// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-Handle `.dslibrary` & Loose-WAV Folder Mount, Cold Micro-Burst Audition,
//! Equal-Depth `-16.0 LUFS` Studio Canvas Re-Record, Locked Two-Take A/B Export,
//! 6-Container Dual-Codec Export, and Timeline Marker Controllers.

#![forbid(unsafe_code)]

use super::*;
use std::path::Path;
use vectracraft_mono::app_session::{AudioArtifact, AudioOrigin};
use vectracraft_mono::equal_depth_canvas::{
    EqualDepthConfig, apply_dynamic_velocity_blend, build_locked_two_take_ab_wav_24bit,
    rerecord_to_equal_depth_studio_canvas,
};
use vectracraft_mono::ingest_router::{IngestPolicy, route_incoming_audio_asset};
use vectracraft_mono::report_export::atomic_write_bytes;
use vectracraft_mono::soft_track_rerecorder::rerecord_soft_track_to_24bit_headroom;
use vectracraft_mono::vx_codec::{
    DsPreflightError, PrecomputedMcltKernel1024, WaveImageTier, build_mixed_pkzip_dslibrary,
    lift_stereo_zone_to_flat_arena, mount_loose_wav_folder_zero_handle,
    mount_pkzip_dslibrary_zero_handle, stream_cold_note_on_first_block,
    warm_zone_from_onset_into_lru,
};

