// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]

//! Lane-2 adversarial crash-test scout for Track B (`research/vectracraft-causal-lab`):
//! - `ScvecDocumentV2::decode_binary` across empty, truncated, corrupted magic/version,
//!   oversized `duration_ticks`, varint overflow/OOM-shaped headers, non-finite floats,
//!   invalid `AnchorKind`, duplicate anchor ticks, and bit-flips across a valid payload.
//! - `ingest_with_rosetta_prior`, `outgest_with_rosetta_prior`, and
//!   `audit_outgest_with_rosetta_receipt` across `0`/`1`/`3`-sample micro-buffers,
//!   `8_000 Hz` & `384_000 Hz` extreme rates, `NaN`/`±Inf`/negative frequencies,
//!   inverted `[hi, lo]` bounds, and all 9 `RosettaFamily` archetypes.
//! - `RealRecordingWassersteinHealer`, `PassiveSoundboardBodyCoupler`, and
//!   `PerceptualAcousticSanityAuditor` on micro-gaps, extreme rates, `NaN`/`±Inf`,
//!   and `10,000`-sample silence tails (checking zero subnormals `0.0 < |x| < 1.0e-15`).

use vectracraft_causal_lab::real_recording_acoustic_guard_and_healer::{
    flush_subnormal, PassiveSoundboardBodyCoupler, PerceptualAcousticSanityAuditor,
    RealRecordingWassersteinHealer, SoundboardCouplerConfig,
};
use vectracraft_causal_lab::rosetta_v2_contract::{
    PhysicalDispersionKind, RosettaFamily, RosettaPriorView,
};
use vectracraft_causal_lab::scvec_v2_engine::{
    audit_outgest_with_rosetta_receipt, ingest_with_rosetta_prior, outgest_with_rosetta_prior,
    MirrorReceiptV2, RosettaMirrorVerdict, ScvecDocumentV2, MAX_SCVEC_DURATION_TICKS, SCVEC_MAGIC,
    SCVEC_SCHEMA_VERSION,
};

const HARMONIC_RATIOS: [f64; 9] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
const TINE_RATIOS: [f64; 4] = [1.0, 6.2669, 17.5475, 34.3871];
const BAR_RATIOS: [f64; 4] = [1.0, 4.0, 10.0, 17.0];
const CHIME_RATIOS: [f64; 4] = [1.0, 1.4938, 2.0864, 2.7531];
const BELL_RATIOS: [f64; 5] = [0.5, 1.0, 1.2, 1.5, 2.0];
const ODD_RATIOS: [f64; 5] = [1.0, 3.0, 5.0, 7.0, 9.0];
const SUBNORMAL_FLOOR: f64 = 1.0e-15;

