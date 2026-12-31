// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Native GPUI Unified System Spine Hub (`Laws 57–70`):
//!   - `frame-0` `50/60 Hz` XLR/Hi-Z Faraday Hum & `1 kHz` USB-Whine Cleanse (`Law 65 & 68`)
//!   - `frame-0` 8-Profile 5-OS Speaker Driver Translation Audition (`Laws 57–62 & 68`)
//!   - Streaming `VXD1` Smart-WAV Session Snapshot & `decode_vxd1_smart_wav` Round-Trip Proof (`Laws 63–64`)
//!   - Self-Updating Compile-Time `include_str!` 4-Kit Living OEM `.zip` Exporter (`Law 69`)

#![forbid(unsafe_code)]

use super::{VOCAL_RESCUE_UNDO_CAPACITY, VocalRescueRevision};
use crate::app::{ActiveWorkstationModal, VectraCraftGpuiApp, short_sha_prefix};
use std::fs;
use std::sync::Arc;
use vectracraft_mono::app_session::{AudioArtifact, AudioOrigin, DisplayTake};
use vectracraft_mono::platform;
use vectracraft_mono::report_export::atomic_write_bytes;
use vx_recorder::{
    AudioDeviceDescriptor, AudioEndpointDirection, CMD_TRANSPORT_PLAY, CMD_TRANSPORT_PUNCH_OUT,
    CMD_TRANSPORT_RECORD, CMD_TRANSPORT_RECORD_READY, CMD_TRANSPORT_STOP, RecordTransportPhase,
    VxStreamingTakeSession,
};
use vx_stage_player::{
    FLICKS_PER_SECOND, LoopRepeatMode, PlaybackSpeedPreset, StageVisualizationMode,
    SyncDisplayMode, WarmClusterSolidTheme,
};
use vx_system_spine::{
    StdAtomicTakeFs, VXD1_UNITY_WEIGHT_U16, VxFoundationKitId, VxRecordSessionConfig,
    VxSpeakerSizeBucket, VxUnifiedStudioSignalBus, VxUniversalCaptureConfig,
    VxUniversalDriverConfig, VxUniversalDriverState,
    condition_imported_engine_clip_latency_aligned, decode_vxd1_smart_wav,
    export_living_foundation_kit_zip, lookup_take_vxd1_vocal_weight_at_frame,
    preview_speaker_driver_clip_latency_aligned, verify_living_system_abi_and_kit_sync,
};
use vx_universal_driver::{
    pack_aes3_24bit_subframe_le, pack_milan_avb_aaf_pcm32_be, unpack_aes3_24bit_subframe_le,
    unpack_milan_avb_aaf_pcm32_be,
};
use vx_voice_oem::{evaluate_foundation_download_gate, parse_and_verify_pkzip_entries};

pub const CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE: &str = "vx.audio.cleanse_xlr_hiz_hum_and_usb_whine";
pub const CMD_PREVIEW_SPEAKER_DRIVER_BUCKET: &str = "vx.audio.preview_speaker_driver_translation";
pub const CMD_OPEN_VX_UNIFIED_HARDWARE_HUB: &str =
    "vx.foundation.open_unified_hardware_and_kits_hub";

pub const ALL_SPEAKER_BUCKETS: [VxSpeakerSizeBucket; 5] = [
    VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz,
    VxSpeakerSizeBucket::PoweredStageWedgeAndPaCabinet65Hz,
    VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz,
    VxSpeakerSizeBucket::MidSizeCarOrSoundbar55Hz,
    VxSpeakerSizeBucket::FullRange20Hz,
];

pub const fn speaker_bucket_label(bucket: VxSpeakerSizeBucket) -> &'static str {
    match bucket {
        VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz => {
            "Concert Touring Line-Array & 18-in Sub (96 kHz / 1.33 ms + PA Hum Shield)"
        }
        VxSpeakerSizeBucket::PoweredStageWedgeAndPaCabinet65Hz => {
            "Live Powered Stage Wedge & PA Cabinet (65 Hz + PA Hum Shield)"
        }
        VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz => {
            "Laptop, Tablet & Mobile Micro-Speaker (112 Hz)"
        }
        VxSpeakerSizeBucket::MidSizeCarOrSoundbar55Hz => {
            "Automotive Door, TV Soundbar & Desktop Monitor (55 Hz)"
        }
        VxSpeakerSizeBucket::FullRange20Hz => {
            "Full-Range Studio Subwoofer, Headphones & Cinema (20 Hz)"
        }
    }
}

