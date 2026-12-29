// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! In-App `VX-Voice Foundation Lab` (`v3.2`) State, 24-Bit Listening Reel Cue Loader,
//! Dual-Track Science (`VCSAL-1.0`) vs. Commercial OEM (`LICENSE-COMMERCIAL.md`) `.zip`
//! Exporter, and Voice-Only Stage-0 / Post-Stem `Vocal Stroke Rescue` Controller.

#![forbid(unsafe_code)]

use crate::app::{ActiveWorkstationModal, VectraCraftGpuiApp, short_sha_prefix};
use gpui::Context;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vectracraft_mono::app_session::{
    AudioArtifact, AudioOrigin, DisplayTake, compute_import_inspection,
};
use vectracraft_mono::platform;
use vectracraft_mono::report_export::atomic_write_bytes;
use vx_voice_oem::{
    EMBEDDED_README_START_HERE, VX_TOTAL_LATENCY_SAMPLES, VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES,
    VX_VOICE_KIT_DEFAULT_ASSET_DIR, VX_VOICE_LISTENING_REELS, VX_VOICE_OEM_KIT_ZIP_FILENAME,
    VxContentAnalysisReport, VxDeclipReport, VxDetectedAudioClass, VxFoundationDownloadTrack,
    VxFoundationLabTab, VxKitArchiveEntry, VxLegalDocPreview, VxOemEndpointProfile,
    VxPipelineStage, VxTrackContentKind, analyze_audio_clip_for_engine_routing,
    assemble_vx_voice_oem_starter_kit_zip, build_deterministic_pkzip, count_clipped_plateaus,
    declip_mono_latency_aligned, declip_stereo_interleaved_latency_aligned,
    evaluate_foundation_download_gate, parse_and_verify_pkzip_entries,
    process_mono_voice_clip_latency_aligned, stage_kit_media_if_missing,
    verify_vocal_stroke_rescue_stage, vx_endpoint_profile_label,
};

#[path = "vx_voice_foundation_views.rs"]
mod vx_voice_foundation_views;
pub use vx_voice_foundation_views::{
    render_vocal_stroke_rescue_inspector_card, render_vx_voice_command_palette_rows,
    render_vx_voice_foundation_lab_modal,
};

#[path = "vx_system_spine_hub.rs"]
mod vx_system_spine_hub;
pub use vx_system_spine_hub::*;

/// Bounded 48-step non-destructive undo/redo capacity (`>= 40` required by workspace contract).
pub(crate) const VOCAL_RESCUE_UNDO_CAPACITY: usize = 48;

/// Click-to-zoom inspection mode for the 300-DPI Dollar-Bill waveform and 10-band charts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartZoomInspection {
    DualSideBySide,
    ZoomFemale2x,
    ZoomMale2x,
}

/// Non-destructive audio revision entry captured before or after `Vocal Stroke Rescue`
/// or `Universal C1 Crest De-Clip`.
#[derive(Clone, Debug)]
pub struct VocalRescueRevision {
    pub path: PathBuf,
    pub label: String,
    pub artifact: Arc<AudioArtifact>,
    pub stereo_carrier: Option<(u32, Vec<f32>, Vec<f32>)>,
}

/// Consolidated GPUI state for the `VX-Voice Foundation Lab`, Stage-0 Acoustic Routing Sensor,
/// `Universal C1 Crest De-Clip`, and `Vocal Stroke Rescue` card.
pub struct VxVoiceFoundationUiState {
    pub active_tab: VxFoundationLabTab,
    pub chart_zoom: ChartZoomInspection,
    pub download_track: VxFoundationDownloadTrack,
    pub acknowledged_terms_and_peripheral_notice: bool,
    pub inline_legal_preview: Option<VxLegalDocPreview>,
    pub track_content_kind: VxTrackContentKind,
    pub pipeline_stage: VxPipelineStage,
    pub endpoint_profile: VxOemEndpointProfile,
    pub content_analysis: Option<VxContentAnalysisReport>,
    pub detected_clipped_plateaus: u32,
    pub last_declip_report: Option<VxDeclipReport>,
    pub auto_routing_lockout_note: Option<String>,
    pub active_reel_idx: usize,
    pub active_cue_seconds: f64,
    pub active_cue_note: String,
    pub last_kit_export_receipt: Option<String>,
    pub last_rescue_status: Option<String>,
    pub rescue_undo_past: Vec<VocalRescueRevision>,
    pub rescue_undo_future: Vec<VocalRescueRevision>,
}