fn all_nine_rosetta_archetypes() -> Vec<RosettaPriorView<'static>> {
    vec![
        RosettaPriorView {
            id: "fuzz-grand-piano",
            family: RosettaFamily::GrandAndUprightPianos,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(2.5e-4),
            f0_range_hz: (27.5, 4_186.0),
            overtone_ratios: &HARMONIC_RATIOS,
            characteristic_cutoff_or_peak_hz: 2_800.0,
            loaded_q_or_brassiness: 1.8,
            decay_fast_slow_db_per_s: (14.0, 4.5),
        },
        RosettaPriorView {
            id: "fuzz-rhodes-tine",
            family: RosettaFamily::ElectromechanicalAndPipeKeys,
            dispersion: PhysicalDispersionKind::CantileverTineOrReed,
            f0_range_hz: (41.2, 2_093.0),
            overtone_ratios: &TINE_RATIOS,
            characteristic_cutoff_or_peak_hz: 1_800.0,
            loaded_q_or_brassiness: 1.5,
            decay_fast_slow_db_per_s: (12.0, 3.5),
        },
        RosettaPriorView {
            id: "fuzz-cello-bowed",
            family: RosettaFamily::BowedStrings,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(4.0e-5),
            f0_range_hz: (65.4, 880.0),
            overtone_ratios: &HARMONIC_RATIOS,
            characteristic_cutoff_or_peak_hz: 2_200.0,
            loaded_q_or_brassiness: 4.5,
            decay_fast_slow_db_per_s: (0.0, 0.0),
        },
        RosettaPriorView {
            id: "fuzz-classical-guitar",
            family: RosettaFamily::AcousticAndWorldPluckedStrings,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(1.8e-4),
            f0_range_hz: (82.4, 1_174.7),
            overtone_ratios: &HARMONIC_RATIOS,
            characteristic_cutoff_or_peak_hz: 2_600.0,
            loaded_q_or_brassiness: 2.1,
            decay_fast_slow_db_per_s: (18.0, 5.5),
        },
        RosettaPriorView {
            id: "fuzz-strat-electric",
            family: RosettaFamily::ElectricGuitarsAndBasses,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(1.2e-4),
            f0_range_hz: (82.4, 1_318.5),
            overtone_ratios: &HARMONIC_RATIOS,
            characteristic_cutoff_or_peak_hz: 3_400.0,
            loaded_q_or_brassiness: 2.4,
            decay_fast_slow_db_per_s: (12.0, 3.0),
        },
        RosettaPriorView {
            id: "fuzz-clarinet-flute",
            family: RosettaFamily::WoodwindsAndFreeReeds,
            dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
            f0_range_hz: (146.8, 1_975.5),
            overtone_ratios: &ODD_RATIOS,
            characteristic_cutoff_or_peak_hz: 2_050.0,
            loaded_q_or_brassiness: 18.0,
            decay_fast_slow_db_per_s: (0.0, 0.0),
        },
        RosettaPriorView {
            id: "fuzz-trumpet-brass",
            family: RosettaFamily::BrassInstruments,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (164.8, 1_046.5),
            overtone_ratios: &HARMONIC_RATIOS,
            characteristic_cutoff_or_peak_hz: 2_900.0,
            loaded_q_or_brassiness: 16.0,
            decay_fast_slow_db_per_s: (0.0, 0.0),
        },
        RosettaPriorView {
            id: "fuzz-marimba-perc",
            family: RosettaFamily::TunedAndAcousticPercussion,
            dispersion: PhysicalDispersionKind::UndercutArchBar,
            f0_range_hz: (65.4, 2_093.0),
            overtone_ratios: &BAR_RATIOS,
            characteristic_cutoff_or_peak_hz: 2_400.0,
            loaded_q_or_brassiness: 1.2,
            decay_fast_slow_db_per_s: (28.0, 12.0),
        },
        RosettaPriorView {
            id: "fuzz-vocal-soprano",
            family: RosettaFamily::HumanVocalArchetypes,
            dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(1.2),
            f0_range_hz: (220.0, 1_046.5),
            overtone_ratios: &HARMONIC_RATIOS,
            characteristic_cutoff_or_peak_hz: 3_100.0,
            loaded_q_or_brassiness: 6.5,
            decay_fast_slow_db_per_s: (0.0, 0.0),
        },
    ]
}

fn synth_decay_tone(fs: u32, duration_s: f64, f0: f64) -> Vec<f64> {
    let n = ((f64::from(fs) * duration_s).round() as usize).max(1);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f64) / f64::from(fs);
        let env = (-3.2 * t).exp() * (1.0 - (-220.0 * t).exp());
        let mut s = 0.0;
        for h in 1..=6 {
            let fh = f0 * (h as f64);
            if fh >= 0.45 * f64::from(fs) {
                break;
            }
            let w = 1.0 / (h as f64).powf(1.35);
            s += w * (-1.4 * (h as f64) * t).exp() * (core::f64::consts::TAU * fh * t).sin();
        }
        out.push(0.45 * env * s);
    }
    out
}