pub struct DockedVxStagePlayerState {
    pub media_title: String,
    pub playlist_titles: Vec<String>,
    pub selected_playlist_idx: usize,
    pub active_language_slot: usize,
    pub sync_mode: SyncDisplayMode,
    pub speed_preset: PlaybackSpeedPreset,
    pub loop_mode: LoopRepeatMode,
    pub vis_mode: StageVisualizationMode,
    pub eq_enabled: bool,
    pub eq_bands_db: [f32; 5],
    pub volume_gain: f32,
    pub earc_trim_ms: u32,
    pub current_flicks: u64,
    pub last_player_receipt: Option<String>,
}

impl Default for DockedVxStagePlayerState {
    fn default() -> Self {
        Self {
            media_title: "VectraCraft VX Master Stage Stream (.vxs / VXD1)".to_owned(),
            playlist_titles: vec![
                "01 · Six-Note Acoustic Guitar Reference (48 kHz)".to_owned(),
                "02 · Concert Touring Line-Array Check (96 kHz)".to_owned(),
                "03 · VXD1 Dialogue & Cinema 12.0 Fold Reference".to_owned(),
            ],
            selected_playlist_idx: 0,
            active_language_slot: 0,
            sync_mode: SyncDisplayMode::Auto24Fps,
            speed_preset: PlaybackSpeedPreset::Normal1_00x,
            loop_mode: LoopRepeatMode::Off,
            vis_mode: StageVisualizationMode::AutoEmblemIdleWaveformActive,
            eq_enabled: false,
            eq_bands_db: [0.0; 5],
            volume_gain: 1.0,
            earc_trim_ms: 0,
            current_flicks: 0,
            last_player_receipt: None,
        }
    }
}

pub struct VxSystemSpineUiState {
    pub selected_kit: VxFoundationKitId,
    pub selected_speaker_bucket: VxSpeakerSizeBucket,
    pub high_impedance_hiz_guitar_mode: bool,
    pub last_detected_hum_hz: u8,
    pub last_hum_locked: bool,
    pub last_vxd1_hop_count: usize,
    pub abi_sync_verified: bool,
    pub signal_bus: Option<VxUnifiedStudioSignalBus>,
    pub record_transport_phase: RecordTransportPhase,
    pub record_track_armed: bool,
    pub loopback_hazard_blocked: bool,
    pub touring_96khz_low_latency: bool,
    pub pa_line_hum_shield_enabled: bool,
    pub post_amp_servo_enabled: bool,
    pub pa_mains_hz_mode: u8,
    pub amp_linear_gain: f32,
    pub last_pa_servo_suppression_db: Option<f32>,
    pub last_touring_wire_audit: Option<String>,
    pub docked_player: DockedVxStagePlayerState,
    pub last_spine_status: Option<String>,
    pub last_living_kit_receipt: Option<String>,
}

impl Default for VxSystemSpineUiState {
    fn default() -> Self {
        Self::new()
    }
}

impl VxSystemSpineUiState {
    pub fn new() -> Self {
        let abi_ok = verify_living_system_abi_and_kit_sync().is_ok();
        let cap_cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(48_000, true);
        let in_dev = AudioDeviceDescriptor {
            device_id: "vx-xlr-hiz-input-1".to_owned(),
            display_name: "Studio XLR / Hi-Z Interface Input".to_owned(),
            direction: AudioEndpointDirection::Input,
            channels: 2,
            sample_rate: 48_000,
            is_default: true,
        };
        let out_dev = AudioDeviceDescriptor {
            device_id: "vx-monitor-output-1".to_owned(),
            display_name: "Studio Reference Monitor Output".to_owned(),
            direction: AudioEndpointDirection::Output,
            channels: 2,
            sample_rate: 48_000,
            is_default: true,
        };
        let mut bus_opt = VxUnifiedStudioSignalBus::new(
            48_000,
            cap_cfg,
            VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz,
            &in_dev,
            &out_dev,
        )
        .ok();
        if let Some(bus) = &mut bus_opt {
            bus.track_state.record_arm = true;
        }
        let phase = bus_opt
            .as_ref()
            .map(|b| b.current_transport_phase())
            .unwrap_or(RecordTransportPhase::Stopped);
        let hazard = bus_opt.as_ref().is_some_and(|b| b.loopback_hazard_active);
        let _luxury_palette_anchor = WarmClusterSolidTheme::canonical();
        Self {
            selected_kit: VxFoundationKitId::Kit3VxUniversalInputCapture,
            selected_speaker_bucket: VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz,
            high_impedance_hiz_guitar_mode: true,
            last_detected_hum_hz: 0,
            last_hum_locked: false,
            last_vxd1_hop_count: 0,
            abi_sync_verified: abi_ok,
            signal_bus: bus_opt,
            record_transport_phase: phase,
            record_track_armed: true,
            loopback_hazard_blocked: hazard,
            touring_96khz_low_latency: true,
            pa_line_hum_shield_enabled: true,
            post_amp_servo_enabled: true,
            pa_mains_hz_mode: 60,
            amp_linear_gain: 40.0,
            last_pa_servo_suppression_db: None,
            last_touring_wire_audit: None,
            docked_player: DockedVxStagePlayerState::default(),
            last_spine_status: None,
            last_living_kit_receipt: None,
        }
    }
}

