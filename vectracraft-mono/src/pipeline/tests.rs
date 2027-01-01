// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `pipeline`.
use super::*;
use crate::studio_catalog::{mic_catalog, source_catalog, surface_catalog};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_WAV_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempWavGuard(std::path::PathBuf);

impl TempWavGuard {
    fn new(tag: &str) -> Self {
        let seq = TEST_WAV_SEQ.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!(
            "vectracraft-{tag}-{}-{seq}.wav",
            std::process::id()
        )))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempWavGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn post_dry_pipeline_stages_are_off_by_default_and_independently_bypassable() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..4800)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.45 * (TAU * 330.0 * t).sin() + 0.15 * (TAU * 990.0 * t).sin()) as f32
        })
        .collect();

    // 1. Default config (Mic OFF, Room OFF, Plugin OFF) -> BIT-IDENTICAL to dry take!
    let def_cfg = PostDryPipelineConfig::default();
    assert!(!def_cfg.mic_enabled);
    assert!(!def_cfg.room_enabled);
    assert!(!def_cfg.plugin_slot.enabled);
    let out_def = run_post_dry_pipeline(&dry, rate, &def_cfg, &sources, &mics, &surfaces);
    assert!(out_def.summary.bit_identical_to_dry);
    assert_eq!(out_def.samples, dry);

    // 2. Stage 3 ONLY (Mic ON, Room OFF) alters signal
    let mut mic_only = def_cfg.clone();
    mic_only.mic_enabled = true;
    let out_mic = run_post_dry_pipeline(&dry, rate, &mic_only, &sources, &mics, &surfaces);
    assert!(out_mic.summary.mic_stage_active);
    assert!(!out_mic.summary.room_stage_active);
    assert_ne!(out_mic.samples, dry);

    // 3. Stage 4 ONLY (Mic OFF, Room ON: 10x10x10 padded room) alters signal independently
    let mut room_only = def_cfg.clone();
    room_only.room_enabled = true;
    let out_room = run_post_dry_pipeline(&dry, rate, &room_only, &sources, &mics, &surfaces);
    assert!(!out_room.summary.mic_stage_active);
    assert!(out_room.summary.room_stage_active);
    assert_ne!(out_room.samples, dry);
    assert_ne!(out_room.samples, out_mic.samples);

    // 4. Stage 5 ONLY (PhaseLimiter ON, Mic/Room OFF) respects ceiling
    let mut plug_only = def_cfg.clone();
    plug_only.plugin_slot.enabled = true;
    plug_only.plugin_slot.plugin_id = PluginId::PhaseLimiter;
    plug_only.plugin_slot.amount = 0.8;
    plug_only.plugin_slot.ceiling_dbfs = -3.0;
    let out_plug = run_post_dry_pipeline(&dry, rate, &plug_only, &sources, &mics, &surfaces);
    assert!(out_plug.summary.plugin_slot_active);
    let peak = out_plug
        .samples
        .iter()
        .fold(0.0_f32, |m, &v| m.max(v.abs()));
    let ceiling_lin = 10.0_f32.powf(-3.0 / 20.0);
    assert!(
        peak <= ceiling_lin + 1e-4,
        "limiter peak {peak} exceeded ceiling {ceiling_lin}"
    );

    // 5. Verify craft-atomic crash-safe WAV write produces readable WAV with no temp residue
    let tmp = TempWavGuard::new("atomic-test");
    write_wav_f32_atomic(tmp.path(), rate, &out_plug.samples).expect("atomic wav write");
    let reader = hound::WavReader::open(tmp.path()).expect("read back atomic wav");
    assert_eq!(reader.len() as usize, dry.len());
}

