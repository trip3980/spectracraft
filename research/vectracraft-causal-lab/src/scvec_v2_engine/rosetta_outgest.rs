// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Rosetta outgest synthesis and mirror receipt audit spoke.
use super::*;

/// Rosetta-driven `.scvec v2` out-gest (`Law 33`):
/// - Automatically branches between **Three-Term Chebyshev Harmonic Recurrence** (for strictly
///   integer-harmonic wind pipes, vocals, and tonewheels) and **Dispersion-Warped Block Rotor
///   Accumulators** (for Fletcher stiff piano/guitar strings `B > 0`, Rhodes cantilever tines,
///   marimba bars, timpani kettles, and carillon bells).
/// - Synthesizes sub-fundamental/passive resonances at `contract.sub_fundamental_or_body_q`,
///   couples inter-harmonic valley texture via `contract.noise_law`, and injects micro-transient
///   corner attack atoms at any target studio sample rate (`8 kHz..=384 kHz`).
pub fn outgest_with_rosetta_prior(
    doc: &ScvecDocumentV2,
    target_sample_rate: u32,
    prior: &RosettaPriorView<'_>,
) -> Vec<f64> {
    let sr = target_sample_rate.clamp(8_000, 384_000);
    let fs = f64::from(sr);
    let dt = 1.0 / fs;
    let ticks_per_sample = (MASTER_TICKS_PER_SEC / u64::from(sr)).max(1);
    let safe_duration_ticks = doc.receipt.duration_ticks.min(MAX_SCVEC_DURATION_TICKS);
    let num_samples = (safe_duration_ticks / ticks_per_sample) as usize;
    if num_samples == 0 || doc.harm_db.is_empty() {
        return Vec::new();
    }

    let contract = prior.acoustic_contract();
    let ratios = prior.partial_frequency_ratios(doc.harm_db.len());
    let n_harm = ratios.len().min(doc.harm_db.len());
    let use_chebyshev = prior
        .dispersion
        .supports_integer_chebyshev_recurrence(&ratios);
    let int_multipliers: Vec<usize> = ratios
        .iter()
        .map(|&r| r.round().max(1.0) as usize)
        .collect();
    let max_cheb_order = int_multipliers.iter().copied().max().unwrap_or(1).min(32);

    let emit_valley_noise = !matches!(
        contract.noise_law,
        NoiseCouplingLaw::SilentSustainOnsetContactOnly | NoiseCouplingLaw::ZeroSustainTurbulence
    );

    let mut valley_filters = [SteepValleyFilter::default(); NUM_VALLEY_BANDS];
    if emit_valley_noise {
        for (j, &(flo, fhi)) in DEFAULT_VALLEY_BAND_EDGES_HZ.iter().enumerate() {
            valley_filters[j] = SteepValleyFilter::new_calibrated(
                fs,
                flo,
                fhi,
                0xA1B2_C3D4_u64 + (j as u64) * 7919,
            );
        }
    }

    let n_sub_active = doc
        .sub_mode_freq_hz
        .len()
        .min(doc.sub_mode_db.len())
        .min(NUM_BORE_OR_BODY_MODES);
    let sub_q = if contract.sub_fundamental_or_body_q.is_finite() {
        contract.sub_fundamental_or_body_q.clamp(0.5, 60.0)
    } else {
        1.0
    };
    let mut sub_resonators = [SubnormalSafeBiquad::default(); NUM_BORE_OR_BODY_MODES];
    let mut sub_norm = [0.0_f64; NUM_BORE_OR_BODY_MODES];
    if emit_valley_noise {
        for b in 0..n_sub_active {
            let raw_fc0 = doc.sub_mode_freq_hz[b].eval_at_tick(0);
            let fc0 = if raw_fc0.is_finite() {
                raw_fc0.clamp(60.0, 0.44 * fs)
            } else {
                440.0_f64.min(0.44 * fs)
            };
            sub_resonators[b] = SubnormalSafeBiquad::bandpass_q(fs, fc0, sub_q);
            let analytic_rms = ((PI * fc0) / (2.0 * sub_q * fs)).sqrt().max(1.0e-5);
            sub_norm[b] = 1.0 / analytic_rms;
        }
    }

    let block = 32_usize;
    let mut out = vec![0.0_f64; num_samples];
    let mut fund_phase = 0.0_f64;
    // Per-partial dispersion-warped rotor state `z_k = (cos phi_k, sin phi_k)` for inharmonic families
    let mut partial_phases = vec![0.0_f64; n_harm];

    let mut rng_val = 0x5EC7_2AC2_2026_0002_u64;
    let mut rng_sub = 0xB02E_F107_E000_0084_u64;

    let mut cur_f0 = cents_to_hz(doc.f0_cents.eval_at_tick(0));
    let mut cur_h = vec![0.0_f64; n_harm];
    for (h, slot) in cur_h.iter_mut().enumerate() {
        *slot = db_to_amp(doc.harm_db[h].eval_at_tick(0));
    }
    let mut cur_b = [0.0_f64; NUM_BORE_OR_BODY_MODES];
    for (b, slot) in cur_b.iter_mut().enumerate().take(n_sub_active) {
        *slot = db_to_amp(doc.sub_mode_db[b].eval_at_tick(0));
    }
    let mut cur_j = [0.0_f64; NUM_VALLEY_BANDS];
    for (j, slot) in cur_j
        .iter_mut()
        .enumerate()
        .take(doc.valley_noise_db.len().min(NUM_VALLEY_BANDS))
    {
        *slot = db_to_amp(doc.valley_noise_db[j].eval_at_tick(0));
    }

    let aero_norm = match contract.noise_law {
        NoiseCouplingLaw::CycleLockedAeroVelocity {
            dc_floor,
            cos_depth,
            ..
        } => {
            let safe_dc = if dc_floor.is_finite() {
                dc_floor.clamp(0.0, 2.0)
            } else {
                0.0
            };
            let safe_depth = if cos_depth.is_finite() {
                cos_depth.clamp(-2.0, 2.0)
            } else {
                0.0
            };
            1.0 / (safe_dc * safe_dc + 0.5 * safe_depth * safe_depth)
                .sqrt()
                .max(1.0e-6)
        }
        _ => 1.0,
    };
    let need_fund_trig = use_chebyshev || emit_valley_noise;
    let tau_dt = TAU * dt;

    let mut pos = 0_usize;
    let mut dh = vec![0.0_f64; n_harm];
    let mut rotor_re = vec![1.0_f64; n_harm];
    let mut rotor_im = vec![0.0_f64; n_harm];
    let mut state_re = vec![1.0_f64; n_harm];
    let mut state_im = vec![0.0_f64; n_harm];

    while pos < num_samples {
        let blk_end = (pos + block).min(num_samples);
        let blk_len = (blk_end - pos) as f64;
        let next_tick = (blk_end as u64) * ticks_per_sample;

        let nxt_f0 = cents_to_hz(doc.f0_cents.eval_at_tick(next_tick));
        let mid_f0 = 0.5 * (cur_f0 + nxt_f0);
        let df0 = (nxt_f0 - cur_f0) / blk_len;

        for h in 0..n_harm {
            let nh = db_to_amp(doc.harm_db[h].eval_at_tick(next_tick));
            dh[h] = (nh - cur_h[h]) / blk_len;
            if !use_chebyshev {
                let fk = mid_f0 * ratios[h];
                if fk < 0.485 * fs {
                    let dphi = tau_dt * fk;
                    rotor_re[h] = dphi.cos();
                    rotor_im[h] = dphi.sin();
                    state_re[h] = partial_phases[h].cos();
                    state_im[h] = partial_phases[h].sin();
                } else {
                    rotor_re[h] = 1.0;
                    rotor_im[h] = 0.0;
                    state_re[h] = 0.0;
                    state_im[h] = 0.0;
                }
            }
        }

        let mut db_step = [0.0_f64; NUM_BORE_OR_BODY_MODES];
        if emit_valley_noise {
            for b in 0..n_sub_active {
                let raw_fc = doc.sub_mode_freq_hz[b].eval_at_tick(next_tick);
                let fc = if raw_fc.is_finite() {
                    raw_fc.clamp(60.0, 0.44 * fs)
                } else {
                    440.0_f64.min(0.44 * fs)
                };
                let z1_keep = sub_resonators[b].z1;
                let z2_keep = sub_resonators[b].z2;
                let mut updated = SubnormalSafeBiquad::bandpass_q(fs, fc, sub_q);
                updated.z1 = z1_keep;
                updated.z2 = z2_keep;
                sub_resonators[b] = updated;
                let analytic_rms = ((PI * fc) / (2.0 * sub_q * fs)).sqrt().max(1.0e-5);
                sub_norm[b] = 1.0 / analytic_rms;
                let nb = db_to_amp(doc.sub_mode_db[b].eval_at_tick(next_tick));
                db_step[b] = (nb - cur_b[b]) / blk_len;
            }
        }

        let mut dj = [0.0_f64; NUM_VALLEY_BANDS];
        if emit_valley_noise {
            for j in 0..doc.valley_noise_db.len().min(NUM_VALLEY_BANDS) {
                let nj = db_to_amp(doc.valley_noise_db[j].eval_at_tick(next_tick));
                dj[j] = (nj - cur_j[j]) / blk_len;
            }
        }

        // 16-sample re-anchored second-order coupled complex chirp-rotor (`EXP-EVOLVE-CHIRP-ROTOR-CHEBYSHEV-SCVEC-V2`)
        let (s_a, c_a) = if need_fund_trig {
            (tau_dt * df0).sin_cos()
        } else {
            (0.0, 1.0)
        };
        let mut c_z = 1.0_f64;
        let mut s_z = 0.0_f64;
        let mut c_w = 1.0_f64;
        let mut s_w = 0.0_f64;
        let mut sub_rem = 0_usize;

        for slot in out.iter_mut().take(blk_end).skip(pos) {
            let (cos1, sin1) = if need_fund_trig {
                if sub_rem == 0 {
                    (s_z, c_z) = fund_phase.sin_cos();
                    (s_w, c_w) = (tau_dt * (cur_f0 + df0)).sin_cos();
                    sub_rem = 16;
                }
                sub_rem -= 1;

                cur_f0 += df0;
                fund_phase += tau_dt * cur_f0;
                if fund_phase >= TAU {
                    fund_phase -= TAU;
                } else if fund_phase < 0.0 {
                    fund_phase = fund_phase.rem_euclid(TAU);
                }

                let next_cz = c_z * c_w - s_z * s_w;
                let next_sz = c_z * s_w + s_z * c_w;
                c_z = next_cz;
                s_z = next_sz;

                let next_cw = c_w * c_a - s_w * s_a;
                let next_sw = c_w * s_a + s_w * c_a;
                c_w = next_cw;
                s_w = next_sw;

                (c_z, s_z)
            } else {
                cur_f0 += df0;
                fund_phase += tau_dt * cur_f0;
                if fund_phase >= TAU {
                    fund_phase -= TAU;
                } else if fund_phase < 0.0 {
                    fund_phase = fund_phase.rem_euclid(TAU);
                }
                (1.0, 0.0)
            };

            let mut tonal = 0.0_f64;
            if use_chebyshev {
                // Three-term Chebyshev sine recurrence: `S_k = 2 cos(theta) S_{k-1} - S_{k-2}`
                let two_cos1 = 2.0 * cos1;
                let mut s_prev2 = 0.0_f64;
                let mut s_prev1 = sin1;
                let mut cheb_s = [0.0_f64; 33];
                cheb_s[1] = sin1;
                for slot_s in cheb_s.iter_mut().take(max_cheb_order + 1).skip(2) {
                    let sm = two_cos1 * s_prev1 - s_prev2;
                    *slot_s = sm;
                    s_prev2 = s_prev1;
                    s_prev1 = sm;
                }
                for h in 0..n_harm {
                    cur_h[h] += dh[h];
                    let mult = int_multipliers[h].min(32);
                    if (mult as f64) * cur_f0 < 0.485 * fs {
                        tonal += cur_h[h] * cheb_s[mult];
                    }
                }
            } else {
                // Dispersion-warped block complex rotor `z_k <- z_k * exp(i * dphi_k)`
                for h in 0..n_harm {
                    cur_h[h] += dh[h];
                    let fk = cur_f0 * ratios[h];
                    if fk < 0.485 * fs {
                        tonal += cur_h[h] * state_im[h];
                        let next_re = state_re[h] * rotor_re[h] - state_im[h] * rotor_im[h];
                        let next_im = state_re[h] * rotor_im[h] + state_im[h] * rotor_re[h];
                        state_re[h] = next_re;
                        state_im[h] = next_im;
                    }
                }
            }

            let mut sub_sum = 0.0_f64;
            let mut val_sum = 0.0_f64;
            if emit_valley_noise {
                let w_sub = next_splitmix_gaussian(&mut rng_sub);
                for b in 0..n_sub_active {
                    cur_b[b] += db_step[b];
                    if cur_b[b] > 1.0e-7 {
                        sub_sum += cur_b[b] * sub_resonators[b].step(w_sub) * sub_norm[b];
                    }
                }

                let gate = match contract.noise_law {
                    NoiseCouplingLaw::CycleLockedAeroVelocity {
                        dc_floor,
                        cos_depth,
                        ..
                    } => {
                        let safe_dc = if dc_floor.is_finite() {
                            dc_floor.clamp(0.0, 2.0)
                        } else {
                            0.0
                        };
                        let safe_depth = if cos_depth.is_finite() {
                            cos_depth.clamp(-2.0, 2.0)
                        } else {
                            0.0
                        };
                        let g = (safe_dc + safe_depth * cos1) * aero_norm;
                        if g.is_finite() {
                            g.max(0.0)
                        } else {
                            0.0
                        }
                    }
                    NoiseCouplingLaw::HelmholtzCornerStickSlip {
                        pulse_sharpness, ..
                    } => {
                        let safe_sharp = if pulse_sharpness.is_finite() {
                            pulse_sharpness.clamp(0.1, 16.0)
                        } else {
                            1.0
                        };
                        let raw = (0.5 * (1.0 + cos1)).clamp(0.0, 1.0).powf(safe_sharp);
                        raw * 2.15
                    }
                    _ => 0.0,
                };
                let w_val = next_splitmix_gaussian(&mut rng_val);
                for j in 0..doc.valley_noise_db.len().min(NUM_VALLEY_BANDS) {
                    cur_j[j] += dj[j];
                    if cur_j[j] > 1.0e-7 {
                        val_sum += cur_j[j] * valley_filters[j].step(w_val) * gate;
                    }
                }
            }

            *slot = flush_subnormal(tonal + sub_sum + val_sum);
        }

        if !use_chebyshev {
            for h in 0..n_harm {
                let next_ph = partial_phases[h] + TAU * mid_f0 * ratios[h] * dt * blk_len;
                partial_phases[h] = if next_ph.is_finite() {
                    next_ph.rem_euclid(TAU)
                } else {
                    0.0
                };
            }
        }
        pos = blk_end;
    }

    // Superimpose short onset micro-transient atoms (`0.5–25 ms`) with raised-cosine Hann envelope
    let mut atom_rng = 0x72A4_51E4_7A70_0001_u64;
    for atom in &doc.transient_atoms {
        if !atom.center_hz.is_finite()
            || !atom.bandwidth_q.is_finite()
            || !atom.peak_amp.is_finite()
            || atom.center_hz <= 0.0
        {
            continue;
        }
        let s_idx = (atom.start_tick / ticks_per_sample) as usize;
        let len = ((atom.duration_ticks / ticks_per_sample) as usize).clamp(8, 4096);
        if s_idx >= num_samples {
            continue;
        }
        let end_idx = s_idx.saturating_add(len).min(num_samples);
        let safe_center_hz = f64::from(atom.center_hz).clamp(20.0, 0.45 * fs);
        let safe_q = f64::from(atom.bandwidth_q).clamp(0.5, 64.0);
        let mut bp = SubnormalSafeBiquad::bandpass_q(fs, safe_center_hz, safe_q);
        let analytic_rms = ((PI * safe_center_hz) / (2.0 * safe_q * fs))
            .sqrt()
            .max(1.0e-5);
        let norm = 1.0 / analytic_rms;
        for (k, slot) in out.iter_mut().take(end_idx).skip(s_idx).enumerate() {
            let env = 0.5 * (1.0 - (TAU * (k as f64) / (len as f64)).cos());
            let burst = bp.step(next_splitmix_gaussian(&mut atom_rng)) * norm;
            *slot = flush_subnormal(*slot + f64::from(atom.peak_amp) * env * burst);
        }
    }

    out
}