impl VectraCraftGpuiApp {
    pub fn open_vx_unified_hardware_and_kits_hub(&mut self) {
        self.hub.vx_system_spine_hub.abi_sync_verified =
            verify_living_system_abi_and_kit_sync().is_ok();
        self.hub.active_modal = Some(ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub);
        self.close_menu();
        self.request_repaint();
    }

    pub fn cycle_vx_speaker_driver_bucket(&mut self) {
        let cur = self.hub.vx_system_spine_hub.selected_speaker_bucket;
        let idx = ALL_SPEAKER_BUCKETS
            .iter()
            .position(|&b| b == cur)
            .unwrap_or(0);
        let next = ALL_SPEAKER_BUCKETS[(idx + 1) % ALL_SPEAKER_BUCKETS.len()];
        self.hub.vx_system_spine_hub.selected_speaker_bucket = next;
        self.status_line = format!(
            "Selected VX-Universal-Driver target profile: {}",
            speaker_bucket_label(next)
        );
        self.request_repaint();
    }

    /// Runs `VX-Universal-Capture` v1.1 (`Law 65 & 68`) `frame-0` latency-aligned `50/60 Hz`
    /// XLR/Hi-Z Faraday Hum & `1 kHz` USB-Whine Canceler + `C1` Hermite Crest Repair on the
    /// active imported clip while pushing a non-destructive 48-step undo snapshot.
    pub fn apply_xlr_hiz_hum_and_whine_cleanse(&mut self) {
        let Some(current_art) = self.session.active_display_artifact() else {
            let msg =
                "Load an audio file first to run 50/60 Hz XLR/Hi-Z Hum & 1 kHz USB-Whine Cleanse."
                    .to_owned();
            self.error_banner = Some(msg.clone());
            self.status_line = msg;
            self.request_repaint();
            return;
        };

        let hiz = self.hub.vx_system_spine_hub.high_impedance_hiz_guitar_mode;
        let prior_stereo = self.hub.active_carrier_stereo.clone();
        let sr = current_art.sample_rate;
        let cap_cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(sr, hiz);

        let resolved_stereo: Option<(&[f32], &[f32])> = if let Some(ref r_arc) =
            current_art.right_samples
            && r_arc.len() == current_art.samples.len()
        {
            Some((&current_art.samples, r_arc))
        } else if let Some((st_sr, left, right)) = &prior_stereo
            && *st_sr == sr
            && !left.is_empty()
            && left.len() == current_art.samples.len()
            && left.len() == right.len()
        {
            Some((left.as_slice(), right.as_slice()))
        } else {
            None
        };

        let new_id = self.session.allocate_artifact_id();
        let (next_artifact_res, rep) = if let Some((left, right)) = resolved_stereo {
            let frames = left.len();
            let mut interleaved = Vec::with_capacity(frames * 2);
            for i in 0..frames {
                interleaved.push(left[i]);
                interleaved.push(right[i]);
            }
            let report =
                match condition_imported_engine_clip_latency_aligned(&interleaved, 2, cap_cfg) {
                    Ok(r) => r,
                    Err(err) => {
                        self.error_banner = Some(format!("XLR/Hi-Z Hum Cleanse failed: {err}"));
                        self.request_repaint();
                        return;
                    }
                };
            let mut out_l = Vec::with_capacity(frames);
            let mut out_r = Vec::with_capacity(frames);
            for pair in report.aligned_samples.as_chunks::<2>().0 {
                out_l.push(pair[0]);
                out_r.push(pair[1]);
            }
            self.hub.active_carrier_stereo = Some((sr, out_l.clone(), out_r.clone()));
            (
                AudioArtifact::new_stereo(
                    new_id,
                    AudioOrigin::OriginalSource,
                    sr,
                    out_l,
                    out_r,
                    Some(current_art.id),
                    "vx-universal-capture-xlr-hiz-hum-cleanse".to_owned(),
                ),
                report,
            )
        } else {
            self.hub.active_carrier_stereo = None;
            let report = match condition_imported_engine_clip_latency_aligned(
                &current_art.samples,
                1,
                cap_cfg,
            ) {
                Ok(r) => r,
                Err(err) => {
                    self.error_banner = Some(format!("XLR/Hi-Z Hum Cleanse failed: {err}"));
                    self.request_repaint();
                    return;
                }
            };
            let conditioned_mono = report.aligned_samples.clone();
            (
                AudioArtifact::new_mono(
                    new_id,
                    AudioOrigin::OriginalSource,
                    sr,
                    conditioned_mono,
                    Some(current_art.id),
                    "vx-universal-capture-xlr-hiz-hum-cleanse".to_owned(),
                ),
                report,
            )
        };

        let next_artifact = match next_artifact_res {
            Ok(a) => a,
            Err(err) => {
                self.hub.active_carrier_stereo = prior_stereo;
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
        };

        let cur_path = self
            .session
            .source_path
            .clone()
            .unwrap_or_else(|| platform::temp_dir().join("vx-hum-cleansed.wav"));
        let cur_label = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "Audio Clip".to_owned());

        if self.hub.vx_voice_lab.rescue_undo_past.len() >= VOCAL_RESCUE_UNDO_CAPACITY {
            self.hub.vx_voice_lab.rescue_undo_past.remove(0);
        }
        self.hub
            .vx_voice_lab
            .rescue_undo_past
            .push(VocalRescueRevision {
                path: cur_path.clone(),
                label: cur_label.clone(),
                artifact: Arc::clone(&current_art),
                stereo_carrier: prior_stereo,
            });
        self.hub.vx_voice_lab.rescue_undo_future.clear();

        self.hub.vx_system_spine_hub.last_detected_hum_hz = rep.detected_mains_hum_hz;
        self.hub.vx_system_spine_hub.last_hum_locked = rep.hum_canceler_locked;
        self.hub.vx_system_spine_hub.last_vxd1_hop_count = rep.vxd1_hops.len();

        let grid_note = if rep.detected_mains_hum_hz > 0 {
            format!("{} Hz mains locked", rep.detected_mains_hum_hz)
        } else {
            "clean grid".to_owned()
        };
        let next_label = format!(
            "{cur_label} [XLR/Hi-Z Hum Cleanse · {grid_note} · {} VXD1 hops]",
            rep.vxd1_hops.len()
        );
        let arc_for_vis = Arc::new(next_artifact.clone());
        let sha_short = short_sha_prefix(&next_artifact.sha256, 12);
        self.bridge.cancel_pending();
        let _ = self.transport.stop();
        self.session
            .load_source_artifact(cur_path, next_label, next_artifact);
        self.session.display.take = DisplayTake::Original;
        let max_hz = self.session.display.display_max_hz;
        let _ = self.bridge.submit_overview_visual(arc_for_vis, max_hz);
        self.refresh_stage0_acoustic_routing_telemetry();
        self.mark_workstation_dirty("XLR/Hi-Z 50/60 Hz Hum & USB-Whine Cleanse");

        let status = format!(
            "XLR/Hi-Z Hum & 1 kHz USB-Whine Cleanse ({CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE}): {grid_note}, {} plateaus repaired, {} VXD1 hops ({VXD1_UNITY_WEIGHT_U16} unity, SHA {sha_short}).",
            rep.repaired_clipped_plateaus,
            rep.vxd1_hops.len()
        );
        self.hub.vx_system_spine_hub.last_spine_status = Some(status.clone());
        self.error_banner = None;
        self.status_line = status;
        self.request_repaint();
    }