#[test]
fn mic_bypass_with_room_enabled_has_zero_mic_eq_coloration() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..4800)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.35 * (TAU * 40.0 * t).sin() + 0.35 * (TAU * 9000.0 * t).sin()) as f32
        })
        .collect();

    // Compare two different colored mic catalog entries with Stage 3 bypassed and Stage 4 enabled:
    // both MUST produce bit-identical flat omni room-only output regardless of catalog_index.
    let mut cfg_a = PostDryPipelineConfig {
        mic_enabled: false,
        room_enabled: true,
        ..Default::default()
    };
    cfg_a.rig.mics[0].catalog_index = 0; // SM7B dynamic
    let out_a = run_post_dry_pipeline(&dry, rate, &cfg_a, &sources, &mics, &surfaces);

    let mut cfg_b = cfg_a.clone();
    cfg_b.rig.mics[0].catalog_index = mics.len().saturating_sub(1);
    let out_b = run_post_dry_pipeline(&dry, rate, &cfg_b, &sources, &mics, &surfaces);

    assert_eq!(
        out_a.samples, out_b.samples,
        "room-only render with bypassed mic must not depend on mic catalog EQ"
    );

    // Also match direct 6-band omni room rendering with canonical physical timing & tail.
    let mut omni_rig = cfg_a.rig.clone();
    omni_rig.mics[0].pattern_override = Some(Pattern::Omni);
    let expected = capture::render_studio_rig_with_tail(
        &dry, rate, &omni_rig, &sources, &mics, &surfaces, false,
    );
    assert_eq!(out_a.samples, expected);
}

#[test]
fn gentle_eq_at_zero_db_is_bit_identical_pass_through() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..2400)
        .map(|i| (0.4 * (TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();

    let mut cfg = PostDryPipelineConfig::default();
    cfg.plugin_slot.enabled = true;
    cfg.plugin_slot.plugin_id = PluginId::GentleEq;
    cfg.plugin_slot.eq_low_db = 0.0;
    cfg.plugin_slot.eq_high_db = 0.0;
    cfg.plugin_slot.amount = 1.0;

    let out = run_post_dry_pipeline(&dry, rate, &cfg, &sources, &mics, &surfaces);
    assert!(
        out.summary.bit_identical_to_dry,
        "GentleEq at 0.0 / 0.0 dB must not apply a hidden boost"
    );
    assert_eq!(out.samples, dry);
}

#[test]
fn write_wav_f32_atomic_rejects_non_finite_samples() {
    let tmp = TempWavGuard::new("nan-test");
    assert!(write_wav_f32_atomic(tmp.path(), 48_000, &[0.0, f32::NAN, 0.1]).is_err());
    assert!(write_wav_f32_atomic(tmp.path(), 48_000, &[0.0, f32::INFINITY, 0.1]).is_err());
    assert!(
        !tmp.path().exists(),
        "failed non-finite WAV write must not leave a file behind"
    );
}

#[test]
fn write_wav_atomic_with_hash_matches_written_file_without_reread() {
    let samples = [0.0_f32, 0.25, -0.25, 0.5];
    let tmp_f32 = TempWavGuard::new("hash-f32");
    let receipt_f32 = write_wav_f32_atomic_with_hash(tmp_f32.path(), 48_000, &samples).unwrap();
    let disk_f32 = std::fs::read(tmp_f32.path()).unwrap();
    assert_eq!(receipt_f32.bytes, disk_f32.len() as u64);
    assert_eq!(receipt_f32.sha256, digest::sha256(&disk_f32));

    let tmp_i24 = TempWavGuard::new("hash-i24");
    let receipt_i24 =
        write_wav_i24_tpdf_atomic_with_hash(tmp_i24.path(), 48_000, &samples).unwrap();
    let disk_i24 = std::fs::read(tmp_i24.path()).unwrap();
    assert_eq!(receipt_i24.bytes, disk_i24.len() as u64);
    assert_eq!(receipt_i24.sha256, digest::sha256(&disk_i24));
}

#[test]
fn audio_pipeline_engine_buffer_in_out_preserves_order_and_bypass_identity() {
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..4800)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.4 * (TAU * 330.0 * t).sin() + 0.12 * (TAU * 660.0 * t).sin()) as f32
        })
        .collect();

    let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
    assert_eq!(engine.sample_rate(), rate);

    // Default state: all post-dry stages bypassed -> bit-identical pass-through
    let mut out_bypass = vec![0.0_f32; dry.len()];
    let summary_bypass = engine
        .process_post_dry_buffer(&dry, &mut out_bypass)
        .expect("bypass render");
    assert!(summary_bypass.bit_identical_to_dry);
    assert!(!summary_bypass.original_audio_opened);
    assert_eq!(out_bypass, dry);

    // Enable Stage 3 Mic only -> alters signal cleanly without Room or Plugin
    engine.post_dry_config_mut().mic_enabled = true;
    let mut out_mic = vec![0.0_f32; dry.len()];
    let summary_mic = engine
        .process_post_dry_buffer(&dry, &mut out_mic)
        .expect("mic render");
    assert!(summary_mic.mic_stage_active);
    assert!(!summary_mic.room_stage_active);
    assert!(!summary_mic.plugin_slot_active);
    assert_ne!(out_mic, dry);

    // State chunk round-trip (DAW preset save/recall)
    let chunk = engine.export_state_json().expect("export state");
    let mut restored = AudioPipelineEngine::new(rate).expect("restored engine");
    restored.import_state_json(&chunk).expect("import state");
    assert_eq!(restored.snapshot_state(), engine.snapshot_state());

    let mut out_restored = vec![0.0_f32; dry.len()];
    restored
        .process_post_dry_buffer(&dry, &mut out_restored)
        .expect("restored render");
    assert_eq!(out_restored, out_mic);
}

