// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Cascading workstation menu bar and live import/cursor measurement strip for
//! `VectraCraftGpuiApp`.

#![forbid(unsafe_code)]

use super::{ActiveWorkstationModal, HelpAboutTab, VectraCraftGpuiApp, WorkspaceMenu};
use crate::theme;
use gpui::{Context, Div, div, prelude::*, px};
use vectracraft_mono::app_session::{DisplayTake, ExportTarget};
use vectracraft_mono::visualization::{FrequencyScale, measure_cursor_at};

impl VectraCraftGpuiApp {
    pub(super) fn render_cascading_menu_bar(&self, cx: &mut Context<Self>) -> Div {
        let has_src = self.session.source.is_some();
        let has_dry = self.session.dry.is_some();
        let has_cap = self.session.capture.is_some() && !self.session.capture_stale;
        let has_prev = self.session.candidate_preview.is_some();
        let has_note = has_dry && self.session.selected_note_summary().is_some();
        let has_chord = self
            .session
            .selected_note_summary()
            .is_some_and(|n| has_dry && n.chord_member_indices.len() > 1);
        let menus = [
            ("menu-file", WorkspaceMenu::File),
            ("menu-edit", WorkspaceMenu::Edit),
            ("menu-view", WorkspaceMenu::View),
            ("menu-audio", WorkspaceMenu::Audio),
            ("menu-recon", WorkspaceMenu::Reconstruct),
            ("menu-note", WorkspaceMenu::NoteChord),
            ("menu-region", WorkspaceMenu::Region),
            ("menu-cap", WorkspaceMenu::Capture),
            ("menu-export", WorkspaceMenu::Export),
            ("menu-tools", WorkspaceMenu::Tools),
            ("menu-help", WorkspaceMenu::Help),
        ];
        let mut bar_row = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(12.0))
            .py(px(4.0))
            .bg(theme::chrome())
            .border_b_1()
            .border_color(theme::line());
        for (id, m) in menus {
            let open = self.open_menu == Some(m);
            bar_row = bar_row.child(Self::header_btn(
                id,
                m.label(),
                open,
                false,
                cx,
                move |this, cx| this.toggle_menu(m, cx),
            ));
        }

        if self.open_menu.is_some() {
            bar_row = bar_row.child(Self::header_btn(
                "menu-dismiss",
                "Close Menu ×",
                false,
                false,
                cx,
                |this, cx| this.close_menu(cx),
            ));
        }