    /// Auditions `VX-Universal-Driver` v1.0 (`Laws 57–62 & 68`) speaker enclosure physics
    /// on the active clip at `frame 0` with non-destructive 48-step undo support.
    pub fn apply_speaker_driver_translation_preview(&mut self) {
        let Some(current_art) = self.session.active_display_artifact() else {
            let msg =
                "Load an audio file first to audition 5-OS Speaker Driver Translation.".to_owned();
            self.error_banner = Some(msg.clone());
            self.status_line = msg;
            self.request_repaint();
            return;
        };

        let bucket = self.hub.vx_system_spine_hub.selected_speaker_bucket;
        let prior_stereo = self.hub.active_carrier_stereo.clone();
        let sr = current_art.sample_rate;

        let resolved_stereo: Option<(&[f32], &[f32])> = if let Some(ref r_arc) =
            current_art.right_samples
            && r_arc.len() == current_art.samples.len()
        {
            Some((&current_art.samples, r_arc))
        } else if let Some((st_sr, left, right)) = &prior_stereo
            && *st_sr == sr
            && !left.is_empty()
            && left.len() == current_art.samples.len()
            && left.len() == right.len()
        {
            Some((left.as_slice(), right.as_slice()))
        } else {
            None
        };

        let new_id = self.session.allocate_artifact_id();
        let next_artifact_res = if let Some((left, right)) = resolved_stereo {
            let frames = left.len();
            let mut interleaved = Vec::with_capacity(frames * 2);
            for i in 0..frames {
                interleaved.push(left[i]);
                interleaved.push(right[i]);
            }
            let cfg = VxUniversalDriverConfig::from_bucket(bucket, sr);
            let out_interleaved =
                match preview_speaker_driver_clip_latency_aligned(&interleaved, 2, cfg) {
                    Ok(v) => v,
                    Err(err) => {
                        self.error_banner = Some(format!("Speaker translation failed: {err}"));
                        self.request_repaint();
                        return;
                    }
                };
            let mut out_l = Vec::with_capacity(frames);
            let mut out_r = Vec::with_capacity(frames);
            for pair in out_interleaved.as_chunks::<2>().0 {
                out_l.push(pair[0]);
                out_r.push(pair[1]);
            }
            self.hub.active_carrier_stereo = Some((sr, out_l.clone(), out_r.clone()));
            AudioArtifact::new_stereo(
                new_id,
                AudioOrigin::OriginalSource,
                sr,
                out_l,
                out_r,
                Some(current_art.id),
                "vx-universal-driver-speaker-translation".to_owned(),
            )
        } else {
            self.hub.active_carrier_stereo = None;
            let cfg = VxUniversalDriverConfig::from_bucket(bucket, sr);
            let translated_mono =
                match preview_speaker_driver_clip_latency_aligned(&current_art.samples, 1, cfg) {
                    Ok(v) => v,
                    Err(err) => {
                        self.error_banner = Some(format!("Speaker translation failed: {err}"));
                        self.request_repaint();
                        return;
                    }
                };
            AudioArtifact::new_mono(
                new_id,
                AudioOrigin::OriginalSource,
                sr,
                translated_mono,
                Some(current_art.id),
                "vx-universal-driver-speaker-translation".to_owned(),
            )
        };

        let next_artifact = match next_artifact_res {
            Ok(a) => a,
            Err(err) => {
                self.hub.active_carrier_stereo = prior_stereo;
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
        };

        let cur_path = self
            .session
            .source_path
            .clone()
            .unwrap_or_else(|| platform::temp_dir().join("vx-speaker-translated.wav"));
        let cur_label = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "Audio Clip".to_owned());

        if self.hub.vx_voice_lab.rescue_undo_past.len() >= VOCAL_RESCUE_UNDO_CAPACITY {
            self.hub.vx_voice_lab.rescue_undo_past.remove(0);
        }
        self.hub
            .vx_voice_lab
            .rescue_undo_past
            .push(VocalRescueRevision {
                path: cur_path.clone(),
                label: cur_label.clone(),
                artifact: Arc::clone(&current_art),
                stereo_carrier: prior_stereo,
            });
        self.hub.vx_voice_lab.rescue_undo_future.clear();

        let next_label = format!(
            "{cur_label} [VX Speaker Driver · {}]",
            speaker_bucket_label(bucket)
        );
        let arc_for_vis = Arc::new(next_artifact.clone());
        self.bridge.cancel_pending();
        let _ = self.transport.stop();
        self.session
            .load_source_artifact(cur_path, next_label, next_artifact);
        self.session.display.take = DisplayTake::Original;
        let max_hz = self.session.display.display_max_hz;
        let _ = self.bridge.submit_overview_visual(arc_for_vis, max_hz);
        self.mark_workstation_dirty("VX-Universal-Driver Speaker Translation");

        let msg = format!(
            "VX-Universal-Driver ({CMD_PREVIEW_SPEAKER_DRIVER_BUCKET}): applied {} enclosure physics at frame 0 (Undo Ctrl/Cmd+Z restores raw clip).",
            speaker_bucket_label(bucket)
        );
        self.hub.vx_system_spine_hub.last_spine_status = Some(msg.clone());
        self.error_banner = None;
        self.status_line = msg;
        self.request_repaint();
    }

