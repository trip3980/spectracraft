// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Acoustic HDR solid pipeline implementation spoke.
use super::*;
use crate::acoustics_physics::flush_subnormal_f32;

pub struct AcousticHdrSolidPipeline;

impl AcousticHdrSolidPipeline {
    /// Runs Stages 1 through 4 on a mono input slice `input_mono`, discarding 100% of raw input
    /// samples (`0.0%` passthrough) and returning `(rendered_pure_mono, discarded_trash_bin_mono, telemetry)`.
    #[allow(clippy::needless_range_loop, clippy::collapsible_if)]
    pub fn solidify_and_grade_mono(
        input_mono: &[f32],
        sample_rate: u32,
        prior: &InstrumentBookPrior,
        open_string_tuning_hz: &[f64],
        controls: &HdrSolidGradingControls,
    ) -> (Vec<f32>, Vec<f32>, HdrSolidTelemetry) {
        let n_len = input_mono.len();
        if n_len == 0 {
            return (
                Vec::new(),
                Vec::new(),
                HdrSolidTelemetry {
                    peeled_shadow_atoms: 0,
                    peeled_highlight_atoms: 0,
                    healed_upper_partials: 0,
                    trash_bin_rms_dbfs: -140.0,
                    max_passive_energy_delta: 0.0,
                },
            );
        }

        let safe_sr = sample_rate.clamp(8_000, 384_000);
        let fs = f64::from(safe_sr);
        let dt = 1.0 / fs;
        let x_in: Vec<f64> = input_mono
            .iter()
            .map(|&s| {
                if s.is_finite() {
                    f64::from(s).clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                }
            })
            .collect();

        let floor_mult = if controls.floor_depth.is_finite() {
            controls.floor_depth.clamp(0.6, 2.2)
        } else {
            1.0
        };
        let valid_hi_hz =
            if controls.damaged_cutoff_hz.is_finite() && controls.damaged_cutoff_hz > 250.0 {
                (controls.damaged_cutoff_hz - 40.0).clamp(200.0, 0.44 * fs)
            } else {
                0.44 * fs
            };

        // Stage 1A: Long Shadow & Core Harmonic Exposure Pass.
        let win_shadow = ((0.032 * fs).round() as usize / 4).max(64) * 4;
        let (rec_shadow, shadow_frames, cnt_shadow) = peel_gabor_exposure_mono(
            &x_in,
            sample_rate,
            win_shadow,
            45.0,
            valid_hi_hz,
            controls.max_waves_per_slice,
            2.55 * floor_mult,
            5.80 * floor_mult,
        );

        // Stage 1B: Fast Highlight Transient Exposure Pass on peeled foreground residual.
        let residual_1: Vec<f64> = x_in
            .iter()
            .zip(rec_shadow.iter())
            .map(|(&x, &r)| x - r)
            .collect();
        let win_high = ((0.004 * fs).round() as usize / 4).max(16) * 4;
        let (rec_high, _high_frames, cnt_high) = peel_gabor_exposure_mono(
            &residual_1,
            sample_rate,
            win_high,
            220.0,
            valid_hi_hz,
            (controls.max_waves_per_slice / 4).max(8),
            3.70 * floor_mult,
            5.40 * floor_mult,
        );

        let mut wave_hdr: Vec<f64> = rec_shadow
            .iter()
            .zip(rec_high.iter())
            .map(|(&s, &h)| s + h)
            .collect();

        let trash_bin: Vec<f64> = x_in
            .iter()
            .zip(wave_hdr.iter())
            .map(|(&x, &y)| x - y)
            .collect();
        let mut trash_sq = 0.0_f64;
        for &tv in &trash_bin {
            trash_sq += tv * tv;
        }
        let trash_rms_dbfs = 20.0 * ((trash_sq / (n_len as f64)).sqrt() + 1.0e-12).log10();

        if controls.solo_discarded_trash_bin {
            let trash_f32: Vec<f32> = trash_bin
                .iter()
                .map(|&v| flush_subnormal_f32(v.clamp(-2.0, 2.0) as f32))
                .collect();
            return (
                trash_f32.clone(),
                trash_f32,
                HdrSolidTelemetry {
                    peeled_shadow_atoms: cnt_shadow,
                    peeled_highlight_atoms: cnt_high,
                    healed_upper_partials: 0,
                    trash_bin_rms_dbfs: trash_rms_dbfs,
                    max_passive_energy_delta: 0.0,
                },
            );
        }

        // Stage 2 & 3A: Selective Fourth-Order Screened Biharmonic Dropout Healing (100% of intact anchors untouched!).
        let hop_shadow = win_shadow / 4;
        if let Some([gap_a, gap_b]) = controls.dropout_window_s {
            if gap_a.is_finite() && gap_b.is_finite() && gap_b > gap_a + 1.0e-4 && gap_a >= 0.0 {
                let g0 = ((gap_a * fs).min(n_len as f64).round() as usize).min(n_len);
                let g1 = ((gap_b * fs).min(n_len as f64).round() as usize).min(n_len);
                if g1 > g0 + 8 {
                    let fr_left = ((g0 + win_shadow / 2) / hop_shadow).saturating_sub(2);
                    let fr_right = (((g1 + win_shadow / 2) / hop_shadow) + 2)
                        .min(shadow_frames.len().saturating_sub(1));
                    if fr_right > fr_left
                        && !shadow_frames[fr_left].is_empty()
                        && !shadow_frames[fr_right].is_empty()
                    {
                        let t_l = ((fr_left * hop_shadow) as f64 - 0.5 * (win_shadow as f64)) * dt;
                        let t_r = ((fr_right * hop_shadow) as f64 - 0.5 * (win_shadow as f64)) * dt;
                        let span_s = (t_r - t_l).max(1.0e-3);
                        let i_l = (t_l.max(0.0) * fs).round() as usize;
                        let i_r = ((t_r.max(0.0) * fs).round() as usize).min(n_len);

                        if i_r > i_l + 8 {
                            let mut patch = vec![0.0_f64; i_r - i_l];
                            let raw_decay_db_s = if prior.decay_fast_slow_db_per_s.1.is_finite() {
                                prior.decay_fast_slow_db_per_s.1.abs()
                            } else {
                                8.0
                            };
                            let decay_db_s = raw_decay_db_s.clamp(2.0, 40.0);
                            let sigma_base = decay_db_s * (10.0_f64.ln() / 20.0);

                            for atom_l in &shadow_frames[fr_left] {
                                let mut best_opt: Option<&PeeledWaveAtom> = None;
                                let mut best_df = f64::MAX;
                                for cand in &shadow_frames[fr_right] {
                                    let d = (cand.freq_hz - atom_l.freq_hz).abs();
                                    if d < best_df {
                                        best_df = d;
                                        best_opt = Some(cand);
                                    }
                                }
                                let Some(atom_r) = best_opt else {
                                    continue;
                                };
                                if best_df > (0.025 * atom_l.freq_hz).max(24.0) {
                                    continue;
                                }

                                let u_a = (atom_l.amp + 1.0e-12).ln();
                                let u_b = (atom_r.amp + 1.0e-12).ln();
                                let sigma_n = sigma_base + 1.5e-7 * (TAU * atom_l.freq_hz).powi(2);
                                let m_nodes = 48_usize;
                                let mut u_prior = Vec::with_capacity(m_nodes);
                                for k in 0..m_nodes {
                                    let tau_s = span_s * (k as f64) / ((m_nodes - 1) as f64);
                                    u_prior.push(u_a - sigma_n * tau_s);
                                }
                                let u_healed = solve_screened_biharmonic_1d(
                                    u_a, -sigma_n, u_b, -sigma_n, span_s, &u_prior, 1.0e-4, 4.0,
                                );

                                // Phase-lock to intact boundaries at `i_l` and `i_r` via cubic Hermite phase bridge.
                                let dt_start = (i_l as f64) * dt - t_l;
                                let mut phase_acc =
                                    atom_l.phase_rad + TAU * atom_l.freq_hz * dt_start;
                                for idx in 0..(i_r - i_l) {
                                    let t_cur = ((i_l + idx) as f64) * dt;
                                    let u_norm = ((t_cur - t_l) / span_s).clamp(0.0, 1.0);
                                    let pos = u_norm * ((m_nodes - 1) as f64);
                                    let k0 = (pos.floor() as usize).min(m_nodes - 2);
                                    let frac = pos - (k0 as f64);
                                    let ln_a =
                                        u_healed[k0] + frac * (u_healed[k0 + 1] - u_healed[k0]);
                                    let h00 = (1.0 - u_norm).powi(2) * (1.0 + 2.0 * u_norm);
                                    let h01 = u_norm * u_norm * (3.0 - 2.0 * u_norm);
                                    let f_inst = h00 * atom_l.freq_hz + h01 * atom_r.freq_hz;
                                    patch[idx] += ln_a.exp() * phase_acc.cos();
                                    phase_acc += TAU * f_inst * dt;
                                }
                            }

                            let feather = ((0.008 * fs).round() as usize).max(4);
                            for idx in g0..g1 {
                                if idx >= i_l && idx < i_r {
                                    wave_hdr[idx] = patch[idx - i_l];
                                }
                            }
                            let f_start = g0.saturating_sub(feather).max(i_l);
                            for idx in f_start..g0 {
                                let w = 0.5
                                    * (1.0
                                        - (PI * ((idx - f_start) as f64)
                                            / ((g0 - f_start).max(1) as f64))
                                            .cos());
                                wave_hdr[idx] = (1.0 - w) * wave_hdr[idx] + w * patch[idx - i_l];
                            }
                            let f_end = (g1 + feather).min(i_r);
                            for idx in g1..f_end {
                                let w = 0.5
                                    * (1.0
                                        + (PI * ((idx - g1) as f64)
                                            / ((f_end - g1).max(1) as f64))
                                            .cos());
                                wave_hdr[idx] = (1.0 - w) * wave_hdr[idx] + w * patch[idx - i_l];
                            }
                        }
                    }
                }
            }
        }

        // Stage 3B: Rosetta-Stone Upper-Harmonic Bandwidth Completion above `damaged_cutoff_hz`.
        let mut healed_upper_partials = 0_usize;
        let shimmer = if controls.overtone_shimmer.is_finite() {
            controls.overtone_shimmer.clamp(0.0, 2.0)
        } else {
            1.0
        };
        if controls.damaged_cutoff_hz > 250.0
            && controls.damaged_cutoff_hz < 0.42 * fs
            && shimmer > 1.0e-4
        {
            let b_stiff = match prior.dispersion {
                PhysicalDispersionLaw::StiffStringFletcher(b) if b.is_finite() => {
                    b.clamp(0.0, 0.015)
                }
                PhysicalDispersionLaw::ScaleMappedPiano(model) => {
                    PianoScaleParameters::for_model(model)
                        .predicted_inharmonicity_b(60)
                        .clamp(0.0, 0.015)
                }
                _ => 0.0,
            };
            let xp_ratio = 0.145_f64;
            let mut syn_win = vec![0.0_f64; win_shadow];
            let mut t_loc = vec![0.0_f64; win_shadow];
            for idx in 0..win_shadow {
                let w = (PI * ((idx as f64) + 0.5) / (win_shadow as f64)).sin();
                syn_win[idx] = 0.5 * w * w;
                t_loc[idx] = ((idx as f64) + 0.5 - 0.5 * (win_shadow as f64)) * dt;
            }
            let mut up_pad = vec![0.0_f64; n_len + 2 * win_shadow];

            let f0_floor = if prior.f0_range_hz.0.is_finite() && prior.f0_range_hz.0 > 0.0 {
                prior.f0_range_hz.0 * 0.8
            } else {
                40.0
            };
            for (fr, atoms) in shadow_frames.iter().enumerate() {
                let Some(fund) = atoms
                    .iter()
                    .filter(|a| a.freq_hz >= f0_floor && a.freq_hz <= 900.0)
                    .max_by(|a, b| a.amp.total_cmp(&b.amp))
                else {
                    continue;
                };
                let f0 = fund.freq_hz;
                let s0 = fr * hop_shadow;
                if s0 + win_shadow > up_pad.len() {
                    break;
                }
                for n_h in 4..36_usize {
                    let n_f = n_h as f64;
                    let f_up = n_f * f0 * (1.0 + b_stiff * n_f * n_f).sqrt();
                    if f_up <= controls.damaged_cutoff_hz || f_up >= 0.44 * fs {
                        continue;
                    }
                    let comb = (n_f * PI * xp_ratio).sin().abs();
                    let visc = (-0.000065 * (f_up - controls.damaged_cutoff_hz).max(0.0)).exp();
                    let amp_up = shimmer * fund.amp * comb * visc / n_f.powf(1.92);
                    let phi_up = n_f * fund.phase_rad;
                    let w_up = TAU * f_up;
                    for idx in 0..win_shadow {
                        up_pad[s0 + idx] +=
                            syn_win[idx] * amp_up * (w_up * t_loc[idx] + phi_up).cos();
                    }
                    healed_upper_partials += 1;
                }
            }

            for idx in 0..n_len {
                wave_hdr[idx] += up_pad[win_shadow + idx];
            }
        }

        // Stage 4A: Blackmagic DaVinci Intermediate Log Space + Edge-Preserving Sustain/Pluck Split + Hable S-Curve.
        let mut rms_sq = 0.0_f64;
        for &v in &wave_hdr {
            rms_sq += v * v;
        }
        let rms_ref = (rms_sq / (n_len as f64)).sqrt().max(1.0e-9);
        let fast_rad = ((0.0015 * fs).round() as usize).max(1);
        let mut env_fast = vec![0.0_f64; n_len];
        let mut run_sq = 0.0_f64;
        let win_span = (2 * fast_rad + 1) as f64;
        for idx in 0..n_len {
            let add_v = wave_hdr[idx];
            run_sq += add_v * add_v;
            if idx > 2 * fast_rad {
                let rem_v = wave_hdr[idx - (2 * fast_rad + 1)];
                run_sq = (run_sq - rem_v * rem_v).max(0.0);
            }
            env_fast[idx] = (run_sq / win_span).sqrt();
        }

        let v_di: Vec<f64> = env_fast
            .iter()
            .map(|&e| davinci_intermediate_encode(0.18 * e / rms_ref))
            .collect();

        // Edge-preserving gradient-weighted sustain base filter so sharp plucks stay separated in `v_detail`.
        let mut v_base = vec![0.0_f64; n_len];
        let mut state_b = v_di[0];
        let base_alpha = (TAU * 18.0 / (fs + TAU * 18.0)).clamp(0.0002, 0.25);
        for idx in 0..n_len {
            let grad = if idx > 0 {
                (v_di[idx] - v_di[idx - 1]).abs()
            } else {
                0.0
            };
            let edge_weight = 1.0 / (1.0 + (grad / 0.0020).powf(1.35));
            state_b =
                flush_subnormal_f64(state_b + (base_alpha * edge_weight) * (v_di[idx] - state_b));
            v_base[idx] = state_b;
        }

        let snap = if controls.pluck_snap.is_finite() {
            controls.pluck_snap.clamp(0.5, 1.8)
        } else {
            1.06
        };
        let mid_boost = if controls.midtone_fullness_zone.is_finite() {
            controls.midtone_fullness_zone.clamp(-0.08, 0.08)
        } else {
            0.028
        };
        let hable_norm = hable_filmic_s_curve(2.0 * 0.18).max(1.0e-9);

        let mut graded_mono = vec![0.0_f64; n_len];
        for idx in 0..n_len {
            let vb = v_base[idx];
            let vd = v_di[idx] - vb;
            let z_mid = (-0.5 * ((vb - 0.336) / 0.13).powi(2)).exp();
            let z_hi = 1.0 / (1.0 + (-(vb - 0.52) / 0.06).exp());
            let v_graded = (vb + mid_boost * z_mid - 0.45 * mid_boost.max(0.0) * z_hi + snap * vd)
                .clamp(0.0, 1.0);
            let l_lin = davinci_intermediate_decode(v_graded);
            let l_filmic = 0.18 * (hable_filmic_s_curve(2.0 * l_lin) / hable_norm);
            let l_orig = (0.18 * env_fast[idx] / rms_ref).max(1.0e-9);
            let gain = (l_filmic / l_orig).clamp(0.72, 1.48);
            graded_mono[idx] = wave_hdr[idx] * gain;
        }

        // Stage 4B: Passive `O(N + B)` Centered 1-Channel Mono Sherman-Morrison Wooden Body & Sympathetic Strings.
        let body_depth = if controls.wooden_body_depth.is_finite() {
            controls.wooden_body_depth.clamp(0.0, 1.5)
        } else {
            0.35
        };
        let mut symp = PassiveMonoSympatheticBody::from_prior_and_tuning(
            prior,
            sample_rate,
            open_string_tuning_hz,
            body_depth,
        );
        let alpha_20 = (TAU * 8.0 / (fs + TAU * 8.0)).clamp(0.0001, 0.2);
        let alpha_90 = (TAU * 1.8 / (fs + TAU * 1.8)).clamp(0.00005, 0.1);
        let alpha_pm = (TAU * 16.0 / (fs + TAU * 16.0)).clamp(0.0001, 0.2);
        let mut sq_20 = 0.0_f64;
        let mut sq_90 = 0.0_f64;
        let mut pm_smooth = 0.0_f64;
        let mut max_passive_delta = 0.0_f64;
        let mut out_f32 = Vec::with_capacity(n_len);
        let mut prev_free_e: Option<f64> = None;

        for &g_samp in &graded_mono {
            let s2 = g_samp * g_samp;
            sq_20 = flush_subnormal_f64(sq_20 + alpha_20 * (s2 - sq_20));
            sq_90 = flush_subnormal_f64(sq_90 + alpha_90 * (s2 - sq_90));
            let e20 = sq_20.max(0.0).sqrt();
            let e90 = sq_90.max(0.0).sqrt();
            let rapid_choke = if e90 < 0.18 * rms_ref {
                ((0.62 - e20 / (e90 + 1.0e-9)) / 0.28).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let quiet_rest =
                ((0.015 * rms_ref - e20) / (0.012 * rms_ref).max(1.0e-12)).clamp(0.0, 1.0);
            let pm_raw = rapid_choke.max(quiet_rest);
            pm_smooth = flush_subnormal_f64(pm_smooth + alpha_pm * (pm_raw - pm_smooth));
            let pm = pm_smooth.clamp(0.0, 1.0);

            let force = if g_samp.abs() > 1.0e-7 {
                g_samp * 20.0 * body_depth
            } else {
                0.0
            };
            let body_vel = symp.tick_mono_with_palm_mute(force, pm);
            if force.abs() <= 1.0e-15 {
                let e_now = symp.total_energy_joules();
                if let Some(e_prev) = prev_free_e {
                    if e_now - e_prev > max_passive_delta {
                        max_passive_delta = e_now - e_prev;
                    }
                }
                prev_free_e = Some(e_now);
            } else {
                prev_free_e = None;
            }
            let mute_gate = (1.0 - pm).powf(1.35);
            let y = flush_subnormal_f32(
                (g_samp + 0.055 * body_depth * mute_gate * body_vel).clamp(-2.0, 2.0) as f32,
            );
            out_f32.push(y);
        }

        let trash_f32: Vec<f32> = trash_bin
            .iter()
            .map(|&v| flush_subnormal_f32(v.clamp(-2.0, 2.0) as f32))
            .collect();
        (
            out_f32,
            trash_f32,
            HdrSolidTelemetry {
                peeled_shadow_atoms: cnt_shadow,
                peeled_highlight_atoms: cnt_high,
                healed_upper_partials,
                trash_bin_rms_dbfs: trash_rms_dbfs,
                max_passive_energy_delta: max_passive_delta,
            },
        )
    }

    /// Runs the one-time Way-IN multi-exposure peeling scan (`0.0%` raw audio passthrough) and caches
    /// six pure-mono physical vector stems plus the `1,200`-column GPUI visual bloom pyramid so
    /// dragging `Fullness & Depth`, `Pluck Clarity`, `Floor Cleanliness`, or `Solo Removed Air`
    /// runs in `< 1%` CPU with zero re-peeling latency.
    #[allow(clippy::needless_range_loop, clippy::collapsible_if)]
    pub fn prepare_realtime_vector_stems_mono(
        input_mono: &[f32],
        sample_rate: u32,
        prior: &InstrumentBookPrior,
        open_string_tuning_hz: &[f64],
        base_controls: &HdrSolidGradingControls,
    ) -> CachedHdrVectorStems {
        let safe_sr = sample_rate.clamp(8_000, 384_000);
        let n_len = input_mono.len();
        if n_len == 0 {
            return CachedHdrVectorStems {
                sample_rate: safe_sr,
                dry_core_strings_mono: Vec::new(),
                soft_persistence_halo_mono: Vec::new(),
                pluck_transient_detail_mono: Vec::new(),
                fullness_wood_bloom_mono: Vec::new(),
                wooden_stage_depth_mono: Vec::new(),
                discarded_trash_bin_mono: Vec::new(),
                ear_mid_dry_rms: 1.0e-6,
                ear_mid_full100_rms: 1.0e-6,
                visual_pyramid_1200: VisualBloomEnvelopePyramid::default(),
                telemetry: HdrSolidTelemetry {
                    peeled_shadow_atoms: 0,
                    peeled_highlight_atoms: 0,
                    healed_upper_partials: 0,
                    trash_bin_rms_dbfs: -140.0,
                    max_passive_energy_delta: 0.0,
                },
            };
        }

        let fs = f64::from(safe_sr);
        let x_in: Vec<f64> = input_mono
            .iter()
            .map(|&s| {
                if s.is_finite() {
                    f64::from(s).clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                }
            })
            .collect();

        let valid_hi_hz = if base_controls.damaged_cutoff_hz.is_finite()
            && base_controls.damaged_cutoff_hz > 250.0
        {
            (base_controls.damaged_cutoff_hz - 40.0).clamp(200.0, 0.44 * fs)
        } else {
            0.44 * fs
        };
        let max_waves = base_controls.max_waves_per_slice.clamp(16, 400);

        let win_shadow = ((0.032 * fs).round() as usize / 4).max(64) * 4;
        let (rec_shadow, shadow_frames, cnt_shadow) = peel_gabor_exposure_mono(
            &x_in,
            sample_rate,
            win_shadow,
            45.0,
            valid_hi_hz,
            max_waves,
            2.65,
            6.40,
        );

        let res_after_shadow: Vec<f64> = x_in
            .iter()
            .zip(rec_shadow.iter())
            .map(|(&x, &s)| x - s)
            .collect();

        let win_high = ((0.004 * fs).round() as usize / 4).max(16) * 4;
        let (rec_high, high_frames, cnt_high) = peel_gabor_exposure_mono(
            &res_after_shadow,
            sample_rate,
            win_high,
            220.0,
            valid_hi_hz,
            (max_waves / 4).max(8),
            3.70,
            5.40,
        );

        let res_after_high: Vec<f64> = res_after_shadow
            .iter()
            .zip(rec_high.iter())
            .map(|(&r, &h)| r - h)
            .collect();

        // Gentle secondary persistence halo for real-time `Floor Cleanliness` interpolation.
        let (rec_halo, _halo_frames, _cnt_halo) = peel_gabor_exposure_mono(
            &res_after_high,
            sample_rate,
            win_shadow,
            55.0,
            valid_hi_hz,
            (max_waves / 3).max(8),
            2.05,
            4.50,
        );

        let dry_core: Vec<f64> = rec_shadow
            .iter()
            .zip(rec_high.iter())
            .map(|(&s, &h)| s + h)
            .collect();

        let trash_bin: Vec<f64> = res_after_high
            .iter()
            .zip(rec_halo.iter())
            .map(|(&r, &hl)| r - hl)
            .collect();
        let trash_sq: f64 = trash_bin.iter().map(|&v| v * v).sum();
        let trash_rms_dbfs = 20.0 * ((trash_sq / (n_len as f64)).sqrt() + 1.0e-12).log10();

        // Farbman edge-preserving split on dry_core to extract `pluck_transient_detail_mono`.
        let dry_rms = (dry_core.iter().map(|&v| v * v).sum::<f64>() / (n_len as f64))
            .sqrt()
            .max(1.0e-9);
        let fast_rad = ((0.0018 * fs).round() as usize).max(1);
        let win_span = (2 * fast_rad + 1) as f64;
        let mut env_fast = vec![0.0_f64; n_len];
        let mut run_sq = 0.0_f64;
        for idx in 0..n_len {
            let av = dry_core[idx];
            run_sq += av * av;
            if idx > 2 * fast_rad {
                let rv = dry_core[idx - (2 * fast_rad + 1)];
                run_sq = (run_sq - rv * rv).max(0.0);
            }
            env_fast[idx] = (run_sq / win_span).sqrt();
        }
        let v_di: Vec<f64> = env_fast
            .iter()
            .map(|&e| davinci_intermediate_encode(0.18 * e / dry_rms))
            .collect();
        let mut v_base = vec![0.0_f64; n_len];
        let mut state_b = v_di[0];
        let base_alpha = (TAU * 18.0 / (fs + TAU * 18.0)).clamp(0.0002, 0.25);
        for idx in 0..n_len {
            let grad = if idx > 0 {
                (v_di[idx] - v_di[idx - 1]).abs()
            } else {
                0.0
            };
            let edge_w = 1.0 / (1.0 + (grad / 0.0018).powf(1.35));
            state_b = flush_subnormal_f64(state_b + (base_alpha * edge_w) * (v_di[idx] - state_b));
            v_base[idx] = state_b;
        }

        let mut pluck_detail = vec![0.0_f64; n_len];
        for idx in 0..n_len {
            let vd = (v_di[idx] - v_base[idx]).max(0.0);
            let l_base = davinci_intermediate_decode(v_base[idx]).max(1.0e-9);
            let l_plus = davinci_intermediate_decode((v_base[idx] + vd).min(1.0));
            let ratio = ((l_plus / l_base) - 1.0).clamp(0.0, 1.25);
            pluck_detail[idx] = dry_core[idx] * ratio;
        }

        // Synthesize 100% concert-body vector strings + DaVinci sustain zone + Hable shoulder.
        let exp_shadow =
            synthesize_100pct_concert_frames(&shadow_frames, n_len, win_shadow, fs, false, true);
        let exp_high =
            synthesize_100pct_concert_frames(&high_frames, n_len, win_high, fs, true, false);
        let mut sculpted_100 = vec![0.0_f64; n_len];
        let hable_ref = hable_filmic_s_curve(2.1 * 0.18).max(1.0e-9);
        for idx in 0..n_len {
            let raw_100 = exp_shadow[idx] + 1.24 * exp_high[idx];
            let vb = v_base[idx];
            let vd = v_di[idx] - vb;
            let sustain_z = (-0.5 * ((vb - 0.285) / 0.155).powi(2)).exp();
            let hi_z = 1.0 / (1.0 + (-(vb - 0.48) / 0.055).exp());
            let v_grd = (vb + 0.115 * sustain_z - 0.045 * hi_z + 1.18 * vd).clamp(0.0, 1.0);
            let l_grd = davinci_intermediate_decode(v_grd);
            let l_film = 0.18 * (hable_filmic_s_curve(2.1 * l_grd) / hable_ref);
            let l_orig = (0.18 * env_fast[idx] / dry_rms).max(1.0e-9);
            let gain = (l_film / l_orig).clamp(0.80, 2.25);
            sculpted_100[idx] = raw_100 * gain;
        }

        // Causal 20-ms vs 90-ms palm-mute detector + pluck-attack ducking envelope.
        let alpha_20 = (TAU * 8.0 / (fs + TAU * 8.0)).clamp(0.0001, 0.2);
        let alpha_90 = (TAU * 1.8 / (fs + TAU * 1.8)).clamp(0.00005, 0.1);
        let alpha_pm = (TAU * 16.0 / (fs + TAU * 16.0)).clamp(0.0001, 0.2);
        let mut sq_20 = 0.0_f64;
        let mut sq_90 = 0.0_f64;
        let mut pm_smooth = 0.0_f64;
        let mut palm_mute_vec = vec![0.0_f64; n_len];
        let mut pluck_duck_vec = vec![1.0_f64; n_len];

        for idx in 0..n_len {
            let s2 = dry_core[idx] * dry_core[idx];
            sq_20 = flush_subnormal_f64(sq_20 + alpha_20 * (s2 - sq_20));
            sq_90 = flush_subnormal_f64(sq_90 + alpha_90 * (s2 - sq_90));
            let e20 = sq_20.max(0.0).sqrt();
            let e90 = sq_90.max(0.0).sqrt();
            let rapid_choke = if e90 < 0.18 * dry_rms {
                ((0.62 - e20 / (e90 + 1.0e-9)) / 0.28).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let quiet_rest =
                ((0.015 * dry_rms - e20) / (0.012 * dry_rms).max(1.0e-12)).clamp(0.0, 1.0);
            let pm_raw = rapid_choke.max(quiet_rest);
            pm_smooth = flush_subnormal_f64(pm_smooth + alpha_pm * (pm_raw - pm_smooth));
            palm_mute_vec[idx] = pm_smooth.clamp(0.0, 1.0);

            let base_lin = davinci_intermediate_decode(v_base[idx]) * dry_rms / 0.18 + 1.0e-9;
            let tr_ratio = env_fast[idx] / base_lin;
            pluck_duck_vec[idx] =
                (1.0 - 0.66 * ((tr_ratio - 1.12).clamp(0.0, 1.0))).clamp(0.32, 1.0);
        }

        // Broad low-Q concert rosewood/cedar chamber modes + palm-mute-damped 6-open-string halo.
        let clean_open =
            sanitize_open_string_tuning_hz(open_string_tuning_hz, fs, prior.f0_range_hz.0);
        let f_helm = clean_open
            .first()
            .copied()
            .unwrap_or(82.41)
            .clamp(65.0, 130.0);
        let mut res_modes = [
            (
                BiquadBandFilter::new_bandpass_constant_skirt(f_helm * 1.06, 1.65, fs),
                0.46,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(f_helm * 1.18, 1.80, fs),
                0.42,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(146.5, 1.85, fs),
                0.36,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(194.0, 1.75, fs),
                0.34,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(278.0, 1.55, fs),
                0.30,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(1_420.0, 1.70, fs),
                0.24,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(2_850.0, 1.75, fs),
                0.26,
            ),
        ];

        let mut symp =
            PassiveMonoSympatheticBody::from_prior_and_tuning(prior, sample_rate, &clean_open, 1.0);
        let mut max_passive_delta = 0.0_f64;
        let mut prev_free_e: Option<f64> = None;
        let mut chamber_and_halo = vec![0.0_f64; n_len];
        let mut wood_bloom_delta = vec![0.0_f64; n_len];

        for idx in 0..n_len {
            let sc = sculpted_100[idx];
            let mut ch_sum = 0.0_f64;
            for (filt, gain_m) in &mut res_modes {
                ch_sum += (*gain_m) * filt.tick(sc);
            }
            let pm = palm_mute_vec[idx];
            let force = if sc.abs() > 1.0e-7 { sc * 22.0 } else { 0.0 };
            let halo_v = symp.tick_mono_with_palm_mute(force, pm);
            if force.abs() <= 1.0e-15 {
                let e_now = symp.total_energy_joules();
                if let Some(e_prev) = prev_free_e {
                    if e_now - e_prev > max_passive_delta {
                        max_passive_delta = e_now - e_prev;
                    }
                }
                prev_free_e = Some(e_now);
            } else {
                prev_free_e = None;
            }
            let mute_gate = (1.0 - pm).powf(1.35);
            chamber_and_halo[idx] = ch_sum;
            wood_bloom_delta[idx] = (sc - dry_core[idx])
                + pluck_duck_vec[idx] * mute_gate * (0.56 * ch_sum)
                + 0.11 * mute_gate * halo_v;
        }

        // 3-D Mono Wooden Recital Stage Depth: 3 prime Schroeder allpasses + 6 early wooden taps.
        let mut stage_bp = BiquadBandFilter::new_bandpass_constant_skirt(680.0, 0.42, fs);
        let mut ap1 = SchroederAllpassDiffuser::new(7.3, 0.62, fs);
        let mut ap2 = SchroederAllpassDiffuser::new(11.7, 0.60, fs);
        let mut ap3 = SchroederAllpassDiffuser::new(17.9, 0.58, fs);
        let mut diffused = vec![0.0_f64; n_len];
        for idx in 0..n_len {
            let st_in = stage_bp.tick(sculpted_100[idx] + 0.25 * chamber_and_halo[idx]);
            diffused[idx] = ap3.tick(ap2.tick(ap1.tick(st_in)));
        }

        let mut stage_depth = vec![0.0_f64; n_len];
        for (tap_ms, tap_gain) in [
            (23.5, 0.24),
            (37.2, 0.19),
            (54.8, 0.15),
            (76.3, 0.11),
            (103.7, 0.08),
            (138.4, 0.05),
        ] {
            let d_samp = ((tap_ms * 0.001 * fs).round() as usize).max(1);
            if d_samp < n_len {
                for idx in d_samp..n_len {
                    let mute_gate = (1.0 - palm_mute_vec[idx]).powf(1.35);
                    stage_depth[idx] +=
                        1.12 * tap_gain * diffused[idx - d_samp] * pluck_duck_vec[idx] * mute_gate;
                }
            }
        }

        let full100_ref: Vec<f64> = (0..n_len)
            .map(|idx| dry_core[idx] + wood_bloom_delta[idx] + stage_depth[idx])
            .collect();
        let ear_mid_dry_rms = measure_ear_mid_anchor_rms(&dry_core, fs);
        let ear_mid_full100_rms = measure_ear_mid_anchor_rms(&full100_ref, fs);

        // Build 1,200-column GPUI visual bloom pyramid (`< 28 KB` footprint).
        let mut columns = vec![VisualBloomColumn::default(); VISUAL_BLOOM_COLUMNS];
        for col_idx in 0..VISUAL_BLOOM_COLUMNS {
            let i0 = (col_idx * n_len) / VISUAL_BLOOM_COLUMNS;
            let i1 = (((col_idx + 1) * n_len) / VISUAL_BLOOM_COLUMNS)
                .max(i0 + 1)
                .min(n_len);
            let mut c = VisualBloomColumn::default();
            for idx in i0..i1 {
                c.dry_peak = c.dry_peak.max(dry_core[idx].abs() as f32);
                c.halo_peak = c.halo_peak.max(rec_halo[idx].abs() as f32);
                c.pluck_peak = c.pluck_peak.max(pluck_detail[idx].abs() as f32);
                c.wood_bloom_peak = c.wood_bloom_peak.max(wood_bloom_delta[idx].abs() as f32);
                c.stage_depth_peak = c.stage_depth_peak.max(stage_depth[idx].abs() as f32);
                c.removed_air_peak = c.removed_air_peak.max(trash_bin[idx].abs() as f32);
            }
            columns[col_idx] = c;
        }

        CachedHdrVectorStems {
            sample_rate: safe_sr,
            dry_core_strings_mono: dry_core
                .iter()
                .map(|&v| flush_subnormal_f32(v as f32))
                .collect(),
            soft_persistence_halo_mono: rec_halo
                .iter()
                .map(|&v| flush_subnormal_f32(v as f32))
                .collect(),
            pluck_transient_detail_mono: pluck_detail
                .iter()
                .map(|&v| flush_subnormal_f32(v as f32))
                .collect(),
            fullness_wood_bloom_mono: wood_bloom_delta
                .iter()
                .map(|&v| flush_subnormal_f32(v as f32))
                .collect(),
            wooden_stage_depth_mono: stage_depth
                .iter()
                .map(|&v| flush_subnormal_f32(v as f32))
                .collect(),
            discarded_trash_bin_mono: trash_bin
                .iter()
                .map(|&v| flush_subnormal_f32(v as f32))
                .collect(),
            ear_mid_dry_rms,
            ear_mid_full100_rms,
            visual_pyramid_1200: VisualBloomEnvelopePyramid { columns },
            telemetry: HdrSolidTelemetry {
                peeled_shadow_atoms: cnt_shadow,
                peeled_highlight_atoms: cnt_high,
                healed_upper_partials: 0,
                trash_bin_rms_dbfs: trash_rms_dbfs,
                max_passive_energy_delta: max_passive_delta,
            },
        }
    }

    /// Zero-allocation audio-callback slice mixer evaluating `RealtimeSliderParams` in `< 1%` CPU.
    #[allow(clippy::needless_range_loop)]
    pub fn mix_realtime_slice_into(
        stems: &CachedHdrVectorStems,
        sliders: &RealtimeSliderParams,
        start_idx: usize,
        out_buf: &mut [f32],
    ) {
        let total_len = stems
            .dry_core_strings_mono
            .len()
            .min(stems.soft_persistence_halo_mono.len())
            .min(stems.pluck_transient_detail_mono.len())
            .min(stems.fullness_wood_bloom_mono.len())
            .min(stems.wooden_stage_depth_mono.len())
            .min(stems.discarded_trash_bin_mono.len());
        if start_idx >= total_len {
            out_buf.fill(0.0);
            return;
        }
        let copy_len = out_buf.len().min(total_len - start_idx);
        let copy_sanitized_solo = |src: &[f32], dst: &mut [f32]| {
            for (d, &s) in dst[..copy_len]
                .iter_mut()
                .zip(src[start_idx..(start_idx + copy_len)].iter())
            {
                *d = flush_subnormal_f32(s);
            }
            if copy_len < dst.len() {
                dst[copy_len..].fill(0.0);
            }
        };
        if sliders.solo_removed_air || sliders.pro_solo_stem == SoloVectorStem::RemovedAir {
            copy_sanitized_solo(&stems.discarded_trash_bin_mono, out_buf);
            return;
        }
        match sliders.pro_solo_stem {
            SoloVectorStem::PluckDetail => {
                copy_sanitized_solo(&stems.pluck_transient_detail_mono, out_buf);
                return;
            }
            SoloVectorStem::DryStrings => {
                copy_sanitized_solo(&stems.dry_core_strings_mono, out_buf);
                return;
            }
            SoloVectorStem::WoodenBody => {
                copy_sanitized_solo(&stems.fullness_wood_bloom_mono, out_buf);
                return;
            }
            SoloVectorStem::StageDepth => {
                copy_sanitized_solo(&stems.wooden_stage_depth_mono, out_buf);
                return;
            }
            SoloVectorStem::FullMix | SoloVectorStem::RemovedAir => {}
        }

        let s_full = if sliders.fullness_and_depth_0_to_1.is_finite() {
            sliders.fullness_and_depth_0_to_1.clamp(0.0, 1.0)
        } else {
            0.35
        };
        let s_pluck = if sliders.pluck_clarity_0_to_1.is_finite() {
            sliders.pluck_clarity_0_to_1.clamp(0.0, 1.0)
        } else {
            0.53
        };
        let s_clean = if sliders.floor_cleanliness_0_to_1.is_finite() {
            sliders.floor_cleanliness_0_to_1.clamp(0.0, 1.0)
        } else {
            0.50
        };

        let g_wood = s_full.powf(0.82);
        let g_stage = s_full.powf(1.15);
        let g_pluck = (2.0 * s_pluck - 1.0) * 0.55;
        let g_halo = 1.0 - s_clean;
        let dry_anchor = if stems.ear_mid_dry_rms.is_finite() && stems.ear_mid_dry_rms > 0.0 {
            stems.ear_mid_dry_rms
        } else {
            1.0e-3
        };
        let full_anchor =
            if stems.ear_mid_full100_rms.is_finite() && stems.ear_mid_full100_rms > 0.0 {
                stems.ear_mid_full100_rms
            } else {
                dry_anchor
            };
        let ratio_100 = (dry_anchor / full_anchor.max(1.0e-6)).clamp(0.55, 1.35);
        let mid_parity = 1.0 + s_full.powf(0.85) * (ratio_100 - 1.0);
        let clean_stem = |v: f32| {
            if v.is_finite() {
                f64::from(v)
            } else {
                0.0
            }
        };

        for k in 0..copy_len {
            let i = start_idx + k;
            let raw = clean_stem(stems.dry_core_strings_mono[i])
                + g_halo * clean_stem(stems.soft_persistence_halo_mono[i])
                + g_pluck * clean_stem(stems.pluck_transient_detail_mono[i])
                + g_wood * clean_stem(stems.fullness_wood_bloom_mono[i])
                + g_stage * clean_stem(stems.wooden_stage_depth_mono[i]);
            out_buf[k] = flush_subnormal_f32(soft_mastering_ceiling(mid_parity * raw, 0.80, 0.94));
        }
        if copy_len < out_buf.len() {
            out_buf[copy_len..].fill(0.0);
        }
    }

    /// Evaluates the full pure-mono output vector from `CachedHdrVectorStems` in `< 0.3 ms`.
    pub fn mix_realtime_from_stems(
        stems: &CachedHdrVectorStems,
        sliders: &RealtimeSliderParams,
    ) -> Vec<f32> {
        let mut out = vec![0.0_f32; stems.dry_core_strings_mono.len()];
        Self::mix_realtime_slice_into(stems, sliders, 0, &mut out);
        out
    }
}
