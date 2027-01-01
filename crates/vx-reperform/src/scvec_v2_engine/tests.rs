// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `scvec_v2_engine`.
#[cfg(test)]
mod suite {
    use super::super::*;
    use crate::rosetta_v2_contract::{PhysicalDispersionKind, RosettaFamily};

    fn boehm_flute_prior() -> RosettaPriorView<'static> {
        RosettaPriorView {
            id: "boehm_1847_unsw_pearl_concert_flute",
            family: RosettaFamily::WoodwindsAndFreeReeds,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (246.94, 2349.3),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
            characteristic_cutoff_or_peak_hz: 2050.0,
            loaded_q_or_brassiness: 0.35,
            decay_fast_slow_db_per_s: (0.0, 18.0),
        }
    }

    fn steinway_b_prior() -> RosettaPriorView<'static> {
        RosettaPriorView {
            id: "steinway_model_b_211_uiowa",
            family: RosettaFamily::GrandAndUprightPianos,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_43),
            f0_range_hz: (27.5, 4186.0),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
            characteristic_cutoff_or_peak_hz: 1100.0,
            loaded_q_or_brassiness: 0.68,
            decay_fast_slow_db_per_s: (28.1, 2.45),
        }
    }

    #[test]
    fn master_clock_divides_every_studio_rate_8khz_to_384khz_exactly() {
        let rates = [
            8_000_u64, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400,
            192_000, 352_800, 384_000,
        ];
        for r in rates {
            assert_eq!(
                MASTER_TICKS_PER_SEC % r,
                0,
                "MASTER_TICKS_PER_SEC must divide {r} Hz into exact integer ticks"
            );
        }
    }

    #[test]
    fn rosetta_branches_chebyshev_for_flute_and_fletcher_rotors_for_steinway() {
        let flute = boehm_flute_prior();
        let piano = steinway_b_prior();
        let flute_ratios = flute.partial_frequency_ratios(8);
        let piano_ratios = piano.partial_frequency_ratios(8);
        assert!(flute
            .dispersion
            .supports_integer_chebyshev_recurrence(&flute_ratios));
        assert!(!piano
            .dispersion
            .supports_integer_chebyshev_recurrence(piano.overtone_ratios));
        assert!(!piano
            .dispersion
            .supports_integer_chebyshev_recurrence(&piano_ratios));
        assert!(
            piano_ratios[7] > 8.0 * 1.012,
            "Steinway 8th partial must exhibit Fletcher stiffness stretch"
        );
        // Cutoff-aware upper harmonic threshold prevents false rejection on C7 (2150 Hz > 2050 Hz cutoff)
        assert!(flute.expected_min_upper_harmonic_ratio(2150.0, 44_100) <= 0.001);
        assert!(piano.expected_min_upper_harmonic_ratio(220.0, 44_100) >= 0.10);
    }

    #[test]
    fn scvec_v2_roundtrips_binary_and_auditor_rejects_ocean_surf_and_tail_squeal() {
        let sr = 44_100_u32;
        let fs = f64::from(sr);
        let prior = boehm_flute_prior();
        let len = (2.2 * fs) as usize;
        // Realistic sustained C7 flute signal with 5.5 Hz vibrato + subtle cycle-locked air
        let mut rng = 0x1234_5678_9ABC_DEF0_u64;
        let mut ph = 0.0_f64;
        let sig: Vec<f64> = (0..len)
            .map(|n| {
                let t = (n as f64) / fs;
                let env = if t < 0.08 {
                    t / 0.08
                } else if t > 1.85 {
                    ((2.15 - t) / 0.30).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let vib = 1.0 + 0.0033 * (TAU * 5.5 * t).sin();
                let f0 = 2150.0 * vib;
                ph = (ph + TAU * f0 / fs).rem_euclid(TAU);
                let h3_am = 1.0 + 0.45 * (TAU * 5.5 * t).sin();
                let tone =
                    0.55 * ph.sin() + 0.045 * (2.0 * ph).sin() + 0.022 * h3_am * (3.0 * ph).sin();
                let air = 0.0005 * (0.69 + 0.31 * ph.cos()) * next_splitmix_gaussian(&mut rng);
                env * (tone + air)
            })
            .collect();

        let doc = ingest_with_rosetta_prior(&sig, sr, &prior);
        let bytes = doc.encode_binary();
        let decoded = ScvecDocumentV2::decode_binary(&bytes).expect("valid SCV2 roundtrip");
        assert_eq!(decoded.total_anchors(), doc.total_anchors());

        let clean_render = outgest_with_rosetta_prior(&decoded, sr, &prior);
        let clean_verdict =
            audit_outgest_with_rosetta_receipt(&clean_render, sr, &decoded.receipt, &prior, 2150.0);
        assert!(
            matches!(
                clean_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "clean render failed MirrorReceiptV2: {clean_verdict:?}"
        );

        // Inject +8 dB stationary white ocean-surf hiss -> must be REJECTED headlessly!
        let mut surf_rng = 0xBAD5_02F0_u64;
        let surf_render: Vec<f64> = clean_render
            .iter()
            .map(|&x| x + 0.012 * next_splitmix_gaussian(&mut surf_rng))
            .collect();
        let surf_verdict =
            audit_outgest_with_rosetta_receipt(&surf_render, sr, &decoded.receipt, &prior, 2150.0);
        assert!(
            matches!(
                surf_verdict,
                RosettaMirrorVerdict::RejectedOceanSurfValleyHissExcess { .. }
            ),
            "auditor failed to catch ocean surf: {surf_verdict:?}"
        );

        // Inject >4 kHz high-frequency release squeal in tail -> must be REJECTED headlessly!
        let mut squeal_render = clean_render.clone();
        let tail_start = ((decoded.receipt.note_spans_ticks[0].1
            / (MASTER_TICKS_PER_SEC / u64::from(sr))) as usize)
            .min(squeal_render.len().saturating_sub(4096));
        for (k, slot) in squeal_render
            .iter_mut()
            .take((tail_start + 4096).min(len))
            .skip(tail_start)
            .enumerate()
        {
            let t = (k as f64) / fs;
            *slot += 0.015 * (TAU * 7200.0 * t).sin();
        }
        let squeal_verdict = audit_outgest_with_rosetta_receipt(
            &squeal_render,
            sr,
            &decoded.receipt,
            &prior,
            2150.0,
        );
        assert!(
            matches!(
                squeal_verdict,
                RosettaMirrorVerdict::RejectedReleaseTailHfSqueal { .. }
            ),
            "auditor failed to catch release-tail HF squeal: {squeal_verdict:?}"
        );
    }

    #[test]
    fn steinway_fletcher_dispersive_free_decay_passes_and_emits_zero_valley_surf() {
        let sr = 48_000_u32;
        let fs = f64::from(sr);
        let piano = steinway_b_prior();
        let ratios = piano.partial_frequency_ratios(8);
        let len = (0.85 * fs) as usize;
        let sig: Vec<f64> = (0..len)
            .map(|n| {
                let t = (n as f64) / fs;
                let mut s = 0.0_f64;
                for (k, &r) in ratios.iter().enumerate() {
                    let fk = 220.0 * r;
                    // Higher partials decay faster -> natural downward spectral cooling
                    let decay = (-t * (2.6 + 1.45 * (k as f64))).exp();
                    let amp = 0.42 / ((k + 1) as f64).powf(0.82);
                    s += amp * decay * (TAU * fk * t).sin();
                }
                s
            })
            .collect();

        let doc = ingest_with_rosetta_prior(&sig, sr, &piano);
        // SilentSustainOnsetContactOnly guarantees valley noise curves stay at -120 dBFS floor!
        for curve in &doc.valley_noise_db {
            assert!(curve.anchors.iter().all(|a| a.val <= -119.0));
        }
        let rendered = outgest_with_rosetta_prior(&doc, sr, &piano);
        let verdict =
            audit_outgest_with_rosetta_receipt(&rendered, sr, &doc.receipt, &piano, 220.0);
        assert!(
            matches!(
                verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Steinway dispersive render failed Rosetta audit: {verdict:?}"
        );
    }

    #[test]
    fn seam10_scvec_v2_rejects_oom_headers_nan_receipts_and_handles_micro_buffers_8k_to_384k() {
        let flute = boehm_flute_prior();
        let piano = steinway_b_prior();

        for &sr in &[8_000_u32, 44_100, 384_000] {
            let empty_doc = ingest_with_rosetta_prior(&[], sr, &flute);
            assert!(outgest_with_rosetta_prior(&empty_doc, sr, &flute).is_empty());

            let one_doc = ingest_with_rosetta_prior(&[0.25], sr, &flute);
            let one_bytes = one_doc.encode_binary();
            let one_dec = ScvecDocumentV2::decode_binary(&one_bytes).expect("1-sample decode");
            let one_out = outgest_with_rosetta_prior(&one_dec, sr, &flute);
            assert_eq!(one_out.len(), 1);
            assert!(one_out[0].is_finite());

            let mut micro_poison: Vec<f64> = (0..512)
                .map(|i| 0.35 * (TAU * 440.0 * (i as f64) / f64::from(sr)).sin())
                .collect();
            micro_poison[3] = f64::NAN;
            micro_poison[19] = f64::INFINITY;
            micro_poison[47] = f64::NEG_INFINITY;
            let p_doc = ingest_with_rosetta_prior(&micro_poison, sr, &flute);
            let p_bytes = p_doc.encode_binary();
            let p_dec = ScvecDocumentV2::decode_binary(&p_bytes).expect("poisoned input roundtrip");
            let p_out = outgest_with_rosetta_prior(&p_dec, sr, &flute);
            assert_eq!(p_out.len(), micro_poison.len());
            assert!(p_out.iter().all(|x| x.is_finite()));
        }

        let valid_doc = ingest_with_rosetta_prior(&[0.2; 128], 48_000, &piano);
        let mut oom_bytes = valid_doc.encode_binary();
        oom_bytes[10..18].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(ScvecDocumentV2::decode_binary(&oom_bytes).is_err());

        let mut mismatched = ingest_with_rosetta_prior(&[0.15; 256], 48_000, &flute);
        mismatched.sub_mode_freq_hz.truncate(1);
        let mm_bytes = mismatched.encode_binary();
        let mm_dec = ScvecDocumentV2::decode_binary(&mm_bytes).expect("mismatched sub_mode decode");
        assert_eq!(mm_dec.sub_mode_freq_hz.len(), 1);
        assert_eq!(mm_dec.sub_mode_db.len(), 1);
        let mm_out = outgest_with_rosetta_prior(&mismatched, 48_000, &flute);
        assert_eq!(mm_out.len(), 256);
        assert!(mm_out.iter().all(|x| x.is_finite()));

        let mut nan_receipt = mm_dec.receipt;
        nan_receipt.integrated_rms_dbfs = f32::NAN;
        assert_eq!(
            audit_outgest_with_rosetta_receipt(&mm_out, 48_000, &nan_receipt, &flute, 440.0),
            RosettaMirrorVerdict::RejectedNonFiniteOrEmpty
        );
        assert_eq!(
            audit_outgest_with_rosetta_receipt(&mm_out, 48_000, &mm_dec.receipt, &flute, f64::NAN),
            RosettaMirrorVerdict::RejectedNonFiniteOrEmpty
        );

        let silence_doc = ingest_with_rosetta_prior(&vec![0.0; 10_000], 48_000, &flute);
        let silence_out = outgest_with_rosetta_prior(&silence_doc, 48_000, &flute);
        assert_eq!(silence_out.len(), 10_000);
        assert!(silence_out
            .iter()
            .all(|&x| x.is_finite() && (x == 0.0 || x.is_normal())));
    }

    #[test]
    fn decode_binary_rejects_nan_header_and_cents_helpers_stay_finite() {
        let valid_doc = ingest_with_rosetta_prior(&[0.2; 128], 48_000, &steinway_b_prior());
        let mut nan_bytes = valid_doc.encode_binary();
        // Bytes 18..22 store receipt.integrated_rms_dbfs (f32 LE).
        nan_bytes[18..22].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(ScvecDocumentV2::decode_binary(&nan_bytes).is_err());

        let mut inf_bytes = valid_doc.encode_binary();
        inf_bytes[18..22].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(ScvecDocumentV2::decode_binary(&inf_bytes).is_err());

        assert!(hz_to_cents(f64::INFINITY).is_finite());
        assert!(hz_to_cents(f64::NAN).is_finite());
        assert!(cents_to_hz(f64::NAN).is_finite());
        assert!(cents_to_hz(f64::INFINITY).is_finite());

        // KINGPIN-01 48 kHz vs 96 kHz Parseval PSD density drift < 0.05 dB
        let sig_48: Vec<f64> = (0..4096)
            .map(|i| 0.35 * (TAU * 41.203_4 * (i as f64) / 48_000.0).sin())
            .collect();
        let sig_96: Vec<f64> = (0..8192)
            .map(|i| 0.35 * (TAU * 41.203_4 * (i as f64) / 96_000.0).sin())
            .collect();
        let p48 = parseval_invariant_bin_psd_v2_per_hz(&sig_48, 48_000, 41.203_4);
        let p96 = parseval_invariant_bin_psd_v2_per_hz(&sig_96, 96_000, 41.203_4);
        assert!((10.0 * (p96 / p48).log10()).abs() < 0.05);

        let psd_ext = parseval_invariant_bin_psd_v2_per_hz(&[1.0e200_f64; 512], 48_000, 440.0);
        assert!(psd_ext.is_finite());
        let val_ext = measure_valley_median_psds_db(&[1.0e200_f64; 16_384], 48_000, None);
        assert!(val_ext.iter().all(|v| v.is_finite()));
        let loud_sig: Vec<f64> = (0..4096)
            .map(|i| 1.0e200 * (TAU * 440.0 * (i as f64) / 48_000.0).sin())
            .collect();
        let loud_doc = ingest_with_rosetta_prior(&loud_sig, 48_000, &steinway_b_prior());
        assert!(loud_doc.harm_db[0].anchors.iter().any(|a| a.val > -60.0));
    }
}