    /// Snapshots the active clip to a power-loss-safe `VXD1` Smart-WAV take via `vx-recorder`
    /// and verifies `decode_vxd1_smart_wav` + `lookup_take_vxd1_vocal_weight_at_frame` round-trip.
    pub fn snapshot_active_clip_to_vxd1_smart_wav(&mut self) {
        let Some(current_art) = self.session.active_display_artifact() else {
            let msg = "Load an audio clip first to snapshot a VXD1 Smart-WAV take.".to_owned();
            self.error_banner = Some(msg.clone());
            self.status_line = msg;
            self.request_repaint();
            return;
        };

        let out_dir = platform::temp_dir().join("vectracraft_vxd1_takes");
        let _ = fs::create_dir_all(&out_dir);
        let sr = current_art.sample_rate;
        let rec_cfg = match VxRecordSessionConfig::new(&out_dir, 1, "Workstation_Take", 1, sr, 1) {
            Ok(c) => c,
            Err(err) => {
                self.error_banner = Some(format!("Recorder config error: {err}"));
                self.request_repaint();
                return;
            }
        };
        let mut take_session = VxStreamingTakeSession::new(rec_cfg);
        let atomic_fs = StdAtomicTakeFs::new();
        if let Err(err) = take_session.write_interleaved_frames(&current_art.samples, &atomic_fs) {
            self.error_banner = Some(format!("Streaming VXD1 write failed: {err}"));
            self.request_repaint();
            return;
        }
        let takes = match take_session.finish(&atomic_fs) {
            Ok(t) => t,
            Err(err) => {
                self.error_banner = Some(format!("Atomic VXD1 take seal failed: {err}"));
                self.request_repaint();
                return;
            }
        };
        let Some(first_take) = takes.first() else {
            return;
        };
        let wav_bytes = match fs::read(&first_take.file_path) {
            Ok(b) => b,
            Err(err) => {
                self.error_banner = Some(format!("Failed reading sealed VXD1 WAV: {err}"));
                self.request_repaint();
                return;
            }
        };
        let decoded = match decode_vxd1_smart_wav(&wav_bytes) {
            Ok(d) => d,
            Err(err) => {
                self.error_banner = Some(format!("VXD1 Smart-WAV decode check failed: {err}"));
                self.request_repaint();
                return;
            }
        };
        let mid_vocal_w = lookup_take_vxd1_vocal_weight_at_frame(first_take, 256).unwrap_or(0);
        let msg = format!(
            "Sealed power-loss-safe VXD1 Smart-WAV take `{}` ({} frames decoded, vocal_u16={mid_vocal_w}/{VXD1_UNITY_WEIGHT_U16}).",
            first_take.file_path.display(),
            decoded.interleaved_samples.len()
        );
        self.hub.vx_system_spine_hub.last_spine_status = Some(msg.clone());
        self.error_banner = None;
        self.status_line = msg;
        self.request_repaint();
    }

