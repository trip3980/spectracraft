// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `real_recording_acoustic_guard_and_healer`.
#[cfg(test)]
mod suite {
    use super::super::*;

    fn natural_cooling_guitar_like_probe(sr: u32, f0: f64, dur_s: f64) -> Vec<f64> {
        let fs = f64::from(sr);
        let n = (dur_s * fs) as usize;
        (0..n)
            .map(|idx| {
                let t = (idx as f64) / fs;
                let attack = (t / 0.003).clamp(0.0, 1.0);
                let mut y = 0.0_f64;
                for h in 1..=18 {
                    let hf = h as f64;
                    let f = f0 * hf * (1.0 + 0.00015 * hf * hf).sqrt();
                    if f >= 0.45 * fs {
                        break;
                    }
                    let decay = (-t * (1.8 + 1.15 * hf + 0.08 * hf * hf)).exp();
                    let amp = 0.55 / hf.powf(0.72);
                    y += attack * amp * decay * (TAU * f * t + 0.3 * hf).sin();
                }
                y
            })
            .collect()
    }

    #[test]
    fn perceptual_auditor_kills_inverted_boing_sweep_and_dead_sine_bass_while_passing_natural_decay(
    ) {
        let sr = 48_000_u32;
        let fs = f64::from(sr);
        let auditor = PerceptualAcousticSanityAuditor::default();

        let natural = natural_cooling_guitar_like_probe(sr, 110.0, 0.50);
        let v_nat = auditor.audit_free_decay_note(&natural, sr, 110.0);
        match v_nat {
            AcousticDecayVerdict::PassedNaturalAcousticDecay {
                centroid_onset_hz,
                centroid_tail_hz,
                ..
            } => {
                assert!(centroid_onset_hz > centroid_tail_hz);
            }
            other => panic!("expected natural decay to pass, got {other:?}"),
        }

        let boing_mutant: Vec<f64> = (0..24_000)
            .map(|n| {
                let t = (n as f64) / fs;
                let total_decay = (-3.2 * t).exp();
                let up_pump = (t / 0.22).clamp(0.0, 1.0);
                let low = (1.0 - 0.82 * up_pump) * (TAU * 110.0 * t).sin();
                let high_buzz =
                    0.78 * up_pump * ((TAU * 1_430.0 * t).sin() + 0.65 * (TAU * 2_090.0 * t).sin());
                0.5 * total_decay * (low + high_buzz)
            })
            .collect();
        let v_boing = auditor.audit_free_decay_note(&boing_mutant, sr, 110.0);
        assert!(matches!(
            v_boing,
            AcousticDecayVerdict::RejectedInvertedSpectralHeatingBoing { .. }
        ));

        let dead_keyboard_bass: Vec<f64> = (0..24_000)
            .map(|n| {
                let t = (n as f64) / fs;
                0.65 * (-2.5 * t).exp() * ((TAU * 110.0 * t).sin() + 0.12 * (TAU * 220.0 * t).sin())
            })
            .collect();
        let v_dead = auditor.audit_free_decay_note(&dead_keyboard_bass, sr, 110.0);
        assert!(matches!(
            v_dead,
            AcousticDecayVerdict::RejectedLifelessSyntheticSineTimbre { .. }
        ));
    }

    #[test]
    fn passive_soundboard_coupler_is_bit_exact_at_zero_wet_and_strictly_passive_across_sample_rates(
    ) {
        for &sr in &[8_000_u32, 44_100, 48_000, 96_000, 384_000] {
            let probe = natural_cooling_guitar_like_probe(sr, 196.0, 0.30);

            let mut dry_coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
                sample_rate: sr,
                wet_body_blend: 0.0,
                dry_headroom_trim: 0.0,
            });
            assert_eq!(dry_coupler.process_real_buffer(&probe), probe);

