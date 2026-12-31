// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `plugin_host`.
use super::*;
use crate::pipeline::PluginSlotConfig;

#[test]
fn daw_plugin_host_defaults_bypass_stages_3_to_5_bit_identically() {
    let host = DawPluginHost::new(48_000, 512).expect("plugin host init");
    assert_eq!(DawPluginHost::descriptor().abi_version, PLUGIN_ABI_VERSION);
    assert_eq!(host.latency_samples(), 0);

    let dry: Vec<f32> = (0..1024)
        .map(|i| (0.35 * (TAU * 440.0 * i as f64 / 48_000.0).sin()) as f32)
        .collect();
    let mut out_mono = vec![0.0_f32; dry.len()];
    let summary = host
        .process_post_dry_mono(&dry, &mut out_mono)
        .expect("mono bypass");
    assert!(summary.bit_identical_to_dry);
    assert!(!summary.original_audio_opened);
    assert_eq!(out_mono, dry);

    let mut out_l = vec![0.0_f32; dry.len()];
    let mut out_r = vec![0.0_f32; dry.len()];
    let st_summary = host
        .process_post_dry_stereo(&dry, &mut out_l, &mut out_r)
        .expect("stereo bypass");
    assert!(st_summary.bit_identical_to_dry);
    assert_eq!(out_l, dry);
    assert_eq!(out_r, dry);
}

#[test]
fn daw_plugin_parameters_roundtrip_and_state_chunk_restores_identically() {
    let mut host = DawPluginHost::new(48_000, 256).expect("init");
    assert_eq!(DawPluginHost::param_specs().len(), PluginParamId::ALL.len());

    // Reject NaN/Inf automation values cleanly
    assert!(host
        .set_param_normalized(PluginParamId::PreampDrive, f64::NAN)
        .is_err());
    assert!(host
        .set_param_plain(PluginParamId::PluginEqLowDb, f64::INFINITY)
        .is_err());

    // Mutate parameters across Stages 1, 3, 4, 5 via normalized DAW automation
    host.set_param_plain(PluginParamId::CharacterTarget, 2.0)
        .unwrap();
    host.set_param_normalized(PluginParamId::MicEnabled, 1.0)
        .unwrap();
    host.set_param_normalized(PluginParamId::PreampDrive, 0.4)
        .unwrap();
    host.set_param_normalized(PluginParamId::RoomEnabled, 1.0)
        .unwrap();
    host.set_param_plain(PluginParamId::RoomPreset, 2.0)
        .unwrap();
    host.set_param_normalized(PluginParamId::PluginSlotEnabled, 1.0)
        .unwrap();
    host.set_param_plain(PluginParamId::PluginSlotModel, 4.0)
        .unwrap();
    host.set_param_plain(PluginParamId::PluginCeilingDbfs, -1.2)
        .unwrap();

    assert!(
        host.latency_samples() > 0,
        "PhaseLimiter reports PDC latency"
    );

    // Save/restore state chunk across fresh plugin instance
    let chunk = host.export_state_json().expect("export state chunk");
    let mut restored = DawPluginHost::new(48_000, 256).expect("restored");
    restored
        .import_state_json(&chunk)
        .expect("import state chunk");
    assert_eq!(restored.snapshot_state(), host.snapshot_state());
    assert_eq!(
        restored.get_param_plain(PluginParamId::CharacterTarget),
        2.0
    );
    assert_eq!(restored.get_param_plain(PluginParamId::MicEnabled), 1.0);
    assert!((restored.get_param_plain(PluginParamId::PreampDrive) - 0.4).abs() < 1e-6);
    assert_eq!(restored.get_param_plain(PluginParamId::RoomPreset), 2.0);
    assert_eq!(
        restored.get_param_plain(PluginParamId::PluginSlotModel),
        4.0
    );
}