#[test]
fn audio_pipeline_engine_rejects_mismatched_buffers_and_non_finite_input() {
    let mut engine = AudioPipelineEngine::new(48_000).expect("engine init");
    let mut short_out = vec![0.0_f32; 4];
    assert!(engine
        .process_post_dry_buffer(&[0.0; 8], &mut short_out)
        .is_err());
    assert!(engine
        .process_post_dry_buffer(&[0.0, f32::NAN, 0.1, 0.2], &mut short_out)
        .is_err());
    assert!(engine.prepare(200).is_err());
}

#[test]
fn stereo_full_tail_preamp_and_24bit_export_preserve_invariants() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..4800)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (-t * 10.0).exp();
            (env * 0.45 * (TAU * 330.0 * t).sin()) as f32
        })
        .collect();

    // Bypassed stereo matches dry bit-for-bit on both L & R
    let mut cfg = PostDryPipelineConfig::default();
    let bypass_st =
        run_post_dry_pipeline_stereo(&dry, rate, &cfg, &sources, &mics, &surfaces, true);
    assert!(bypass_st.summary.bit_identical_to_dry);
    assert_eq!(bypass_st.audio.left, dry);
    assert_eq!(bypass_st.audio.right, dry);

    // Enabled live room + mic + preamp + full tail produces decorrelated stereo > dry.len()
    cfg.mic_enabled = true;
    cfg.room_enabled = true;
    cfg.preamp_drive = 0.55;
    cfg.rig.apply_preset(RoomPreset::Medium);
    cfg.plugin_slot.enabled = true;
    cfg.plugin_slot.plugin_id = PluginId::PhaseLimiter;
    cfg.plugin_slot.ceiling_dbfs = -1.0;

    let out_st = run_post_dry_pipeline_stereo(&dry, rate, &cfg, &sources, &mics, &surfaces, true);
    assert!(
        out_st.audio.left.len() > dry.len(),
        "preserve_tail must retain full room decay tail"
    );
    assert_eq!(out_st.audio.left.len(), out_st.audio.right.len());
    assert_ne!(
        out_st.audio.left, out_st.audio.right,
        "stereo room FDN must decorrelate L vs R"
    );
    assert!(
        out_st.loudness.true_peak_dbtp <= -0.8,
        "4x true-peak limiter should hold ceiling"
    );

    // Crash-safe 24-bit TPDF stereo WAV export round-trip
    let tmp = TempWavGuard::new("stereo24");
    write_wav_stereo_i24_tpdf_atomic(tmp.path(), rate, &out_st.audio).expect("24-bit stereo WAV");
    let reader = hound::WavReader::open(tmp.path()).expect("read 24-bit stereo WAV");
    assert_eq!(reader.spec().channels, 2);
    assert_eq!(reader.spec().bits_per_sample, 24);
}