            let mut coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
                sample_rate: sr,
                wet_body_blend: 0.14,
                dry_headroom_trim: 0.04,
            });
            let embodied = coupler.process_real_buffer(&probe);
            assert!(embodied.iter().all(|x| x.is_finite()));

            let mut prev_h = coupler.stored_energy_joules();
            assert!(prev_h > 0.0);
            for _ in 0..4_000 {
                let y = coupler.step_unforced_body_only();
                assert!(y.is_finite());
                let now_h = coupler.stored_energy_joules();
                assert!(now_h <= prev_h + 1.0e-15);
                prev_h = now_h;
            }
            for _ in 0..12_000 {
                let _ = coupler.process_real_sample(0.0);
            }
            assert!(coupler.has_clean_state());
        }
    }

    #[test]
    fn fsst2_cancels_am_fm_decay_bias_and_wasserstein_healer_passes_strict_seam_audit() {
        let sr = 44_100_u32;
        let fs = f64::from(sr);
        let len = 44_100_usize;
        let gap_s = 20_000_usize;
        let gap_e = 21_985_usize;

        let mut phases = [0.15_f64; 14];
        let mut gt = Vec::with_capacity(len);
        for n in 0..len {
            let t = (n as f64) / fs;
            let bend_u = ((t - 0.32) / 0.28).clamp(0.0, 1.0);
            let f0 = 392.0 + (466.16 - 392.0) * bend_u;
            let mut y = 0.0_f64;
            for (h0, ph) in phases.iter_mut().enumerate() {
                let hf = (h0 + 1) as f64;
                let decay = (-t * (1.2 + 0.35 * hf)).exp();
                y += (0.34 / hf.powf(0.82)) * decay * ph.cos();
                *ph += TAU * (hf * f0) / fs;
            }
            let air = 0.004 * ((n as f64 * 12.9898).sin() * 43_758.545_3).fract();
            gt.push(y + air);
        }

        let mut fsst = Fsst2ChirpletExtractor::new(2048, sr, 0.018);
        let knot = fsst
            .extract_band_knot(&gt, 20_500, 300.0, 560.0, 0.015)
            .expect("knot");
        assert!((knot.chirp_slope_hz_per_s - 264.8).abs() < 25.0);

        let mut damaged = gt.clone();
        for x in &mut damaged[gap_s..gap_e] {
            *x = 0.0;
        }

        let auditor = PerceptualAcousticSanityAuditor::default();
        let healer = RealRecordingWassersteinHealer::new(2048, sr);
        let (healed, telem) = healer.heal_mid_bend_dropout(&damaged, gap_s, gap_e);
        assert!(telem.used_optimal_transport);
        assert!(telem.transport_pairs_count >= 10);

        let healed_verdict =
            auditor.audit_repaired_recording_seam(&damaged, &healed, gap_s, gap_e, sr);
        assert!(matches!(
            healed_verdict,
            RepairSeamVerdict::PassedSeamlessEventPreservingRepair { .. }
        ));
    }

    #[test]
    fn seam10_guard_coupler_and_healer_handle_micro_gaps_nan_poison_and_subnormal_inputs() {
        let auditor = PerceptualAcousticSanityAuditor::default();
        let probe = natural_cooling_guitar_like_probe(48_000, 110.0, 0.40);

        // 1. NaN / non-positive nominal_f0_hz must never bypass RejectedLifelessSyntheticSineTimbre
        assert_eq!(
            auditor.audit_free_decay_note(&probe, 48_000, f64::NAN),
            AcousticDecayVerdict::RejectedInvalidOrSilent
        );
        assert_eq!(
            auditor.audit_free_decay_note(&probe, 48_000, -50.0),
            AcousticDecayVerdict::RejectedInvalidOrSilent
        );

        // 2. PassiveSoundboardBodyCoupler must sanitize NaN/Inf even in dry-bypass and flush subnormals
        let mut dry = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
            sample_rate: 48_000,
            wet_body_blend: 0.0,
            dry_headroom_trim: 0.0,
        });
        assert_eq!(dry.process_real_sample(f64::NAN), 0.0);
        assert_eq!(dry.process_real_sample(f64::INFINITY), 0.0);

        let mut active = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
            sample_rate: 384_000,
            wet_body_blend: 0.14,
            dry_headroom_trim: 0.04,
        });
        assert_eq!(active.process_real_sample(1.0e-315), 0.0);
        assert!(active.has_clean_state());
        assert_eq!(active.process_real_sample(f64::NEG_INFINITY), 0.0);
        assert!(active.has_clean_state());

        // 3. Micro-gap dropouts (1, 2, 3 samples) on both periodic and multi-partial bend signals
        // must NEVER mutate untouched exterior samples (`0` exterior mutations, Principle B1)!
        for &sr in &[8_000_u32, 48_000, 384_000] {
            let fs = f64::from(sr);
            let n = ((0.18 * fs) as usize).max(512);
            let sig: Vec<f64> = (0..n)
                .map(|i| {
                    let t = (i as f64) / fs;
                    let f0 = 220.0 + 90.0 * t;
                    0.45 * (TAU * f0 * t).sin() + 0.18 * (TAU * 2.07 * f0 * t + 0.4).cos()
                })
                .collect();
            let healer = RealRecordingWassersteinHealer::new(1024, sr);
            let gs = n / 2;
            for gap_len in [1_usize, 2, 3, 5] {
                let ge = gs + gap_len;
                let mut dmg = sig.clone();
                for slot in &mut dmg[gs..ge] {
                    *slot = 0.0;
                }
                let (rep, _) = healer.heal_mid_bend_dropout(&dmg, gs, ge);
                assert_eq!(
                    &rep[..gs],
                    &dmg[..gs],
                    "left exterior mutated at gap_len={gap_len}, sr={sr}"
                );
                assert_eq!(
                    &rep[ge..],
                    &dmg[ge..],
                    "right exterior mutated at gap_len={gap_len}, sr={sr}"
                );
                assert!(rep[gs..ge].iter().all(|x| x.is_finite()));
            }

            // Isolated NaN in exterior collar must not poison healed interior with NaN
            let mut poisoned = sig;
            poisoned[gs - 1] = f64::NAN;
            poisoned[gs] = 0.0;
            poisoned[gs + 1] = 0.0;
            let (rep_nan, _) = healer.heal_mid_bend_dropout(&poisoned, gs, gs + 2);
            assert!(rep_nan[gs..gs + 2].iter().all(|x| x.is_finite()));
            assert_eq!(
                auditor.audit_repaired_recording_seam(&poisoned, &rep_nan, gs, gs + 2, sr),
                RepairSeamVerdict::RejectedInvalidBuffer
            );
        }

        // KINGPIN-02: Auto-detect and heal a 3-hop (17.4 ms) -34 dB micro-dropout inside a
        // 2-polarization beating guitar sustain without false-triggering on beating valleys.
        let sr = 48_000_u32;
        let fs = f64::from(sr);
        let hop = 256_usize;
        let clean: Vec<f64> = (0..hop * 80)
            .map(|i| {
                let t = (i as f64) / fs;
                0.28 * (-0.8 * t).exp() * (TAU * 196.0 * t).sin()
                    + 0.21 * (-0.95 * t).exp() * (TAU * 197.4 * t + 0.3).sin()
                    + 0.14 * (-1.1 * t).exp() * (TAU * 392.0 * t).sin()
            })
            .collect();
        let healer = RealRecordingWassersteinHealer::new(2048, sr);
        let (_, clean_spans, _) = healer.auto_detect_and_heal_micro_dropouts(&clean, hop, -14.0);
        assert!(
            clean_spans.is_empty(),
            "2-polarization beating must produce zero false micro-dropout spans"
        );
        let mut damaged = clean.clone();
        for slot in &mut damaged[30 * hop..33 * hop] {
            *slot *= 0.02;
        }
        let (repaired, spans, tels) =
            healer.auto_detect_and_heal_micro_dropouts(&damaged, hop, -14.0);
        assert_eq!(spans, vec![(30 * hop, 33 * hop)]);
        assert_eq!(tels.len(), 1);
        let e_orig: f64 = clean[30 * hop..33 * hop].iter().map(|x| x * x).sum();
        let e_rep: f64 = repaired[30 * hop..33 * hop].iter().map(|x| x * x).sum();
        assert!(e_rep > 0.35 * e_orig);
    }

    #[test]
    fn auditor_rejects_interior_energy_burst_inside_silent_collar_and_nan_thresholds() {
        let orig = vec![0.0_f64; 512];
        let mut burst = vec![0.0_f64; 512];
        let span = 256_usize;
        for k in 0..span {
            let w = 0.5 * (1.0 - (TAU * (k as f64) / ((span - 1) as f64)).cos());
            burst[128 + k] = 0.5 * w;
        }
        let verdict = PerceptualAcousticSanityAuditor::default()
            .audit_repaired_recording_seam(&orig, &burst, 128, 384, 48_000);
        assert!(matches!(
            verdict,
            RepairSeamVerdict::RejectedInteriorEnergyDiscontinuity { .. }
        ));

        let bad_auditor = PerceptualAcousticSanityAuditor {
            max_seam_derivative_ratio: f64::NAN,
            ..PerceptualAcousticSanityAuditor::default()
        };
        let nan_verdict = bad_auditor.audit_repaired_recording_seam(&orig, &orig, 128, 384, 48_000);
        assert!(matches!(
            nan_verdict,
            RepairSeamVerdict::RejectedInvalidBuffer
        ));

        assert!(
            RealRecordingWassersteinHealer::detect_sub6frame_micro_dropouts(
                &[1.0e200_f64; 9],
                -12.0,
            )
            .is_empty()
        );
    }
}