#[test]
fn realtime_stage5_streaming_matches_continuous_filtering_across_block_boundaries() {
    let rate = 48_000_u32;
    let signal: Vec<f32> = (0..1024)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.45 * (TAU * 180.0 * t).sin() + 0.25 * (TAU * 6000.0 * t).sin()) as f32
        })
        .collect();

    let mut single_shot = DawPluginHost::new(rate, 1024).expect("single");
    single_shot
        .set_param_plain(PluginParamId::PluginSlotEnabled, 1.0)
        .unwrap();
    single_shot
        .set_param_plain(PluginParamId::PluginSlotModel, 1.0)
        .unwrap();
    single_shot
        .set_param_plain(PluginParamId::PluginEqLowDb, 3.0)
        .unwrap();
    single_shot
        .set_param_plain(PluginParamId::PluginEqHighDb, -2.5)
        .unwrap();

    let mut chunked = DawPluginHost::new(rate, 128).expect("chunked");
    chunked
        .import_state_json(&single_shot.export_state_json().unwrap())
        .unwrap();

    let mut out_full = vec![0.0_f32; signal.len()];
    single_shot
        .process_realtime_stage5_mono(&signal, &mut out_full)
        .expect("full block");

    let mut out_chunked = vec![0.0_f32; signal.len()];
    for (in_blk, out_blk) in signal.chunks(128).zip(out_chunked.chunks_mut(128)) {
        chunked
            .process_realtime_stage5_mono(in_blk, out_blk)
            .expect("128-sample block");
    }

    assert_eq!(
        out_chunked, out_full,
        "stateful streaming Stage 5 GentleEq must be sample-accurate across DAW block boundaries"
    );
}

#[test]
fn param_catalog_bounds_match_embedded_catalog_lengths() {
    let host = DawPluginHost::new(48_000, 256).expect("init");
    let src_spec = param_spec(PluginParamId::SourceIndex);
    let mic_spec = param_spec(PluginParamId::MicCatalogIndex);
    assert_eq!(
        src_spec.max as usize,
        host.engine().source_count() - 1,
        "SourceIndex param max must match embedded source catalog"
    );
    assert_eq!(
        mic_spec.max as usize,
        host.engine().mic_count() - 1,
        "MicCatalogIndex param max must match embedded mic catalog"
    );
}

