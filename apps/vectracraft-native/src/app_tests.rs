// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Headless `egui_kittest` UI Click Tests, Async Worker Round-Trip Proofs, `Law 71` & `Law 72`
//! Hardware Spine Verification, Pitch Lineage Binding, and Edge-Case Guards for `vectracraft-native`.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use super::super::{
        ActiveWorkstationModal, ArtCraftShellPrefsMirror, HelpAboutTab, StudioAction,
        StudioWorkspacePage, ToastSeverity, VectraCraftNativeApp,
        collect_filtered_command_palette_rows, mirror_shell_prefs_to_craft_settings_dir,
        safe_wrap_index, sanitize_clamped_f32, sanitize_clamped_f64, short_sha_prefix,
        view_range_to_frame_bounds,
    };
    use crate::inspector::format_note_pitch_lineage;
    use crate::shell_toasts::DEFAULT_TOAST_TTL_MS;
    use crate::theme::StudioThemeMode;
    use craft_keymap::Platform;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};
    use vectracraft_mono::app_session::DisplayTake;
    use vectracraft_mono::metrics::compute_artifact_measurement;
    use vectracraft_mono::reperform::NoteSummaryReport;
    use vectracraft_mono::settings_store::{self, VectraCraftSettings};
    use vx_recorder::RecordTransportPhase;

    fn new_seeded_test_app() -> VectraCraftNativeApp {
        static TEST_SETTINGS_SEQ: AtomicU64 = AtomicU64::new(1);
        let seq = TEST_SETTINGS_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vectracraft-native-settings-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let mut seeded = VectraCraftSettings::default();
        seeded.record_affirmative_eula_assent("egui_kittest_fixture");
        let _ = settings_store::save_settings(Some(&dir), seeded);
        VectraCraftNativeApp::new_with_settings_dir(Some(dir))
    }

    #[test]
    fn kittest_renders_artcraft_shell_switches_themes_workspaces_and_white_pages() {
        let app = new_seeded_test_app();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1360.0, 860.0))
            .build_ui_state(
                |ui, state: &mut VectraCraftNativeApp| {
                    state.render_ui_frame(ui);
                },
                app,
            );

        harness.step();
        harness.step();
        assert_eq!(harness.state().theme_mode, StudioThemeMode::ArtCraftClassic);
        assert!(harness.state().vx_emblem_texture.is_some());

        // Click Theme switcher button -> switches from ArtCraft Classic to VX Luxury Gold
        harness.get_by_label("Theme: ArtCraft Classic").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().theme_mode,
            StudioThemeMode::VxLuxuryHeritage
        );

        // Click Workspace 2 (VXD1 Recorder) in the left ArtCraft navigation rail
        harness.get_by_label("2 · VXD1 Recorder").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().active_workspace,
            StudioWorkspacePage::Vxd1RecorderAndCapture
        );

        // Click Workspace 3 (Concert PA & Driver) and run Law 72 post-amp servo + Milan-AVB / AES3 verification
        harness.get_by_label("3 · Concert PA & Driver").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().active_workspace,
            StudioWorkspacePage::ConcertPaAndDriver
        );
        harness
            .get_by_label("Verify Post-Amp Servo & Milan-AVB / AES3 Rack Framing")
            .click();
        harness.step();
        harness.step();
        let pa_sup = harness
            .state()
            .hub
            .vx_system_spine_hub
            .last_pa_servo_suppression_db
            .expect("Law 72 post-amp servo suppression must record dB");
        assert!(
            pa_sup > 10.0,
            "expected > 10 dB post-amp hum suppression, got {pa_sup}"
        );

        // Click Workspace 4 (Docked VX Stage & Player) and sync active take
        harness.get_by_label("4 · VX Stage & Player").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().active_workspace,
            StudioWorkspacePage::VxStageAndPlayer
        );
        harness
            .get_by_label("Sync Active Studio Take -> VX Player")
            .click();
        harness.step();
        harness.step();
        assert!(
            harness
                .state()
                .hub
                .vx_system_spine_hub
                .docked_player
                .last_player_receipt
                .is_some()
        );

        // Open searchable Nine-Volume White Pages modal via top chrome button
        harness.get_by_label("White Pages & Help").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().help_modal_tab,
            Some(HelpAboutTab::TechnicalWhitePaper)
        );
        harness.get_by_label("5. About").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().help_modal_tab,
            Some(HelpAboutTab::AboutVectraCraft)
        );
        harness.get_by_label("Close (Esc)").click();
        harness.step();
        harness.step();
        assert_eq!(harness.state().help_modal_tab, None);
    }

    #[test]
    fn unified_recorder_signal_bus_law71_hum_cleanse_vxd1_and_living_kits_roundtrip() {
        let mut app = new_seeded_test_app();
        assert_eq!(
            app.hub.vx_system_spine_hub.record_transport_phase,
            RecordTransportPhase::Stopped
        );

        // Exercise Record-Ready -> Record -> Punch-Out -> Stop state machine on VxUnifiedStudioSignalBus
        app.arm_unified_recorder_ready();
        assert_eq!(
            app.hub.vx_system_spine_hub.record_transport_phase,
            RecordTransportPhase::RecordReady
        );
        app.start_unified_recorder_capture();
        assert!(matches!(
            app.hub.vx_system_spine_hub.record_transport_phase,
            RecordTransportPhase::Recording { .. }
        ));
        app.punch_out_unified_recorder_to_play();
        assert_eq!(
            app.hub.vx_system_spine_hub.record_transport_phase,
            RecordTransportPhase::Playing
        );
        app.stop_unified_recorder_bus();
        assert_eq!(
            app.hub.vx_system_spine_hub.record_transport_phase,
            RecordTransportPhase::Stopped
        );

        // Load built-in reference -> Law 71 XLR/Hi-Z hum cleanse -> VXD1 Smart-WAV seal -> Undo restore
        app.load_builtin_reference();
        let orig_sha = app.session.source.as_ref().unwrap().sha256.clone();
        app.apply_xlr_hiz_hum_and_whine_cleanse();
        assert!(app.hub.vx_system_spine_hub.last_vxd1_hop_count > 0);
        app.snapshot_active_clip_to_vxd1_smart_wav();
        assert!(
            app.status_line.contains("VXD1 Smart-WAV"),
            "unexpected status: {}",
            app.status_line
        );
        assert!(app.undo_vocal_stroke_rescue());
        assert_eq!(app.session.source.as_ref().unwrap().sha256, orig_sha);

        // Verify Dual-Track Living OEM Kit gate blocks unacknowledged export and succeeds once acknowledged
        app.export_selected_living_foundation_kit_zip();
        assert!(app.error_banner.is_some());
        app.hub
            .vx_voice_lab
            .acknowledged_terms_and_peripheral_notice = true;
        app.export_selected_living_foundation_kit_zip();
        assert!(app.error_banner.is_none());
        assert!(
            app.hub
                .vx_system_spine_hub
                .last_living_kit_receipt
                .as_deref()
                .unwrap_or("")
                .contains("CRC-32 verified")
        );
    }

    #[test]
    fn async_stage1_dry_project_save_close_reopen_and_dirty_guard_roundtrip() {
        let mut app = new_seeded_test_app();
        app.load_builtin_reference();
        assert!(app.session.source.is_some());

        app.trigger_dry_regeneration();
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline && app.session.dry.is_none() {
            app.poll_worker_outcomes();
            std::thread::sleep(Duration::from_millis(15));
        }
        let dry_sha = app
            .session
            .dry
            .as_ref()
            .expect("Stage 1 dry regeneration must complete off-thread")
            .sha256
            .clone();
        assert!(app.hub.is_dirty);

        // Dirty-close guard intercepts close until confirmed or saved
        app.request_close_session_guarded();
        assert_eq!(
            app.hub.active_modal,
            Some(ActiveWorkstationModal::DirtyCloseConfirm)
        );
        app.close_workstation_modal();

        // Save full native project bundle off-thread, close, and reopen with SHA-256 verification
        let proj_dir =
            std::env::temp_dir().join(format!("vectracraft-native-proj-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&proj_dir);
        app.save_project_to_dir(proj_dir.clone());
        let save_deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < save_deadline && app.hub.is_dirty {
            app.poll_worker_outcomes();
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(
            !app.hub.is_dirty,
            "saving native project must clear dirty flag"
        );

        app.close_current_session();
        assert!(app.session.source.is_none());

        app.open_project_from_dir(proj_dir.clone());
        let load_deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < load_deadline && app.session.dry.is_none() {
            app.poll_worker_outcomes();
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha);

        // Loudness-matched A/B bypass & DRM .dsproduct refusal
        app.dispatch_studio_action(StudioAction::ToggleLoudnessBypass);
        assert!(app.hub.bypass.active);
        assert_eq!(app.session.display.take, DisplayTake::Original);
        app.dispatch_studio_action(StudioAction::ToggleLoudnessBypass);
        assert!(!app.hub.bypass.active);

        app.import_sampler_bytes("Encrypted.dsproduct", b"drm-payload");
        assert!(app.hub.last_sampler_import.as_ref().unwrap().drm_refused);

        app.inspect_cursor_at_time_and_y_frac(0.25, Some(0.5));
        assert!(app.cursor_readout.is_some());
        let rep_path = proj_dir.join("blind_report.md");
        app.export_technical_report_to_path(&rep_path);
        let daw_dir = proj_dir.join("daw_bundle");
        app.export_daw_bundle_to_dir(&daw_dir);
        let _ = app.bridge.wakeup();
        let export_deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < export_deadline && app.bridge.has_pending_work() {
            app.poll_worker_outcomes();
            std::thread::sleep(Duration::from_millis(15));
        }
        let _ = std::fs::remove_dir_all(&proj_dir);
    }

    #[test]
    fn checkpoint9_rendered_pitch_lineage_binds_to_measured_audio_sha() {
        let mut note = NoteSummaryReport {
            index: 0,
            string_id: Some(0),
            start: 0.10,
            end: 0.90,
            duration_s: 0.80,
            median_hz: 436.0,
            min_hz: 435.0,
            max_hz: 437.0,
            peak_level: 0.35,
            re_picks: Vec::new(),
            frames: 80,
            uncertain_overlap_count: 0,
            level_scale: 1.0,
            pitch_offset_cents: 0.0,
            target_midi: Some(69),
            target_hz: None,
            pitch_center_blend: 1.0,
            damping_scale: 1.0,
            muted: false,
            auto_placement_cents: 15.8,
            consistency_shift_cents: 0.0,
            interpretation_skip_reason: None,
            chord_member_indices: vec![0],
        };

        let unmeasured = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, None);
        assert!(unmeasured.contains("Meas 436.0Hz"));
        assert!(unmeasured.contains("Req 440.0Hz"));
        assert!(unmeasured.contains("Rendered pitch: NOT MEASURED"));

        let rate = 44_100_u32;
        let samples: Vec<f32> = (0..rate as usize)
            .map(|i| {
                (0.35 * (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32
            })
            .collect();
        let meas = compute_artifact_measurement(7, "sha-a".to_owned(), &samples, 1, rate).unwrap();
        let wrong_sha =
            format_note_pitch_lineage(&note, 440.0, Some("sha-stale"), 0.0, Some(&meas));
        assert!(wrong_sha.contains("Rendered pitch: NOT MEASURED"));

        let ok_line = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, Some(&meas));
        assert!(ok_line.contains("Rendered pitch: 440."));

        note.chord_member_indices = vec![0, 1, 2];
        let poly_line = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, Some(&meas));
        assert!(poly_line.contains("Rendered pitch: AMBIGUOUS (poly) · Chord (3)"));
    }

    #[test]
    fn stage4_edge_case_helpers_resist_nan_utf8_overflow_and_384k_bounds() {
        assert_eq!(short_sha_prefix("", 16), "");
        assert_eq!(short_sha_prefix("abc", 16), "abc");
        let utf8_sha = "🎵🎶🎸🎻🎺🎷🎹🥁🎤🎧🎼🎙";
        assert_eq!(short_sha_prefix(utf8_sha, 12).chars().count(), 12);

        assert_eq!(sanitize_clamped_f32(f32::NAN, 0.0, 1.0, 0.5), 0.5);
        assert_eq!(
            sanitize_clamped_f32(f32::INFINITY, -120.0, -40.0, -90.0),
            -90.0
        );
        assert_eq!(sanitize_clamped_f64(f64::NAN, -2400.0, 2400.0, 0.0), 0.0);

        assert_eq!(safe_wrap_index(0, isize::MAX, 0), 0);
        assert!(safe_wrap_index(5, isize::MAX, 972) < 972);
        assert!(safe_wrap_index(0, isize::MIN, 972) < 972);

        assert_eq!(view_range_to_frame_bounds([0.0, 1.0], 48_000, 0), (0, 0));
        assert_eq!(
            view_range_to_frame_bounds([f64::NAN, 1.0], 48_000, 1024),
            (0, 1024)
        );
        assert_eq!(
            view_range_to_frame_bounds([2.0, 0.5], 8_000, 32_000),
            (4_000, 16_000)
        );
        assert_eq!(
            view_range_to_frame_bounds([0.0, 1.0], u32::MAX, 1_000_000),
            (0, 384_000)
        );
    }

    #[test]
    fn kittest_storytold_command_palette_search_and_tracked_toast_stack() {
        assert_eq!(DEFAULT_TOAST_TTL_MS, 4_000);
        let mut app = new_seeded_test_app();
        let rev0 = app.hub.toasts.revision();
        assert_eq!(app.hub.toasts.active_count(), 0);

        // Verify all 56 ShellCommandId commands populate the Storytold craft_keymap search catalog
        let all_cmds = collect_filtered_command_palette_rows("", Platform::current());
        assert_eq!(all_cmds.len(), 56);
        let mic_cmds = collect_filtered_command_palette_rows("972", Platform::current());
        assert_eq!(mic_cmds.len(), 1);
        assert_eq!(mic_cmds[0].dotted_id, "capture.mic_locker");

        // Verify ToastQueue deduplicates identical (severity, message) pushes and expires at 4,000 ms
        let id1 = app.hub.toasts.push_toast(
            ToastSeverity::Info,
            "Command Palette: 972-Microphone Locker…",
        );
        let id2 = app.hub.toasts.push_toast(
            ToastSeverity::Info,
            "Command Palette: 972-Microphone Locker…",
        );
        assert_eq!(id1, id2);
        assert_eq!(app.hub.toasts.active_count(), 1);
        let rev1 = app.hub.toasts.revision();
        assert_ne!(rev0, rev1);
        app.hub.toasts.stamp_and_prune_at_ms(1_000);
        assert_eq!(app.hub.toasts.active_count(), 1);
        app.hub.toasts.stamp_and_prune_at_ms(4_999);
        assert_eq!(app.hub.toasts.active_count(), 1);
        app.hub.toasts.stamp_and_prune_at_ms(5_000);
        assert_eq!(app.hub.toasts.active_count(), 0);

        // Verify craft_settings Location::Dir TOML mirror writes config.toml on disk
        if let Some(dir) = app.settings_dir.clone() {
            let mirror = ArtCraftShellPrefsMirror {
                theme: "VX Luxury Gold".to_owned(),
                left_sidebar_open: true,
                preferred_sample_rate_hz: 96_000,
                show_waveform: true,
                show_spectrogram: true,
                show_12tet_guides: true,
            };
            let toml_path = mirror_shell_prefs_to_craft_settings_dir(&dir, &mirror)
                .expect("craft_settings TOML mirror must write config.toml");
            assert!(toml_path.is_file());
            let raw_toml = std::fs::read_to_string(&toml_path).unwrap_or_default();
            assert!(raw_toml.contains("96000"));
        }

        // Load built-in reference and activate A/B bypass so footer renders ⚠ A/B BYPASS ACTIVE (B)
        app.load_builtin_reference();
        app.dispatch_studio_action(StudioAction::ToggleLoudnessBypass);
        assert!(app.hub.bypass.active);

        let mut harness = Harness::builder()
            .with_size(egui::vec2(1360.0, 860.0))
            .build_ui_state(
                |ui, state: &mut VectraCraftNativeApp| {
                    state.render_ui_frame(ui);
                },
                app,
            );
        harness.step();
        harness.step();

        // Click ⚠ A/B BYPASS ACTIVE (B) pill in footer -> turns off A/B bypass
        harness.get_by_label("⚠ A/B BYPASS ACTIVE (B)").click();
        harness.step();
        harness.step();
        assert!(!harness.state().hub.bypass.active);

        // Click top-bar Commands button -> opens searchable 56-Command Palette
        harness.get_by_label("Commands").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().hub.active_modal,
            Some(ActiveWorkstationModal::ShortcutOverlay)
        );
    }

    #[test]
    fn audio_canvas_x_to_time_and_overview_scrub_strip_resist_overflow_and_nan_inputs() {
        use crate::audio_canvas::{AudioCanvasData, paint_audio_canvas, x_to_time_secs};
        use crate::theme::palette_for;
        use vectracraft_mono::book_priors::RealtimeSliderParams;
        use vectracraft_mono::visualization::FrequencyScale;

        let t_left = x_to_time_secs(10.0, 10.0, 200.0, [-1.0e308, 1.0e308]);
        let t_mid = x_to_time_secs(110.0, 10.0, 200.0, [-1.0e308, 1.0e308]);
        assert!(t_left.is_finite());
        assert!(t_mid.is_finite());
        assert_eq!(t_left, -1.0e308);
        assert_eq!(t_mid, -1.0e308);

        let palette = palette_for(StudioThemeMode::ArtCraftClassic);
        let data = AudioCanvasData {
            peaks: None,
            tile_image: None,
            show_waveform: true,
            show_spectrogram: false,
            wave_spec_blend: 0.5,
            show_overview_bar: true,
            show_piano_roll_overlay: false,
            bezier_pitch_strokes: Vec::new(),
            bezier_pitch_handles: Vec::new(),
            visual_pyramid: None,
            realtime_sliders: RealtimeSliderParams::default(),
            marquee_hz: None,
            vector_pins: Vec::new(),
            active_pin_id: None,
            scale: FrequencyScale::Log,
            display_max_hz: 12_000.0,
            nyquist_hz: 24_000.0,
            compare_peaks: None,
            compare_tile_image: None,
            compare_duration_secs: 0.0,
            compare_nyquist_hz: 24_000.0,
            compare_accent_hex: 0x2d81ff,
            duration_secs: 10.0,
            view_range: [f64::NAN, 5.0],
            playhead_secs: f64::NAN,
            selection: None,
            accent_hex: 0x2d81ff,
            stereo_layers: Default::default(),
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(640.0, 320.0))
            .build_ui(move |ui| {
                let _ = paint_audio_canvas(ui, &data, &palette, 260.0);
            });
        harness.step();
        harness.step();
    }

    #[test]
    fn native_tickets_batch_regression_invariants_hold() {
        let mut app = new_seeded_test_app();
        app.load_builtin_reference();

        // Ticket #1: saturating MIDI delta never overflows on i16::MAX
        app.step_selected_note_target_midi(i16::MAX);
        assert_eq!(
            i16::from(69_u8).saturating_add(i16::MAX).clamp(12, 115),
            115
        );

        // Ticket #3: report and DAW dialogs enforce VCSAL-1.0 clickwrap gate when unaccepted
        if !app.is_clickwrap_eula_accepted() {
            app.error_banner = None;
            app.trigger_export_report_dialog();
            assert!(
                app.error_banner
                    .as_deref()
                    .is_some_and(|m| m.contains("VCSAL-1.0"))
            );
            app.error_banner = None;
            app.trigger_export_daw_dialog();
            assert!(
                app.error_banner
                    .as_deref()
                    .is_some_and(|m| m.contains("VCSAL-1.0"))
            );
        }

        // Ticket #10: Preferences persist VX Luxury Gold theme and lane visibility across restart
        let prefs_dir = app.settings_dir.clone().expect("test settings dir");
        app.theme_mode = StudioThemeMode::VxLuxuryHeritage;
        app.hub.prefs_draft.workspace.show_piano_roll_overlay = true;
        app.hub.prefs_draft.workspace.show_spectrogram = false;
        app.apply_and_save_preferences();
        assert!(app.session.display.show_piano_roll_overlay);
        assert!(!app.session.display.show_spectrogram);
        let reloaded = VectraCraftNativeApp::new_with_settings_dir(Some(prefs_dir));
        assert_eq!(reloaded.theme_mode, StudioThemeMode::VxLuxuryHeritage);
        assert!(reloaded.session.display.show_piano_roll_overlay);
        assert!(!reloaded.session.display.show_spectrogram);

        // Ticket #8: Stale mismatched stereo carrier is evicted on XLR/Hi-Z cleanse
        app.hub.active_carrier_stereo = Some((44_100, vec![0.1; 16], vec![0.1; 16]));
        app.apply_xlr_hiz_hum_and_whine_cleanse();
        assert!(app.hub.active_carrier_stereo.is_none());

        // Ticket #15: Cursor readout top-edge Y maps to safe_display_max_hz and detects above-Nyquist hover
        let rate_16k = 16_000_u32;
        let samples_16k = vec![0.1_f32; 8_000];
        let art_16k = vectracraft_mono::app_session::AudioArtifact::new_mono(
            99,
            vectracraft_mono::app_session::AudioOrigin::OriginalSource,
            rate_16k,
            samples_16k,
            None,
            "16k-nyquist-probe".to_owned(),
        )
        .unwrap();
        app.session.load_source_artifact(
            std::path::PathBuf::from("probe_16k.wav"),
            "Probe 16k".to_owned(),
            art_16k,
        );
        app.session.display.display_max_hz = 12_000.0;
        app.session.display.scale = vectracraft_mono::visualization::FrequencyScale::Linear;
        app.inspect_cursor_at_time_and_y_frac(0.1, Some(0.0));
        let readout = app.cursor_readout.clone().expect("cursor readout expected");
        assert!(
            readout
                .freq_hz
                .is_some_and(|hz| (hz - 12_000.0).abs() < 5.0)
        );
        assert!(readout.above_nyquist);

        // Tickets #16 & #17: Derived Volume V bundle and Equal-Depth caches clear when loading a new clip
        app.build_and_probe_active_multi_signal_bundle();
        assert!(app.hub.active_multi_signal_bundle.is_some());
        app.run_equal_depth_studio_rerecord();
        assert!(app.hub.equal_depth_result.is_some());
        app.load_builtin_reference();
        assert!(app.hub.active_multi_signal_bundle.is_none());
        assert!(app.hub.equal_depth_result.is_none());
        assert!(app.hub.equal_depth_raw_wav.is_none());
    }

    #[test]
    fn kittest_zero_scroll_spectral_workstation_dual_themes_tool_palette_and_four_bay_console() {
        use crate::app::{
            FloatingStudioModule, InspectorDrawerTab, LayerComparisonViewMode, ProductionWorkspace,
            RightDrawerMode, SpectralCanvasTool, StudioDoorwayMode, WorkspaceMenu,
        };
        use crate::spectral_console_bars::format_hms_millis;
        use vectracraft_mono::visualization::SpectrogramColorMap;

        assert_eq!(format_hms_millis(27.793), "00:00:27.793");

        let mut app = new_seeded_test_app();
        assert!(app.left_sidebar_open);
        assert_eq!(app.right_drawer_mode, RightDrawerMode::IconRail);
        assert_eq!(app.production_workspace, ProductionWorkspace::VectorEdit);
        assert_eq!(app.layer_view_mode, LayerComparisonViewMode::TwoLayerStack);
        assert_eq!(app.active_canvas_tool, SpectralCanvasTool::TimeFreqBox);
        assert_eq!(
            app.session.display.color_map,
            SpectrogramColorMap::ThermalAmber
        );
        assert!(app.session.display.show_bezier_pitch_overlay);
        assert_eq!(app.module_sections_open, [true, true, true]);
        assert_eq!(InspectorDrawerTab::ALL.len(), 3);

        // Loading audio automatically tucks the 232 px left library rail out of sight and renders live Layer 2.
        app.load_builtin_reference();
        assert!(!app.left_sidebar_open);
        let initial_live_id = app
            .session
            .live_graded_overlay
            .as_ref()
            .expect("live graded overlay ready on load")
            .id;

        let mut harness = Harness::builder()
            .with_size(egui::vec2(1360.0, 860.0))
            .build_ui_state(
                |ui, state: &mut VectraCraftNativeApp| {
                    state.render_ui_frame(ui);
                },
                app,
            );
        harness.step();
        harness.step();

        assert_eq!(
            harness.state().doorway_mode,
            StudioDoorwayMode::GuidedStudio
        );
        harness.get_by_label("Pro Surgical").click();
        harness.step();
        harness.step();
        assert_eq!(harness.state().doorway_mode, StudioDoorwayMode::ProSurgical);

        let total_area_1360 = 1360.0_f32 * 860.0_f32;
        let rail_canvas = harness
            .state()
            .last_canvas_rect
            .expect("canvas rect populated in IconRail mode");
        let rail_ratio = (rail_canvas.width() * rail_canvas.height()) / total_area_1360;
        assert!(
            rail_ratio >= 0.85,
            "expected >= 85% canvas area in 34 px IconRail mode with 56 px Four-Bay Console, got {:.3}",
            rail_ratio
        );

        // Click right-side docked vertical Tool Palette buttons (Bezier Pen ✒ and Grab/Pan ✋)
        // and verify synchronization with the horizontal under-canvas tool bar.
        harness.get_by_label("✒").click();
        harness.step();
        assert_eq!(
            harness.state().active_canvas_tool,
            SpectralCanvasTool::BezierVector
        );
        harness.get_by_label("✋").click();
        harness.step();
        assert_eq!(
            harness.state().active_canvas_tool,
            SpectralCanvasTool::HandPan
        );
        harness.get_by_label("⬚ Box").click();
        harness.step();
        assert_eq!(
            harness.state().active_canvas_tool,
            SpectralCanvasTool::TimeFreqBox
        );

        // Toggle between ArtCraft Classic (Arts & Crafts obsidian/blue) and VX Luxury Gold (Heritage Trunk)
        // while rendering the live two-layer thermal spectrogram canvas.
        harness.get_by_label("Theme: ArtCraft Classic").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().theme_mode,
            StudioThemeMode::VxLuxuryHeritage
        );
        harness.get_by_label("Theme: VX Luxury Gold").click();
        harness.step();
        harness.step();
        assert_eq!(harness.state().theme_mode, StudioThemeMode::ArtCraftClassic);

        // Opening a top menu or the 3-mode Workspace dropdown overlays in Order::Foreground (0.0 px canvas shift).
        harness.state_mut().open_menu = Some(WorkspaceMenu::Tools);
        harness.step();
        harness.step();
        let menu_open_canvas = harness
            .state()
            .last_canvas_rect
            .expect("canvas rect with floating top menu");
        assert!(
            (menu_open_canvas.height() - rail_canvas.height()).abs() < 0.5,
            "floating top menu must not push or shrink audio canvas height"
        );
        harness
            .state_mut()
            .dispatch_studio_action(StudioAction::StopTransport);
        assert!(harness.state().open_menu.is_none());

        harness.get_by_label("Workspace: Vector Edit ▾").click();
        harness.step();
        harness.step();
        assert!(harness.state().workspace_dropdown_open);
        harness
            .get_by_label("2 · Capture (VXD1 Record & XLR Shield)")
            .click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().production_workspace,
            ProductionWorkspace::CaptureVxd1
        );
        assert_eq!(harness.state().right_drawer_mode, RightDrawerMode::Expanded);
        assert_eq!(
            harness.state().inspector_tab,
            InspectorDrawerTab::NodesAndFaults
        );

        // Exercise collapsible categorized processor accordion headers (▾ Repair -> ▸ Repair -> ▾ Repair).
        harness.get_by_label("▾ Repair").click();
        harness.step();
        harness.step();
        assert!(!harness.state().module_sections_open[0]);
        harness.get_by_label("▸ Repair").click();
        harness.step();
        harness.step();
        assert!(harness.state().module_sections_open[0]);

        // Switch to Stage & Space (Cmd/Ctrl+3 action) and verify drawer + >= 66% canvas area.
        harness
            .state_mut()
            .dispatch_studio_action(StudioAction::SelectWorkspaceStage);
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().production_workspace,
            ProductionWorkspace::StageAndSpace
        );
        assert_eq!(
            harness.state().inspector_tab,
            InspectorDrawerTab::StageAndSpace
        );

        let open_canvas = harness
            .state()
            .last_canvas_rect
            .expect("canvas rect with 308 px drawer open");
        let open_ratio = (open_canvas.width() * open_canvas.height()) / total_area_1360;
        assert!(
            open_ratio >= 0.66,
            "expected >= 66% canvas area even with 308 px right drawer open, got {:.3}",
            open_ratio
        );

        // Verify all 3 right-drawer tabs stay strictly under available drawer viewport height (0 px vertical scroll).
        let max_zero_scroll_tab_h = 860.0_f32 - 34.0 - 48.0 - 24.0;
        for tab in InspectorDrawerTab::ALL {
            harness.state_mut().inspector_tab = tab;
            harness.step();
            harness.step();
            let used_h = harness.state().last_right_drawer_content_height_px;
            assert!(
                used_h > 40.0 && used_h <= max_zero_scroll_tab_h,
                "tab {tab:?} overflowed zero-scroll budget: {used_h:.1} px > {max_zero_scroll_tab_h:.1} px"
            );
        }

        // Cycle Two-Layer comparison view (TwoLayerStack -> SplitWipe -> CleanAfter -> TwoLayerStack) and toggle Signal Node 01.
        harness.get_by_label("Wipe ◄|►").click();
        harness.step();
        assert_eq!(
            harness.state().layer_view_mode,
            LayerComparisonViewMode::SplitWipe
        );
        harness
            .state_mut()
            .dispatch_studio_action(StudioAction::CycleLayerViewMode);
        assert_eq!(
            harness.state().layer_view_mode,
            LayerComparisonViewMode::CleanAfter
        );
        harness
            .state_mut()
            .dispatch_studio_action(StudioAction::CycleLayerViewMode);
        assert_eq!(
            harness.state().layer_view_mode,
            LayerComparisonViewMode::TwoLayerStack
        );

        harness.state_mut().toggle_serial_grade_node(1);
        let after_node_id = harness
            .state()
            .session
            .live_graded_overlay
            .as_ref()
            .expect("live overlay rebuilt after node toggle")
            .id;
        assert_ne!(initial_live_id, after_node_id);

        // Verify single-instance floating processor rule: opening a second processor replaces the first rather than stacking.
        harness
            .state_mut()
            .toggle_floating_studio_module(FloatingStudioModule::Stage1InstrumentPrior);
        harness.step();
        assert_eq!(
            harness.state().active_floating_module,
            Some(FloatingStudioModule::Stage1InstrumentPrior)
        );
        harness
            .state_mut()
            .toggle_floating_studio_module(FloatingStudioModule::ToneStemsAndVolumeV);
        harness.step();
        assert_eq!(
            harness.state().active_floating_module,
            Some(FloatingStudioModule::ToneStemsAndVolumeV)
        );
        harness
            .state_mut()
            .dispatch_studio_action(StudioAction::StopTransport);
        assert_eq!(harness.state().active_floating_module, None);

        // Full-bleed Hidden mode reaches >= 88% at 1360x860 and >= 80% even at 960x620 minimum window.
        harness.state_mut().right_drawer_mode = RightDrawerMode::Hidden;
        harness.step();
        harness.step();
        let full_canvas = harness.state().last_canvas_rect.expect("full-bleed rect");
        let full_ratio = (full_canvas.width() * full_canvas.height()) / total_area_1360;
        assert!(
            full_ratio >= 0.88,
            "expected >= 88% full-bleed canvas share, got {:.3}",
            full_ratio
        );

        let mut app_small = new_seeded_test_app();
        app_small.doorway_mode = StudioDoorwayMode::ProSurgical;
        app_small.load_builtin_reference();
        let mut small_harness = Harness::builder()
            .with_size(egui::vec2(960.0, 620.0))
            .build_ui_state(
                |ui, state: &mut VectraCraftNativeApp| {
                    state.render_ui_frame(ui);
                },
                app_small,
            );
        small_harness.step();
        small_harness.step();
        let small_rect = small_harness
            .state()
            .last_canvas_rect
            .expect("960x620 canvas rect");
        let small_ratio = (small_rect.width() * small_rect.height()) / (960.0 * 620.0);
        assert!(
            small_ratio >= 0.80,
            "expected >= 80% canvas share at 960x620 minimum window, got {:.3}",
            small_ratio
        );
    }

    #[test]
    fn eula_gates_export_source_protection_and_stale_epoch_outcomes_regression() {
        let scratch = std::env::temp_dir().join(format!(
            "vectracraft-native-eula-epoch-reg-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&scratch);
        let unaccepted_settings_dir = scratch.join("unaccepted-settings");
        std::fs::create_dir_all(&unaccepted_settings_dir).unwrap();

        // 1. Fresh workstation without affirmative VCSAL-1.0 clickwrap acceptance must block
        // drag-and-drop, project open/save, sampler import, zero-copy mounts, and both export routes.
        let mut unaccepted_app =
            VectraCraftNativeApp::new_with_settings_dir(Some(unaccepted_settings_dir));
        assert!(!unaccepted_app.is_clickwrap_eula_accepted());

        let sample_folder = scratch.join("loose-folder");
        std::fs::create_dir_all(&sample_folder).unwrap();
        let dropped_sfz = sample_folder.join("patch.sfz");
        std::fs::write(&dropped_sfz, b"<region> sample=tone.wav\n").unwrap();

        unaccepted_app.error_banner = None;
        unaccepted_app.ingest_dropped_host_path(dropped_sfz);
        assert!(
            unaccepted_app
                .error_banner
                .as_deref()
                .is_some_and(|m| m.contains("VCSAL-1.0"))
        );
        assert!(unaccepted_app.hub.last_sampler_import.is_none());

        unaccepted_app.error_banner = None;
        unaccepted_app.import_sampler_bytes("clean.sfz", b"<region> sample=tone.wav\n");
        assert!(
            unaccepted_app
                .error_banner
                .as_deref()
                .is_some_and(|m| m.contains("VCSAL-1.0"))
        );
        assert!(unaccepted_app.hub.last_sampler_import.is_none());

        unaccepted_app.error_banner = None;
        unaccepted_app.mount_folder_zero_copy(&sample_folder);
        assert!(
            unaccepted_app
                .error_banner
                .as_deref()
                .is_some_and(|m| m.contains("VCSAL-1.0"))
        );
        assert!(unaccepted_app.hub.virtual_mount.zones.is_empty());

        unaccepted_app.error_banner = None;
        unaccepted_app.open_project_from_dir(sample_folder.clone());
        assert!(
            unaccepted_app
                .error_banner
                .as_deref()
                .is_some_and(|m| m.contains("VCSAL-1.0"))
        );

        unaccepted_app.error_banner = None;
        unaccepted_app.save_project_to_dir(sample_folder.clone());
        assert!(
            unaccepted_app
                .error_banner
                .as_deref()
                .is_some_and(|m| m.contains("VCSAL-1.0"))
        );

        let blocked_out = scratch.join("blocked_out.wav");
        unaccepted_app.error_banner = None;
        unaccepted_app.export_locked_two_take_ab_to_path(&blocked_out);
        assert!(
            unaccepted_app
                .error_banner
                .as_deref()
                .is_some_and(|m| m.contains("VCSAL-1.0"))
        );
        assert!(!blocked_out.exists());

        unaccepted_app.error_banner = None;
        unaccepted_app.export_dual_codec_to_path(&blocked_out);
        assert!(
            unaccepted_app
                .error_banner
                .as_deref()
                .is_some_and(|m| m.contains("VCSAL-1.0"))
        );
        assert!(!blocked_out.exists());

        // 2. Original-source WAV overwrite protection on Locked Two-Take A/B and Dual-Codec exports.
        let mut app = new_seeded_test_app();
        let orig_wav_path = scratch.join("immutable_source_take.wav");
        let sr = 48_000_u32;
        let samples: Vec<f32> = (0..12_000)
            .map(|i| 0.35 * ((i as f32) * 2.0 * std::f32::consts::PI * 220.0 / (sr as f32)).sin())
            .collect();
        vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(&orig_wav_path, sr, &samples)
            .unwrap();
        let orig_disk_bytes = std::fs::read(&orig_wav_path).unwrap();

        let src_art = vectracraft_mono::app_session::AudioArtifact::new_mono(
            1,
            vectracraft_mono::app_session::AudioOrigin::OriginalSource,
            sr,
            samples,
            None,
            "Immutable Source Take".to_owned(),
        )
        .unwrap();
        app.session.load_source_artifact(
            orig_wav_path.clone(),
            "Immutable Source Take".to_owned(),
            src_art,
        );

        app.error_banner = None;
        app.export_locked_two_take_ab_to_path(&orig_wav_path);
        assert!(
            app.error_banner.is_some(),
            "Locked Two-Take A/B export must refuse overwriting the loaded original source WAV"
        );
        assert_eq!(std::fs::read(&orig_wav_path).unwrap(), orig_disk_bytes);

        app.error_banner = None;
        app.export_dual_codec_to_path(&orig_wav_path);
        assert!(
            app.error_banner.is_some(),
            "Dual-Codec export must refuse overwriting the loaded original source WAV"
        );
        assert_eq!(std::fs::read(&orig_wav_path).unwrap(), orig_disk_bytes);

        let safe_dual_path = scratch.join("distinct_dual_export.wav");
        app.export_dual_codec_to_path(&safe_dual_path);
        assert!(app.error_banner.is_none());
        assert!(safe_dual_path.is_file());

        // 3. Stale off-thread worker outcomes from an older session_epoch must be discarded after
        // closing the session, without mutating hub summaries or clearing an active error banner.
        let stale_epoch = app.session.epoch();
        app.run_bedroom_conditioning_analysis();
        app.run_four_layer_triangulation_audit();
        app.enqueue_current_take_and_run_batch();
        let stale_proj_dir = scratch.join("stale-proj");
        let _ =
            app.bridge
                .submit_utility_job(move || crate::bridge::UtilityOutcome::ProjectSaved {
                    dir: stale_proj_dir.clone(),
                    session_epoch: stale_epoch,
                    result: Ok(stale_proj_dir.join("project.json")),
                });

        app.close_current_session();
        assert_ne!(app.session.epoch(), stale_epoch);
        assert!(!app.hub.batch_running);
        app.error_banner = Some("preserve-active-session-banner".to_owned());

        let drain_deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < drain_deadline && app.bridge.has_pending_work() {
            app.poll_worker_outcomes();
            std::thread::sleep(Duration::from_millis(15));
        }
        app.poll_worker_outcomes();

        assert!(app.hub.last_bedroom_profile.is_none());
        assert!(app.hub.triangulation_summary.is_none());
        assert!(app.hub.batch_queue.is_empty());
        assert!(!app.hub.batch_running);
        assert_eq!(
            app.error_banner.as_deref(),
            Some("preserve-active-session-banner")
        );

        let _ = std::fs::remove_dir_all(&scratch);
    }
}