fn base_scv2_header(sample_rate: u32, duration_ticks: u64) -> Vec<u8> {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(&SCVEC_MAGIC);
    buf.extend_from_slice(&SCVEC_SCHEMA_VERSION.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&duration_ticks.to_le_bytes());
    // 4 header f32s + 5 valley f32s + 1 release_tail_hf_ratio f32 = 10 f32s
    for val in [
        -18.0_f32, 2.5, 1.2, -9.0, -72.0, -74.0, -75.0, -76.0, -78.0, 0.01,
    ] {
        buf.extend_from_slice(&val.to_le_bytes());
    }
    // 2 note spans (4 u64s)
    for tick in [0_u64, 1_000_000, 0, 0] {
        buf.extend_from_slice(&tick.to_le_bytes());
    }
    // n_harm, n_sub, n_val
    buf.push(0);
    buf.push(0);
    buf.push(0);
    // n_atoms varint = 0
    buf.push(0);
    buf
}

fn assert_no_subnormals(label: &str, samples: &[f64]) {
    for (idx, &x) in samples.iter().enumerate() {
        assert!(
            x.is_finite(),
            "{label}: non-finite sample at index {idx}: {x}"
        );
        assert!(
            !(x != 0.0 && x.abs() < SUBNORMAL_FLOOR),
            "{label}: leaked subnormal at index {idx}: {x:e}"
        );
    }
}

#[test]
fn fuzz_scvec_decode_binary_rejects_malformed_and_truncated_headers() {
    // Empty and short payloads
    for len in [0_usize, 1, 3, 4, 5, 16, 48, 89] {
        let payload = vec![0xAA_u8; len];
        assert!(
            ScvecDocumentV2::decode_binary(&payload).is_err(),
            "expected Err for truncated len={len}"
        );
    }

    // Wrong magic
    let mut bad_magic = base_scv2_header(44_100, 56_448_000);
    bad_magic[0] = b'X';
    assert!(ScvecDocumentV2::decode_binary(&bad_magic).is_err());

    // Wrong schema version
    let mut bad_ver = base_scv2_header(44_100, 56_448_000);
    bad_ver[4] = 99;
    bad_ver[5] = 0;
    assert!(ScvecDocumentV2::decode_binary(&bad_ver).is_err());

    // Oversized duration_ticks (OOM guard)
    let over_dur = base_scv2_header(44_100, MAX_SCVEC_DURATION_TICKS.saturating_add(1));
    assert!(ScvecDocumentV2::decode_binary(&over_dur).is_err());

    // Extreme sample rates (0 and u32::MAX) must never panic
    for sr in [0_u32, 1, 8_000, 384_000, u32::MAX] {
        let buf = base_scv2_header(sr, 56_448_000);
        let _ = ScvecDocumentV2::decode_binary(&buf);
    }

    // Overflowing varint (all 0xFF continuation bytes) for n_atoms
    let mut oom_varint = base_scv2_header(44_100, 56_448_000);
    if let Some(last) = oom_varint.last_mut() {
        *last = 0xFF;
    }
    oom_varint.extend_from_slice(&[0xFF; 16]);
    assert!(ScvecDocumentV2::decode_binary(&oom_varint).is_err());

    // Inflated curve counts (n_harm = 255, n_sub = 255, n_val = 255) with empty trailing bytes
    let mut many_curves = base_scv2_header(44_100, 56_448_000);
    let len = many_curves.len();
    many_curves[len - 4] = 255;
    many_curves[len - 3] = 255;
    many_curves[len - 2] = 255;
    many_curves[len - 1] = 0;
    assert!(ScvecDocumentV2::decode_binary(&many_curves).is_err());

    // Inflated anchor count inside a single curve (triggers OOM-shaped Vec::with_capacity test)
    let mut big_curve = base_scv2_header(44_100, 56_448_000);
    let len = big_curve.len();
    big_curve[len - 4] = 1; // n_harm = 1
    big_curve[len - 3] = 0;
    big_curve[len - 2] = 0;
    big_curve[len - 1] = 0; // n_atoms = 0
                            // f0/anchor count varint = 100_000 (clamped internally to 65_536) with no anchor bytes
    big_curve.extend_from_slice(&[0xA0, 0x8D, 0x06]);
    assert!(ScvecDocumentV2::decode_binary(&big_curve).is_err());

    // All-NaN / +Inf / -Inf header floats must never panic
    for bad_f in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut buf = base_scv2_header(44_100, 56_448_000);
        for k in 0..10 {
            let off = 18 + k * 4;
            buf[off..off + 4].copy_from_slice(&bad_f.to_le_bytes());
        }
        let _ = ScvecDocumentV2::decode_binary(&buf);
    }

    // Invalid AnchorKind byte (2) and duplicate tick (dt = 0)
    let mut bad_kind = base_scv2_header(44_100, 56_448_000);
    let len = bad_kind.len();
    bad_kind[len - 4] = 1;
    bad_kind.push(1); // 1 anchor
    bad_kind.push(0); // dt = 0
    bad_kind.push(2); // invalid AnchorKind
    bad_kind.extend_from_slice(&0.0_f32.to_le_bytes());
    bad_kind.extend_from_slice(&0.0_f32.to_le_bytes());
    assert!(ScvecDocumentV2::decode_binary(&bad_kind).is_err());

    // Invalid trailing payload mutations over a real encoded document
    let prior = &all_nine_rosetta_archetypes()[3];
    let tone = synth_decay_tone(44_100, 0.25, 220.0);
    let doc = ingest_with_rosetta_prior(&tone, 44_100, prior);
    let encoded = doc.encode_binary();
    assert!(
        ScvecDocumentV2::decode_binary(&encoded).is_ok(),
        "valid encoded document should decode cleanly"
    );
    // Truncations across prefixes
    let mut step = 1_usize;
    while step < encoded.len() {
        let _ = ScvecDocumentV2::decode_binary(&encoded[..encoded.len() - step]);
        step = if step < 16 { step + 1 } else { step * 2 };
    }
    // Single-byte flips across header and sampled body positions
    for idx in (0..encoded.len()).step_by(7.max(encoded.len() / 64)) {
        let mut flipped = encoded.clone();
        flipped[idx] ^= 0x5A;
        let _ = ScvecDocumentV2::decode_binary(&flipped);
    }
}

