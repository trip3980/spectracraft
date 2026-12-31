// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Pitch tracker, declip ring, and real-time block processor peeled from `oem_core.rs`.

use super::*;

impl VxVoiceOemState {
    fn update_clean_pitch_tracker(&mut self) {
        let mut energy = 0.0_f32;
        let mut ordered = [0.0_f32; VX_PITCH_DECIM_SAMPLES];
        for (k, slot) in ordered.iter_mut().enumerate() {
            let idx = (self.pitch_write + k) % VX_PITCH_DECIM_SAMPLES;
            let s = self.pitch_ring[idx];
            *slot = s;
            energy += s * s;
        }

        let rms = vx_sqrt_f32(energy / (VX_PITCH_DECIM_SAMPLES as f32));
        if rms < 0.004 || self.tone_bypass_target > 0.5 {
            self.pitch_corr *= 0.60;
            return;
        }

        let mut best_lag = 60_usize;
        let mut best_corr = -1.0_f32;
        let mut corr_table = [0.0_f32; 96];
        for (lag, corr_slot) in corr_table.iter_mut().enumerate().take(95).skip(30) {
            let mut num = 0.0_f32;
            let mut den_a = 0.0_f32;
            let mut den_b = 0.0_f32;
            let limit = VX_PITCH_DECIM_SAMPLES - lag;
            for i in 0..limit {
                let a = ordered[i];
                let b = ordered[i + lag];
                num += a * b;
                den_a += a * a;
                den_b += b * b;
            }
            let corr = num / (vx_sqrt_f32(den_a * den_b) + 1.0e-9);
            *corr_slot = corr;
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }

        let half_lag = best_lag / 2;
        if half_lag >= 30 && corr_table[half_lag] > best_corr * 0.92 {
            best_lag = half_lag;
            best_corr = corr_table[half_lag];
        }

        let frac_offset = if best_lag > 30 && best_lag < 94 {
            let c_m = corr_table[best_lag - 1];
            let c_0 = corr_table[best_lag];
            let c_p = corr_table[best_lag + 1];
            let denom = 2.0 * (2.0 * c_0 - c_m - c_p);
            if denom.abs() > 1.0e-5 {
                ((c_p - c_m) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        } else {
            0.0
        };
        let precise_lag = (best_lag as f32) + frac_offset;

        if best_corr > 0.58 {
            let target_f0 = (8000.0 / precise_lag).clamp(82.0, 265.0);
            self.locked_f0_hz = 0.65 * self.locked_f0_hz + 0.35 * target_f0;
            self.pitch_corr = 0.55 * self.pitch_corr + 0.45 * best_corr;
        } else {
            self.pitch_corr *= 0.60;
        }
    }

    fn push_and_declip_sample(&mut self, raw_in: f32) -> f32 {
        self.local_rms = (0.9992 * self.local_rms + 0.0008 * raw_in * raw_in).max(1.0e-6);
        let rms_amp = vx_sqrt_f32(self.local_rms);

        let oldest_idx = self.declip_write;
        let out_declipped = self.declip_buf[oldest_idx];
        self.declip_buf[oldest_idx] = raw_in;
        self.declip_write = (self.declip_write + 1) % VX_DECLIP_LOOKAHEAD_SAMPLES;

        if self.declip_cooldown > 0 {
            self.declip_cooldown -= 1;
            return out_declipped;
        }

        let base = self.declip_write;
        let at = |offset: usize| -> f32 {
            self.declip_buf[(base + offset) % VX_DECLIP_LOOKAHEAD_SAMPLES]
        };
        let sm = |offset: usize| -> f32 {
            0.25 * at(offset - 1) + 0.50 * at(offset) + 0.25 * at(offset + 1)
        };

        let y0 = sm(2);
        let sgn = y0.signum();
        let min_rail = (rms_amp * 1.48).max(0.26);
        let m0 = y0 - sm(1);

        if y0.abs() > min_rail * 0.88
            && sm(3).abs() > min_rail
            && sm(3).signum() == sgn
            && m0 * sgn > 0.018
        {
            let rail_ref = sm(3);
            let max_flat_step = (0.20 * m0.abs()).max(0.0055);
            let mut run_len = 0_usize;
            let mut interior_curv_sum = 0.0_f32;

            for k in 3..(VX_DECLIP_LOOKAHEAD_SAMPLES - 6) {
                let cur = sm(k);
                let nxt = sm(k + 1);
                if cur.signum() == sgn
                    && (cur - rail_ref).abs() < 0.022
                    && (nxt - cur).abs() <= max_flat_step
                {
                    run_len += 1;
                    let prv = sm(k - 1);
                    interior_curv_sum += (nxt - 2.0 * cur + prv).abs();
                } else {
                    break;
                }
            }

            if (4..=(VX_DECLIP_LOOKAHEAD_SAMPLES - 8)).contains(&run_len) {
                let end_off = 3 + run_len;
                let y1 = sm(end_off);
                let m1 = sm(end_off + 1) - y1;
                let entry_corner_curv = ((sm(3) - y0) - m0).abs();
                let exit_corner_curv = (m1 - (y1 - sm(end_off - 1))).abs();
                let corner_curv = 0.5 * (entry_corner_curv + exit_corner_curv);
                let mean_interior_curv = interior_curv_sum / (run_len as f32);

                if m1 * sgn < -0.016 && mean_interior_curv < 0.21 * corner_curv {
                    let span_t = (end_off - 2) as f32;
                    let y_mid_actual = sm(2 + (end_off - 2) / 2);
                    let hermite_mid = 0.5 * (y0 + y1) + 0.125 * span_t * (m0 - m1);
                    let arch_excess = (hermite_mid - y_mid_actual) * sgn;

                    if arch_excess > 0.024 {
                        let arch_cap = ((span_t - 3.0) * 0.028).clamp(0.06, 0.44);
                        let max_peak = (rail_ref.abs() * (1.0 + arch_cap)).min(0.66);
                        let peak_mag = hermite_mid.abs();
                        let tangent_scale = if peak_mag > max_peak {
                            ((max_peak - 0.5 * (y0.abs() + y1.abs())).max(0.02)
                                / (0.125 * span_t * (m0 - m1).abs() + 1.0e-6))
                                .clamp(0.08, 1.0)
                        } else {
                            1.0
                        };
                        let tm0 = span_t * m0 * tangent_scale;
                        let tm1 = span_t * m1 * tangent_scale;
                        let steps = end_off - 2;
                        let raw_y0 = at(2);
                        let raw_y1 = at(end_off);

                        for step in 1..steps {
                            let u = (step as f32) / span_t;
                            let u2 = u * u;
                            let u3 = u2 * u;
                            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
                            let h10 = u3 - 2.0 * u2 + u;
                            let h01 = -2.0 * u3 + 3.0 * u2;
                            let h11 = u3 - u2;
                            let restored = (h00 * raw_y0 + h10 * tm0 + h01 * raw_y1 + h11 * tm1)
                                .clamp(-0.92, 0.92);
                            let slot = (base + 2 + step) % VX_DECLIP_LOOKAHEAD_SAMPLES;
                            self.declip_buf[slot] = restored;
                        }
                        self.declip_cooldown = steps;
                    }
                }
            }
        }

        out_declipped
    }

    pub fn process_block(&mut self, samples: &mut [f32]) {
        let chest_gain = self.config.chest_warmth_gain.clamp(0.0, 1.0);
        let tilt_gain = self.config.intelligibility_tilt_gain.clamp(0.0, 1.0);
        let use_iir_driver_hp = self.config.driver_highpass_hz > 65.0;

        for sample_slot in samples.iter_mut() {
            let raw_x = if sample_slot.is_finite() {
                sample_slot.clamp(-1.0e4, 1.0e4)
            } else {
                0.0
            };
            let declipped = self.push_and_declip_sample(raw_x);

            let hop_idx = self.ola_pos % VX_FFT_HOP;
            let spectral_stroke = self.ola_hop_fifo[hop_idx];
            self.ola_in_ring[self.ola_pos] = declipped;
            self.ola_pos = (self.ola_pos + 1) % VX_FFT_LEN;
            if self.ola_pos.is_multiple_of(VX_FFT_HOP) {
                self.process_ola_spectral_frame();
            }

            let bypass_rate = if self.tone_bypass_target > self.tone_bypass_smooth {
                0.004
            } else {
                0.0015
            };
            self.tone_bypass_smooth +=
                bypass_rate * (self.tone_bypass_target - self.tone_bypass_smooth);
            let voice_active_scale = (1.0 - self.tone_bypass_smooth).clamp(0.0, 1.0);

            self.low_pinch_sample_smooth +=
                0.0075 * (self.low_pinch_smooth - self.low_pinch_sample_smooth);
            self.high_pinch_sample_smooth +=
                0.0085 * (self.high_pinch_smooth - self.high_pinch_sample_smooth);

            let decim_s = self.decim_lp.tick(spectral_stroke);
            self.decim_counter += 1;
            if self.decim_counter >= self.decim_step {
                self.decim_counter = 0;
                self.pitch_ring[self.pitch_write] = decim_s;
                self.pitch_write = (self.pitch_write + 1) % VX_PITCH_DECIM_SAMPLES;
                self.pitch_hop_counter += 1;
                if self.pitch_hop_counter >= 64 {
                    self.pitch_hop_counter = 0;
                    self.update_clean_pitch_tracker();
                }
            }

            // Asymmetric 4th-Order Linkwitz-Riley Glottal Closure Stroke (82 .. 330 Hz)
            // 1.08 * v_pos^2 + 0.16 * v_neg^2 preserves sharp one-sided vocal-fold closure snap.
            let v_core = self
                .core_extract_lp
                .tick(self.core_extract_hp.tick(spectral_stroke));
            let abs_core = v_core.abs();
            let core_rate = if abs_core > self.core_env {
                0.06
            } else {
                0.004
            };
            self.core_env += core_rate * (abs_core - self.core_env);

            let asym_glottal =
                (0.62 * v_core * v_core + 0.46 * v_core * abs_core) / (self.core_env + 0.0010);
            let glottal_hp = self
                .glottal_lr_hp2
                .tick(self.glottal_lr_hp1.tick(asym_glottal));
            let glottal_stroke = self
                .glottal_lr_lp2
                .tick(self.glottal_lr_lp1.tick(glottal_hp))
                * chest_gain
                * self.low_pinch_sample_smooth
                * voice_active_scale
                * 3.95;

            // Continuous Vowel-to-Sibilant Orthogonal Self-Convolved Upper Stroke (2.95 .. 6.5 kHz)
            let v_body = self.body_ref_lp.tick(spectral_stroke).abs();
            let body_rate = if v_body > self.body_env { 0.05 } else { 0.004 };
            self.body_env += body_rate * (v_body - self.body_env);

            let v_up = self
                .upper_src_lp
                .tick(self.upper_src_hp.tick(spectral_stroke));
            let abs_up = v_up.abs();
            let up_rate = if abs_up > self.upper_env { 0.24 } else { 0.035 };
            self.upper_env += up_rate * (abs_up - self.upper_env);

            let fric_dom = self.upper_env / (self.body_env + 0.0010);
            let sib_target = ((fric_dom - 0.32) / 0.95).clamp(0.0, 1.0);
            self.sibilant_stroke_smooth += 0.035 * (sib_target - self.sibilant_stroke_smooth);

            let u_raw = v_up / (self.upper_env * 1.12 + 0.0008);
            let u_tilde = u_raw / vx_sqrt_f32(1.0 + u_raw * u_raw);
            let p2_raw = (u_tilde * u_tilde) * self.upper_env;
            let p3_raw = (u_tilde * u_tilde * u_tilde - 0.75 * u_tilde) * self.upper_env;

            let upper_s2 = self.conv_s2_lp.tick(self.conv_s2_hp.tick(p2_raw));
            let upper_s3 = self.conv_s3_lp.tick(self.conv_s3_hp.tick(p3_raw));
            let stroke_drive = 0.96 + 1.15 * self.sibilant_stroke_smooth;
            let upper_stroke = (1.02 * upper_s2 + 2.35 * upper_s3)
                * stroke_drive
                * self.high_pinch_sample_smooth
                * tilt_gain
                * voice_active_scale;

            let full_stroke = spectral_stroke + glottal_stroke + upper_stroke;

            let protected = if use_iir_driver_hp {
                self.driver_protect_hp.tick(full_stroke)
            } else {
                let raw_y = full_stroke - self.dc_prev_x + 0.9992 * self.dc_prev_y;
                let y = if raw_y.is_finite() && raw_y.abs() >= 1.0e-15 {
                    raw_y
                } else {
                    0.0
                };
                self.dc_prev_x = full_stroke;
                self.dc_prev_y = y;
                y
            };
            let out_sample = if !protected.is_finite() || protected.abs() < 1.0e-15 {
                0.0
            } else if protected.abs() > 0.82 {
                let sign = protected.signum();
                let excess = protected.abs() - 0.82;
                sign * (0.82 + 0.14 * (excess / (0.14 + excess)))
            } else {
                protected
            };
            *sample_slot = out_sample;
        }
    }
}
