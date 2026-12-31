// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Blind Before/After technical report and universal DAW interchange bundle export
//! commands for `VectraCraftGpuiApp`.

#![forbid(unsafe_code)]

use super::{UtilityOutcome, VectraCraftGpuiApp};
use vectracraft_mono::daw_bridge::{self, InterchangeExportRequest, StemTrack};
use vectracraft_mono::report_export;
use vectracraft_mono::technical_report;

impl VectraCraftGpuiApp {
    /// Generate blind Before/After technical report & PDF/Markdown off the UI thread (Audit M05, H02).
    pub fn trigger_export_report_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required before exporting blind reports."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(path) = crate::app::host_dialogs::save_report_file("vectracraft_report.pdf") {
            if let Err(err) = self
                .session
                .preflight_export_paths(std::slice::from_ref(&path))
            {
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
            let Some(source) = self.session.source.clone() else {
                self.error_banner =
                    Some("Load a reference WAV before exporting a report.".to_owned());
                self.request_repaint();
                return;
            };
            let (after_art, stage_label) = match (&self.session.capture, self.session.capture_stale)
            {
                (Some(cap), false) => (cap.clone(), "Stages 1-5 Current Capture".to_owned()),
                _ => match &self.session.dry {
                    Some(dry) => (dry.clone(), "Stage 1/2 Dry Regeneration".to_owned()),
                    None => {
                        self.error_banner = Some(
                            "Run Stage 1 Dry Regeneration before exporting a blind Before/After report."
                                .to_owned(),
                        );
                        self.request_repaint();
                        return;
                    }
                },
            };
            let input_title = self
                .session
                .source_name
                .clone()
                .unwrap_or_else(|| "VectraCraft Reference".to_owned());
            let path_for_job = path.clone();
            self.error_banner = None;
            self.status_line = format!(
                "Generating blind report off-thread to {}...",
                path.display()
            );
            if let Err(err) = self.bridge.submit_utility_job(move || {
                let res = technical_report::build_technical_report(
                    &source.samples,
                    &after_art.samples,
                    source.sample_rate,
                    &input_title,
                    &stage_label,
                )
                .map_err(|e| e.to_string())
                .and_then(|report| {
                    let fmt = match path_for_job.extension().and_then(|e| e.to_str()) {
                        Some(ext) if ext.eq_ignore_ascii_case("pdf") => "pdf",
                        Some(ext) if ext.eq_ignore_ascii_case("docx") => "docx",
                        _ => "markdown",
                    };
                    report_export::export_report(&report, &path_for_job, fmt)
                        .map_err(|e| e.to_string())
                });
                UtilityOutcome::ReportExported {
                    dir: path_for_job,
                    result: res,
                }
            }) {
                self.error_banner = Some(err);
            }
            self.request_repaint();
        }
    }

    /// Export verified DAW interchange bundle off the UI thread (Audit M05, H02, H04).
    pub fn trigger_export_daw_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required before exporting DAW bundles."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            let Some(dry) = self.session.dry.clone() else {
                self.error_banner =
                    Some("Run Stage 1 Dry Regeneration before exporting a DAW bundle.".to_owned());
                self.request_repaint();
                return;
            };
            let cap_opt = if !self.session.capture_stale {
                self.session.capture.clone()
            } else {
                None
            };
            let include_capture = cap_opt.is_some();
            let mut stem_slugs: Vec<&str> = if include_capture {
                vec!["dry", "capture"]
            } else {
                vec!["dry"]
            };
            let cached_stems_opt = self.session.active_cached_hdr_stems_for_daw_export();
            let include_removed_air = self.session.daw_export_include_removed_air();
            if cached_stems_opt.is_some() {
                stem_slugs.extend_from_slice(&daw_bridge::VECTOR_STEM_SLUGS);
                if include_removed_air {
                    stem_slugs.push(daw_bridge::VECTOR_REMOVED_AIR_SLUG);
                }
            }
            if let Err(err) =
                self.session
                    .preflight_daw_bundle_export(&dir, self.daw_target, &stem_slugs)
            {
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
            let engine_snap = match self.session.exported_engine_state_snapshot(include_capture) {
                Ok(snap) => snap,
                Err(err) => {
                    self.error_banner = Some(err);
                    self.request_repaint();
                    return;
                }
            };
            let perf = self.session.performance.clone();
            let vector_pins = self.session.vector_region_pins().to_vec();
            let custom_markers = self.hub.custom_markers.clone();
            let title = self
                .session
                .source_name
                .clone()
                .unwrap_or_else(|| "VectraCraft Session".to_owned());
            let producing_source_id = self
                .session
                .dry_producing_config
                .as_ref()
                .map(|c| c.source_id.as_str())
                .unwrap_or_else(|| self.session.current_source_entry().id.as_str());
            let sig_note = format!(
                "source_id={} dry_sha256={} capture_included={}",
                producing_source_id, dry.sha256, include_capture
            );
            let target = self.daw_target;
            let bit_depth = self.daw_bit_depth;
            let protected_src = self
                .session
                .original_source_path
                .clone()
                .or_else(|| self.session.source_path.clone());
            let target_name = target.display_name().to_owned();
            let dir_for_job = dir.clone();
            self.error_banner = None;
            self.status_line = format!(
                "Exporting {target_name} DAW bundle off-thread to {}...",
                dir.display()
            );
            if let Err(err) = self.bridge.submit_utility_job(move || {
                let mut stems = vec![StemTrack {
                    name: "Stage 1-2 Dry Regeneration",
                    slug: "dry",
                    samples: &dry.samples,
                }];
                if let Some(cap) = &cap_opt {
                    stems.push(StemTrack {
                        name: "Stages 3-5 Capture",
                        slug: "capture",
                        samples: &cap.samples,
                    });
                }
                if let Some(cached_stems) = cached_stems_opt.as_deref() {
                    stems.extend(daw_bridge::vector_stem_tracks_from_cached(
                        cached_stems,
                        include_removed_air,
                    ));
                }
                let mut markers =
                    daw_bridge::markers_from_performance_and_pins(perf.as_deref(), &vector_pins);
                markers.extend(custom_markers);
                let req = InterchangeExportRequest {
                    session_title: &title,
                    sample_rate: dry.sample_rate,
                    bit_depth,
                    target,
                    stems: &stems,
                    markers: &markers,
                    engine_state: Some(&engine_snap),
                    source_signature_note: Some(&sig_note),
                };
                let res = daw_bridge::export_for_editor_protected(
                    &dir_for_job,
                    &req,
                    protected_src.as_deref(),
                )
                .map_err(|e| e.to_string());
                UtilityOutcome::DawBundleExported {
                    dir: dir_for_job,
                    target_name,
                    result: res,
                }
            }) {
                self.error_banner = Some(err);
            }
            self.request_repaint();
        }
    }

    /// Generate a strictly blind Before/After technical report and write the report atomically to PDF or Markdown.
    #[cfg(test)]
    #[cfg(test)]
    pub fn export_technical_report_to_path(&mut self, out_path: &std::path::Path) {
        if let Err(err) = self
            .session
            .preflight_export_paths(&[out_path.to_path_buf()])
        {
            self.error_banner = Some(err);
            self.request_repaint();
            return;
        }
        let Some(source) = self.session.source.as_ref() else {
            self.error_banner = Some("Load a reference WAV before exporting a report.".to_owned());
            self.request_repaint();
            return;
        };
        let (after_art, stage_label) = match (&self.session.capture, self.session.capture_stale) {
            (Some(cap), false) => (cap.clone(), "Stages 1-5 Current Capture"),
            _ => match &self.session.dry {
                Some(dry) => (dry.clone(), "Stage 1/2 Dry Regeneration"),
                None => {
                    self.error_banner = Some(
                        "Run Stage 1 Dry Regeneration before exporting a blind Before/After report."
                            .to_owned(),
                    );
                    self.request_repaint();
                    return;
                }
            },
        };
        let input_title = self
            .session
            .source_name
            .as_deref()
            .unwrap_or("VectraCraft Reference");
        match technical_report::build_technical_report(
            &source.samples,
            &after_art.samples,
            source.sample_rate,
            input_title,
            stage_label,
        ) {
            Ok(report) => {
                let fmt = match out_path.extension().and_then(|e| e.to_str()) {
                    Some(ext) if ext.eq_ignore_ascii_case("pdf") => "pdf",
                    Some(ext) if ext.eq_ignore_ascii_case("docx") => "docx",
                    _ => "markdown",
                };
                let res = report_export::export_report(&report, out_path, fmt);
                match res {
                    Ok(receipt) => {
                        self.error_banner = None;
                        self.status_line = format!(
                            "Exported blind {} report to {} ({}).",
                            receipt.actual_format.to_uppercase(),
                            out_path.display(),
                            receipt.engine
                        );
                    }
                    Err(err) => self.error_banner = Some(err.to_string()),
                }
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        self.request_repaint();
    }

    /// Export verified generated stems (never opening original PCM) into a universal DAW interchange bundle.
    /// Uses producing metadata snapshot (Audit H04) and protected staged export (Audit H02).
    #[cfg(test)]
    #[cfg(test)]
    pub fn export_daw_bundle_to_dir(&mut self, out_dir: &std::path::Path) {
        let Some(dry) = self.session.dry.as_ref() else {
            self.error_banner =
                Some("Run Stage 1 Dry Regeneration before exporting a DAW bundle.".to_owned());
            self.request_repaint();
            return;
        };
        let include_capture = self.session.capture.is_some() && !self.session.capture_stale;
        let stem_slugs: Vec<&str> = if include_capture {
            vec!["dry", "capture"]
        } else {
            vec!["dry"]
        };
        let mut stem_slugs = stem_slugs;
        let cached_stems_opt = self.session.active_cached_hdr_stems_for_daw_export();
        let include_removed_air = self.session.daw_export_include_removed_air();
        if cached_stems_opt.is_some() {
            stem_slugs.extend_from_slice(&daw_bridge::VECTOR_STEM_SLUGS);
            if include_removed_air {
                stem_slugs.push(daw_bridge::VECTOR_REMOVED_AIR_SLUG);
            }
        }
        if let Err(err) =
            self.session
                .preflight_daw_bundle_export(out_dir, self.daw_target, &stem_slugs)
        {
            self.error_banner = Some(err);
            self.request_repaint();
            return;
        }
        let engine_snap = match self.session.exported_engine_state_snapshot(include_capture) {
            Ok(snap) => snap,
            Err(err) => {
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
        };
        let mut stems = vec![StemTrack {
            name: "Stage 1-2 Dry Regeneration",
            slug: "dry",
            samples: &dry.samples,
        }];
        if let (Some(cap), false) = (&self.session.capture, self.session.capture_stale) {
            stems.push(StemTrack {
                name: "Stages 3-5 Capture",
                slug: "capture",
                samples: &cap.samples,
            });
        }
        if let Some(cached_stems) = cached_stems_opt.as_deref() {
            stems.extend(daw_bridge::vector_stem_tracks_from_cached(
                cached_stems,
                include_removed_air,
            ));
        }
        let mut markers = daw_bridge::markers_from_performance_and_pins(
            self.session.performance.as_deref(),
            self.session.vector_region_pins(),
        );
        markers.extend(self.hub.custom_markers.iter().cloned());
        let title = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "VectraCraft Session".to_owned());
        let producing_source_id = self
            .session
            .dry_producing_config
            .as_ref()
            .map(|c| c.source_id.as_str())
            .unwrap_or_else(|| self.session.current_source_entry().id.as_str());
        let sig_note = format!(
            "source_id={} dry_sha256={} capture_included={}",
            producing_source_id, dry.sha256, include_capture
        );
        let req = InterchangeExportRequest {
            session_title: &title,
            sample_rate: dry.sample_rate,
            bit_depth: self.daw_bit_depth,
            target: self.daw_target,
            stems: &stems,
            markers: &markers,
            engine_state: Some(&engine_snap),
            source_signature_note: Some(&sig_note),
        };
        let protected_src = self
            .session
            .original_source_path
            .as_deref()
            .or(self.session.source_path.as_deref());
        match daw_bridge::export_for_editor_protected(out_dir, &req, protected_src) {
            Ok(receipt) => {
                self.error_banner = None;
                self.status_line = format!(
                    "Exported {} DAW bundle ({} stems, {} markers) to {}.",
                    receipt.target_name,
                    receipt.stem_count,
                    receipt.marker_count,
                    out_dir.display()
                );
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        self.request_repaint();
    }
}