#[test]
fn realtime_stage5_resets_state_on_rate_change_and_links_stereo_limiter_gain() {
    let mut host = DawPluginHost::new(48_000, 256).expect("init");
    host.set_param_plain(PluginParamId::PluginSlotEnabled, 1.0)
        .unwrap();
    host.set_param_plain(PluginParamId::PluginSlotModel, 1.0)
        .unwrap();
    host.set_param_plain(PluginParamId::PluginEqLowDb, 4.0)
        .unwrap();

    let pulse: Vec<f32> = (0..256).map(|i| if i == 0 { 0.8 } else { 0.0 }).collect();
    let mut warm_out = vec![0.0_f32; 256];
    host.process_realtime_stage5_mono(&pulse, &mut warm_out)
        .unwrap();

    // Changing sample rate (48 kHz -> 96 kHz) must reset EQ/env states as well as limiter rings.
    host.prepare(96_000, 256).unwrap();
    let silence = vec![0.0_f32; 64];
    let mut silent_out = vec![1.0_f32; 64];
    host.process_realtime_stage5_mono(&silence, &mut silent_out)
        .unwrap();
    assert!(
        silent_out.iter().all(|&s| s == 0.0),
        "sample-rate prepare() must clear prior EQ filter memory"
    );

    // Stereo-linked PhaseLimiter must attenuate quiet right channel equally when left peaks.
    host.set_param_plain(PluginParamId::PluginSlotModel, 4.0)
        .unwrap();
    host.set_param_plain(PluginParamId::PluginAmount, 1.0)
        .unwrap();
    host.set_param_plain(PluginParamId::PluginCeilingDbfs, -3.0)
        .unwrap();

    let frames = 1024;
    let mut in_l = vec![0.0_f32; frames];
    let mut in_r = vec![0.0_f32; frames];
    for i in 0..frames {
        let t = i as f64 / 96_000.0;
        in_l[i] = (0.95 * (TAU * 500.0 * t).sin()) as f32;
        in_r[i] = (0.20 * (TAU * 500.0 * t).sin()) as f32;
    }
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    host.process_realtime_stage5_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
        .unwrap();
    let mut ip_l = in_l.clone();
    let mut ip_r = in_r.clone();
    host.reset();
    host.process_realtime_stage5_stereo_in_place(&mut ip_l, &mut ip_r)
        .unwrap();
    assert_eq!(ip_l, out_l);
    assert_eq!(ip_r, out_r);

    // Verify L/R amplitude ratio is preserved on the limited steady-state region (4.75:1).
    let peak_l = out_l[512..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
    let peak_r = out_r[512..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
    let ratio = peak_l / peak_r.max(1e-6);
    assert!(
        (ratio - (0.95 / 0.20)).abs() < 0.25,
        "linked stereo PhaseLimiter must preserve L/R balance (~4.75), got {ratio:.3}"
    );
}

#[cfg(feature = "plugin-ffi")]
#[test]
fn ffi_handles_in_place_buffers_rejects_partial_overlap_and_roundtrips_state() {
    unsafe {
        let h = ffi::vectracraft_plugin_create(48_000, 256);
        assert!(!h.is_null());

        assert_eq!(
            ffi::vectracraft_plugin_set_param_normalized(
                h,
                PluginParamId::PluginSlotEnabled as u32,
                1.0,
            ),
            ffi::SC_OK
        );
        assert_eq!(
            ffi::vectracraft_plugin_set_param_normalized(
                h,
                PluginParamId::PluginSlotModel as u32,
                0.25,
            ),
            ffi::SC_OK
        );

        // In-place mono processing (in == out) must succeed cleanly
        let mut mono = vec![0.25_f32; 128];
        assert_eq!(
            ffi::vectracraft_plugin_process_realtime_stage5_mono(
                h,
                mono.as_ptr(),
                mono.as_mut_ptr(),
                mono.len(),
            ),
            ffi::SC_OK
        );
        assert_eq!(
            ffi::vectracraft_plugin_process_post_dry_mono(
                h,
                mono.as_ptr(),
                mono.as_mut_ptr(),
                mono.len(),
            ),
            ffi::SC_OK
        );

        // Partial overlap (in != out, overlapping ranges) must return SC_ERR_INVALID_ARG
        assert_eq!(
            ffi::vectracraft_plugin_process_realtime_stage5_mono(
                h,
                mono.as_ptr(),
                mono.as_mut_ptr().add(1),
                64,
            ),
            ffi::SC_ERR_INVALID_ARG
        );

        // In-place stereo processing must succeed and cross-channel overlap must fail
        let mut st_l = vec![0.3_f32; 64];
        let mut st_r = vec![-0.3_f32; 64];
        assert_eq!(
            ffi::vectracraft_plugin_process_realtime_stage5_stereo(
                h,
                st_l.as_ptr(),
                st_r.as_ptr(),
                st_l.as_mut_ptr(),
                st_r.as_mut_ptr(),
                64,
            ),
            ffi::SC_OK
        );
        assert_eq!(
            ffi::vectracraft_plugin_process_realtime_stage5_stereo(
                h,
                st_l.as_ptr(),
                st_r.as_ptr(),
                st_l.as_mut_ptr(),
                st_l.as_mut_ptr(),
                64,
            ),
            ffi::SC_ERR_INVALID_ARG
        );

        // Box<[u8]> state export -> import -> free round-trip
        let mut ptr: *mut u8 = std::ptr::null_mut();
        let mut len: usize = 0;
        assert_eq!(
            ffi::vectracraft_plugin_export_state_json(h, &mut ptr, &mut len),
            ffi::SC_OK
        );
        assert!(!ptr.is_null() && len > 0);
        assert_eq!(
            ffi::vectracraft_plugin_import_state_json(h, ptr, len),
            ffi::SC_OK
        );
        ffi::vectracraft_plugin_free_bytes(ptr, len);
        ffi::vectracraft_plugin_destroy(h);
    }
}

#[test]
fn m07_descriptor_is_honest_and_streaming_stage5_is_block_partition_invariant() {
    let desc = PluginDescriptor::canonical();
    assert_eq!(desc.abi_version, PLUGIN_ABI_VERSION);
    assert!(
        !desc.supports_realtime_stages_3_5,
        "Stages 3/4 are offline post-dry only; descriptor must not claim realtime stages 3-5"
    );
    assert!(
        desc.supports_realtime_stage_5,
        "Zero-alloc realtime Stage 5 streaming is supported"
    );

    let rate = 48_000u32;
    let frames = 1024usize;
    let input: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.42 * (TAU * 220.0 * t).sin() + 0.18 * (TAU * 3200.0 * t).sin()) as f32
        })
        .collect();

    // Verify block-partition invariance (1x1024 vs 16x64) across all Stage 5 models.
    for model_idx in [1.0_f64, 2.0, 3.0, 4.0] {
        let mut h_full = DawPluginHost::new(rate, 1024).unwrap();
        let mut h_chunk = DawPluginHost::new(rate, 64).unwrap();
        for h in [&mut h_full, &mut h_chunk] {
            h.set_param_plain(PluginParamId::PluginSlotEnabled, 1.0)
                .unwrap();
            h.set_param_plain(PluginParamId::PluginSlotModel, model_idx)
                .unwrap();
            h.set_param_plain(PluginParamId::PluginEqLowDb, 3.0)
                .unwrap();
            h.set_param_plain(PluginParamId::PluginEqHighDb, -2.5)
                .unwrap();
            h.set_param_plain(PluginParamId::PluginAmount, 0.65)
                .unwrap();
            h.set_param_plain(PluginParamId::PluginCeilingDbfs, -1.5)
                .unwrap();
            h.reset();
        }
        let mut out_full = vec![0.0_f32; frames];
        h_full
            .process_realtime_stage5_mono(&input, &mut out_full)
            .unwrap();

        let mut out_chunk = vec![0.0_f32; frames];
        for start in (0..frames).step_by(64) {
            h_chunk
                .process_realtime_stage5_mono(
                    &input[start..start + 64],
                    &mut out_chunk[start..start + 64],
                )
                .unwrap();
        }

        let max_diff = out_full
            .iter()
            .zip(out_chunk.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_diff < 1e-6,
            "Stage 5 model {model_idx} must be block-partition invariant (max_diff={max_diff})"
        );

        // Offline vs streaming parity check for deterministic stateful models (GentleEq, SoftDynamics, WarmTube)
        if model_idx <= 3.0 {
            let mut offline = vec![0.0_f32; frames];
            h_full.process_post_dry_mono(&input, &mut offline).unwrap();
            let offline_diff = out_full
                .iter()
                .zip(offline.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                offline_diff < 1e-4,
                "Stage 5 model {model_idx} offline vs streaming parity drifted (diff={offline_diff})"
            );
        }
    }
}

