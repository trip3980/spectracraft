// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! SoundCraft gap-closure and streaming `VXD1` Smart-WAV / RF64 unit tests (`10 / 10`).

use std::f32::consts::PI;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use super::*;

fn temp_test_dir(label: &str) -> PathBuf {
    let pid = std::process::id();
    let seq = ATOMIC_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("vx_recorder_test_{label}_{pid}_{seq}"));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn test_01_lock_free_spsc_ring_zero_drop_and_overrun_latch() {
    let (mut prod, mut cons) = create_spsc_capture_ring(512, 2).unwrap_or_else(|e| panic!("{e}"));
    let input: Vec<f32> = (0..600).map(|i| (i as f32) * 0.001 - 0.3).collect();
    let written = prod.push_interleaved_rt(&input);
    assert_eq!(written, 300);
    assert_eq!(cons.available_frames(), 300);
    assert_eq!(cons.overrun_frames(), 0);

    let mut recovered = vec![0.0_f32; 600];
    let popped = cons.pop_interleaved(&mut recovered);
    assert_eq!(popped, 300);
    assert_eq!(input, recovered);

    // Overflowing beyond 512 stereo frames records exact overrun count without blocking.
    let huge = vec![0.25_f32; 1400];
    let pushed_huge = prod.push_interleaved_rt(&huge);
    assert_eq!(pushed_huge, 512);
    assert_eq!(cons.overrun_frames(), 188);
    assert_eq!(cons.first_rt_warning_code(), RT_WARN_RING_OVERRUN);
}

#[test]
fn test_02_issue_42_input_monitor_decoupling_and_voicemeeter_loopback_guard() {
    let vm_in = AudioDeviceDescriptor {
        device_id: String::from("vm_vaio_out"),
        display_name: String::from("VoiceMeeter Output (VB-Audio VoiceMeeter VAIO)"),
        direction: AudioEndpointDirection::Input,
        channels: 2,
        sample_rate: 48_000,
        is_default: true,
    };
    let cable_out = AudioDeviceDescriptor {
        device_id: String::from("vb_cable_in"),
        display_name: String::from("CABLE Input (VB-Audio Virtual Cable)"),
        direction: AudioEndpointDirection::Output,
        channels: 2,
        sample_rate: 48_000,
        is_default: true,
    };
    let hazard = detect_virtual_loopback_hazard(&vm_in, &cable_out);
    assert!(hazard.is_some());

    let mut track = TrackRuntimeRecordState::new(1, "System Capture", 2);
    track.record_arm = true;
    track.input_monitor = false;

    // Armed track with `auto_input_monitoring == false` never monitors (`#42` fix).
    assert!(!should_monitor_track(&track, false, false));
    // Even with `auto_input_monitoring == true`, virtual loopback hazard blocks runaway feedback.
    assert!(!should_monitor_track(&track, true, true));
    // Physical hardware mic + speakers with `auto_input_monitoring == true` monitors normally.
    assert!(should_monitor_track(&track, true, false));
    // Explicit user `I` (`input_monitor = true`) always honors explicit request.
    track.input_monitor = true;
    assert!(should_monitor_track(&track, false, true));

    // Issue `#781`: reopening or recovering a session clears both runtime flags.
    track.reset_ephemeral_on_session_open();
    assert!(!track.record_arm);
    assert!(!track.input_monitor);
}