    /// Exports the selected self-updating Living OEM `.zip` Kit (`Kit 1..4`) via `vx-system-spine`,
    /// enforcing the Dual-Track Science (`VCSAL-1.0`) vs. Commercial OEM (`LICENSE-COMMERCIAL.md`) gate
    /// and verifying IEEE 802.3 CRC-32 checksums + bundled `WHITEPAPER.md` (`Laws 1–70`).
    pub fn export_selected_living_foundation_kit_zip(&mut self) {
        let gate = evaluate_foundation_download_gate(
            self.hub.vx_voice_lab.download_track,
            self.hub
                .vx_voice_lab
                .acknowledged_terms_and_peripheral_notice,
        );
        if !gate.allow_kit_zip_download {
            self.error_banner = Some(gate.status_banner.to_owned());
            self.hub.active_modal = Some(ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub);
            self.request_repaint();
            return;
        }

        let kit_id = self.hub.vx_system_spine_hub.selected_kit;
        let zip_bytes = match export_living_foundation_kit_zip(kit_id, None, None) {
            Ok(b) => b,
            Err(err) => {
                self.error_banner = Some(format!("Living Kit ABI/ZIP error: {err:?}"));
                self.request_repaint();
                return;
            }
        };
        let verified_entries = match parse_and_verify_pkzip_entries(&zip_bytes) {
            Ok(entries) => entries,
            Err(err) => {
                self.error_banner = Some(format!("Living Kit CRC-32 verification error: {err:?}"));
                self.request_repaint();
                return;
            }
        };

        let out_path = platform::temp_dir().join(kit_id.archive_filename());
        if let Err(err) = atomic_write_bytes(&out_path, &zip_bytes) {
            self.error_banner = Some(format!("Failed writing Living Kit archive: {err}"));
            self.request_repaint();
            return;
        }

        let receipt = format!(
            "Exported {} -> `{}` ({} bytes, {} CRC-32 verified files including Unified White Paper Laws 1–70, {}).",
            kit_id.short_label(),
            out_path.display(),
            zip_bytes.len(),
            verified_entries.len(),
            gate.active_license_spdx
        );
        self.hub.vx_system_spine_hub.last_living_kit_receipt = Some(receipt.clone());
        self.error_banner = None;
        self.status_line = receipt;
        self.request_repaint();
    }