#[test]
fn fuzz_all_nine_rosetta_archetypes_micro_buffers_and_extreme_rates() {
    let archetypes = all_nine_rosetta_archetypes();
    assert_eq!(archetypes.len(), 9);

    let micro_buffers: [Vec<f64>; 6] = [
        vec![],
        vec![0.0],
        vec![0.25, -0.25, 0.1],
        vec![f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0],
        vec![1.0e-300, -1.0e-300, 1.0e-20, 0.0],
        vec![1.0e6, -1.0e6, 0.5, -0.5],
    ];

    for prior in &archetypes {
        let _contract = prior.acoustic_contract();
        let _ratios = prior.partial_frequency_ratios(9);
        let _ = prior.expected_min_upper_harmonic_ratio(f64::NAN, 44_100);
        let _ = prior.expected_min_upper_harmonic_ratio(-220.0, 8_000);
        let _ = prior.expected_min_upper_harmonic_ratio(f64::INFINITY, 384_000);

        for &sr in &[8_000_u32, 384_000_u32] {
            for buf in &micro_buffers {
                let doc = ingest_with_rosetta_prior(buf, sr, prior);
                let encoded = doc.encode_binary();
                let _ = ScvecDocumentV2::decode_binary(&encoded);
                let out = outgest_with_rosetta_prior(&doc, sr, prior);
                assert_no_subnormals(prior.id, &out);

                for &bad_f0 in &[
                    f64::NAN,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    -110.0,
                    0.0,
                    220.0,
                ] {
                    let verdict =
                        audit_outgest_with_rosetta_receipt(&out, sr, &doc.receipt, prior, bad_f0);
                    if !bad_f0.is_finite() || bad_f0 <= 0.0 || out.is_empty() {
                        assert_eq!(
                            verdict,
                            RosettaMirrorVerdict::RejectedNonFiniteOrEmpty,
                            "expected RejectedNonFiniteOrEmpty for {} sr={sr} f0={bad_f0}",
                            prior.id
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn fuzz_inverted_bounds_and_non_integer_dispersion_priors() {
    let weird_priors = [
        RosettaPriorView {
            id: "fuzz-inverted-bounds-chime",
            family: RosettaFamily::TunedAndAcousticPercussion,
            dispersion: PhysicalDispersionKind::FreeTubeVirtualPitch,
            f0_range_hz: (2_000.0, 50.0), // inverted [hi, lo]
            overtone_ratios: &CHIME_RATIOS,
            characteristic_cutoff_or_peak_hz: -100.0,
            loaded_q_or_brassiness: f64::NAN,
            decay_fast_slow_db_per_s: (-10.0, -5.0),
        },
        RosettaPriorView {
            id: "fuzz-bell-neg-stiffness",
            family: RosettaFamily::TunedAndAcousticPercussion,
            dispersion: PhysicalDispersionKind::CarillonBellShell,
            f0_range_hz: (f64::INFINITY, f64::NEG_INFINITY),
            overtone_ratios: &BELL_RATIOS,
            characteristic_cutoff_or_peak_hz: f64::NAN,
            loaded_q_or_brassiness: f64::INFINITY,
            decay_fast_slow_db_per_s: (f64::NAN, 0.0),
        },
        RosettaPriorView {
            id: "fuzz-string-neg-b",
            family: RosettaFamily::GrandAndUprightPianos,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(-1.0e-3),
            f0_range_hz: (440.0, 440.0),
            overtone_ratios: &HARMONIC_RATIOS,
            characteristic_cutoff_or_peak_hz: 0.0,
            loaded_q_or_brassiness: -2.0,
            decay_fast_slow_db_per_s: (10.0, 20.0),
        },
    ];

    let tone = synth_decay_tone(8_000, 0.15, 220.0);
    for prior in &weird_priors {
        let _ = prior.partial_frequency_ratios(0);
        let _ = prior.partial_frequency_ratios(999);
        let doc = ingest_with_rosetta_prior(&tone, 8_000, prior);
        let out = outgest_with_rosetta_prior(&doc, 8_000, prior);
        assert_no_subnormals(prior.id, &out);

        let poison_receipt = MirrorReceiptV2 {
            source_sample_rate: 8_000,
            duration_ticks: doc.receipt.duration_ticks,
            integrated_rms_dbfs: f32::NAN,
            vibrato_std_cents: f32::INFINITY,
            h3_mod_3_9hz_db: f32::NEG_INFINITY,
            harm_h2_h4_db: -6.0,
            valley_median_psd_db: [f32::NAN; 5],
            release_tail_hf_ratio: 0.01,
            note_spans_ticks: [(500, 100), (0, 0)], // inverted note span
        };
        assert_eq!(
            audit_outgest_with_rosetta_receipt(&out, 8_000, &poison_receipt, prior, 220.0),
            RosettaMirrorVerdict::RejectedNonFiniteOrEmpty
        );
    }
}

#[test]
fn fuzz_guard_healer_and_coupler_extreme_inputs_and_10k_subnormal_tail() {
    let auditor = PerceptualAcousticSanityAuditor::default();

    // Auditor on empty, micro, non-finite, and negative-f0 buffers
    for &sr in &[8_000_u32, 384_000_u32] {
        for buf in [
            vec![],
            vec![0.0],
            vec![0.1, -0.1, 0.05],
            vec![f64::NAN; 256],
            vec![f64::INFINITY; 256],
        ] {
            for &f0 in &[f64::NAN, -50.0, 0.0, 220.0, f64::INFINITY] {
                let _ = auditor.audit_free_decay_note(&buf, sr, f0);
            }
            let _ = auditor.audit_repaired_recording_seam(&buf, &buf, 10, 5, sr);
            let _ = auditor.audit_repaired_recording_seam(&buf, &buf, 0, 2, sr);
        }
    }

    // RealRecordingWassersteinHealer on micro-gaps, inverted gaps, non-finite inputs
    for &sr in &[8_000_u32, 384_000_u32] {
        let healer = RealRecordingWassersteinHealer::new(512, sr);
        for sig in [
            vec![],
            vec![0.1],
            vec![0.1, -0.1, 0.2],
            vec![f64::NAN; 128],
            synth_decay_tone(sr, 0.05, 220.0),
        ] {
            let len = sig.len();
            // Inverted gap, zero-length gap, 1-sample micro-gap, out-of-bounds gap
            for (g0, g1) in [(20, 10), (0, 0), (16, 17), (16, 19), (len, len + 10)] {
                let (repaired, _tel) = healer.heal_mid_bend_dropout(&sig, g0, g1);
                assert_eq!(repaired.len(), len);
            }
        }
        let mut fallback_buf = vec![0.1, -0.2, 0.05, 0.0];
        RealRecordingWassersteinHealer::vertical_c1_hermite_fallback(&mut fallback_buf, 3, 1);
        RealRecordingWassersteinHealer::vertical_c1_hermite_fallback(&mut fallback_buf, 1, 2);
        RealRecordingWassersteinHealer::vertical_c1_hermite_fallback(&mut fallback_buf, 0, 99);
    }

    // PassiveSoundboardBodyCoupler: 10,000-sample silence tail after impulse & subnormal flush
    for &sr in &[8_000_u32, 44_100_u32, 384_000_u32] {
        let mut coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
            sample_rate: sr,
            wet_body_blend: 0.16,
            dry_headroom_trim: 0.04,
        });
        let mut excitation = vec![0.0_f64; 10_000];
        excitation[0] = 0.85;
        excitation[1] = -0.45;
        excitation[2] = 1.0e-300;
        let out = coupler.process_real_buffer(&excitation);
        assert_eq!(out.len(), 10_000);
        assert_no_subnormals("PassiveSoundboardBodyCoupler 10k tail", &out);
        assert!(
            coupler.has_clean_state(),
            "coupler state polluted at sr={sr}"
        );

        // Non-finite injection must not leave NaN/Inf stuck inside coupler state
        let mut bad_coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
            sample_rate: sr,
            wet_body_blend: f64::NAN,
            dry_headroom_trim: f64::INFINITY,
        });
        let y1 = bad_coupler.process_real_sample(f64::NAN);
        let y2 = bad_coupler.process_real_sample(f64::INFINITY);
        let y3 = bad_coupler.process_real_sample(f64::NEG_INFINITY);
        let y4 = bad_coupler.step_unforced_body_only();
        assert!(
            y1.is_finite(),
            "coupler emitted non-finite on NaN input at sr={sr}: {y1}"
        );
        assert!(
            y2.is_finite(),
            "coupler emitted non-finite on +Inf input at sr={sr}: {y2}"
        );
        assert!(
            y3.is_finite(),
            "coupler emitted non-finite on -Inf input at sr={sr}: {y3}"
        );
        assert!(
            y4.is_finite(),
            "coupler emitted non-finite on unforced step at sr={sr}: {y4}"
        );
        assert!(
            bad_coupler.has_clean_state(),
            "coupler state poisoned by non-finite input at sr={sr}"
        );
        assert!(
            bad_coupler.stored_energy_joules().is_finite(),
            "coupler stored_energy_joules non-finite at sr={sr}"
        );
        assert!(flush_subnormal(1.0e-300) == 0.0);
    }
}

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[test]
fn fuzz_scvec_xorshift_mutations_tick_overflow_and_corner_truncation() {
    // 1. Anchor tick overflow (anchor 0 tick = u64::MAX - 1, anchor 1 dt = 10 -> checked_add overflow)
    let mut tick_ovf = base_scv2_header(44_100, 56_448_000);
    let len = tick_ovf.len();
    tick_ovf[len - 4] = 1; // n_harm = 1
    tick_ovf.push(2); // 2 anchors
    tick_ovf.extend_from_slice(&[0xFE, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01]);
    tick_ovf.push(0); // Smooth
    tick_ovf.extend_from_slice(&(-12.0_f32).to_le_bytes());
    tick_ovf.extend_from_slice(&0.0_f32.to_le_bytes());
    tick_ovf.push(10); // dt = 10 -> overflows u64
    tick_ovf.push(0);
    tick_ovf.extend_from_slice(&(-12.0_f32).to_le_bytes());
    tick_ovf.extend_from_slice(&0.0_f32.to_le_bytes());
    assert!(ScvecDocumentV2::decode_binary(&tick_ovf).is_err());

    // 2. Duplicate tick (dt = 0 on anchor 1)
    let mut dup_tick = base_scv2_header(44_100, 56_448_000);
    let len = dup_tick.len();
    dup_tick[len - 4] = 1;
    dup_tick.push(2);
    dup_tick.push(100);
    dup_tick.push(0);
    dup_tick.extend_from_slice(&(-12.0_f32).to_le_bytes());
    dup_tick.extend_from_slice(&0.0_f32.to_le_bytes());
    dup_tick.push(0); // duplicate tick
    dup_tick.push(0);
    dup_tick.extend_from_slice(&(-12.0_f32).to_le_bytes());
    dup_tick.extend_from_slice(&0.0_f32.to_le_bytes());
    assert!(ScvecDocumentV2::decode_binary(&dup_tick).is_err());

    // 3. Corner AnchorKind truncated right before slope_out
    let mut corner_trunc = base_scv2_header(44_100, 56_448_000);
    let len = corner_trunc.len();
    corner_trunc[len - 4] = 1;
    corner_trunc.push(1);
    corner_trunc.push(0);
    corner_trunc.push(1); // Corner requires both slope_in and slope_out
    corner_trunc.extend_from_slice(&(-6.0_f32).to_le_bytes());
    corner_trunc.extend_from_slice(&0.1_f32.to_le_bytes());
    assert!(ScvecDocumentV2::decode_binary(&corner_trunc).is_err());

    // 4. Deterministic 2,000-iteration xorshift mutation fuzz over a valid encoded document
    let prior = &all_nine_rosetta_archetypes()[0];
    let tone = synth_decay_tone(8_000, 0.12, 220.0);
    let seed_doc = ingest_with_rosetta_prior(&tone, 8_000, prior);
    let seed_bytes = seed_doc.encode_binary();
    let mut rng = 0x5EC0_CAFE_1234_5678_u64;
    let mut decoded_ok = 0_usize;
    for iter in 0..2_000_usize {
        let mut mutated = seed_bytes.clone();
        let flips = 1 + (xorshift64(&mut rng) as usize % 5);
        for _ in 0..flips {
            let idx = xorshift64(&mut rng) as usize % mutated.len();
            let mask = (xorshift64(&mut rng) & 0xFF) as u8;
            mutated[idx] ^= mask;
        }
        if iter % 7 == 0 {
            let cut = xorshift64(&mut rng) as usize % mutated.len();
            mutated.truncate(cut);
        }
        if let Ok(doc) = ScvecDocumentV2::decode_binary(&mutated) {
            decoded_ok += 1;
            // Re-encoding must never panic even on fuzzed documents with non-finite floats
            let _ = doc.encode_binary();
            let _ = doc.total_anchors();
        }
    }
    assert!(decoded_ok < 2_000, "mutator should trigger rejections");
}

#[test]
fn fuzz_scvec_curve_math_and_healer_exterior_bit_exactness() {
    use vectracraft_causal_lab::scvec_v2_engine::{
        amp_to_db, bilateral_denoise_1d, build_steffen_scvec_curve, cents_to_hz, db_to_amp,
        fit_adaptive_scvec_curve, hz_to_cents, measure_h3_vibrato_mod_db,
        measure_release_tail_hf_ratio, measure_valley_median_psds_db, median_in_place, AnchorKind,
    };

    // Scalar math helpers on non-finite / negative / zero inputs
    for &v in &[
        0.0_f64,
        -0.0,
        -1.0,
        1.0e-300,
        1.0e300,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        let _ = hz_to_cents(v);
        let _ = cents_to_hz(v);
        let _ = db_to_amp(v);
        let _ = amp_to_db(v);
    }

    // Empty / tiny / non-finite slices on curve builders & estimators
    for bad in [
        vec![],
        vec![0.0],
        vec![1.0, -2.0],
        vec![f64::NAN, 1.0, f64::INFINITY, -f64::INFINITY],
    ] {
        let mut copy = bad.clone();
        let _ = median_in_place(&mut copy);
        let _ = bilateral_denoise_1d(&bad, 1.0, 0, 1);
        let _ = bilateral_denoise_1d(&bad, f64::NAN, 5, 2);
        let ticks: Vec<u64> = (0..bad.len()).map(|i| i as u64 * 1000).collect();
        let selected: Vec<(usize, AnchorKind)> = (0..bad.len())
            .map(|i| {
                (
                    i,
                    if i % 2 == 0 {
                        AnchorKind::Smooth
                    } else {
                        AnchorKind::Corner
                    },
                )
            })
            .collect();
        let curve = build_steffen_scvec_curve(&ticks, &bad, &selected);
        let _ = curve.eval_at_tick(0);
        let _ = curve.eval_at_tick(u64::MAX);
        let tols: Vec<Option<f64>> = vec![Some(0.5); bad.len()];
        let _ = fit_adaptive_scvec_curve(&ticks, &bad, &tols, 1.0, -1.0, 0);
        let _ = fit_adaptive_scvec_curve(&ticks, &bad, &tols, f64::NAN, f64::INFINITY, 64);
        let _ = measure_valley_median_psds_db(&bad, 8_000, None);
        let _ = measure_valley_median_psds_db(&bad, 384_000, Some(usize::MAX));
        let _ = measure_release_tail_hf_ratio(&bad, 8_000, 0);
        let _ = measure_release_tail_hf_ratio(&bad, 384_000, usize::MAX);
        let _ = measure_h3_vibrato_mod_db(&bad, 8_000, 220.0, (0, bad.len()));
        let _ = measure_h3_vibrato_mod_db(&bad, 8_000, 220.0, (100, 10)); // inverted span
        let _ = measure_h3_vibrato_mod_db(&bad, 8_000, f64::NAN, (0, 100));
    }

    // Healer bit-exact exterior preservation across realistic decaying tone with dropouts
    let auditor = PerceptualAcousticSanityAuditor::default();
    for &sr in &[8_000_u32, 44_100_u32] {
        let tone = synth_decay_tone(sr, 0.30, 220.0);
        let healer = RealRecordingWassersteinHealer::new(1024, sr);
        let mid = tone.len() / 2;
        for gap_len in [1_usize, 3, 24] {
            let mut gapped = tone.clone();
            for s in &mut gapped[mid..mid + gap_len] {
                *s = 0.0;
            }
            let (repaired, _tel) = healer.heal_mid_bend_dropout(&gapped, mid, mid + gap_len);
            assert_eq!(repaired.len(), gapped.len());
            assert_no_subnormals("healer gap interior", &repaired[mid..mid + gap_len]);
            for idx in (0..mid).chain(mid + gap_len..gapped.len()) {
                assert_eq!(
                    repaired[idx].to_bits(),
                    gapped[idx].to_bits(),
                    "healer mutated exterior sample {idx} at sr={sr} gap_len={gap_len}"
                );
            }
            let _ =
                auditor.audit_repaired_recording_seam(&gapped, &repaired, mid, mid + gap_len, sr);
        }
    }
}