#[test]
fn daw_plugin_vector_sliders_and_non_destructive_pins_roundtrip_bit_identically() {
    use crate::region_edit::RegionFixAction;

    let rate = 48_000_u32;
    let frames = 9_600_usize;
    let dry: Vec<f32> = (0..frames)
        .map(|i| {
            let t = (i as f64) / f64::from(rate);
            (0.30 * (TAU * 220.0 * t).sin() + 0.12 * (TAU * 440.0 * t).sin()) as f32
        })
        .collect();

    let mut host = DawPluginHost::new(rate, 256).expect("plugin host");
    host.prepare_vector_stems_from_dry(&dry, 0)
        .expect("prepare vector stems");

    let mut blk_default = vec![0.0_f32; 256];
    host.mix_realtime_vector_stems_block(1_024, &mut blk_default)
        .expect("default block mix");
    assert!(blk_default.iter().any(|v| v.abs() > 1.0e-3));

    host.set_param_normalized(PluginParamId::VectorFullnessAndDepth, 1.0)
        .expect("set fullness 100%");
    host.set_param_normalized(PluginParamId::VectorPluckClarity, 0.85)
        .expect("set pluck clarity");
    host.set_param_normalized(PluginParamId::VectorFloorCleanliness, 0.90)
        .expect("set floor cleanliness");
    assert!((host.realtime_sliders().fullness_and_depth_0_to_1 - 1.0).abs() < 1.0e-9);

    let mut blk_full = vec![0.0_f32; 256];
    host.mix_realtime_vector_stems_block(1_024, &mut blk_full)
        .expect("100% fullness block mix");
    assert_ne!(blk_full, blk_default);

    host.set_param_plain(PluginParamId::VectorSoloStem, 5.0)
        .expect("solo removed air");
    assert!(host.realtime_sliders().solo_removed_air);
    assert_eq!(
        host.realtime_sliders().pro_solo_stem,
        SoloVectorStem::RemovedAir
    );

    // Law-30 anchor-locked touch-up pin apply + non-destructive removal restores exact anchor dry.
    let edit = DryRegionEdit {
        id: "pin-daw-1".to_owned(),
        kind: "range".to_owned(),
        start_s: 0.040,
        end_s: 0.110,
        min_hz: None,
        max_hz: None,
        note: String::new(),
        action: RegionFixAction::TightenTail,
        strength: 0.70,
        crossfade_ms: 10.0,
        pass_step: 1,
        target_partial_index: None,
    };
    let (out1, pin1) = host.apply_vector_touchup_pin(&edit).expect("apply pin p1");
    assert!(out1.outside_bit_identical);
    assert_eq!(pin1.pass_step, 1);
    assert_ne!(out1.edited_dry, dry);

    let (_out2, pin2) = host
        .apply_vector_touchup_pin(&DryRegionEdit {
            pass_step: 0,
            ..edit.clone()
        })
        .expect("apply pin p2");
    assert_eq!(pin2.pass_step, 2);
    assert_eq!(host.vector_region_pins().len(), 1);

    let restored = host
        .remove_vector_touchup_pin("pin-daw-1")
        .expect("remove pin");
    assert_eq!(
        restored, dry,
        "removing pin must restore Stage-1 anchor bit-identically"
    );
    assert!(host.vector_region_pins().is_empty());
}

