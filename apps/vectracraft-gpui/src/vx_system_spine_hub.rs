// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Native GPUI Unified System Spine Hub (`Laws 57–70`):
//!   - `frame-0` `50/60 Hz` XLR/Hi-Z Faraday Hum & `1 kHz` USB-Whine Cleanse (`Law 65 & 68`)
//!   - `frame-0` 8-Profile 5-OS Speaker Driver Translation Audition (`Laws 57–62 & 68`)
//!   - Streaming `VXD1` Smart-WAV Session Snapshot & `decode_vxd1_smart_wav` Round-Trip Proof (`Laws 63–64`)
//!   - Self-Updating Compile-Time `include_str!` 4-Kit Living OEM `.zip` Exporter (`Law 69`)

#![forbid(unsafe_code)]

use super::{VOCAL_RESCUE_UNDO_CAPACITY, VocalRescueRevision};
use crate::app::{ActiveWorkstationModal, VectraCraftGpuiApp, short_sha_prefix};
use crate::theme;
use gpui::{Context, Div, SharedString, Stateful, div, prelude::*, px};
use std::fs;
use std::sync::Arc;
use vectracraft_mono::app_session::{AudioArtifact, AudioOrigin, DisplayTake};
use vectracraft_mono::platform;
use vectracraft_mono::report_export::atomic_write_bytes;
use vx_system_spine::{
    StdAtomicTakeFs, VXD1_UNITY_WEIGHT_U16, VxFoundationKitId, VxRecordSessionConfig,
    VxSpeakerSizeBucket, VxUniversalCaptureConfig, VxUniversalCaptureState,
    VxUniversalDriverConfig, VxUniversalDriverState,
    condition_imported_engine_clip_latency_aligned, decode_vxd1_smart_wav,
    export_living_foundation_kit_zip, lookup_take_vxd1_vocal_weight_at_frame,
    preview_speaker_driver_clip_latency_aligned, verify_living_system_abi_and_kit_sync,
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

pub struct VxSystemSpineUiState {
    pub selected_kit: VxFoundationKitId,
    pub selected_speaker_bucket: VxSpeakerSizeBucket,
    pub high_impedance_hiz_guitar_mode: bool,
    pub last_detected_hum_hz: u8,
    pub last_hum_locked: bool,
    pub last_vxd1_hop_count: usize,
    pub abi_sync_verified: bool,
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
        Self {
            selected_kit: VxFoundationKitId::Kit3VxUniversalInputCapture,
            selected_speaker_bucket: VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz,
            high_impedance_hiz_guitar_mode: true,
            last_detected_hum_hz: 0,
            last_hum_locked: false,
            last_vxd1_hop_count: 0,
            abi_sync_verified: abi_ok,
            last_spine_status: None,
            last_living_kit_receipt: None,
        }
    }
}

impl VectraCraftGpuiApp {
    pub fn open_vx_unified_hardware_and_kits_hub(&mut self, cx: &mut Context<Self>) {
        self.hub.vx_system_spine_hub.abi_sync_verified =
            verify_living_system_abi_and_kit_sync().is_ok();
        self.hub.active_modal = Some(ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub);
        self.close_menu(cx);
        cx.notify();
    }