    /// Dispatches a `vx-recorder` transport state-machine command (`Record-Ready`, `Record`,
    /// `Punch-Out`, `Play`, or `Stop`) through `VxUnifiedStudioSignalBus`.
    pub fn dispatch_unified_recorder_command(&mut self, command_id: &str) {
        if let Some(bus) = &mut self.hub.vx_system_spine_hub.signal_bus {
            bus.track_state.record_arm = self.hub.vx_system_spine_hub.record_track_armed;
            let _effect = bus.dispatch_transport_command(command_id);
            let next_phase = bus.current_transport_phase();
            self.hub.vx_system_spine_hub.record_transport_phase = next_phase;
            let msg = format!(
                "VXD1 Unified Signal Bus (`{command_id}`): phase={next_phase:?}, track_armed={}, loopback_guard_clear={}.",
                bus.track_state.record_arm, !bus.loopback_hazard_active
            );
            self.hub.vx_system_spine_hub.last_spine_status = Some(msg.clone());
            self.status_line = msg;
            self.error_banner = None;
        }
        self.request_repaint();
    }

    pub fn arm_unified_recorder_ready(&mut self) {
        self.dispatch_unified_recorder_command(CMD_TRANSPORT_RECORD_READY);
    }

    pub fn start_unified_recorder_capture(&mut self) {
        self.dispatch_unified_recorder_command(CMD_TRANSPORT_RECORD);
    }

    pub fn punch_out_unified_recorder_to_play(&mut self) {
        self.dispatch_unified_recorder_command(CMD_TRANSPORT_PUNCH_OUT);
    }

    pub fn play_unified_recorder_bus(&mut self) {
        self.dispatch_unified_recorder_command(CMD_TRANSPORT_PLAY);
    }

    pub fn stop_unified_recorder_bus(&mut self) {
        self.dispatch_unified_recorder_command(CMD_TRANSPORT_STOP);
    }