impl Default for VxVoiceFoundationUiState {
    fn default() -> Self {
        Self::new()
    }
}

impl VxVoiceFoundationUiState {
    pub fn new() -> Self {
        Self {
            active_tab: VxFoundationLabTab::WhitePaperAndDiscovery,
            chart_zoom: ChartZoomInspection::DualSideBySide,
            download_track: VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal,
            acknowledged_terms_and_peripheral_notice: false,
            inline_legal_preview: None,
            track_content_kind: VxTrackContentKind::IsolatedSpeechOrDialogue,
            pipeline_stage: VxPipelineStage::Stage0PreIngest,
            endpoint_profile: VxOemEndpointProfile::FullRangeLuxurySpeaker,
            content_analysis: None,
            detected_clipped_plateaus: 0,
            last_declip_report: None,
            auto_routing_lockout_note: None,
            active_reel_idx: 0,
            active_cue_seconds: 0.0,
            active_cue_note:
                "Click any 24-bit listening reel cue button below to load and seek immediately."
                    .to_owned(),
            last_kit_export_receipt: None,
            last_rescue_status: None,
            rescue_undo_past: Vec::new(),
            rescue_undo_future: Vec::new(),
        }
    }
}

/// Panic-free RIFF WAVE mono PCM (`16-bit` or `24-bit` signed little-endian) reader used to
/// load the three deterministic 24-bit Foundation Lab listening reels with zero async seek race.
fn decode_mono_pcm_riff_wav_f32(bytes: &[u8]) -> Result<(u32, u16, Vec<f32>), String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid RIFF WAVE header on listening reel.".to_owned());
    }
    let mut offset = 12_usize;
    let mut format_tag = 0_u16;
    let mut channels = 0_u16;
    let mut sample_rate = 0_u32;
    let mut bits_per_sample = 0_u16;
    let mut pcm_slice: Option<&[u8]> = None;

    while offset.saturating_add(8) <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_len = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let body_start = offset + 8;
        let body_end = body_start.saturating_add(chunk_len).min(bytes.len());
        let body = &bytes[body_start..body_end];
        if chunk_id == b"fmt " && body.len() >= 16 {
            format_tag = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits_per_sample = u16::from_le_bytes([body[14], body[15]]);
        } else if chunk_id == b"data" {
            pcm_slice = Some(body);
            break;
        }
        let padded = chunk_len.saturating_add(chunk_len & 1);
        offset = body_start.saturating_add(padded);
    }

    if format_tag != 1 || channels == 0 || !(8_000..=96_000).contains(&sample_rate) {
        return Err(format!(
            "Unsupported WAV format (tag={format_tag}, ch={channels}, sr={sample_rate})."
        ));
    }
    let Some(data) = pcm_slice else {
        return Err("Missing RIFF data chunk in listening reel.".to_owned());
    };
    let ch = usize::from(channels);
    let mut out = Vec::new();
    match bits_per_sample {
        24 => {
            let frame_bytes = 3_usize.saturating_mul(ch);
            for frame in data.chunks_exact(frame_bytes) {
                let raw_i32 = (i32::from(frame[0])
                    | (i32::from(frame[1]) << 8)
                    | (i32::from(frame[2]) << 16))
                    << 8
                    >> 8;
                let s = (raw_i32 as f32) / 8_388_608.0_f32;
                out.push(if s.is_finite() {
                    s.clamp(-1.0, 1.0)
                } else {
                    0.0
                });
            }
        }
        16 => {
            let frame_bytes = 2_usize.saturating_mul(ch);
            for frame in data.chunks_exact(frame_bytes) {
                let raw_i16 = i16::from_le_bytes([frame[0], frame[1]]);
                out.push(f32::from(raw_i16) / 32_768.0_f32);
            }
        }
        other => {
            return Err(format!("Unsupported PCM bit depth {other}-bit."));
        }
    }
    if out.is_empty() {
        return Err("Decoded WAV reel contains zero audio frames.".to_owned());
    }
    Ok((sample_rate, bits_per_sample, out))
}