        let mut wrapper = div().flex().flex_col().child(bar_row);
        if let Some(open) = self.open_menu {
            let mut drop_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .px(px(12.0))
                .py(px(6.0))
                .bg(theme::panel())
                .border_b_1()
                .border_color(theme::accent());
            drop_row = match open {
                WorkspaceMenu::File => drop_row
                    .child(Self::menu_item_btn(
                        "m-open-wav",
                        "Open WAV...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_open_wav_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-demo-ref",
                        "Load Built-in Six-Note Ref",
                        false,
                        cx,
                        |t, cx| {
                            t.load_builtin_reference(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-open-proj",
                        "Open Project...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_open_project_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-save-proj",
                        "Save Project...",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_save_project_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-import-sampler",
                        "Import Clean-Room Sampler (.sfz/.sf2/.exs/.dslibrary)...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(ActiveWorkstationModal::SamplerImport, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-mount-zc-folder",
                        "Mount External Library Folder (Zero-Copy)...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_mount_loose_folder_zero_copy(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-mount-zc-dslibrary",
                        "Mount .dslibrary Archive (Zero-Copy)...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_mount_dslibrary_zero_copy(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-batch-queue",
                        "Batch Queue & Shadow Mirror (Laws 31-49)...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(ActiveWorkstationModal::BatchQueue, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-prefs",
                        "Preferences (Cmd/Ctrl+,)...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(ActiveWorkstationModal::Preferences, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-close",
                        "Close Session",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.request_close_session_guarded(cx);
                        },
                    )),
                WorkspaceMenu::Edit => drop_row
                    .child(Self::menu_item_btn(
                        "m-undo",
                        format!(
                            "Undo ({})",
                            self.session.history.past_len()
                                + self.hub.vx_voice_lab.rescue_undo_past.len()
                        ),
                        !self.session.history.can_undo()
                            && self.hub.vx_voice_lab.rescue_undo_past.is_empty(),
                        cx,
                        |t, cx| t.perform_undo(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-redo",
                        format!(
                            "Redo ({})",
                            self.session.history.future_len()
                                + self.hub.vx_voice_lab.rescue_undo_future.len()
                        ),
                        !self.session.history.can_redo()
                            && self.hub.vx_voice_lab.rescue_undo_future.is_empty(),
                        cx,
                        |t, cx| t.perform_redo(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-flatten-vec",
                        "Flatten Vector Layers (Law 36)",
                        false,
                        cx,
                        |t, cx| t.flatten_active_vector_layers(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-unflatten-vec",
                        "Unflatten Compound Receipt",
                        self.hub.flatten_receipt.is_none(),
                        cx,
                        |t, cx| t.unflatten_active_vector_layers(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-reset-notes",
                        "Reset All Note Refinements",
                        !has_dry || self.session.active_refinement_count() == 0,
                        cx,
                        |t, cx| {
                            t.reset_all_note_refinements(cx);
                        },
                    )),
                WorkspaceMenu::View => drop_row
                    .child(Self::menu_item_btn(
                        "m-scale-lin",
                        "Scale: Linear",
                        false,
                        cx,
                        |t, cx| {
                            t.set_frequency_scale(FrequencyScale::Linear, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-scale-log",
                        "Scale: Log",
                        false,
                        cx,
                        |t, cx| {
                            t.set_frequency_scale(FrequencyScale::Log, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-scale-mel",
                        "Scale: Mel",
                        false,
                        cx,
                        |t, cx| {
                            t.set_frequency_scale(FrequencyScale::Mel, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-blend-spec",
                        "Blend: 100% Spec",
                        false,
                        cx,
                        |t, cx| {
                            t.set_wave_spec_blend(0.0, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-blend-50",
                        "Blend: 50/50 Wave+Spec",
                        false,
                        cx,
                        |t, cx| {
                            t.set_wave_spec_blend(0.5, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-blend-wave",
                        "Blend: 100% Wave",
                        false,
                        cx,
                        |t, cx| {
                            t.set_wave_spec_blend(1.0, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cycle-cmap",
                        "Cycle Color Map",
                        false,
                        cx,
                        |t, cx| {
                            t.cycle_color_map(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cycle-res",
                        "Cycle Multi-Res / Sparse",
                        false,
                        cx,
                        |t, cx| {
                            t.cycle_spectrogram_resolution(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-piano-ov",
                        "Toggle Piano-Roll Guides",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_piano_roll_overlay(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cycle-maxhz",
                        "Cycle Display Max Hz (250Hz–48kHz)",
                        false,
                        cx,
                        |t, cx| {
                            t.cycle_display_max_hz(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-compare",
                        "Toggle Split Orig+Dry",
                        !has_src || !has_dry,
                        cx,
                        |t, cx| {
                            t.toggle_compare_original_and_dry(cx);
                        },
                    )),
                WorkspaceMenu::Reconstruct => drop_row
                    .child(Self::menu_item_btn(
                        "m-regen-dry",
                        "Regenerate Committed Dry",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_dry_regeneration(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-reanalyze",
                        "Force Re-Analyze Cues",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_dry_regeneration_force_reanalyze(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-a0-a1",
                        "Toggle Auto Pitch Placement (A0/A1)",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_draft_pitch_placement(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-consist",
                        "Toggle Gentle Note Consistency",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_draft_note_consistency(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-consist-mode",
                        "Cycle Consistency Target (Auto/Scale/Chrom)",
                        !self
                            .session
                            .reconstruct_draft_voicing
                            .pitch_interpretation
                            .note_consistency_enabled,
                        cx,
                        |t, cx| {
                            t.cycle_draft_consistency_mode(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-preview",
                        "Preview Candidate Dry",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_candidate_preview(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-apply",
                        "Apply Candidate / Draft",
                        !has_src
                            || (!self.session.has_pending_reconstruct_changes()
                                && !has_prev
                                && has_dry),
                        cx,
                        |t, cx| {
                            t.apply_candidate_preview_action(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cancel",
                        "Cancel Draft / Preview",
                        !self.session.has_pending_reconstruct_changes() && !has_prev,
                        cx,
                        |t, cx| {
                            t.cancel_candidate_preview_action(cx);
                        },
                    )),
                WorkspaceMenu::NoteChord => drop_row
                    .child(Self::menu_item_btn(
                        "m-snap-midi",
                        "Snap Note to Nearest MIDI",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.snap_selected_note_to_nearest_midi(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-clr-target",
                        "Clear Explicit Pitch Target",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.clear_selected_note_pitch_target(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-chord-snap",
                        "Snap Entire Chord to MIDI",
                        !has_chord,
                        cx,
                        |t, cx| {
                            t.snap_selected_chord_midi(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-orig",
                        "Audition Note on Original",
                        !has_src || !has_note,
                        cx,
                        |t, cx| {
                            t.audition_selected_note_on(DisplayTake::Original, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-dry",
                        "Audition Note on Dry",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.audition_selected_note_on(DisplayTake::Dry, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-prev",
                        "Audition Note on Preview",
                        !has_prev || !has_note,
                        cx,
                        |t, cx| {
                            t.audition_selected_note_on(DisplayTake::CandidatePreview, cx);
                        },
                    )),
                WorkspaceMenu::Region => drop_row
                    .child(Self::menu_item_btn(
                        "m-sel-mid",
                        "Select Middle 25%",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.select_middle_quarter(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-sel-note",
                        "Select Active Note Span",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.select_note_region(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-reg",
                        "Audition Selected Region",
                        self.session.selection.is_none(),
                        cx,
                        |t, cx| {
                            t.audition_selected_region(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-apply-reg",
                        "Apply Stage 2 Dry Edit",
                        !has_dry
                            || self.session.selection.is_none()
                            || self.session.display.take != DisplayTake::Dry,
                        cx,
                        |t, cx| {
                            t.trigger_region_edit(cx);
                        },
                    )),
                WorkspaceMenu::Capture => drop_row
                    .child(Self::menu_item_btn(
                        "m-tog-mic",
                        "Toggle Stage 3 Mic",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_mic_stage(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-tog-room",
                        "Toggle Stage 4 Room",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_room_stage(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-tog-plug",
                        "Toggle Stage 5 Plugin",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_plugin_stage(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-run-cap",
                        "Render Stages 3-5 Capture",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_post_dry_render(cx);
                        },
                    )),
                WorkspaceMenu::Export => drop_row
                    .child(Self::menu_item_btn(
                        "m-exp-dry",
                        "Export Dry WAV...",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_export_dialog(ExportTarget::Dry, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-cap",
                        "Export Current Capture WAV...",
                        !has_cap,
                        cx,
                        |t, cx| {
                            t.trigger_export_dialog(ExportTarget::CurrentCapture, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-rep",
                        "Export Blind Report (PDF/DOCX/MD)...",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_export_report_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-daw",
                        "Export DAW Bundle...",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_export_daw_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-dual-codec",
                        "Export 5-Container Dual-Codec & 3-Tier DRM-Free...",
                        !has_src && !has_dry,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(ActiveWorkstationModal::DualCodecExport, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-locked-two-take",
                        "Export Locked 2-Take A/B WAV (Raw vs Equal-Depth 24-Bit)...",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_locked_two_take_ab_export_dialog(cx);
                        },
                    )),
                WorkspaceMenu::Audio => drop_row
                    .child(Self::menu_item_btn(
                        "m-audio-universal-hermite-declip",
                        "Universal C1 Crest De-Clip (Music & Voice)",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.apply_universal_hermite_declip(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-audio-vocal-stroke-rescue",
                        "Vocal Stroke Rescue (Speech / Vocal Stem Only)",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.apply_or_toggle_vocal_stroke_rescue(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-audio-xlr-hiz-hum-cleanse",
                        "50/60 Hz XLR/Hi-Z Hum & 1 kHz USB-Whine Cleanse",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.apply_xlr_hiz_hum_and_whine_cleanse(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-audio-speaker-driver-preview",
                        "Audition 5-OS Speaker Enclosure Physics",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.apply_speaker_driver_translation_preview(cx);
                        },
                    )),
                WorkspaceMenu::Tools => drop_row
                    .child(Self::menu_item_btn(
                        "m-tools-universal-hermite-declip",
                        "Universal C1 Crest De-Clip (Music & Voice)",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.apply_universal_hermite_declip(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-tools-vx-voice-lab",
                        "VX-Voice Foundation Lab & OEM Kit...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_vx_voice_foundation_lab(
                                vx_voice_oem::VxFoundationLabTab::WhitePaperAndDiscovery,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-tools-vocal-stroke-rescue",
                        "Vocal Stroke Rescue (Speech / Vocal Stem Only)...",
                        false,
                        cx,
                        |t, cx| {
                            t.apply_or_toggle_vocal_stroke_rescue(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-tools-vx-unified-hardware-hub",
                        "VX Unified Drivers, VXD1 Recorder & Living 4-Kit Hub...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_vx_unified_hardware_and_kits_hub(cx);
                        },
                    )),
                WorkspaceMenu::Help => drop_row
                    .child(Self::menu_item_btn(
                        "m-help-vx-voice-whitepaper",
                        "VX-Voice White Paper & Prior-Art Ledger...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_vx_voice_foundation_lab(
                                vx_voice_oem::VxFoundationLabTab::WhitePaperAndDiscovery,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-shortcuts",
                        "Keyboard Shortcut Overlay (? / Cmd+K)",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(ActiveWorkstationModal::ShortcutOverlay, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-updates",
                        "Release & Dependency Pin Audit...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(ActiveWorkstationModal::UpdateManager, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-vec",
                        "1. Vector Sound (Adobe Illustrator for Sound)",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::WelcomeVectorConcept, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-sliders",
                        "2. Live Sliders & Removed Air",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::SlidersAndTrashBin, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-brush",
                        "3. Non-Destructive Healing Brush",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::VectorHealingBrush, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-pro",
                        "4. Pro Layers & Shortcuts",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::ProLayersAndShortcuts, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-about",
                        "5. About & Creator-Free & Vector Exchange Licensing",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::AboutVectraCraft, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-whitepaper",
                        "6. Technical White Paper (Laws 1-44)",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::TechnicalWhitePaper, cx);
                        },
                    )),
            };
            wrapper = wrapper.child(drop_row);
        }
        wrapper
    }

    pub(super) fn render_import_and_cursor_strip(
        &self,
        playhead_secs: f64,
        cx: &mut Context<Self>,
    ) -> Div {
        let import_line = if let Some(info) = &self.session.import_inspection {
            format!(
                "Import: {} ({}, {}, {:.1} kHz, {:.2}s, {} frames) · Peak {:+.1} dBFS · RMS {:+.1} dBFS · DC {:+.4} · {} ({})",
                info.file_name,
                info.measurement_channel_basis,
                info.sample_format_label,
                f64::from(info.sample_rate) / 1000.0,
                info.duration_s,
                info.frames,
                info.peak_dbfs,
                info.rms_dbfs,
                info.dc_offset,
                info.character_hint,
                info.uncertainty_note
            )
        } else {
            "Import Inspection: Load a WAV or Demo Ref to inspect sample format, channels, headroom, DC offset & acoustic hint."
                .to_owned()
        };

        let readout = self.cursor_readout.clone().or_else(|| {
            let art = self.session.active_display_artifact()?;
            measure_cursor_at(&art.samples, art.sample_rate, playhead_secs, None)
        });

        let audition_tag = self
            .transport
            .last_audition_request()
            .map(|(aid, [a, b])| format!(" | last audition #{aid} [{a:.2}-{b:.2}s]"))
            .unwrap_or_default();

        let cursor_line = if let Some(r) = readout {
            let freq_part = if r.above_nyquist {
                format!(
                    "> Nyquist ({:.1} kHz > {:.1} kHz — unmeasured)",
                    r.freq_hz.unwrap_or(0.0) / 1000.0,
                    r.nyquist_hz / 1000.0
                )
            } else if let Some(hz) = r.freq_hz {
                let note_txt = r.note_name.as_deref().unwrap_or("—");
                let cents_txt = r
                    .cents_offset
                    .map(|c| format!(" {c:+.0}c"))
                    .unwrap_or_default();
                format!("{hz:.1} Hz ({note_txt}{cents_txt})")
            } else {
                format!("Nyquist {:.1} kHz", r.nyquist_hz / 1000.0)
            };
            format!(
                "Cursor: t = {:.3}s | frame {} | {} | local {:+.1} dBFS{audition_tag}",
                r.time_s, r.frame_idx, freq_part, r.window_rms_dbfs
            )
        } else {
            format!(
                "Cursor: hover canvas for live time, frame, frequency / MIDI note & local dBFS.{audition_tag}"
            )
        };

        let ceil_label = if self.session.display.display_max_hz < 1000.0 {
            format!("Ceil {:.0}Hz", self.session.display.display_max_hz)
        } else {
            format!("Ceil {:.1}k", self.session.display.display_max_hz / 1000.0)
        };
        let blend_pct = (self.session.display.wave_spec_blend * 100.0).round() as i32;

        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .px(px(8.0))
            .py(px(5.0))
            .rounded(px(theme::RADIUS_PX))
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line())
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(theme::sidebar_ink())
                    .child(import_line),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .font_family("Geist Mono")
                            .text_xs()
                            .text_color(theme::accent_ink())
                            .child(cursor_line),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(2.0))
                            .child(Self::header_btn(
                                "blend-dn",
                                format!("Blend {blend_pct}%-"),
                                false,
                                false,
                                cx,
                                |t, cx| t.step_wave_spec_blend(-0.05, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s0",
                                "0",
                                blend_pct <= 5,
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(0.0, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s36",
                                "36",
                                (30..=42).contains(&blend_pct),
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(0.36, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s65",
                                "65",
                                (58..=72).contains(&blend_pct),
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(0.65, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s100",
                                "100",
                                blend_pct >= 95,
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(1.0, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-up",
                                "+",
                                false,
                                false,
                                cx,
                                |t, cx| t.step_wave_spec_blend(0.05, cx),
                            ))
                            .child(Self::header_btn(
                                "cmap-cycle",
                                format!("Map:{}", self.session.display.color_map.short_label()),
                                false,
                                false,
                                cx,
                                |t, cx| t.cycle_color_map(cx),
                            ))
                            .child(Self::header_btn(
                                "res-cycle",
                                format!(
                                    "Res:{}",
                                    self.session.display.spec_resolution.short_label()
                                ),
                                false,
                                false,
                                cx,
                                |t, cx| t.cycle_spectrogram_resolution(cx),
                            ))
                            .child(Self::header_btn(
                                "piano-guides",
                                "Guides",
                                self.session.display.show_piano_roll_overlay,
                                false,
                                cx,
                                |t, cx| t.toggle_piano_roll_overlay(cx),
                            ))
                            .child(Self::header_btn(
                                "bezier-pitch-overlay",
                                "Bezier",
                                self.session.display.show_bezier_pitch_overlay,
                                false,
                                cx,
                                |t, cx| t.toggle_bezier_pitch_overlay(cx),
                            ))
                            .child(Self::header_btn(
                                "floor-dn",
                                format!("Floor {:.0}dB-", self.session.display.spectrum_floor_db),
                                false,
                                false,
                                cx,
                                |t, cx| t.step_spectrum_floor_db(-10.0, cx),
                            ))
                            .child(Self::header_btn(
                                "floor-up",
                                "Floor+",
                                false,
                                false,
                                cx,
                                |t, cx| t.step_spectrum_floor_db(10.0, cx),
                            ))
                            .child(Self::header_btn(
                                "maxhz-cycle",
                                ceil_label,
                                false,
                                false,
                                cx,
                                |t, cx| t.cycle_display_max_hz(cx),
                            )),
                    ),
            )
    }
}