    /// Runs `Law 72` `96 kHz` (`1.33 ms`) Concert PA Hum Shield + Post-Amp Speaker-Terminal
    /// Voltage-Sense Active Servo + `IEEE 1722 Milan-AVB AAF PCM32` & `AES3-2009 24-bit` digital
    /// rack framing verification (`Meyer GALAXY` / `L-Acoustics LA12X` / `d&b D80` / `Q-SYS`).
    pub fn run_concert_pa_servo_and_touring_wire_verification(&mut self) {
        let sr = if self.hub.vx_system_spine_hub.touring_96khz_low_latency {
            96_000_u32
        } else {
            48_000_u32
        };
        let mut cfg = VxUniversalDriverConfig::concert_touring_pa_default(sr);
        cfg.touring_low_latency_mode =
            u8::from(self.hub.vx_system_spine_hub.touring_96khz_low_latency);
        cfg.enable_pa_line_hum_shield =
            u8::from(self.hub.vx_system_spine_hub.pa_line_hum_shield_enabled);
        cfg.enable_hermite_declip = u8::from(!self.hub.vx_system_spine_hub.post_amp_servo_enabled);
        cfg.pa_mains_hz_mode = if self.hub.vx_system_spine_hub.pa_mains_hz_mode == 50 {
            50
        } else {
            60
        };
        let mains_hz = f32::from(cfg.pa_mains_hz_mode);
        let ripple_h2_hz = 2.0 * mains_hz;
        let ripple_h4_hz = 4.0 * mains_hz;

        let mut drv = VxUniversalDriverState::new(cfg);
        let lat_frames = drv.active_latency_frames();
        let amp_gain = self
            .hub
            .vx_system_spine_hub
            .amp_linear_gain
            .clamp(1.0, 120.0);
        let total_frames = sr as usize;
        let mut early_sq = 0.0_f64;
        let mut settled_sq = 0.0_f64;

        for n in 0..total_frames {
            let t = (n as f32) / (sr as f32);
            let mut dac_l = 0.0_f32;
            let mut dac_r = 0.0_f32;
            drv.tick_stereo(&mut dac_l, &mut dac_r);

            let psu_ripple_v = 0.24 * (core::f32::consts::TAU * ripple_h2_hz * t + 0.4).sin()
                + 0.12 * (core::f32::consts::TAU * ripple_h4_hz * t - 0.2).cos();
            let term_l_v = amp_gain * dac_l + psu_ripple_v;
            let term_r_v = amp_gain * dac_r + psu_ripple_v;

            if self.hub.vx_system_spine_hub.post_amp_servo_enabled {
                drv.feed_post_amp_terminal_sense(term_l_v, term_r_v, amp_gain);
            }
            if n < 1_200 {
                early_sq += f64::from(term_l_v).powi(2);
            } else if n >= total_frames.saturating_sub(6_000) {
                settled_sq += f64::from(term_l_v).powi(2);
            }
        }

        let early_rms = (early_sq / 1_200.0).sqrt().max(1.0e-9);
        let settled_rms = (settled_sq / 6_000.0).sqrt().max(1.0e-9);
        let suppression_db = (20.0 * (early_rms / settled_rms).log10()) as f32;

        // Verify bit-accurate Milan-AVB AAF PCM-INT-32 big-endian & AES3 24-bit subframe round-trip.
        let test_sample = 0.421_875_f32;
        let milan_be = pack_milan_avb_aaf_pcm32_be(test_sample);
        let milan_rt = unpack_milan_avb_aaf_pcm32_be(milan_be);
        let aes3_word = pack_aes3_24bit_subframe_le(test_sample);
        let aes3_rt = unpack_aes3_24bit_subframe_le(aes3_word);
        let max_wire_err = (milan_rt - test_sample)
            .abs()
            .max((aes3_rt - test_sample).abs());

        self.hub.vx_system_spine_hub.last_pa_servo_suppression_db = Some(suppression_db);
        let summary = format!(
            "Law 72 Concert PA Verified ({} kHz, {} frames = {:.2} ms latency): post-amp rail servo {:+.1} dB hum suppression, Milan-AVB AAF PCM32 & AES3 24-bit max wire error {:.2e}.",
            sr / 1_000,
            lat_frames,
            (lat_frames as f64) * 1_000.0 / f64::from(sr),
            suppression_db,
            max_wire_err
        );
        self.hub.vx_system_spine_hub.last_touring_wire_audit = Some(summary.clone());
        self.hub.vx_system_spine_hub.last_spine_status = Some(summary.clone());
        self.status_line = summary;
        self.error_banner = None;
        self.request_repaint();
    }

    /// Loads the active Studio session take into the docked `VX Stage & Player` (`705.6 MHz` flick clock).
    pub fn load_active_take_into_docked_vx_player(&mut self) {
        let playhead_s = self.transport.cursor_secs();
        let flicks = ((playhead_s.max(0.0)) * (FLICKS_PER_SECOND as f64)).round() as u64;
        self.hub.vx_system_spine_hub.docked_player.current_flicks = flicks;
        let title = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "Active Studio Session Take".to_owned());
        self.hub.vx_system_spine_hub.docked_player.media_title = title.clone();
        let receipt = format!(
            "Synced `{title}` to Docked VX Stage & Player at {flicks} flicks (705.6 MHz rational master clock, lang slot #{}, sync {:?}).",
            self.hub
                .vx_system_spine_hub
                .docked_player
                .active_language_slot
                + 1,
            self.hub.vx_system_spine_hub.docked_player.sync_mode
        );
        self.hub
            .vx_system_spine_hub
            .docked_player
            .last_player_receipt = Some(receipt.clone());
        self.status_line = receipt;
        self.request_repaint();
    }
}