#[test]
fn test_03_issue_42_dual_clock_drift_monitor_cushion_smoothness() {
    let mut cushion = ClockDriftMonitorCushion::new(2, 256);
    let mut phase = 0.0_f32;
    let omega = 2.0 * PI * 440.0 / 48_000.0;

    // Prime 300 stereo frames (+100 ppm faster input crystal simulation).
    let mut block = Vec::with_capacity(600);
    for _ in 0..300 {
        let s = 0.5 * phase.sin();
        block.push(s);
        block.push(-s);
        phase += omega;
    }
    cushion.push_input_interleaved(&block);

    let mut prev_l = 0.0_f32;
    let mut max_step = 0.0_f32;
    for step in 0..40 {
        // Push 65 input frames per 64 output frames (~1.5% severe clock mismatch stress test)
        block.clear();
        for _ in 0..65 {
            let s = 0.5 * phase.sin();
            block.push(s);
            block.push(-s);
            phase += omega;
        }
        cushion.push_input_interleaved(&block);

        let mut out = vec![0.0_f32; 128];
        cushion.pull_monitor_interleaved(&mut out);
        for f in 0..64 {
            let cur_l = out[f * 2];
            if step > 0 || f > 0 {
                let diff = (cur_l - prev_l).abs();
                if diff > max_step {
                    max_step = diff;
                }
            }
            prev_l = cur_l;
        }
    }
    // Continuous 440 Hz wave step is ~0.029; zero discontinuity spikes occur under clock drift.
    assert!(
        max_step < 0.08,
        "unexpected monitor discontinuity step {max_step}"
    );
    assert!(cushion.current_resample_ratio() > 1.0);
}

#[test]
fn test_04_issues_1820_and_1265_record_ready_and_non_stopping_punch_out() {
    let mut transport = TransportRecordController::new();
    transport.set_selection_and_preroll(48_000, 0, None);

    // Unarmed Record button shows helpful hint without entering Record Ready (`#329` / `#1820`).
    let unarmed = transport.dispatch_command(CMD_TRANSPORT_RECORD_READY, false);
    assert!(matches!(
        unarmed,
        TransportTransitionEffect::NoOpWithHint(_)
    ));
    assert!(!transport.snapshot().record_ready);

    // Armed Record button from stop enters flashing `RecordReady` WITHOUT advancing playhead (`#1820`).
    let ready_fx = transport.dispatch_command(CMD_TRANSPORT_RECORD_READY, true);
    assert_eq!(
        ready_fx,
        TransportTransitionEffect::PrimeInputStreamRecordReady
    );
    let snap1 = transport.snapshot();
    assert!(snap1.record_ready);
    assert!(!snap1.is_playing);
    assert!(!snap1.is_recording);
    assert_eq!(snap1.playhead_frame, 48_000);

    // Spacebar (`transport.toggle`) starts the recording pass from `RecordReady`!
    let start_fx = transport.dispatch_command(CMD_TRANSPORT_TOGGLE, true);
    assert_eq!(
        start_fx,
        TransportTransitionEffect::BeginRecordingPass {
            start_frame: 48_000,
            punch_range: None,
        }
    );
    assert!(transport.snapshot().is_recording);

    let _ = transport.advance_audio_clock(24_000);
    assert_eq!(transport.snapshot().playhead_frame, 72_000);

    // Pressing Record during an active recording pass punches out WITHOUT stopping playback (`#1265`)!
    let punch_out_fx = transport.dispatch_command(CMD_TRANSPORT_RECORD_READY, true);
    assert_eq!(
        punch_out_fx,
        TransportTransitionEffect::SealTakeAndKeepPlaying {
            captured_range: SampleRange {
                start: 48_000,
                end: 72_000,
            },
        }
    );
    let snap_after = transport.snapshot();
    assert!(snap_after.is_playing);
    assert!(!snap_after.is_recording);

    // `F12` / `Cmd+Space` (`transport.record`) from Stop still records immediately in one keystroke.
    let _ = transport.dispatch_command(CMD_TRANSPORT_STOP, true);
    let f12_fx = transport.dispatch_command(CMD_TRANSPORT_RECORD, true);
    assert!(matches!(
        f12_fx,
        TransportTransitionEffect::BeginRecordingPass { .. }
    ));
}