#[cfg(feature = "plugin-ffi")]
#[test]
fn ffi_vector_stems_prepare_and_mix_block_safely() {
    unsafe {
        let h = ffi::vectracraft_plugin_create(48_000, 256);
        assert!(!h.is_null());
        assert_eq!(ffi::vectracraft_plugin_param_count(), 22);

        let dry: Vec<f32> = (0..4_800)
            .map(|i| (0.28 * (TAU * 330.0 * i as f64 / 48_000.0).sin()) as f32)
            .collect();
        assert_eq!(
            ffi::vectracraft_plugin_prepare_vector_stems(h, dry.as_ptr(), dry.len(), 0),
            ffi::SC_OK
        );
        assert_eq!(
            ffi::vectracraft_plugin_set_param_normalized(
                h,
                PluginParamId::VectorFullnessAndDepth as u32,
                0.85,
            ),
            ffi::SC_OK
        );
        let mut out = vec![0.0_f32; 256];
        assert_eq!(
            ffi::vectracraft_plugin_mix_vector_stems_mono(h, 512, out.as_mut_ptr(), out.len()),
            ffi::SC_OK
        );
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(out.iter().any(|v| v.abs() > 1.0e-3));
        ffi::vectracraft_plugin_destroy(h);
    }
}

#[test]
fn unnamed_vector_touchup_pins_avoid_id_collisions_after_delete() {
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..4_800)
        .map(|i| (0.25 * (TAU * 220.0 * i as f64 / rate as f64).sin()) as f32)
        .collect();
    let mut host = DawPluginHost::new(rate, 256).expect("plugin host");
    host.set_locked_vector_anchor_dry(&dry).expect("set anchor");

    let make_edit = |start_s: f64, end_s: f64| DryRegionEdit {
        id: String::new(),
        kind: "range".to_owned(),
        start_s,
        end_s,
        min_hz: None,
        max_hz: None,
        note: String::new(),
        action: crate::region_edit::RegionFixAction::TightenTail,
        strength: 0.5,
        crossfade_ms: 8.0,
        pass_step: 1,
        target_partial_index: None,
    };
    let (_, p1) = host
        .apply_vector_touchup_pin(&make_edit(0.01, 0.03))
        .expect("pin 1");
    let (_, p2) = host
        .apply_vector_touchup_pin(&make_edit(0.035, 0.055))
        .expect("pin 2");
    assert_eq!(p1.pin_id, "pin-1");
    assert_eq!(p2.pin_id, "pin-2");

    host.remove_vector_touchup_pin("pin-1")
        .expect("remove pin-1");
    let (_, p3) = host
        .apply_vector_touchup_pin(&make_edit(0.06, 0.08))
        .expect("pin 3");
    assert_ne!(p3.pin_id, p2.pin_id);
    assert_eq!(p3.pin_id, "pin-3");
    assert_eq!(host.vector_region_pins().len(), 2);
}