#[test]
fn malformed_rig_is_rejected_and_all_disabled_mics_output_explicit_silence() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;

    // Empty mics vector must fail validation instead of panicking on mics[0]
    let mut empty_rig = StudioRig::default();
    empty_rig.mics.clear();
    assert!(empty_rig
        .validate(sources.len(), mics.len(), surfaces.len())
        .is_err());
    assert!(empty_rig.try_active_mic().is_none());

    // > 4 mics must fail validation
    let mut too_many = StudioRig::default();
    for _ in 0..StudioRig::MAX_MIC_SLOTS {
        too_many
            .mics
            .push(crate::studio_catalog::MicSlot::sm7_baseline());
    }
    assert!(too_many
        .validate(sources.len(), mics.len(), surfaces.len())
        .is_err());

    // Out-of-bounds selected_mic and non-finite coordinates must fail validation
    let bad_sel = StudioRig {
        selected_mic: 9,
        ..Default::default()
    };
    assert!(bad_sel
        .validate(sources.len(), mics.len(), surfaces.len())
        .is_err());
    let mut nan_rig = StudioRig::default();
    nan_rig.mics[0].offset_m[1] = f32::NAN;
    assert!(nan_rig
        .validate(sources.len(), mics.len(), surfaces.len())
        .is_err());

    // AudioPipelineEngine::apply_state rejects malformed rigs cleanly
    let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
    let mut bad_snap = engine.snapshot_state();
    bad_snap.post_dry.rig = empty_rig;
    assert!(engine.apply_state(bad_snap).is_err());

    // All-disabled mic slots output explicit silence (never silently activating selected_mic)
    let dry: Vec<f32> = (0..2400)
        .map(|i| (0.4 * (TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();
    let mut cfg = PostDryPipelineConfig {
        mic_enabled: true,
        room_enabled: true,
        ..Default::default()
    };
    cfg.rig.mics[0].enabled = false;
    let out = run_post_dry_pipeline(&dry, rate, &cfg, &sources, &mics, &surfaces);
    assert!(out.samples.iter().all(|&s| s == 0.0));
    assert!(out
        .summary
        .bypassed_stages
        .iter()
        .any(|s| s == "all_mics_disabled"));
}

#[test]
fn physical_distance_produces_inverse_square_attenuation_and_propagation_delay() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;

    // Clean short pulse at sample 240 so arrival delay and peak amplitude are directly measurable
    let mut dry = vec![0.0_f32; 4800];
    for i in 0..64 {
        let w = 0.5 * (1.0 - (TAU * i as f64 / 64.0).cos());
        dry[240 + i] = (0.5 * w * (TAU * 1000.0 * i as f64 / f64::from(rate)).sin()) as f32;
    }

    // Room-only neutral omni capture at 0.40 m vs 0.80 m (Direct preset: pure direct path, no mic EQ)
    let mut near_cfg = PostDryPipelineConfig {
        mic_enabled: false,
        room_enabled: true,
        ..Default::default()
    };
    near_cfg.rig.apply_preset(RoomPreset::Direct);
    near_cfg.rig.mics[0].pattern_override = Some(Pattern::Omni);
    near_cfg.rig.mics[0].offset_m = [0.0, 0.40, 0.0];

    let mut far_cfg = near_cfg.clone();
    far_cfg.rig.mics[0].offset_m = [0.0, 0.80, 0.0];

    let near_out = run_post_dry_pipeline(&dry, rate, &near_cfg, &sources, &mics, &surfaces);
    let far_out = run_post_dry_pipeline(&dry, rate, &far_cfg, &sources, &mics, &surfaces);

    let energy = |xs: &[f32]| xs.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>();
    let ratio_db = 10.0 * (energy(&far_out.samples) / energy(&near_out.samples).max(1e-24)).log10();
    assert!(
        (ratio_db - (-6.02)).abs() <= 0.35,
        "doubling physical distance (0.4 m -> 0.8 m) must attenuate by ~6.02 dB, got {ratio_db:.2} dB"
    );

    let peak_idx = |xs: &[f32]| {
        xs.iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(i, _)| i)
            .unwrap_or(0)
    };
    let delta_samples = peak_idx(&far_out.samples) as isize - peak_idx(&near_out.samples) as isize;
    let expected_samples = (0.40
        / crate::studio_catalog::speed_of_sound_celsius(f64::from(near_cfg.rig.temperature_c))
        * f64::from(rate))
    .round() as isize;
    assert!(
        (delta_samples - expected_samples).abs() <= 2,
        "expected physical arrival shift ~{expected_samples} samples, got {delta_samples}"
    );
}