#[test]
fn test_05_vxd1_smart_wav_24bit_roundtrip_crc_and_partition_of_unity() {
    let dir = temp_test_dir("vxd1_24bit");
    let mut cfg = VxRecordSessionConfig::new(&dir, 7, "Lead Vocal / Mic 1", 1, 48_000, 2)
        .unwrap_or_else(|e| panic!("{e}"));
    cfg.bit_depth = RecordBitDepth::Pcm24Le;
    cfg.timeline_start_frame = 96_000;

    let atomic_fs = StdAtomicTakeFs::new();
    let mut session = VxStreamingTakeSession::new(cfg);

    // Synthesize 4,096 stereo frames of syllabic modulated center voice so Firewall B tags speech.
    let total_frames = 4_096_usize;
    let mut pcm = Vec::with_capacity(total_frames * 2);
    for n in 0..total_frames {
        let t = (n as f32) / 48_000.0;
        let syllable_env = if (n / 900) % 2 == 0 { 0.65 } else { 0.04 };
        let glottal = syllable_env
            * (0.65 * (2.0 * PI * 185.0 * t).sin()
                + 0.25 * (2.0 * PI * 370.0 * t).sin()
                + 0.10 * (2.0 * PI * 925.0 * t).sin());
        pcm.push(glottal);
        pcm.push(glottal);
    }

    session
        .write_interleaved_frames(&pcm, &atomic_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes = session.finish(&atomic_fs).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(takes.len(), 1);
    let take = &takes[0];
    assert_eq!(take.frame_count, 4_096);
    assert_eq!(
        take.timeline_range,
        SampleRange {
            start: 96_000,
            end: 100_096
        }
    );
    assert_eq!(
        take.vxd1.content_kind,
        VxRecordedContentKind::MonophonicHumanVoice
    );
    assert!(take.vxd1.content_kind.allow_vocal_stroke_rescue());
    assert_eq!(take.vxd1.hop_weights.len(), 16);
    assert_eq!(take.vxd1.peak_buckets_per_channel[0].len(), 16);

    let raw_file = fs::read(&take.file_path).unwrap_or_else(|e| panic!("{e}"));
    let decoded = decode_vxd1_smart_wav(&raw_file).unwrap_or_else(|e| panic!("{e}"));
    assert!(!decoded.is_rf64);
    assert_eq!(decoded.channels, 2);
    assert_eq!(decoded.sample_rate, 48_000);
    assert_eq!(decoded.interleaved_samples.len(), pcm.len());

    for w in &decoded.vxd1.hop_weights {
        assert_eq!(w.sum_u32(), u32::from(VXD1_UNITY_WEIGHT_U16));
    }
    let max_err = pcm
        .iter()
        .zip(decoded.interleaved_samples.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_err < 2.0e-6, "24-bit roundtrip error {max_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_06_issue_888_automatic_segment_rollover_and_rf64_ds64_roundtrip() {
    let dir = temp_test_dir("rollover_rf64");
    let mut cfg =
        VxRecordSessionConfig::new(&dir, 3, "CON", 4, 48_000, 2).unwrap_or_else(|e| panic!("{e}"));
    cfg.bit_depth = RecordBitDepth::Float32Le;
    cfg.max_frames_per_segment = 1_000;
    cfg.force_rf64_container = true;
    cfg.timeline_start_frame = 10_000;

    let atomic_fs = StdAtomicTakeFs::new();
    let mut session = VxStreamingTakeSession::new(cfg);

    // Stream 2,500 stereo frames across 1,000-frame rollover threshold -> 3 seamless segments (1000, 1000, 500).
    let input_frames = 2_500_usize;
    let mut stream = Vec::with_capacity(input_frames * 2);
    for f in 0..input_frames {
        let l = ((f as f32) * 0.013).sin() * 0.5;
        let r = ((f as f32) * 0.017).cos() * 0.5;
        stream.push(l);
        stream.push(r);
    }

    session
        .write_interleaved_frames(&stream, &atomic_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes = session.finish(&atomic_fs).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(takes.len(), 3);
    // Windows reserved stem `"CON"` sanitized to `"AudioTrack_Take_004..."`!
    assert!(takes[0].clip_name.starts_with("AudioTrack_Take_004"));
    assert_eq!(
        takes[0].timeline_range,
        SampleRange {
            start: 10_000,
            end: 11_000
        }
    );
    assert_eq!(
        takes[1].timeline_range,
        SampleRange {
            start: 11_000,
            end: 12_000
        }
    );
    assert_eq!(
        takes[2].timeline_range,
        SampleRange {
            start: 12_000,
            end: 12_500
        }
    );

    // Reassemble all 3 RF64 segments and verify zero dropped or altered float32 samples!
    let mut stitched = Vec::new();
    for seg in &takes {
        assert!(seg.is_rf64);
        let bytes = fs::read(&seg.file_path).unwrap_or_else(|e| panic!("{e}"));
        let dec = decode_vxd1_smart_wav(&bytes).unwrap_or_else(|e| panic!("{e}"));
        assert!(dec.is_rf64);
        stitched.extend_from_slice(&dec.interleaved_samples);
    }
    assert_eq!(stitched, stream);
    let _ = fs::remove_dir_all(&dir);
}

struct FailingRenameFs {
    staged_capture: PathBuf,
}

impl AtomicTakeFs for FailingRenameFs {
    fn atomic_write_take(
        &self,
        destination: &Path,
        writer_fn: &mut dyn FnMut(&mut File) -> io::Result<()>,
    ) -> Result<(), VxRecordError> {
        let mut f =
            File::create(&self.staged_capture).map_err(|e| VxRecordError::TakeCommitFailed {
                target_path: destination.to_path_buf(),
                kept_staging_path: None,
                reason: e.to_string(),
            })?;
        writer_fn(&mut f).map_err(|e| VxRecordError::TakeCommitFailed {
            target_path: destination.to_path_buf(),
            kept_staging_path: None,
            reason: e.to_string(),
        })?;
        let _ = f.sync_all();
        Err(VxRecordError::TakeCommitFailed {
            target_path: destination.to_path_buf(),
            kept_staging_path: Some(self.staged_capture.clone()),
            reason: String::from("simulated rename fault"),
        })
    }

    fn sweep_orphan_staging_files(&self, _folder: &Path, _min_age: Duration) -> usize {
        0
    }
}

#[test]
fn test_07_issue_913_fault_injected_take_writer_reports_kept_staging_path() {
    let dir = temp_test_dir("fault_913");
    let staged = dir.join(".Lead_Take_001.wav.99-1.craft_tmp");
    let fault_fs = FailingRenameFs {
        staged_capture: staged.clone(),
    };
    let cfg =
        VxRecordSessionConfig::new(&dir, 1, "Lead", 1, 48_000, 1).unwrap_or_else(|e| panic!("{e}"));
    let mut session = VxStreamingTakeSession::new(cfg);
    let audio = vec![0.1_f32; 512];
    session
        .write_interleaved_frames(&audio, &fault_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let err = session.finish(&fault_fs).unwrap_err();
    match err {
        VxRecordError::TakeCommitFailed {
            kept_staging_path, ..
        } => {
            assert_eq!(kept_staging_path, Some(staged.clone()));
            assert!(staged.exists());
        }
        other => panic!("expected TakeCommitFailed, got {other}"),
    }

    let std_fs = StdAtomicTakeFs::new();
    let swept = std_fs.sweep_orphan_staging_files(&dir, Duration::ZERO);
    assert_eq!(swept, 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_08_stage0_scale_free_hermite_declip_and_polyphonic_firewall_b() {
    let dir = temp_test_dir("hermite_poly");
    let mut cfg = VxRecordSessionConfig::new(&dir, 9, "Stereo Synth Pad", 1, 48_000, 2)
        .unwrap_or_else(|e| panic!("{e}"));
    cfg.bit_depth = RecordBitDepth::Float32Le;
    cfg.conditioning_mode = VxInputConditioningMode::Stage0UniversalHermiteDeclip;

    // Hard-clipped (`±0.95`) stereo wide chord (`L` and `R` decorrelated -> `PolyphonicInstrumentsOrMusic`).
    let frames = 2_048_usize;
    let mut clipped_stereo = Vec::with_capacity(frames * 2);
    for n in 0..frames {
        let t = (n as f32) / 48_000.0;
        let raw_l = (1.30 * (2.0 * PI * 220.0 * t).sin() + 0.35 * (2.0 * PI * 330.0 * t).sin())
            .clamp(-0.95, 0.95);
        let raw_r = (1.30 * (2.0 * PI * 277.18 * t).cos() + 0.35 * (2.0 * PI * 440.0 * t).sin())
            .clamp(-0.95, 0.95);
        clipped_stereo.push(raw_l);
        clipped_stereo.push(raw_r);
    }

    let std_fs = StdAtomicTakeFs::new();
    let mut session = VxStreamingTakeSession::new(cfg);
    session
        .write_interleaved_frames(&clipped_stereo, &std_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes = session.finish(&std_fs).unwrap_or_else(|e| panic!("{e}"));
    let take = &takes[0];

    assert!(take.vxd1.clipped_plateau_count > 4);
    assert!(take.vxd1.declip_applied_stage0);
    // Firewall B: wide sustained stereo chord locks out single-throat vocal rescue!
    assert_eq!(
        take.vxd1.content_kind,
        VxRecordedContentKind::PolyphonicInstrumentsOrMusic
    );
    assert!(!take.vxd1.content_kind.allow_vocal_stroke_rescue());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_09_corrupted_vxd1_crc_is_rejected_by_decoder() {
    let dir = temp_test_dir("crc_tamper");
    let cfg = VxRecordSessionConfig::new(&dir, 2, "Guitar", 1, 48_000, 1)
        .unwrap_or_else(|e| panic!("{e}"));
    let std_fs = StdAtomicTakeFs::new();
    let mut session = VxStreamingTakeSession::new(cfg);
    session
        .write_interleaved_frames(&vec![0.2_f32; 512], &std_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes = session.finish(&std_fs).unwrap_or_else(|e| panic!("{e}"));
    let mut bytes = fs::read(&takes[0].file_path).unwrap_or_else(|e| panic!("{e}"));

    // Flip one bit inside the trailing VXD1 payload before the 4-byte CRC32.
    let flip_idx = bytes.len() - 8;
    bytes[flip_idx] ^= 0x01;
    let res = decode_vxd1_smart_wav(&bytes);
    assert!(matches!(res, Err(VxRecordError::Vxd1CrcMismatch { .. })));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_10_craft_history_40_entry_bounded_undo_redo_stack() {
    let mut hist = VxRecordHistoryStack::new();
    for idx in 0..45_u32 {
        hist.push_completed_pass(RecordPassUndoEntry {
            pass_label: format!("Record Pass {idx}"),
            committed_takes: Vec::new(),
        });
    }
    assert_eq!(hist.undo_len(), CRAFT_HISTORY_MAX_ENTRIES);
    let last = hist.undo().unwrap_or_else(|| panic!("missing undo entry"));
    assert_eq!(last.pass_label, "Record Pass 44");
    let redone = hist.redo().unwrap_or_else(|| panic!("missing redo entry"));
    assert_eq!(redone.pass_label, "Record Pass 44");
}

#[test]
fn test_11_cushion_hermite_session_wav_and_punch_latch_guards() {
    // 1. ClockDriftMonitorCushion stays finite on 2.0e38 and NaN/Inf inputs
    let mut cushion = ClockDriftMonitorCushion::new(1, 128);
    cushion.push_input_interleaved(&[2.0e38_f32; 160]);
    cushion.push_input_interleaved(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30]);
    let mut mon_out = [0.0_f32; 64];
    cushion.pull_monitor_interleaved(&mut mon_out);
    assert!(mon_out.iter().all(|v| v.is_finite()));

    // 2. ScaleFreeHermiteChannelProbe stays finite on extreme rail sequences and VXD1 rejects NaN gain
    let mut probe = ScaleFreeHermiteChannelProbe::new();
    let mut seq = Vec::with_capacity(165);
    seq.push(0.0_f32);
    seq.push(0.5e38_f32);
    seq.extend(std::iter::repeat_n(2.0e38_f32, 29));
    seq.push(3.4e38_f32);
    seq.push(0.0_f32);
    seq.push(f32::NAN);
    seq.extend(std::iter::repeat_n(0.0_f32, 130));
    for s in seq {
        let y = probe.tick(s, true);
        assert!(y.is_finite());
    }
    assert!(probe.peak_abs_seen().is_finite());

    let mut bad_vxd1 = Vxd1ChunkPayload {
        format_version: VXD1_FORMAT_VERSION,
        channels: 1,
        sample_rate: 48_000,
        total_frames: 256,
        hop_frames: 256,
        content_kind: VxRecordedContentKind::PolyphonicInstrumentsOrMusic,
        declip_applied_stage0: false,
        clipped_plateau_count: 0,
        recommended_headroom_gain: f32::NAN,
        hop_weights: Vec::new(),
        peak_buckets_per_channel: vec![Vec::new()],
        crc32: 0,
    };
    let bad_vxd1_bytes = bad_vxd1.serialize_chunk_body();
    assert!(matches!(
        Vxd1ChunkPayload::deserialize_chunk_body(&bad_vxd1_bytes),
        Err(VxRecordError::MalformedWavContainer(_))
    ));
    bad_vxd1.recommended_headroom_gain = 1.0;
    assert!(Vxd1ChunkPayload::deserialize_chunk_body(&bad_vxd1.serialize_chunk_body()).is_ok());

    // 3. VxStreamingTakeSession rejects channels == 0 without division-by-zero panic,
    // and decode_vxd1_smart_wav rejects non-finite Float32 samples.
    let dir = temp_test_dir("session_guards");
    let valid_cfg = VxRecordSessionConfig::new(&dir, 1, "Guard", 1, 48_000, 1)
        .unwrap_or_else(|e| panic!("{e}"));
    let mut zero_ch_cfg = valid_cfg.clone();
    zero_ch_cfg.channels = 0;
    let std_fs = StdAtomicTakeFs::new();
    let mut bad_session = VxStreamingTakeSession::new(zero_ch_cfg);
    assert_eq!(
        bad_session.write_interleaved_frames(&[0.1_f32], &std_fs),
        Err(VxRecordError::InvalidChannelCount(0))
    );

    let mut float_cfg = valid_cfg;
    float_cfg.bit_depth = RecordBitDepth::Float32Le;
    let mut ok_session = VxStreamingTakeSession::new(float_cfg);
    ok_session
        .write_interleaved_frames(&[0.25_f32; 64], &std_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let committed = ok_session.finish(&std_fs).unwrap_or_else(|e| panic!("{e}"));
    let mut wav_bytes = fs::read(&committed[0].file_path).unwrap_or_else(|e| panic!("{e}"));
    // Corrupt first Float32 sample inside the `data` chunk (offset 44..48) to f32::NAN
    wav_bytes[44..48].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
    assert!(matches!(
        decode_vxd1_smart_wav(&wav_bytes),
        Err(VxRecordError::MalformedWavContainer(_))
    ));
    let _ = fs::remove_dir_all(&dir);

    // 4. TransportRecordController only enters scheduled punch-in on armed CMD_TRANSPORT_RECORD
    let mut t = TransportRecordController::new();
    t.set_selection_and_preroll(500, 0, SampleRange::new(1000, 2000));
    let play_eff = t.dispatch_command(CMD_TRANSPORT_PLAY, false);
    assert_eq!(
        play_eff,
        TransportTransitionEffect::BeginPlaybackOnly { start_frame: 500 }
    );
    assert_eq!(t.advance_audio_clock(600), None);
    assert!(!t.snapshot().is_recording);

    t.dispatch_command(CMD_TRANSPORT_STOP, false);
    t.set_selection_and_preroll(500, 0, SampleRange::new(1000, 2000));
    let rec_eff = t.dispatch_command(CMD_TRANSPORT_RECORD, true);
    assert_eq!(
        rec_eff,
        TransportTransitionEffect::BeginPlaybackOnly { start_frame: 500 }
    );
    assert!(matches!(
        t.advance_audio_clock(600),
        Some(TransportTransitionEffect::BeginRecordingPass {
            start_frame: 1000,
            ..
        })
    ));
    assert!(t.snapshot().is_recording);
}

#[test]
fn test_12_stage0_hermite_zero_shift_rollover_short_take_and_pcm24_headroom() {
    let std_fs = StdAtomicTakeFs::new();

    // 1. Unclipped multi-segment rollover under Stage0UniversalHermiteDeclip must be 100%
    //    sample-aligned and bit-identical in Float32Le (zero leading zeros, zero dropped tail,
    //    zero rollover silence gap across segment boundaries).
    let dir_rollover = temp_test_dir("hermite_rollover_align");
    let mut cfg_roll = VxRecordSessionConfig::new(&dir_rollover, 11, "Stage0 Roll", 1, 48_000, 2)
        .unwrap_or_else(|e| panic!("{e}"));
    cfg_roll.bit_depth = RecordBitDepth::Float32Le;
    cfg_roll.conditioning_mode = VxInputConditioningMode::Stage0UniversalHermiteDeclip;
    cfg_roll.max_frames_per_segment = 400;

    let frames_total = 1_050_usize;
    let mut clean_stereo = Vec::with_capacity(frames_total * 2);
    for f in 0..frames_total {
        let t = (f as f32) / 48_000.0;
        let l = 0.72 * (2.0 * PI * 330.0 * t + 0.35).cos();
        let r = 0.68 * (2.0 * PI * 440.0 * t + 0.20).sin();
        clean_stereo.push(l);
        clean_stereo.push(r);
    }

    let mut sess_roll = VxStreamingTakeSession::new(cfg_roll);
    sess_roll
        .write_interleaved_frames(&clean_stereo, &std_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes_roll = sess_roll.finish(&std_fs).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(takes_roll.len(), 3);
    assert_eq!(takes_roll[0].frame_count, 400);
    assert_eq!(takes_roll[1].frame_count, 400);
    assert_eq!(takes_roll[2].frame_count, 250);

    let mut stitched = Vec::with_capacity(clean_stereo.len());
    for seg in &takes_roll {
        assert_eq!(seg.vxd1.clipped_plateau_count, 0);
        let bytes = fs::read(&seg.file_path).unwrap_or_else(|e| panic!("{e}"));
        let dec = decode_vxd1_smart_wav(&bytes).unwrap_or_else(|e| panic!("{e}"));
        stitched.extend_from_slice(&dec.interleaved_samples);
    }
    assert_eq!(stitched.len(), clean_stereo.len());
    assert_eq!(stitched, clean_stereo);
    let _ = fs::remove_dir_all(&dir_rollover);

    // 2. Short take (< 128 frames) under Stage0UniversalHermiteDeclip preserves exact frame count
    //    and sample values without startup zero padding.
    let dir_short = temp_test_dir("hermite_short_take");
    let mut cfg_short = VxRecordSessionConfig::new(&dir_short, 12, "Short Cue", 1, 48_000, 1)
        .unwrap_or_else(|e| panic!("{e}"));
    cfg_short.bit_depth = RecordBitDepth::Float32Le;
    cfg_short.conditioning_mode = VxInputConditioningMode::Stage0UniversalHermiteDeclip;

    let short_mono: Vec<f32> = (0..64)
        .map(|i| 0.55 * (2.0 * PI * 500.0 * (i as f32) / 48_000.0 + 0.4).sin())
        .collect();
    let mut sess_short = VxStreamingTakeSession::new(cfg_short);
    sess_short
        .write_interleaved_frames(&short_mono, &std_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes_short = sess_short.finish(&std_fs).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(takes_short.len(), 1);
    assert_eq!(takes_short[0].frame_count, 64);
    let dec_short = decode_vxd1_smart_wav(
        &fs::read(&takes_short[0].file_path).unwrap_or_else(|e| panic!("{e}")),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(dec_short.interleaved_samples, short_mono);
    let _ = fs::remove_dir_all(&dir_short);

    // 3. Hard-clipped (+/-1.0) take recorded in default Pcm24Le under Stage0UniversalHermiteDeclip
    //    headroom-trims restored crests > 1.0 instead of flat-chopping the restored arch back to 1.0.
    let dir_pcm24 = temp_test_dir("hermite_pcm24_headroom");
    let mut cfg_pcm24 = VxRecordSessionConfig::new(&dir_pcm24, 13, "Hot Preamp", 1, 48_000, 1)
        .unwrap_or_else(|e| panic!("{e}"));
    cfg_pcm24.bit_depth = RecordBitDepth::Pcm24Le;
    cfg_pcm24.conditioning_mode = VxInputConditioningMode::Stage0UniversalHermiteDeclip;

    let clipped_mono: Vec<f32> = (0..1_024)
        .map(|n| {
            let t = (n as f32) / 48_000.0;
            (1.38 * (2.0 * PI * 440.0 * t).sin()).clamp(-1.0, 1.0)
        })
        .collect();
    let input_rail_hits = clipped_mono.iter().filter(|&&s| s.abs() >= 0.999).count();
    assert!(input_rail_hits > 60);

    let mut sess_pcm24 = VxStreamingTakeSession::new(cfg_pcm24);
    sess_pcm24
        .write_interleaved_frames(&clipped_mono, &std_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes_pcm24 = sess_pcm24.finish(&std_fs).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(takes_pcm24.len(), 1);
    assert!(takes_pcm24[0].vxd1.clipped_plateau_count > 6);
    assert!(takes_pcm24[0].vxd1.recommended_headroom_gain < 0.985);

    let dec_pcm24 = decode_vxd1_smart_wav(
        &fs::read(&takes_pcm24[0].file_path).unwrap_or_else(|e| panic!("{e}")),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(dec_pcm24.interleaved_samples.len(), clipped_mono.len());
    let output_rail_hits = dec_pcm24
        .interleaved_samples
        .iter()
        .filter(|&&s| s.abs() >= 0.995)
        .count();
    assert_eq!(
        output_rail_hits, 0,
        "headroom-trimmed Pcm24Le must not re-clip restored Hermite crests at +/-1.0"
    );
    let max_out = dec_pcm24
        .interleaved_samples
        .iter()
        .map(|s| s.abs())
        .fold(0.0_f32, f32::max);
    assert!(
        (max_out - 0.985).abs() < 0.015,
        "expected trimmed peak near 0.985, got {max_out}"
    );
    let _ = fs::remove_dir_all(&dir_pcm24);
}

#[test]
fn clock_drift_cushion_preserves_frame0_dc_and_never_extrapolates_past_underrun_or_ring_wrap() {
    assert!(SampleRange::new(10, 10).unwrap().is_empty());
    assert!(!SampleRange::new(10, 11).unwrap().is_empty());

    let mut cushion = ClockDriftMonitorCushion::new(1, 128);
    cushion.push_input_interleaved(&vec![0.75_f32; 128]);
    cushion.frac_pos = 0.5;
    let mut first_out = [0.0_f32; 1];
    cushion.pull_monitor_interleaved(&mut first_out);
    assert!(
        (first_out[0] - 0.75).abs() < 1.0e-5,
        "frame-0 DC pull must equal 0.75 without unwritten lookbehind overshoot, got {}",
        first_out[0]
    );

    cushion.push_input_interleaved(&vec![0.75_f32; 600]);
    assert_eq!(cushion.available_frames(), cushion.capacity_frames - 4);

    let mut drain_buf = vec![0.0_f32; 503];
    cushion.pull_monitor_interleaved(&mut drain_buf);
    cushion.available_frames = 6;
    cushion.integral_err = 0.0035;
    cushion.primed = true;
    cushion.frac_pos = 0.999;
    let mut edge_out = [0.0_f32; 4];
    cushion.pull_monitor_interleaved(&mut edge_out);
    assert!(
        cushion.frac_pos >= 0.0 && cushion.frac_pos < 1.0,
        "fractional phase must remain strictly inside [0.0, 1.0) after underrun, got {}",
        cushion.frac_pos
    );
    assert!(!cushion.primed);
}