impl VectraCraftGpuiApp {
    /// Opens the `VX-Voice Foundation Lab` modal on `tab` (`vx.foundation.open_voice_lab`) and
    /// guarantees the 300-DPI Dollar-Bill charts and 24-bit WAV listening reels exist on disk.
    pub fn open_vx_voice_foundation_lab(
        &mut self,
        tab: VxFoundationLabTab,
        cx: &mut Context<Self>,
    ) {
        self.open_menu = None;
        let _ = stage_kit_media_if_missing(Path::new(VX_VOICE_KIT_DEFAULT_ASSET_DIR));
        self.hub.vx_voice_lab.active_tab = tab;
        self.hub.active_modal = Some(ActiveWorkstationModal::VxVoiceFoundationLab);
        cx.notify();
    }

    /// Loads one of the 3 `VX_VOICE_LISTENING_REELS` (`24-bit / 48 kHz`) synchronously and seeks
    /// the workstation transport playhead + viewport directly to `cue_seconds`.
    pub fn audition_vx_voice_reel_at_cue(
        &mut self,
        reel_idx: usize,
        cue_seconds: f64,
        cx: &mut Context<Self>,
    ) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required before loading listening reels."
                    .to_owned(),
            );
            cx.notify();
            return;
        }
        let clamped_idx = reel_idx.min(VX_VOICE_LISTENING_REELS.len().saturating_sub(1));
        let reel = VX_VOICE_LISTENING_REELS[clamped_idx];
        let kit_dir = Path::new(VX_VOICE_KIT_DEFAULT_ASSET_DIR);
        if let Err(err) = stage_kit_media_if_missing(kit_dir) {
            self.error_banner = Some(format!("Failed to stage VX-Voice 24-bit reels: {err}"));
            cx.notify();
            return;
        }
        let wav_path = PathBuf::from(reel.relative_wav_path);
        let bytes = match fs::read(&wav_path) {
            Ok(b) => b,
            Err(err) => {
                self.error_banner = Some(format!("Unable to read {}: {err}", wav_path.display()));
                cx.notify();
                return;
            }
        };
        let (sr, bits, samples) = match decode_mono_pcm_riff_wav_f32(&bytes) {
            Ok(t) => t,
            Err(err) => {
                self.error_banner = Some(err);
                cx.notify();
                return;
            }
        };
        let art_id = self.session.allocate_artifact_id();
        let artifact = match AudioArtifact::new_mono(
            art_id,
            AudioOrigin::OriginalSource,
            sr,
            samples,
            None,
            format!("vx-voice-v3.2-{}", reel.id),
        ) {
            Ok(a) => a,
            Err(err) => {
                self.error_banner = Some(err);
                cx.notify();
                return;
            }
        };

        self.bridge.cancel_pending();
        let _ = self.transport.stop();
        self.bridge.clear_visuals();
        self.texture_cache.clear();
        let dur = artifact.duration_s().max(0.05);
        let safe_cue = if cue_seconds.is_finite() {
            cue_seconds.clamp(0.0, (dur - 0.02).max(0.0))
        } else {
            0.0
        };
        let label = reel.title.to_owned();
        let inspection =
            compute_import_inspection(&label, &artifact, 1, bits, "24-Bit Foundation Reel");
        let arc_for_vis = Arc::new(artifact.clone());
        self.session.load_source_artifact_with_inspection(
            wav_path,
            label,
            artifact,
            Some(inspection),
        );
        self.session.display.view_range = [0.0, dur];
        self.transport.seek(safe_cue, dur);
        let max_hz = self.session.display.display_max_hz;
        let _ = self.bridge.submit_overview_visual(arc_for_vis, max_hz);

        let cue_summary = reel
            .cues
            .iter()
            .find(|c| (c.cue_seconds - safe_cue).abs() < 0.05)
            .map_or(reel.subtitle, |c| c.stage_summary);
        self.hub.vx_voice_lab.active_reel_idx = clamped_idx;
        self.hub.vx_voice_lab.active_cue_seconds = safe_cue;
        self.hub.vx_voice_lab.active_cue_note =
            format!("{} @ {:.2}s — {}", reel.title, safe_cue, cue_summary);
        self.refresh_stage0_acoustic_routing_telemetry();
        self.error_banner = None;
        self.status_line = format!(
            "Loaded {} and cued transport to {:.2}s (press Space to play).",
            reel.title, safe_cue
        );
        cx.notify();
    }

    /// Runs `< 1%` CPU zero-AI Stage-0 acoustic content analysis (`analyze_audio_clip_for_engine_routing`)
    /// and clipped-plateau inspection (`count_clipped_plateaus`) on the active mono preview buffer,
    /// enforcing Architectural Firewall B by unlocking `Vocal Stroke Rescue` automatically on
    /// monophonic speech while locking `Vocal Stroke Rescue` off inline on polyphonic music or signaling tones.
    pub fn refresh_stage0_acoustic_routing_telemetry(&mut self) {
        let Some(art) = self
            .session
            .active_display_artifact()
            .or_else(|| self.session.source.clone())
        else {
            self.hub.vx_voice_lab.content_analysis = None;
            self.hub.vx_voice_lab.detected_clipped_plateaus = 0;
            self.hub.vx_voice_lab.auto_routing_lockout_note = None;
            return;
        };

        let report = analyze_audio_clip_for_engine_routing(&art.samples, art.sample_rate);
        let plateaus = count_clipped_plateaus(&art.samples);
        self.hub.vx_voice_lab.content_analysis = Some(report);
        self.hub.vx_voice_lab.detected_clipped_plateaus = plateaus;

        if report.allow_vocal_stroke_rescue {
            if !matches!(
                self.hub.vx_voice_lab.track_content_kind,
                VxTrackContentKind::IsolatedSpeechOrDialogue
                    | VxTrackContentKind::IsolatedVocalStem
            ) {
                self.hub.vx_voice_lab.track_content_kind =
                    VxTrackContentKind::IsolatedSpeechOrDialogue;
            }
            self.hub.vx_voice_lab.auto_routing_lockout_note = None;
        } else {
            match report.detected_class {
                VxDetectedAudioClass::PolyphonicInstrumentsOrMusic => {
                    self.hub.vx_voice_lab.track_content_kind =
                        VxTrackContentKind::PolyphonicInstrumentTrack;
                    self.hub.vx_voice_lab.auto_routing_lockout_note = Some(
                        "Firewall B: Polyphonic Music/Instruments detected — Vocal Stroke Rescue locked automatically to protect sustained chords; Universal C1 Crest De-Clip remains ready."
                            .to_owned(),
                    );
                }
                VxDetectedAudioClass::PureSignalingOrSynthTone => {
                    self.hub.vx_voice_lab.track_content_kind =
                        VxTrackContentKind::PolyphonicInstrumentTrack;
                    self.hub.vx_voice_lab.auto_routing_lockout_note = Some(
                        "Firewall B: Pure Signaling/Synth Tone detected — Vocal Stroke Rescue locked automatically to preserve dual-tone phase; Universal C1 Crest De-Clip remains ready."
                            .to_owned(),
                    );
                }
                VxDetectedAudioClass::Silence => {
                    self.hub.vx_voice_lab.auto_routing_lockout_note = Some(
                        "Stage-0 Acoustic Sensor: Silence detected (0 active frames above -42 dBFS)."
                            .to_owned(),
                    );
                }
                VxDetectedAudioClass::MonophonicHumanVoice => {
                    self.hub.vx_voice_lab.auto_routing_lockout_note = None;
                }
            }
        }
    }

    /// Runs `Universal C1 Crest De-Clip (Music & Voice)` (`vx.audio.toggle_universal_hermite_declip`)
    /// at Stage-0 Pre-Ingest / studio track conditioning (`128`-sample = `2.67 ms` @ `48 kHz`
    /// zero-lag aligned, `0.985` ceiling, stereo-linked constant scalar gain on stereo carriers,
    /// `0` mutations on unclipped music) with 48-step non-destructive Undo/Redo.
    pub fn apply_universal_hermite_declip(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        let Some(current_art) = self.session.active_display_artifact() else {
            let msg =
                "Load a music, instrument, or voice WAV before running Universal C1 Crest De-Clip."
                    .to_owned();
            self.hub.vx_voice_lab.last_rescue_status = Some(msg.clone());
            self.error_banner = Some(msg);
            cx.notify();
            return;
        };

        let prior_stereo = self.hub.active_carrier_stereo.clone();
        let (conditioned_mono, report) = if let Some((sr, left, right)) = &prior_stereo
            && !left.is_empty()
            && left.len() == right.len()
        {
            let frames = left.len();
            let mut interleaved_pcm = Vec::with_capacity(frames * 2);
            for idx in 0..frames {
                interleaved_pcm.push(left[idx]);
                interleaved_pcm.push(right[idx]);
            }
            let (declipped_interleaved, stereo_rep) =
                declip_stereo_interleaved_latency_aligned(&interleaved_pcm, 0.985);
            let mut out_l = Vec::with_capacity(frames);
            let mut out_r = Vec::with_capacity(frames);
            for pair in declipped_interleaved.chunks_exact(2) {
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
                declip_mono_latency_aligned(&current_art.samples, 0.985).0
            };
            self.hub.active_carrier_stereo = Some((*sr, out_l, out_r));
            (mono_fold, stereo_rep)
        } else {
            declip_mono_latency_aligned(&current_art.samples, 0.985)
        };

        let new_id = self.session.allocate_artifact_id();
        let next_artifact = match AudioArtifact::new_mono(
            new_id,
            AudioOrigin::OriginalSource,
            current_art.sample_rate,
            conditioned_mono,
            Some(current_art.id),
            "vx-universal-c1-hermite-declip".to_owned(),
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
            .unwrap_or_else(|| platform::temp_dir().join("vx-universal-declipped.wav"));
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

        let gain_db = 20.0 * report.stereo_linked_headroom_gain.max(1.0e-6).log10();
        let next_label = format!(
            "{cur_label} [Universal C1 De-Clip · {} plateaus · {gain_db:+.2} dB]",
            report.repaired_plateaus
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
        self.hub.vx_voice_lab.last_declip_report = Some(report);
        self.refresh_stage0_acoustic_routing_telemetry();
        self.mark_workstation_dirty("Universal C1 Crest De-Clip");

        let note = if report.repaired_plateaus == 0 {
            format!(
                "Universal C1 Crest De-Clip: 0 clipped plateaus detected — unclipped audio preserved bit-identical (+0.00 dB, {VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES}-sample aligned, SHA {sha_short})."
            )
        } else {
            format!(
                "Universal C1 Crest De-Clip: repaired {} clipped plateau(s), true peak {:.3} -> stereo-linked headroom {gain_db:+.2} dB (SHA {sha_short}).",
                report.repaired_plateaus, report.true_peak_before_trim
            )
        };
        self.hub.vx_voice_lab.last_rescue_status = Some(note.clone());
        self.error_banner = None;
        self.status_line = note;
        cx.notify();
    }

    /// Assembles and exports `VX_Voice_Foundation_OEM_Starter_Kit_v3_2.zip` (`13` entries,
    /// deterministic `STORE` PKZIP + IEEE 802.3 CRC-32 self-verification) once the dual-track
    /// license & Non-Safety-of-Life Peripheral Notice gate is unlocked (`vx.foundation.export_voice_oem_kit`).
    pub fn trigger_export_vx_voice_oem_kit_zip(&mut self, cx: &mut Context<Self>) {
        let gate = evaluate_foundation_download_gate(
            self.hub.vx_voice_lab.download_track,
            self.hub
                .vx_voice_lab
                .acknowledged_terms_and_peripheral_notice,
        );
        if !gate.allow_kit_zip_download {
            self.error_banner = Some(gate.status_banner.to_owned());
            self.open_vx_voice_foundation_lab(VxFoundationLabTab::LicensingAndOemKitZip, cx);
            return;
        }

        let readme_probe = [VxKitArchiveEntry {
            relative_path: "vx_voice_foundation_oem_kit_v3_2/README_START_HERE.md",
            payload: EMBEDDED_README_START_HERE.as_bytes(),
        }];
        if let Err(err) = build_deterministic_pkzip(&readme_probe) {
            self.error_banner = Some(format!("PKZIP deterministic self-check failed: {err:?}"));
            cx.notify();
            return;
        }

        let kit_dir = Path::new(VX_VOICE_KIT_DEFAULT_ASSET_DIR);
        let zip_bytes = match assemble_vx_voice_oem_starter_kit_zip(kit_dir) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.error_banner = Some(err);
                cx.notify();
                return;
            }
        };
        let verified_records = match parse_and_verify_pkzip_entries(&zip_bytes) {
            Ok(recs) => recs,
            Err(err) => {
                self.error_banner = Some(format!(
                    "Starter kit PKZIP CRC-32 self-verification failed: {err:?}"
                ));
                cx.notify();
                return;
            }
        };

        let target_path = platform::dialogs::save_session_file(VX_VOICE_OEM_KIT_ZIP_FILENAME)
            .unwrap_or_else(|| platform::temp_dir().join(VX_VOICE_OEM_KIT_ZIP_FILENAME));
        if let Err(err) = atomic_write_bytes(&target_path, &zip_bytes) {
            self.error_banner = Some(format!(
                "Atomic starter kit write failed for {}: {err}",
                target_path.display()
            ));
            cx.notify();
            return;
        }

        let receipt = format!(
            "Saved {} ({} entries, {:.2} MiB, SPDX {}, IEEE CRC-32 verified) -> {}",
            VX_VOICE_OEM_KIT_ZIP_FILENAME,
            verified_records.len(),
            (zip_bytes.len() as f64) / (1024.0 * 1024.0),
            gate.active_license_spdx,
            target_path.display()
        );
        self.hub.vx_voice_lab.last_kit_export_receipt = Some(receipt.clone());
        self.error_banner = None;
        self.status_line = receipt;
        cx.notify();
    }

    /// Runs `Vocal Stroke Rescue` (`vx.audio.toggle_vocal_stroke_rescue`) on the active voice clip
    /// strictly when `verify_vocal_stroke_rescue_stage` approves the selected track kind & stage,
    /// pushing a 48-step non-destructive undo snapshot prior to conditioning.
    pub fn apply_or_toggle_vocal_stroke_rescue(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        let kind = self.hub.vx_voice_lab.track_content_kind;
        let stage = self.hub.vx_voice_lab.pipeline_stage;
        if let Err(rejection) = verify_vocal_stroke_rescue_stage(kind, stage) {
            let msg = rejection.user_message().to_owned();
            self.hub.vx_voice_lab.last_rescue_status = Some(msg.clone());
            self.status_line = msg;
            cx.notify();
            return;
        }

        let Some(current_art) = self.session.active_display_artifact() else {
            let msg =
                "Load an isolated speech/vocal WAV or cue a 24-bit Foundation Lab reel before running Vocal Stroke Rescue."
                    .to_owned();
            self.hub.vx_voice_lab.last_rescue_status = Some(msg.clone());
            self.error_banner = Some(msg);
            cx.notify();
            return;
        };

        let profile = self.hub.vx_voice_lab.endpoint_profile;
        let conditioned = process_mono_voice_clip_latency_aligned(
            &current_art.samples,
            current_art.sample_rate,
            profile,
        );
        let new_id = self.session.allocate_artifact_id();
        let next_artifact = match AudioArtifact::new_mono(
            new_id,
            AudioOrigin::OriginalSource,
            current_art.sample_rate,
            conditioned,
            Some(current_art.id),
            format!("vx-voice-v3.2-rescue-{profile:?}"),
        ) {
            Ok(a) => a,
            Err(err) => {
                self.error_banner = Some(err);
                cx.notify();
                return;
            }
        };

        let cur_path = self
            .session
            .source_path
            .clone()
            .unwrap_or_else(|| platform::temp_dir().join("vx-voice-rescued.wav"));
        let cur_label = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "Voice Clip".to_owned());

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
                stereo_carrier: self.hub.active_carrier_stereo.clone(),
            });
        self.hub.vx_voice_lab.rescue_undo_future.clear();

        let next_label = format!(
            "{} [VX-Voice v3.2 {}]",
            cur_label,
            vx_endpoint_profile_label(profile)
        );
        let arc_for_vis = Arc::new(next_artifact.clone());
        let sha_short = short_sha_prefix(&next_artifact.sha256, 12);
        let frames = next_artifact.frames;
        self.bridge.cancel_pending();
        let _ = self.transport.stop();
        self.session
            .load_source_artifact(cur_path, next_label, next_artifact);
        self.session.display.take = DisplayTake::Original;
        let max_hz = self.session.display.display_max_hz;
        let _ = self.bridge.submit_overview_visual(arc_for_vis, max_hz);
        self.refresh_stage0_acoustic_routing_telemetry();
        self.mark_workstation_dirty("VX-Voice v3.2 Vocal Stroke Rescue");

        let note = format!(
            "Applied VX-Voice v3.2 Vocal Stroke Rescue ({frames} frames, {VX_TOTAL_LATENCY_SAMPLES}-sample zero-lag aligned, SHA {sha_short})."
        );
        self.hub.vx_voice_lab.last_rescue_status = Some(note.clone());
        self.error_banner = None;
        self.status_line = note;
        cx.notify();
    }

    /// Restores the prior pre-conditioned buffer from the 48-step Stage-0 conditioning undo ring.
    pub fn undo_vocal_stroke_rescue(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(prev) = self.hub.vx_voice_lab.rescue_undo_past.pop() else {
            return false;
        };
        if let Some(cur) = self.session.active_display_artifact() {
            let cur_path = self
                .session
                .source_path
                .clone()
                .unwrap_or_else(|| prev.path.clone());
            let cur_label = self
                .session
                .source_name
                .clone()
                .unwrap_or_else(|| "Audio Clip".to_owned());
            if self.hub.vx_voice_lab.rescue_undo_future.len() >= VOCAL_RESCUE_UNDO_CAPACITY {
                self.hub.vx_voice_lab.rescue_undo_future.remove(0);
            }
            self.hub
                .vx_voice_lab
                .rescue_undo_future
                .push(VocalRescueRevision {
                    path: cur_path,
                    label: cur_label,
                    artifact: cur,
                    stereo_carrier: self.hub.active_carrier_stereo.clone(),
                });
        }
        self.hub.active_carrier_stereo = prev.stereo_carrier;
        let restored = (*prev.artifact).clone();
        let vis_arc = Arc::clone(&prev.artifact);
        self.bridge.cancel_pending();
        let _ = self.transport.stop();
        self.session
            .load_source_artifact(prev.path, prev.label, restored);
        let max_hz = self.session.display.display_max_hz;
        let _ = self.bridge.submit_overview_visual(vis_arc, max_hz);
        self.refresh_stage0_acoustic_routing_telemetry();
        let msg = "Undo restored pre-conditioned Stage-0 audio buffer.".to_owned();
        self.hub.vx_voice_lab.last_rescue_status = Some(msg.clone());
        self.status_line = msg;
        cx.notify();
        true
    }

    /// Re-applies the next conditioned buffer from the 48-step Stage-0 conditioning redo ring.
    pub fn redo_vocal_stroke_rescue(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(next) = self.hub.vx_voice_lab.rescue_undo_future.pop() else {
            return false;
        };
        if let Some(cur) = self.session.active_display_artifact() {
            let cur_path = self
                .session
                .source_path
                .clone()
                .unwrap_or_else(|| next.path.clone());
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
                    path: cur_path,
                    label: cur_label,
                    artifact: cur,
                    stereo_carrier: self.hub.active_carrier_stereo.clone(),
                });
        }
        self.hub.active_carrier_stereo = next.stereo_carrier;
        let restored = (*next.artifact).clone();
        let vis_arc = Arc::clone(&next.artifact);
        self.bridge.cancel_pending();
        let _ = self.transport.stop();
        self.session
            .load_source_artifact(next.path, next.label, restored);
        let max_hz = self.session.display.display_max_hz;
        let _ = self.bridge.submit_overview_visual(vis_arc, max_hz);
        self.refresh_stage0_acoustic_routing_telemetry();
        let msg = "Redo restored conditioned Stage-0 audio buffer.".to_owned();
        self.hub.vx_voice_lab.last_rescue_status = Some(msg.clone());
        self.status_line = msg;
        cx.notify();
        true
    }
}