#[test]
fn reverberant_concrete_room_capture_preserves_decay_tail_past_legacy_cap() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;

    // Short 0.25 s musical burst into a highly reflective concrete room
    let n = (rate as usize) / 4;
    let dry: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (-t * 12.0).exp();
            (env * 0.6 * (TAU * 440.0 * t).sin()) as f32
        })
        .collect();

    let mut cfg = PostDryPipelineConfig {
        mic_enabled: false,
        room_enabled: true,
        ..Default::default()
    };
    let concrete_idx = surfaces
        .iter()
        .position(|s| s.id.contains("concrete") || s.id.contains("plaster"))
        .unwrap_or(0);
    cfg.rig.surface_faces = [concrete_idx; 6];
    cfg.rig.dimensions_m = [8.0, 10.0, 5.0];

    let out = run_post_dry_pipeline(&dry, rate, &cfg, &sources, &mics, &surfaces);
    let tail_seconds = (out.samples.len().saturating_sub(dry.len())) as f64 / f64::from(rate);
    assert!(
        tail_seconds > 1.5,
        "reflective concrete room export must preserve decay tail beyond legacy 1.25 s cap, got {tail_seconds:.2} s"
    );
    let tail_start = dry.len() + (rate as usize);
    let late_tail_rms = if tail_start < out.samples.len() {
        let slice = &out.samples[tail_start..];
        (slice
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / slice.len() as f64)
            .sqrt()
    } else {
        0.0
    };
    assert!(
        late_tail_rms > 1e-5,
        "preserved late tail after +1.0 s should carry real room decay energy, got {late_tail_rms:.2e}"
    );
}