impl VectraCraftGpuiApp {
    /// Mounts a loose `.wav` / `.sfz` sample folder with zero retained file descriptors (`Laws 45–47`).
    pub fn mount_folder_zero_copy(&mut self, folder: &Path) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before mounting sample folders."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let fd_before = count_open_file_descriptors();
        match mount_loose_wav_folder_zero_handle(folder) {
            Ok((mut discovered, scanned_bytes)) => {
                let base_id = self.hub.virtual_mount.zones.len();
                for (offset, zone) in discovered.iter_mut().enumerate() {
                    zone.zone_id = base_id + offset;
                }
                let added = discovered.len();
                self.hub.virtual_mount.zones.extend(discovered);
                self.hub.virtual_mount.total_header_bytes_scanned += scanned_bytes;
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.baseline_open_fds = fd_after;
                if added > 0 {
                    self.hub.active_mounted_zone_idx = base_id;
                    self.audition_mounted_zone_cold_microburst(base_id);
                }
                self.status_line = format!(
                    "Zero-Copy Mount ({}): +{added} zone(s), {} B headers scanned, Open FDs retained: {}.",
                    folder.display(),
                    scanned_bytes,
                    self.hub.retained_mount_open_fds
                );
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Zero-Copy folder mount refused for {}: {err:?}",
                    folder.display()
                ));
            }
        }
        self.request_repaint();
    }

    /// Mounts a `STORE` + `DEFLATE` PKZIP `.dslibrary` archive via `EOCD` Central Directory scan
    /// without extracting files to disk or retaining open file descriptors (`Law 47`).
    pub fn mount_dslibrary_archive_zero_copy(&mut self, archive_path: &Path) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before mounting .dslibrary archives."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let fd_before = count_open_file_descriptors();
        match mount_pkzip_dslibrary_zero_handle(archive_path) {
            Ok(mut discovered) => {
                let base_id = self.hub.virtual_mount.zones.len();
                for (offset, zone) in discovered.iter_mut().enumerate() {
                    zone.zone_id = base_id + offset;
                }
                let added = discovered.len();
                self.hub.virtual_mount.zones.extend(discovered);
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.baseline_open_fds = fd_after;
                if added > 0 {
                    self.hub.active_mounted_zone_idx = base_id;
                    self.audition_mounted_zone_cold_microburst(base_id);
                }
                self.status_line = format!(
                    "Zero-Copy .dslibrary Mount ({}): +{added} zone(s), Open FDs retained: {}.",
                    archive_path.display(),
                    self.hub.retained_mount_open_fds
                );
                self.error_banner = None;
            }
            Err(DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                self.error_banner = Some(format!(
                    "Refused DRM-encrypted .dsproduct ({}): {msg}",
                    archive_path.display()
                ));
            }
            Err(other) => {
                self.error_banner = Some(format!(
                    "Zero-Copy .dslibrary mount failed for {}: {other:?}",
                    archive_path.display()
                ));
            }
        }
        self.request_repaint();
    }

    pub fn trigger_mount_loose_folder_zero_copy(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before mounting sample folders."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            self.mount_folder_zero_copy(&dir);
        }
    }

    pub fn trigger_mount_dslibrary_zero_copy(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before mounting .dslibrary archives."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(path) = crate::app::host_dialogs::pick_sampler_or_library_file() {
            self.mount_dslibrary_archive_zero_copy(&path);
        }
    }

    /// Streams the `Law 46` Causal `1,024`-Frame First-Block Micro-Burst for `zone_idx`, warms the
    /// remaining tail into `BoundedWaveImageLruCache`, and lifts stereo/mono audio into the 4-buffer
    /// `FlatStereoZoneArena` (`Law 47`).
    pub fn audition_mounted_zone_cold_microburst(&mut self, zone_idx: usize) {
        let Some(zone) = self.hub.virtual_mount.zones.get(zone_idx).cloned() else {
            self.error_banner = Some("No mounted virtual zone at requested index.".to_owned());
            self.request_repaint();
            return;
        };
        let fd_before = count_open_file_descriptors();
        let tier = WaveImageTier::TierBQ15BlockFloat;
        match stream_cold_note_on_first_block(&zone, 0, tier, &mut self.hub.wave_image_lru) {
            Ok(burst) => {
                let _ = warm_zone_from_onset_into_lru(&zone, 0, tier, &mut self.hub.wave_image_lru);
                let left = burst
                    .first_block_planar
                    .first()
                    .cloned()
                    .unwrap_or_default();
                let right = if burst.first_block_planar.len() > 1 {
                    burst.first_block_planar[1].clone()
                } else {
                    left.clone()
                };
                if !left.is_empty() {
                    let kernel = PrecomputedMcltKernel1024::new();
                    let arena = lift_stereo_zone_to_flat_arena(
                        zone.label.clone(),
                        zone.midi_root,
                        zone.bits_per_sample,
                        &left,
                        &right,
                        zone.sample_rate,
                        &kernel,
                    );
                    self.hub.last_flat_arena = Some(arena);
                }
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.active_mounted_zone_idx = zone_idx;
                self.status_line = format!(
                    "Law 46 Micro-Burst ({}) · {} src frames read · LRU {:.2} / {:.0} MB · Open FDs: {}.",
                    zone.label,
                    burst.frames_read_from_source,
                    (self.hub.wave_image_lru.current_ram_bytes as f64) / (1024.0 * 1024.0),
                    (self.hub.wave_image_lru.max_ram_bytes as f64) / (1024.0 * 1024.0),
                    self.hub.retained_mount_open_fds
                );
                self.hub.last_microburst_receipt = Some(burst);
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Cold Note-On micro-burst failed for {}: {err:?}",
                    zone.label
                ));
            }
        }
        self.request_repaint();
    }

    /// Runs an in-memory + temp-archive self-test verifying mixed `STORE` + `DEFLATE` `.dslibrary`
    /// Zero-Handle mounting, `Law 46` `1,024`-frame causal micro-burst, `BoundedWaveImageLruCache`,
    /// and 4-buffer `FlatStereoZoneArena` with `0` retained open file descriptors.
    pub fn run_zero_handle_dslibrary_selftest(&mut self) {
        let sr = 48_000_u32;
        let frames = 4_096_usize;
        let mut pcm_i16 = Vec::with_capacity(frames);
        for n in 0..frames {
            let t = (n as f64) / f64::from(sr);
            let env = (-3.2 * t).exp();
            let s = (0.45 * env * (std::f64::consts::TAU * 220.0 * t).sin() * 32767.0)
                .round()
                .clamp(-32767.0, 32767.0) as i16;
            pcm_i16.push(s);
        }
        let wav_bytes = build_minimal_riff_wav_16bit(&pcm_i16, sr, 1);
        let dspreset_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<DecentSampler minVersion="1.0.0">
  <groups>
    <group>
      <sample path="Samples/A3_pp.wav" rootNote="57" loNote="55" hiNote="59" loVel="1" hiVel="64"/>
      <sample path="Samples/A3_ff.wav" rootNote="57" loNote="55" hiNote="59" loVel="65" hiVel="127"/>
    </group>
  </groups>
</DecentSampler>"#;
        let pkzip_bytes = build_mixed_pkzip_dslibrary(&[
            ("ConcertGrand.dspreset", dspreset_xml, true),
            ("Samples/A3_pp.wav", &wav_bytes, false),
            ("Samples/A3_ff.wav", &wav_bytes, true),
        ]);
        let temp_archive = std::env::temp_dir().join(format!(
            "vectracraft-zero-handle-selftest-{}.dslibrary",
            std::process::id()
        ));
        match atomic_write_bytes(&temp_archive, &pkzip_bytes) {
            Ok(()) => {
                self.mount_dslibrary_archive_zero_copy(&temp_archive);
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Could not stage self-test .dslibrary archive: {err}"
                ));
                self.request_repaint();
            }
        }
    }

    pub(crate) fn build_active_universal_wav(&self) -> Option<UniversalWav> {
        let src = self.session.source.as_ref()?;
        let bits = self
            .session
            .import_inspection
            .as_ref()
            .map(|info| {
                if info.sample_format_label.contains("24") {
                    24_u16
                } else if info.sample_format_label.contains("32") {
                    32_u16
                } else {
                    16_u16
                }
            })
            .unwrap_or(16_u16);
        let ch: Vec<f64> = src
            .samples
            .iter()
            .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
            .collect();
        Some(UniversalWav {
            channels: 2,
            sample_rate: src.sample_rate,
            bits_per_sample: bits,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![ch.clone(), ch],
        })
    }

    fn commit_blended_equal_depth_preview(&mut self) {
        let Some(res) = &self.hub.equal_depth_result else {
            return;
        };
        let blended = apply_dynamic_velocity_blend(
            &res.out_channels,
            res.receipt.original_capture_gain_offset_db,
            self.hub.velocity_offset_blend,
        );
        let Some(mono_ch) = blended.first() else {
            return;
        };
        if mono_ch.is_empty() {
            return;
        }
        let mono_f32: Vec<f32> = mono_ch
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
        let parent_id = self.session.source.as_ref().map(|a| a.id);
        let next_id = self.session.allocate_artifact_id();
        let digest = format!(
            "law49-equal-depth-lufs-{:.1}-blend-{:.3}",
            res.receipt.out_lufs_active, self.hub.velocity_offset_blend
        );
        if let Ok(art) = AudioArtifact::new_mono(
            next_id,
            AudioOrigin::PostDryCapture,
            res.sample_rate,
            mono_f32,
            parent_id,
            digest,
        ) {
            let _ = self.session.stage_equal_depth_candidate_preview(art);
        }
    }

    /// Runs `route_incoming_audio_asset`, `rerecord_to_equal_depth_studio_canvas` (`Law 49`),
    /// `rerecord_soft_track_to_24bit_headroom` (`Law 48`), and `lift_stereo_zone_to_flat_arena`
    /// (`Law 47`) on the active source take, staging `Take 2 (Equal-Depth 24-Bit Re-Record)`.
    pub fn run_equal_depth_studio_rerecord(&mut self) {
        let Some(raw_wav) = self.build_active_universal_wav() else {
            self.error_banner = Some(
                "Load a WAV or Built-in Six-Note Ref before running Equal-Depth 24-Bit Re-Record."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        };
        let source_label = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "active_take.wav".to_owned());
        let policy = IngestPolicy {
            label: source_label.clone(),
            prefer_zero_copy_mount: false,
            ..IngestPolicy::default()
        };
        let route = route_incoming_audio_asset(&raw_wav, policy);
        let cfg = EqualDepthConfig {
            label: source_label.clone(),
            ..EqualDepthConfig::default()
        };
        let eq_res = rerecord_to_equal_depth_studio_canvas(&raw_wav, cfg);
        let soft_res = rerecord_soft_track_to_24bit_headroom(&raw_wav, -2.20, None);

        let left_f32: Vec<f32> = eq_res
            .out_channels
            .first()
            .map(|c| c.iter().map(|&v| v as f32).collect())
            .unwrap_or_default();
        let right_f32: Vec<f32> = if eq_res.out_channels.len() > 1 {
            eq_res.out_channels[1].iter().map(|&v| v as f32).collect()
        } else {
            left_f32.clone()
        };
        if !left_f32.is_empty() {
            let kernel = PrecomputedMcltKernel1024::new();
            let arena = lift_stereo_zone_to_flat_arena(
                source_label,
                60,
                24,
                &left_f32,
                &right_f32,
                eq_res.sample_rate,
                &kernel,
            );
            self.hub.last_flat_arena = Some(arena);
        }

        let summary = format!(
            "{} · {}b container -> {:.2} true bits (Δ={:.1} LSB) · {:.1} -> {:.1} LUFS · Peel {:.1}% · Soft Adv {:+.1} dB",
            route.mode.badge_label(),
            eq_res.receipt.container_bits,
            eq_res.receipt.detected_true_bits,
            eq_res.receipt.detected_quantum_lsb,
            eq_res.receipt.raw_lufs_active,
            eq_res.receipt.out_lufs_active,
            eq_res.receipt.peel_strength_pct,
            soft_res.diagnostics.hiss_advantage_over_fader_db
        );
        self.hub.equal_depth_raw_wav = Some(raw_wav);
        self.hub.equal_depth_result = Some(eq_res);
        self.hub.soft_track_result = Some(soft_res);
        self.hub.ingest_route_receipt = Some(route);
        self.commit_blended_equal_depth_preview();
        self.hub.equal_depth_take_two_active = true;
        self.select_take(DisplayTake::CandidatePreview);
        self.mark_workstation_dirty("Equal-Depth 24-Bit Studio Re-Record");
        self.status_line = summary;
        self.error_banner = None;
        self.request_repaint();
    }

    /// Switches sample-accurately between `Take 1 (Untouched Raw)` and
    /// `Take 2 (Equal-Depth 24-Bit Re-Record)` in the Center-Pane canvas.
    pub fn select_locked_equal_depth_ab_take(&mut self, take_two: bool) {
        if take_two && self.hub.equal_depth_result.is_none() {
            self.run_equal_depth_studio_rerecord();
            return;
        }
        self.hub.equal_depth_take_two_active = take_two;
        if take_two {
            self.commit_blended_equal_depth_preview();
            self.select_take(DisplayTake::CandidatePreview);
            self.status_line =
                "Locked A/B Audition: Take 2 (Equal-Depth 24-Bit Re-Record) active.".to_owned();
        } else {
            self.select_take(DisplayTake::Original);
            self.status_line = "Locked A/B Audition: Take 1 (Untouched Raw) active.".to_owned();
        }
        self.request_repaint();
    }

    /// Updates the Right-Pane `Dynamic Velocity Blend` (`0%` consistent `-16.0 LUFS` Studio Canvas
    /// `<->` `100%` Original Capture Dynamic Spread) in `32-bit` floating point without re-introducing
    /// preamp hiss or low-bit quantization grit (`Law 49`).
    pub fn set_equal_depth_velocity_blend(&mut self, blend_0_to_1: f64) {
        let clamped = if blend_0_to_1.is_finite() {
            blend_0_to_1.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.hub.velocity_offset_blend = clamped;
        if self.hub.equal_depth_result.is_some() {
            self.commit_blended_equal_depth_preview();
            if self.hub.equal_depth_take_two_active {
                self.select_take(DisplayTake::CandidatePreview);
            }
        }
        self.request_repaint();
    }

    /// Exports a locked Two-Take `24-Bit` stereo A/B `.wav` (`Take 1 = Untouched Raw`,
    /// `Take 2 = Equal-Depth 24-Bit Re-Record`, aligned at playable onset frame `n0`).
    pub fn export_locked_two_take_ab_to_path(&mut self, dest_path: &Path) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before exporting audio."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let target_buf = dest_path.to_path_buf();
        if let Err(err) = self
            .session
            .preflight_export_paths(std::slice::from_ref(&target_buf))
        {
            self.error_banner = Some(err);
            self.request_repaint();
            return;
        }
        if self.hub.equal_depth_result.is_none() || self.hub.equal_depth_raw_wav.is_none() {
            self.run_equal_depth_studio_rerecord();
        }
        let (Some(raw_wav), Some(eq_res)) =
            (&self.hub.equal_depth_raw_wav, &self.hub.equal_depth_result)
        else {
            self.error_banner =
                Some("Load a source take before exporting Locked Two-Take A/B WAV.".to_owned());
            self.request_repaint();
            return;
        };
        let gap_frames = (eq_res.sample_rate.clamp(8_000, 384_000) as usize) / 4;
        let wav_bytes = build_locked_two_take_ab_wav_24bit(raw_wav, eq_res, None, gap_frames);
        match atomic_write_bytes(dest_path, &wav_bytes) {
            Ok(()) => {
                let note = format!(
                    "Exported Locked 2-Take 24-Bit A/B WAV (Take 1 Raw -> Take 2 Re-Record @ n0={}, {} bytes) -> {}",
                    eq_res.receipt.playable_onset_frame,
                    wav_bytes.len(),
                    dest_path.display()
                );
                self.hub.last_two_take_export_note = Some(note.clone());
                self.status_line = note;
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Two-Take A/B WAV write failed: {err}"));
            }
        }
        self.request_repaint();
    }

    pub fn trigger_locked_two_take_ab_export_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before exporting audio."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let stem =
            sanitize_export_filename_stem(self.session.source_name.as_deref(), "vectracraft_take");
        let default_name = format!("{stem}_take1_raw_vs_take2_equal_depth_24bit.wav");
        if let Some(dest) = crate::app::host_dialogs::save_wav_file(&default_name) {
            self.export_locked_two_take_ab_to_path(&dest);
        }
    }

    /// Exports the active take to `dest_path` using the chosen 5-Container Dual-Codec carrier
    /// (`.wav`, `.bw64`, `.flac`, `.aiff`, `.m4a`, `.vxpack`) and 3-Tier DRM-Free `ExportTier`.
    pub fn export_dual_codec_to_path(&mut self, dest_path: &Path) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before exporting audio."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let target_buf = dest_path.to_path_buf();
        if let Err(err) = self
            .session
            .preflight_export_paths(std::slice::from_ref(&target_buf))
        {
            self.error_banner = Some(err);
            self.request_repaint();
            return;
        }
        let Some(art) = self
            .session
            .capture
            .clone()
            .filter(|_| !self.session.capture_stale)
            .or_else(|| self.session.dry.clone())
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load or synthesize a take before running Dual-Codec Export.".to_owned());
            self.request_repaint();
            return;
        };
        let (layers, dur_ticks) = if self.hub.flatten_layers.is_empty() {
            build_live_canvas_layers(self)
        } else {
            let resolved_ticks = resolve_vector_layers_duration_ticks(
                &self.hub.flatten_layers,
                Some(art.duration_s()),
            );
            (self.hub.flatten_layers.clone(), resolved_ticks)
        };
        let rosetta_id = self.session.resolved_book_prior().id;
        match build_dual_codec_or_tier_bytes(
            &art.samples,
            art.sample_rate,
            &layers,
            dur_ticks,
            self.hub.export_container,
            self.hub.default_export_tier,
            rosetta_id,
        ) {
            Ok((bytes, desc)) => match atomic_write_bytes(dest_path, &bytes) {
                Ok(()) => {
                    let msg = format!(
                        "Exported {} ({} bytes) -> {}",
                        desc,
                        bytes.len(),
                        dest_path.display()
                    );
                    self.hub.last_export_summary = Some(msg.clone());
                    self.status_line = msg;
                    self.error_banner = None;
                }
                Err(err) => {
                    self.error_banner = Some(format!("Atomic export write failed: {err}"));
                }
            },
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        self.request_repaint();
    }

    pub fn trigger_dual_codec_export_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before exporting audio."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            let ext = self.hub.export_container.extension();
            let stem = sanitize_export_filename_stem(
                self.session.source_name.as_deref(),
                "vectracraft_take",
            );
            let out_path = dir.join(format!("{stem}_dual.{ext}"));
            self.export_dual_codec_to_path(&out_path);
        }
    }

    /// Adds a timeline `SessionMarker` (`Onset`, `SurgicalRegion`, `UncertainFrame`, or `CuePoint`)
    /// at the current selection span or playhead position for DAW interchange export.
    pub fn add_timeline_marker_at_focus(&mut self) {
        let (start_s, duration_s) = match self.session.selection {
            Some([a, b]) if a.is_finite() && b.is_finite() => {
                let lo = a.min(b).max(0.0);
                let hi = a.max(b).max(lo);
                let span = hi - lo;
                (lo, if span.is_finite() { span } else { 0.0 })
            }
            _ => {
                let cur = self.transport.cursor_secs();
                (if cur.is_finite() { cur.max(0.0) } else { 0.0 }, 0.0)
            }
        };
        let idx = self.hub.custom_markers.len() + 1;
        let kind = self.hub.draft_marker_kind;
        let marker = SessionMarker {
            name: format!("{} #{idx}", kind.label()),
            start_s,
            duration_s,
            kind,
            comment: "User timeline flag".to_owned(),
        };
        self.hub.custom_markers.push(marker);
        self.mark_workstation_dirty("Add Timeline Marker");
        self.status_line = format!(
            "Added {} marker at {start_s:.3}s ({} user marker(s) queued for DAW export).",
            kind.label(),
            self.hub.custom_markers.len()
        );
        self.request_repaint();
    }

    pub fn cycle_draft_marker_kind(&mut self) {
        self.hub.draft_marker_kind = match self.hub.draft_marker_kind {
            MarkerKind::CuePoint => MarkerKind::Onset,
            MarkerKind::Onset => MarkerKind::SurgicalRegion,
            MarkerKind::SurgicalRegion => MarkerKind::UncertainFrame,
            MarkerKind::UncertainFrame => MarkerKind::CuePoint,
        };
        self.request_repaint();
    }

    pub(crate) fn stage_volume_v_preview_samples(
        &mut self,
        sample_rate: u32,
        left_f32: &[f32],
        right_f32: &[f32],
        digest: String,
    ) {
        let n = left_f32.len().min(right_f32.len());
        if n == 0 {
            return;
        }
        let mono_f32: Vec<f32> = left_f32[..n]
            .iter()
            .zip(right_f32[..n].iter())
            .map(|(&l, &r)| {
                let v = 0.5 * (l + r);
                if v.is_finite() { v } else { 0.0 }
            })
            .collect();
        let parent_id = self.session.source.as_ref().map(|a| a.id);
        let next_id = self.session.allocate_artifact_id();
        if let Ok(art) = AudioArtifact::new_mono(
            next_id,
            AudioOrigin::PostDryCapture,
            sample_rate.clamp(8_000, 384_000),
            mono_f32,
            parent_id,
            digest,
        ) {
            let _ = self.session.stage_equal_depth_candidate_preview(art);
        }
    }

    pub(crate) fn active_stereo_f32(&self) -> Option<(u32, Vec<f32>, Vec<f32>)> {
        let art = self
            .session
            .capture
            .as_ref()
            .filter(|_| !self.session.capture_stale)
            .or(self.session.dry.as_ref())
            .or(self.session.source.as_ref())?;
        let ch: Vec<f32> = art
            .samples
            .iter()
            .map(|&s| if s.is_finite() { s } else { 0.0 })
            .collect();
        if ch.is_empty() {
            return None;
        }
        Some((art.sample_rate.clamp(8_000, 384_000), ch.clone(), ch))
    }
}