    pub fn cycle_vx_speaker_driver_bucket(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    /// Runs `VX-Universal-Capture` v1.1 (`Law 65 & 68`) `frame-0` latency-aligned `50/60 Hz`
    /// XLR/Hi-Z Faraday Hum & `1 kHz` USB-Whine Canceler + `C1` Hermite Crest Repair on the
    /// active imported clip while pushing a non-destructive 48-step undo snapshot.
    pub fn apply_xlr_hiz_hum_and_whine_cleanse(&mut self, cx: &mut Context<Self>) {
        let Some(current_art) = self.session.active_display_artifact() else {
            let msg =
                "Load an audio file first to run 50/60 Hz XLR/Hi-Z Hum & 1 kHz USB-Whine Cleanse."
                    .to_owned();
            self.error_banner = Some(msg.clone());
            self.status_line = msg;
            cx.notify();
            return;
        };

        let hiz = self.hub.vx_system_spine_hub.high_impedance_hiz_guitar_mode;
        let prior_stereo = self.hub.active_carrier_stereo.clone();
        let sr = current_art.sample_rate;
        let cap_cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(sr, hiz);

        let (conditioned_mono, rep) = if let Some((st_sr, left, right)) = &prior_stereo
            && !left.is_empty()
            && left.len() == right.len()
        {
            let frames = left.len();
            let mut interleaved = Vec::with_capacity(frames * 2);
            for i in 0..frames {
                interleaved.push(left[i]);
                interleaved.push(right[i]);
            }
            let st_cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(*st_sr, hiz);
            let report =
                match condition_imported_engine_clip_latency_aligned(&interleaved, 2, st_cfg) {
                    Ok(r) => r,
                    Err(err) => {
                        self.error_banner = Some(format!("XLR/Hi-Z Hum Cleanse failed: {err}"));
                        cx.notify();
                        return;
                    }
                };
            let mut out_l = Vec::with_capacity(frames);
            let mut out_r = Vec::with_capacity(frames);
            for pair in report.aligned_samples.chunks_exact(2) {
                out_l.push(pair[0]);
                out_r.push(pair[1]);
            }
            let mono_fold = if out_l.len() == current_art.samples.len() {
                out_l
                    .iter()
                    .zip(out_r.iter())
                    .map(|(&l, &r)| 0.5 * (l + r))
                    .collect()
            } else {
                current_art.samples.clone()
            };
            self.hub.active_carrier_stereo = Some((*st_sr, out_l, out_r));
            (mono_fold, report)
        } else {
            let report = match condition_imported_engine_clip_latency_aligned(
                &current_art.samples,
                1,
                cap_cfg,
            ) {
                Ok(r) => r,
                Err(err) => {
                    self.error_banner = Some(format!("XLR/Hi-Z Hum Cleanse failed: {err}"));
                    cx.notify();
                    return;
                }
            };
            (report.aligned_samples.clone(), report)
        };

        let new_id = self.session.allocate_artifact_id();
        let next_artifact = match AudioArtifact::new_mono(
            new_id,
            AudioOrigin::OriginalSource,
            current_art.sample_rate,
            conditioned_mono,
            Some(current_art.id),
            "vx-universal-capture-xlr-hiz-hum-cleanse".to_owned(),
        ) {
            Ok(a) => a,
            Err(err) => {
                self.hub.active_carrier_stereo = prior_stereo;
                self.error_banner = Some(err);
                cx.notify();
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
        cx.notify();
    }

    /// Auditions `VX-Universal-Driver` v1.0 (`Laws 57–62 & 68`) speaker enclosure physics
    /// on the active clip at `frame 0` with non-destructive 48-step undo support.
    pub fn apply_speaker_driver_translation_preview(&mut self, cx: &mut Context<Self>) {
        let Some(current_art) = self.session.active_display_artifact() else {
            let msg =
                "Load an audio file first to audition 5-OS Speaker Driver Translation.".to_owned();
            self.error_banner = Some(msg.clone());
            self.status_line = msg;
            cx.notify();
            return;
        };

        let bucket = self.hub.vx_system_spine_hub.selected_speaker_bucket;
        let prior_stereo = self.hub.active_carrier_stereo.clone();
        let sr = current_art.sample_rate;

        let translated_mono = if let Some((st_sr, left, right)) = &prior_stereo
            && !left.is_empty()
            && left.len() == right.len()
        {
            let frames = left.len();
            let mut interleaved = Vec::with_capacity(frames * 2);
            for i in 0..frames {
                interleaved.push(left[i]);
                interleaved.push(right[i]);
            }
            let cfg = VxUniversalDriverConfig::from_bucket(bucket, *st_sr);
            let out_interleaved =
                match preview_speaker_driver_clip_latency_aligned(&interleaved, 2, cfg) {
                    Ok(v) => v,
                    Err(err) => {
                        self.error_banner = Some(format!("Speaker translation failed: {err}"));
                        cx.notify();
                        return;
                    }
                };
            let mut out_l = Vec::with_capacity(frames);
            let mut out_r = Vec::with_capacity(frames);
            for pair in out_interleaved.chunks_exact(2) {
                out_l.push(pair[0]);
                out_r.push(pair[1]);
            }
            let mono_fold = if out_l.len() == current_art.samples.len() {
                out_l
                    .iter()
                    .zip(out_r.iter())
                    .map(|(&l, &r)| 0.5 * (l + r))
                    .collect()
            } else {
                current_art.samples.clone()
            };
            self.hub.active_carrier_stereo = Some((*st_sr, out_l, out_r));
            mono_fold
        } else {
            let cfg = VxUniversalDriverConfig::from_bucket(bucket, sr);
            match preview_speaker_driver_clip_latency_aligned(&current_art.samples, 1, cfg) {
                Ok(v) => v,
                Err(err) => {
                    self.error_banner = Some(format!("Speaker translation failed: {err}"));
                    cx.notify();
                    return;
                }
            }
        };

        let new_id = self.session.allocate_artifact_id();
        let next_artifact = match AudioArtifact::new_mono(
            new_id,
            AudioOrigin::OriginalSource,
            sr,
            translated_mono,
            Some(current_art.id),
            "vx-universal-driver-speaker-translation".to_owned(),
        ) {
            Ok(a) => a,
            Err(err) => {
                self.hub.active_carrier_stereo = prior_stereo;
                self.error_banner = Some(err);
                cx.notify();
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
        cx.notify();
    }

    /// Snapshots the active clip to a power-loss-safe `VXD1` Smart-WAV take via `vx-recorder`
    /// and verifies `decode_vxd1_smart_wav` + `lookup_take_vxd1_vocal_weight_at_frame` round-trip.
    pub fn snapshot_active_clip_to_vxd1_smart_wav(&mut self, cx: &mut Context<Self>) {
        let Some(current_art) = self.session.active_display_artifact() else {
            let msg = "Load an audio clip first to snapshot a VXD1 Smart-WAV take.".to_owned();
            self.error_banner = Some(msg.clone());
            self.status_line = msg;
            cx.notify();
            return;
        };

        let out_dir = platform::temp_dir().join("vectracraft_vxd1_takes");
        let _ = fs::create_dir_all(&out_dir);
        let sr = current_art.sample_rate;
        let rec_cfg = match VxRecordSessionConfig::new(&out_dir, 1, "Workstation_Take", 1, sr, 1) {
            Ok(c) => c,
            Err(err) => {
                self.error_banner = Some(format!("Recorder config error: {err}"));
                cx.notify();
                return;
            }
        };
        let mut take_session = vx_system_spine::VxStreamingTakeSession::new(rec_cfg);
        let atomic_fs = StdAtomicTakeFs::new();
        if let Err(err) = take_session.write_interleaved_frames(&current_art.samples, &atomic_fs) {
            self.error_banner = Some(format!("Streaming VXD1 write failed: {err}"));
            cx.notify();
            return;
        }
        let takes = match take_session.finish(&atomic_fs) {
            Ok(t) => t,
            Err(err) => {
                self.error_banner = Some(format!("Atomic VXD1 take seal failed: {err}"));
                cx.notify();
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
                cx.notify();
                return;
            }
        };
        let decoded = match decode_vxd1_smart_wav(&wav_bytes) {
            Ok(d) => d,
            Err(err) => {
                self.error_banner = Some(format!("VXD1 Smart-WAV decode check failed: {err}"));
                cx.notify();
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
        cx.notify();
    }

    /// Exports the selected self-updating Living OEM `.zip` Kit (`Kit 1..4`) via `vx-system-spine`,
    /// enforcing the Dual-Track Science (`VCSAL-1.0`) vs. Commercial OEM (`LICENSE-COMMERCIAL.md`) gate
    /// and verifying IEEE 802.3 CRC-32 checksums + bundled `WHITEPAPER.md` (`Laws 1–70`).
    pub fn export_selected_living_foundation_kit_zip(&mut self, cx: &mut Context<Self>) {
        let gate = evaluate_foundation_download_gate(
            self.hub.vx_voice_lab.download_track,
            self.hub
                .vx_voice_lab
                .acknowledged_terms_and_peripheral_notice,
        );
        if !gate.allow_kit_zip_download {
            self.error_banner = Some(gate.status_banner.to_owned());
            self.hub.active_modal = Some(ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub);
            cx.notify();
            return;
        }

        let kit_id = self.hub.vx_system_spine_hub.selected_kit;
        let zip_bytes = match export_living_foundation_kit_zip(kit_id, None, None) {
            Ok(b) => b,
            Err(err) => {
                self.error_banner = Some(format!("Living Kit ABI/ZIP error: {err:?}"));
                cx.notify();
                return;
            }
        };
        let verified_entries = match parse_and_verify_pkzip_entries(&zip_bytes) {
            Ok(entries) => entries,
            Err(err) => {
                self.error_banner = Some(format!("Living Kit CRC-32 verification error: {err:?}"));
                cx.notify();
                return;
            }
        };

        let out_path = platform::temp_dir().join(kit_id.archive_filename());
        if let Err(err) = atomic_write_bytes(&out_path, &zip_bytes) {
            self.error_banner = Some(format!("Failed writing Living Kit archive: {err}"));
            cx.notify();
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
        cx.notify();
    }
}

fn spine_btn(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    disabled: bool,
    cx: &mut Context<VectraCraftGpuiApp>,
    on_click: impl Fn(&mut VectraCraftGpuiApp, &mut Context<VectraCraftGpuiApp>) + 'static,
) -> Stateful<Div> {
    let bg = if disabled {
        theme::bg()
    } else if active {
        theme::accent_wash()
    } else {
        theme::controls()
    };
    let border = if active && !disabled {
        theme::accent()
    } else {
        theme::line()
    };
    let fg = if disabled {
        theme::faint()
    } else if active {
        theme::ink_strong()
    } else {
        theme::ink()
    };
    let mut el = div()
        .id(id)
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_PX))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(11.0))
        .text_color(fg)
        .child(label.into());
    if !disabled {
        el = el
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _win, cx| {
                on_click(this, cx);
            }));
    }
    el
}

pub fn render_vx_system_spine_inspector_card(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> Div {
    let has_src = app.session.source.is_some();
    let st = &app.hub.vx_system_spine_hub;
    let abi_badge = if st.abi_sync_verified {
        "ABI & 4-KIT SYNC: GREEN"
    } else {
        "ABI CHECK REQUIRED"
    };

    div()
        .p(px(10.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .rounded(px(theme::RADIUS_PX))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme::accent_ink())
                        .child("VX UNIFIED DRIVERS, HUM CANCEL & LIVING KITS (LAWS 57–70)"),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme::ink())
                        .child(abi_badge),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme::ink())
                .child(format!(
                    "Capture SRAM: {} B | Driver SRAM: {} B | Speaker: {}",
                    VxUniversalCaptureState::state_size_bytes(),
                    VxUniversalDriverState::state_size_bytes(),
                    speaker_bucket_label(st.selected_speaker_bucket)
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(spine_btn(
                    "insp-xlr-hum-cleanse",
                    "50/60 Hz XLR/Hi-Z Hum Cleanse",
                    false,
                    !has_src,
                    cx,
                    |this, cx| this.apply_xlr_hiz_hum_and_whine_cleanse(cx),
                ))
                .child(spine_btn(
                    "insp-cycle-spk-bucket",
                    "Cycle Speaker Profile",
                    false,
                    false,
                    cx,
                    |this, cx| this.cycle_vx_speaker_driver_bucket(cx),
                ))
                .child(spine_btn(
                    "insp-preview-spk-driver",
                    "Audition Speaker Driver",
                    false,
                    !has_src,
                    cx,
                    |this, cx| this.apply_speaker_driver_translation_preview(cx),
                ))
                .child(spine_btn(
                    "insp-open-unified-kits-hub",
                    "4-Kit Living OEM Hub...",
                    false,
                    false,
                    cx,
                    |this, cx| this.open_vx_unified_hardware_and_kits_hub(cx),
                )),
        )
}

pub fn render_vx_system_spine_hub_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> Stateful<Div> {
    let st = &app.hub.vx_system_spine_hub;
    let has_src = app.session.source.is_some();
    let gate = evaluate_foundation_download_gate(
        app.hub.vx_voice_lab.download_track,
        app.hub
            .vx_voice_lab
            .acknowledged_terms_and_peripheral_notice,
    );

    let mut kit_row = div().flex().flex_wrap().gap(px(6.0));
    for (idx, kit) in VxFoundationKitId::ALL.iter().copied().enumerate() {
        let btn_id = match idx {
            0 => "living-kit-select-1",
            1 => "living-kit-select-2",
            2 => "living-kit-select-3",
            _ => "living-kit-select-4",
        };
        kit_row = kit_row.child(spine_btn(
            btn_id,
            kit.short_label(),
            st.selected_kit == kit,
            false,
            cx,
            move |this, cx| {
                this.hub.vx_system_spine_hub.selected_kit = kit;
                cx.notify();
            },
        ));
    }

    div()
        .id("vx-unified-hardware-and-kits-modal")
        .w(px(820.0))
        .max_h(px(680.0))
        .p(px(16.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::accent())
        .rounded(px(theme::RADIUS_PX))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme::ink_strong())
                        .child(format!(
                            "VECTRACRAFT VX UNIFIED DRIVERS, VXD1 RECORDER & LIVING 4-KIT HUB ({CMD_OPEN_VX_UNIFIED_HARDWARE_HUB})"
                        )),
                )
                .child(spine_btn(
                    "close-vx-unified-hub-modal",
                    "CLOSE (ESC)",
                    false,
                    false,
                    cx,
                    |this, cx| this.close_workstation_modal(cx),
                )),
        )
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme::ink())
                        .child(format!(
                            "Live Compile-Time ABI Sync: {} | Capture Core: {} B SRAM | Speaker Driver Core: {} B SRAM | VXD1 Unity: {}",
                            if st.abi_sync_verified { "VERIFIED" } else { "DRIFT" },
                            VxUniversalCaptureState::state_size_bytes(),
                            VxUniversalDriverState::state_size_bytes(),
                            VXD1_UNITY_WEIGHT_U16
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(spine_btn(
                            "modal-toggle-hiz-mode",
                            if st.high_impedance_hiz_guitar_mode {
                                "Input Mode: Hi-Z Guitar / Faraday +6 dB/oct Pickup"
                            } else {
                                "Input Mode: Balanced XLR Line / Microphone"
                            },
                            st.high_impedance_hiz_guitar_mode,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.vx_system_spine_hub.high_impedance_hiz_guitar_mode =
                                    !this.hub.vx_system_spine_hub.high_impedance_hiz_guitar_mode;
                                cx.notify();
                            },
                        ))
                        .child(spine_btn(
                            "modal-run-hum-cleanse",
                            "Run 50/60 Hz Hum & 1 kHz USB-Whine Cleanse (frame-0)",
                            false,
                            !has_src,
                            cx,
                            |this, cx| this.apply_xlr_hiz_hum_and_whine_cleanse(cx),
                        ))
                        .child(spine_btn(
                            "modal-snapshot-vxd1-take",
                            "Seal & Verify Power-Loss-Safe VXD1 Smart-WAV Take",
                            false,
                            !has_src,
                            cx,
                            |this, cx| this.snapshot_active_clip_to_vxd1_smart_wav(cx),
                        )),
                ),
        )
        .child(kit_row)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(spine_btn(
                    "modal-ack-living-kit-gate",
                    if app.hub.vx_voice_lab.acknowledged_terms_and_peripheral_notice {
                        "Dual-Track VCSAL-1.0 / Commercial OEM & Peripheral Notice Acknowledged ✓"
                    } else {
                        "Acknowledge Dual-Track VCSAL-1.0 / Commercial OEM & Peripheral Notice"
                    },
                    app.hub.vx_voice_lab.acknowledged_terms_and_peripheral_notice,
                    false,
                    cx,
                    |this, cx| {
                        this.hub
                            .vx_voice_lab
                            .acknowledged_terms_and_peripheral_notice = !this
                            .hub
                            .vx_voice_lab
                            .acknowledged_terms_and_peripheral_notice;
                        cx.notify();
                    },
                ))
                .child(spine_btn(
                    "modal-export-living-kit-zip",
                    format!("Export {}", st.selected_kit.archive_filename()),
                    gate.allow_kit_zip_download,
                    false,
                    cx,
                    |this, cx| this.export_selected_living_foundation_kit_zip(cx),
                )),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme::ink())
                .child(
                    st.last_living_kit_receipt
                        .as_deref()
                        .or(st.last_spine_status.as_deref())
                        .unwrap_or(gate.status_banner),
                ),
        )
}