#[test]
fn pipeline_rejects_nan_plugin_state_and_invalid_wav_rates_and_links_stereo_limiter() {
    let mut engine = AudioPipelineEngine::new(48_000).expect("engine init");
    let mut nan_plugin = engine.snapshot_state();
    nan_plugin.post_dry.plugin_slot.eq_low_db = f64::NAN;
    assert!(engine.apply_state(nan_plugin).is_err());

    let mut nan_preamp = engine.snapshot_state();
    nan_preamp.post_dry.preamp_drive = f64::INFINITY;
    assert!(engine.apply_state(nan_preamp).is_err());

    let mut nan_voicing = engine.snapshot_state();
    nan_voicing.voicing.profile_guidance_strength = f64::NAN;
    assert!(engine.apply_state(nan_voicing).is_err());

    let tmp = TempWavGuard::new("badrate");
    assert!(write_wav_f32_atomic(tmp.path(), 0, &[0.0_f32; 8]).is_err());
    assert!(write_wav_i24_tpdf_atomic(tmp.path(), 200, &[0.0_f32; 8]).is_err());
    assert!(!tmp.path().exists());

    // Offline stereo PhaseLimiter links L/R gain reduction to preserve stereo balance.
    let mut left: Vec<f32> = (0..1024)
        .map(|i| (0.95 * (TAU * 500.0 * i as f64 / 48_000.0).sin()) as f32)
        .collect();
    let mut right: Vec<f32> = (0..1024)
        .map(|i| (0.20 * (TAU * 500.0 * i as f64 / 48_000.0).sin()) as f32)
        .collect();
    let slot = PluginSlotConfig {
        enabled: true,
        plugin_id: PluginId::PhaseLimiter,
        amount: 1.0,
        ceiling_dbfs: -3.0,
        ..PluginSlotConfig::default()
    };
    apply_plugin_slot_stereo(&mut left, &mut right, 48_000, &slot);
    let peak_l = left[256..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
    let peak_r = right[256..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
    let ratio = peak_l / peak_r.max(1e-6);
    assert!(
        (ratio - (0.95 / 0.20)).abs() < 0.25,
        "offline stereo PhaseLimiter must preserve L/R balance (~4.75), got {ratio:.3}"
    );
}

#[test]
fn f02_production_pipeline_engine_uses_source_aware_analyzer_for_low_bass() {
    let rate = 48_000_u32;
    let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
    let bass_idx = engine
        .sources
        .iter()
        .position(|s| s.id == "strings___plucked_&_fretted_bass_guitar__4_string_")
        .expect("bass guitar in catalog");
    let mut state = engine.snapshot_state();
    state.post_dry.rig.source_index = bass_idx;
    engine.apply_state(state).expect("select electric bass");

    // Two-note low-register bass fixture (E1 = 41.20 Hz, A1 = 55.00 Hz)
    let mut bass_sig = vec![0.0_f32; rate as usize * 2];
    for (onset, offset, hz) in [(0.15_f64, 0.90_f64, 41.20_f64), (1.00, 1.75, 55.00)] {
        let start = (onset * f64::from(rate)) as usize;
        let end = (offset * f64::from(rate)) as usize;
        for (k, sample) in bass_sig[start..end].iter_mut().enumerate() {
            let lt = k as f64 / f64::from(rate);
            let env = (lt / 0.012).min(1.0) * (-lt / 0.55).exp();
            *sample +=
                (0.35 * env * ((TAU * hz * lt).sin() + 0.35 * (TAU * 2.0 * hz * lt).sin())) as f32;
        }
    }

    let dry = engine
        .regenerate_dry_from_reference(&bass_sig)
        .expect("Stage 1 bass regen via production AudioPipelineEngine");
    assert_eq!(dry.len(), bass_sig.len());
    let rms = (dry
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / dry.len() as f64)
        .sqrt();
    assert!(
        rms > 0.02,
        "expected nonzero low-bass dry synthesis, got rms={rms:.5}"
    );
    let cues = engine.cues.as_ref().expect("cues cached");
    assert_eq!(
        cues.notes().len(),
        2,
        "production AudioPipelineEngine must detect both 41.2/55 Hz bass notes, got {}",
        cues.notes().len()
    );
}

#[test]
fn f15_room_tail_completeness_and_cap_propagate_through_mono_and_stereo_summaries() {
    let rate = 16_000_u32;
    let sources = crate::studio_catalog::source_catalog();
    let mics = crate::studio_catalog::mic_catalog();
    let surfaces = crate::studio_catalog::surface_catalog();
    let reflective_idx = surfaces
        .iter()
        .position(|s| s.id == "marble_slab")
        .expect("marble_slab surface in catalog");

    // Endpoint impulse right at the end of a short dry clip.
    let mut dry = vec![0.0_f32; 256];
    dry[255] = 0.9;

    // Longer zero-padded reference using the exact same timing mode.
    let mut padded = dry.clone();
    padded.resize(dry.len() + (rate as usize) * 14, 0.0);

    // Case 1: Large highly reflective concrete hall whose -96 dBFS tail exceeds the 10 s cap.
    let mut reflective_cfg = PostDryPipelineConfig {
        mic_enabled: false,
        room_enabled: true,
        ..PostDryPipelineConfig::default()
    };
    reflective_cfg.rig.room_preset = RoomPreset::Large;
    reflective_cfg.rig.dimensions_m = [16.0, 14.0, 8.0];
    reflective_cfg.rig.surface_faces = [reflective_idx; 6];
    reflective_cfg
        .rig
        .validate(sources.len(), mics.len(), surfaces.len())
        .expect("valid reflective rig");

    let mono_ref = run_post_dry_pipeline_with_options(
        &padded,
        rate,
        &reflective_cfg,
        &sources,
        &mics,
        &surfaces,
        crate::studio_catalog::Timing::Physical,
        false,
    );
    let mono_out = run_post_dry_pipeline_with_options(
        &dry,
        rate,
        &reflective_cfg,
        &sources,
        &mics,
        &surfaces,
        crate::studio_catalog::Timing::Physical,
        true,
    );
    let mono_truncated_peak = mono_ref
        .samples
        .get(mono_out.samples.len()..)
        .unwrap_or(&[])
        .iter()
        .map(|v| v.abs())
        .fold(0.0_f32, f32::max);
    assert!(
        mono_truncated_peak < capture::TAIL_FLOOR_LIN
            || (!mono_out.summary.tail_complete && mono_out.summary.tail_capped),
        "mono reflective room truncated peak={mono_truncated_peak:.6} must either be < -96 dBFS or flag tail_complete=false & tail_capped=true (got complete={}, capped={})",
        mono_out.summary.tail_complete,
        mono_out.summary.tail_capped
    );
    assert!(
        !mono_out.summary.tail_complete && mono_out.summary.tail_capped,
        "large concrete hall exceeding 10 s cap must explicitly report incomplete & capped mono tail"
    );

    let stereo_out = run_post_dry_pipeline_stereo(
        &dry,
        rate,
        &reflective_cfg,
        &sources,
        &mics,
        &surfaces,
        true,
    );
    assert!(
        !stereo_out.summary.tail_complete && stereo_out.summary.tail_capped,
        "large concrete hall exceeding 10 s cap must explicitly report incomplete & capped stereo tail"
    );

    // Case 2: Padded studio booth whose tail decays completely well under 10 s.
    let padded_cfg = PostDryPipelineConfig {
        mic_enabled: true,
        room_enabled: true,
        ..PostDryPipelineConfig::default()
    };
    let booth_mono = run_post_dry_pipeline_with_options(
        &dry,
        rate,
        &padded_cfg,
        &sources,
        &mics,
        &surfaces,
        crate::studio_catalog::Timing::Physical,
        true,
    );
    assert!(
        booth_mono.summary.tail_complete && !booth_mono.summary.tail_capped,
        "padded booth must drain cleanly below -96 dBFS with tail_complete=true, tail_capped=false"
    );
    let booth_stereo =
        run_post_dry_pipeline_stereo(&dry, rate, &padded_cfg, &sources, &mics, &surfaces, true);
    assert!(
        booth_stereo.summary.tail_complete && !booth_stereo.summary.tail_capped,
        "padded booth stereo must drain cleanly below -96 dBFS with tail_complete=true, tail_capped=false"
    );
}

#[test]
fn post_dry_pipeline_handles_nan_rig_micro_buffers_extreme_rates_and_subnormal_decay() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    // 1. Hostile multi-mic rig with NaN/Inf/huge coordinates and NaN temperature across
    //    micro-buffers (0, 1, 3 samples with embedded NaN) and extreme rates (0..=384_000 Hz).
    let mut hostile_cfg = PostDryPipelineConfig {
        mic_enabled: true,
        preamp_drive: f64::NAN,
        room_enabled: true,
        ..PostDryPipelineConfig::default()
    };
    hostile_cfg.rig.temperature_c = f32::NAN;
    hostile_cfg.rig.dimensions_m = [f32::NAN, f32::INFINITY, -5.0];
    hostile_cfg
        .rig
        .mics
        .push(crate::studio_catalog::MicSlot::sm7_baseline());
    hostile_cfg.rig.mics[0].offset_m = [f32::NAN, f32::INFINITY, 1.0e15];
    hostile_cfg.rig.mics[1].offset_m = [-1.0e15, f32::NEG_INFINITY, f32::NAN];
    hostile_cfg.plugin_slot.enabled = true;
    hostile_cfg.plugin_slot.plugin_id = PluginId::GentleEq;
    hostile_cfg.plugin_slot.eq_low_db = 3.5;
    hostile_cfg.plugin_slot.eq_high_db = 2.5;

    let micro_buffers: [&[f32]; 3] = [&[], &[0.45_f32], &[0.25_f32, f32::NAN, -0.25_f32]];
    for &rate in &[0_u32, 8_000, 44_100, 96_000, 384_000] {
        for micro in micro_buffers {
            let mono = run_post_dry_pipeline(micro, rate, &hostile_cfg, &sources, &mics, &surfaces);
            assert!(
                mono.samples.iter().all(|s| s.is_finite()),
                "non-finite mono output at rate={rate}, len={}",
                micro.len()
            );
            if micro.is_empty() {
                assert!(mono.samples.is_empty() && mono.summary.tail_complete);
            }

            let stereo = run_post_dry_pipeline_stereo(
                micro,
                rate,
                &hostile_cfg,
                &sources,
                &mics,
                &surfaces,
                false,
            );
            assert!(
                stereo.audio.left.iter().all(|s| s.is_finite())
                    && stereo.audio.right.iter().all(|s| s.is_finite()),
                "non-finite stereo output at rate={rate}, len={}",
                micro.len()
            );
            if micro.is_empty() {
                assert!(stereo.audio.left.is_empty() && stereo.summary.tail_complete);
            }
        }
    }

    // 2. >= 10,000-sample (>= 100 ms) post-note silence & subnormal input flush across all 4
    //    Stage-5 plugins at 48 kHz and 384 kHz: zero subnormals (< 1.0e-15) may survive.
    for &rate in &[48_000_u32, 384_000_u32] {
        let silence_len = ((rate as usize) / 10).max(10_000);
        for plugin_id in [
            PluginId::GentleEq,
            PluginId::SoftDynamics,
            PluginId::NoiseControl,
            PluginId::PhaseLimiter,
        ] {
            let mut sig = vec![0.0_f32; 256 + silence_len];
            for (i, s) in sig[..256].iter_mut().enumerate() {
                let t = i as f64 / f64::from(rate);
                *s = (0.85 * (TAU * 440.0 * t).sin()) as f32;
            }
            // Seed trailing silence with f32 subnormals to verify active subnormal flush.
            for s in &mut sig[256..512] {
                *s = 1.0e-40_f32;
            }
            let slot = PluginSlotConfig {
                enabled: true,
                plugin_id,
                eq_low_db: 4.0,
                eq_high_db: 4.0,
                amount: 0.75,
                ceiling_dbfs: -1.5,
            };
            let mut mono_buf = sig.clone();
            let (complete, capped) = apply_plugin_slot_with_tail(&mut mono_buf, rate, &slot, true);
            assert!(
                complete && !capped,
                "plugin {plugin_id:?} at {rate} Hz must complete tail without capping"
            );
            for (idx, &v) in mono_buf.iter().enumerate() {
                assert!(v.is_finite(), "non-finite sample at {idx}");
                assert!(
                    v == 0.0 || f64::from(v).abs() >= 1.0e-15,
                    "subnormal leak ({v:e}) in {plugin_id:?} at {rate} Hz index {idx}"
                );
            }
            assert_eq!(
                mono_buf.last().copied().unwrap_or(0.0),
                0.0,
                "post-note silence tail must decay to exact 0.0 for {plugin_id:?} at {rate} Hz"
            );

            let mut left_buf = sig.clone();
            let mut right_buf = sig[..512].to_vec();
            let (st_complete, st_capped) = apply_plugin_slot_stereo_with_tail(
                &mut left_buf,
                &mut right_buf,
                rate,
                &slot,
                true,
            );
            assert!(st_complete && !st_capped);
            for &v in left_buf.iter().chain(right_buf.iter()) {
                assert!(v.is_finite() && (v == 0.0 || f64::from(v).abs() >= 1.0e-15));
            }
        }
    }
}

#[test]
fn sanitize_active_dry_input_and_atomic_wav_writers_flush_subnormals() {
    let sub_only = [1.0e-20_f32, 1.0e-40_f32, 0.25_f32];
    let sanitized = sanitize_active_dry_input(&sub_only);
    assert_eq!(sanitized.as_ref(), &[0.0_f32, 0.0_f32, 0.25_f32]);

    let mono_tmp = TempWavGuard::new("mono-subnormal");
    write_wav_f32_atomic_with_hash(mono_tmp.path(), 48_000, &[1.0e-40_f32, 0.25_f32]).unwrap();
    let mut mono_reader = hound::WavReader::open(mono_tmp.path()).unwrap();
    let mono_read: Vec<f32> = mono_reader.samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(mono_read, vec![0.0_f32, 0.25_f32]);

    let stereo_tmp = TempWavGuard::new("stereo-subnormal");
    write_wav_stereo_f32_atomic_with_hash(
        stereo_tmp.path(),
        48_000,
        &[1.0e-40_f32, 0.5_f32],
        &[-1.0e-40_f32, -0.5_f32],
    )
    .unwrap();
    let mut st_reader = hound::WavReader::open(stereo_tmp.path()).unwrap();
    let st_read: Vec<f32> = st_reader.samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(st_read, vec![0.0_f32, 0.0_f32, 0.5_f32, -0.5_f32]);
}