/// Reference-free headless perceptual quality audit driven by `RosettaPriorView` and embedded
/// `MirrorReceiptV2` (`Law 34` — eliminates "Green-Signal Blindness" across all 9 families).
pub fn audit_outgest_with_rosetta_receipt(
    rendered: &[f64],
    render_sample_rate: u32,
    receipt: &MirrorReceiptV2,
    prior: &RosettaPriorView<'_>,
    nominal_f0_hz: f64,
) -> RosettaMirrorVerdict {
    if rendered.is_empty()
        || !nominal_f0_hz.is_finite()
        || nominal_f0_hz <= 0.0
        || !receipt.integrated_rms_dbfs.is_finite()
        || !receipt.vibrato_std_cents.is_finite()
        || !receipt.h3_mod_3_9hz_db.is_finite()
        || !receipt.harm_h2_h4_db.is_finite()
        || !receipt.release_tail_hf_ratio.is_finite()
        || receipt.valley_median_psd_db.iter().any(|v| !v.is_finite())
        || rendered.iter().any(|x| !x.is_finite())
    {
        return RosettaMirrorVerdict::RejectedNonFiniteOrEmpty;
    }
    let sr = render_sample_rate.clamp(8_000, 384_000);
    let contract = prior.acoustic_contract();
    let ticks_per_sample = (MASTER_TICKS_PER_SEC / u64::from(sr)).max(1);

    // 1. Impulsive free-decay families must pass cutoff-aware monotonic cooling & boing rejection.
    if contract.excitation == ExcitationRegime::ImpulsiveFreeDecay {
        let auditor = PerceptualAcousticSanityAuditor {
            min_upper_harmonic_energy_ratio: prior
                .expected_min_upper_harmonic_ratio(nominal_f0_hz, sr),
            ..PerceptualAcousticSanityAuditor::default()
        };
        let decay_verdict = auditor.audit_free_decay_note(rendered, sr, nominal_f0_hz);
        if !matches!(
            decay_verdict,
            AcousticDecayVerdict::PassedNaturalAcousticDecay { .. }
        ) {
            return RosettaMirrorVerdict::RejectedFreeDecayGate(decay_verdict);
        }
    }

    // 2. Integrated loudness parity check against embedded MirrorReceiptV2.
    let rend_peak = rendered.iter().fold(0.0_f64, |acc, &x| acc.max(x.abs()));
    let rend_rms = if rend_peak <= 0.0 {
        0.0
    } else {
        let inv_peak = 1.0 / rend_peak;
        rend_peak
            * (rendered
                .iter()
                .map(|&x| {
                    let s = x * inv_peak;
                    s * s
                })
                .sum::<f64>()
                / (rendered.len() as f64))
                .sqrt()
    };
    let rend_dbfs = if rend_rms.is_infinite() && rend_rms.is_sign_positive() {
        6_200.0
    } else {
        amp_to_db(rend_rms)
    };
    let rms_err_db = rend_dbfs - f64::from(receipt.integrated_rms_dbfs);
    if rms_err_db.abs() > 1.8 {
        return RosettaMirrorVerdict::RejectedIntegratedLoudnessDrift {
            rendered_dbfs: rend_dbfs,
            receipt_dbfs: f64::from(receipt.integrated_rms_dbfs),
        };
    }

    // 3. 16,384-point Blackman Inter-Harmonic Valley Median PSD Ocean-Surf Gate (`<= max_allowed_valley_excess_db`).
    let (s0_tick, e0_tick) = receipt.note_spans_ticks[0];
    let center_sample = if e0_tick > s0_tick {
        let mid_tick = s0_tick + (e0_tick - s0_tick) / 2;
        Some((mid_tick / ticks_per_sample) as usize)
    } else {
        None
    };
    let rend_valleys = measure_valley_median_psds_db(rendered, sr, center_sample);
    let max_valley_thresh = if contract.max_allowed_valley_excess_db.is_finite() {
        contract.max_allowed_valley_excess_db.max(0.0)
    } else {
        2.0
    };
    let mut excesses = [0.0_f64; 5];
    let mut max_excess = f64::NEG_INFINITY;
    for z in 0..5 {
        let ref_v = f64::from(receipt.valley_median_psd_db[z]);
        if ref_v > -118.0 {
            excesses[z] = rend_valleys[z] - ref_v;
            if excesses[z] > max_excess {
                max_excess = excesses[z];
            }
        } else if rend_valleys[z] > -102.0 {
            excesses[z] = rend_valleys[z] - ref_v.max(-120.0);
            if excesses[z] > max_excess {
                max_excess = excesses[z];
            }
        }
    }
    if max_excess.is_finite() && max_excess > max_valley_thresh {
        return RosettaMirrorVerdict::RejectedOceanSurfValleyHissExcess {
            max_excess_db: max_excess,
            valley_excesses_db: excesses,
        };
    }

    // 4. Release-Tail `> 4 kHz` Pinch/Squeal Gate.
    let last_end_tick = if receipt.note_spans_ticks[1].1 > 0 {
        receipt.note_spans_ticks[1].1
    } else {
        receipt.note_spans_ticks[0].1
    };
    let rel_win = scale_invariant_window_size(4096, sr);
    let rel_sample = if last_end_tick > 0 {
        ((last_end_tick / ticks_per_sample) as usize).min(rendered.len().saturating_sub(rel_win))
    } else {
        rendered.len().saturating_sub(rel_win)
    };
    let rend_hf = measure_release_tail_hf_ratio(rendered, sr, rel_sample);
    let ref_hf = f64::from(receipt.release_tail_hf_ratio);
    let max_hf_excess = if contract.max_release_hf_excess_share.is_finite() {
        contract.max_release_hf_excess_share.max(0.0)
    } else {
        0.05
    };
    if rend_hf > ref_hf + max_hf_excess {
        return RosettaMirrorVerdict::RejectedReleaseTailHfSqueal {
            rendered_hf_share: rend_hf,
            receipt_hf_share: ref_hf,
        };
    }

    // 5. Sustained vibrato upper-harmonic modulation depth check (`H3` 3-9 Hz modulation).
    if matches!(
        contract.excitation,
        ExcitationRegime::ContinuousAeroAcousticJetOrReed
            | ExcitationRegime::ContinuousStickSlipBowed
    ) && receipt.h3_mod_3_9hz_db > 1.5
    {
        let span = (
            (s0_tick / ticks_per_sample) as usize,
            (e0_tick / ticks_per_sample) as usize,
        );
        let rend_mod = measure_h3_vibrato_mod_db(rendered, sr, nominal_f0_hz, span);
        if rend_mod < 0.55 * f64::from(receipt.h3_mod_3_9hz_db) {
            return RosettaMirrorVerdict::RejectedCollapsedVibratoModulation {
                rendered_h3_mod_db: rend_mod,
                receipt_h3_mod_db: f64::from(receipt.h3_mod_3_9hz_db),
            };
        }
    }

    RosettaMirrorVerdict::PassedCleanPerceptualParity {
        rms_err_db,
        max_valley_excess_db: if max_excess.is_finite() {
            max_excess
        } else {
            0.0
        },
        release_hf_share: rend_hf,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rosetta_v2_contract::{PhysicalDispersionKind, RosettaFamily};

    #[test]
    fn rosetta_outgest_audit_rejects_extreme_finite_amplitude_loudness_drift() {
        static RATIOS: [f64; 4] = [1.0, 2.0, 3.0, 4.0];
        let tonewheel_prior = RosettaPriorView {
            id: "hammond_b3_tonewheel",
            family: RosettaFamily::ElectromechanicalAndPipeKeys,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (55.0, 1760.0),
            overtone_ratios: &RATIOS,
            characteristic_cutoff_or_peak_hz: 4_800.0,
            loaded_q_or_brassiness: 1.0,
            decay_fast_slow_db_per_s: (0.0, 0.0),
        };
        let silent_receipt = MirrorReceiptV2 {
            source_sample_rate: 48_000,
            duration_ticks: MASTER_TICKS_PER_SEC / 2,
            integrated_rms_dbfs: -120.0,
            vibrato_std_cents: 0.0,
            h3_mod_3_9hz_db: 0.0,
            harm_h2_h4_db: -120.0,
            valley_median_psd_db: [-120.0; 5],
            release_tail_hf_ratio: 0.0,
            note_spans_ticks: [(0, MASTER_TICKS_PER_SEC / 3), (0, 0)],
        };
        let extreme_buf = vec![1.0e200_f64; 16_384];
        let verdict = audit_outgest_with_rosetta_receipt(
            &extreme_buf,
            48_000,
            &silent_receipt,
            &tonewheel_prior,
            440.0,
        );
        match verdict {
            RosettaMirrorVerdict::RejectedIntegratedLoudnessDrift {
                rendered_dbfs,
                receipt_dbfs,
            } => {
                assert!(rendered_dbfs > 3_900.0);
                assert_eq!(receipt_dbfs, -120.0);
            }
            other => panic!("Expected RejectedIntegratedLoudnessDrift, received {other:?}"),
        }
    }
}