#[cfg(feature = "plugin-ffi")]
#[test]
fn ffi_rejects_misaligned_pointers_with_invalid_arg() {
    unsafe {
        let h = ffi::vectracraft_plugin_create(48_000, 128);
        assert!(!h.is_null());

        let raw_bytes = [0u8; 64];
        let unaligned_f32 = raw_bytes.as_ptr().add(1) as *const f32;
        let unaligned_f32_mut = raw_bytes.as_ptr().add(1) as *mut f32;
        let unaligned_f64_mut = raw_bytes.as_ptr().add(1) as *mut f64;

        assert_eq!(
            ffi::vectracraft_plugin_get_param_normalized(h, 0, unaligned_f64_mut),
            ffi::SC_ERR_INVALID_ARG
        );
        assert_eq!(
            ffi::vectracraft_plugin_process_realtime_stage5_mono(
                h,
                unaligned_f32,
                unaligned_f32_mut,
                4
            ),
            ffi::SC_ERR_INVALID_ARG
        );
        assert_eq!(
            ffi::vectracraft_plugin_prepare_vector_stems(h, unaligned_f32, 4, 0),
            ffi::SC_ERR_INVALID_ARG
        );
        assert_eq!(
            ffi::vectracraft_plugin_mix_vector_stems_mono(h, 0, unaligned_f32_mut, 4),
            ffi::SC_ERR_INVALID_ARG
        );
        ffi::vectracraft_plugin_destroy(h);
    }
}

#[test]
fn stage5_subnormal_parity_and_vector_pin_id_sanitization_hold() {
    let mut proc = RealtimeStage5Processor::new(48_000, 64).unwrap();
    let flat_eq = PluginSlotConfig {
        enabled: true,
        plugin_id: PluginId::GentleEq,
        eq_low_db: 0.0,
        eq_high_db: 0.0,
        ..PluginSlotConfig::default()
    };
    let mut buf = [1.0e-20_f32, -1.0e-40_f32, 0.25_f32, 1.0e-16_f32];
    proc.process_block_mono_in_place(&mut buf, &flat_eq)
        .unwrap();
    assert_eq!(buf, [0.0, 0.0, 0.25, 0.0]);

    let limiter = PluginSlotConfig {
        enabled: true,
        plugin_id: PluginId::PhaseLimiter,
        amount: 0.5,
        ceiling_dbfs: -1.0,
        ..PluginSlotConfig::default()
    };
    let mut lim_l = vec![1.0e-20_f32; 256];
    let mut lim_r = vec![-1.0e-20_f32; 256];
    proc.process_block_stereo_in_place(&mut lim_l, &mut lim_r, &limiter)
        .unwrap();
    assert!(lim_l.iter().all(|&s| s == 0.0));
    assert!(lim_r.iter().all(|&s| s == 0.0));

    let mut host = DawPluginHost::new(48_000, 256).unwrap();
    let dry: Vec<f32> = (0..4_800)
        .map(|i| 0.2 * (std::f64::consts::TAU * 220.0 * i as f64 / 48_000.0).sin() as f32)
        .collect();
    host.set_locked_vector_anchor_dry(&dry).unwrap();
    let long_ctrl_id = format!(" \n\t{}\x07 ", "a".repeat(90));
    let edit = DryRegionEdit {
        id: long_ctrl_id,
        kind: "range".to_owned(),
        start_s: 0.01,
        end_s: 0.05,
        min_hz: None,
        max_hz: None,
        note: String::new(),
        action: crate::region_edit::RegionFixAction::HealGlitch,
        strength: 0.4,
        crossfade_ms: 8.0,
        pass_step: 1,
        target_partial_index: None,
    };
    let (_, pin) = host.apply_vector_touchup_pin(&edit).unwrap();
    assert_eq!(pin.pin_id.len(), 64);
    assert!(pin.pin_id.chars().all(|c| !c.is_control()));
}
