// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Headless `egui_kittest` & acoustic-wiring verification for `★ Guided Studio | Pro Surgical`,
//! sleek ornament-free `VX Luxury Gold`, constrained polar pickup patterns, `Move: [ Mic | Sound Source ]`
//! with waveform glyph, `X-Axis`/`Y-Axis`/`Z-Axis` sliders, and isolated 3-D orientation cube.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use crate::app::{
        StudioDoorwayMode, StudioThemeMode, VectraCraftNativeApp, project_isometric_cube_point,
    };
    use egui::pos2;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use std::sync::atomic::{AtomicU64, Ordering};
    use vectracraft_mono::app_session::{GuidedSourceRouting, StageMoveTarget};
    use vectracraft_mono::settings_store::{self, VectraCraftSettings};
    use vectracraft_mono::studio_catalog::{MicAimPreset, Pattern, RoomPreset};

    fn new_guided_test_app() -> VectraCraftNativeApp {
        static SEQ: AtomicU64 = AtomicU64::new(500);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vectracraft-guided-kittest-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let mut seeded = VectraCraftSettings::default();
        seeded.record_affirmative_eula_assent("guided_studio_kittest");
        let _ = settings_store::save_settings(Some(&dir), seeded);
        VectraCraftNativeApp::new_with_settings_dir(Some(dir))
    }

    #[test]
    fn kittest_guided_studio_doorway_waveform_move_xyz_constrained_polar_and_zero_reset_surgical_switch()
     {
        let mut app = new_guided_test_app();
        // Launch defaults directly to ★ Guided Studio with shared AppSession & StudioRig
        assert_eq!(app.doorway_mode, StudioDoorwayMode::GuidedStudio);
        app.load_builtin_reference();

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

        // Permanent interlocked VX monogram emblem texture is loaded on launch
        assert!(harness.state().vx_emblem_texture.is_some());

        // Switch theme from ArtCraft Classic to sleek solid-hairline VX Luxury Gold
        harness.get_by_label("Theme: ArtCraft Classic").click();
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().theme_mode,
            StudioThemeMode::VxLuxuryHeritage
        );

        // Verify Move: [ Mic | Sound Source ] switch flips target cleanly via egui_kittest click
        assert_eq!(
            harness.state().session.guided_studio.stage_move_target,
            StageMoveTarget::Microphone
        );
        harness.get_by_label("Sound Source").click();
        harness.step();
        assert_eq!(
            harness.state().session.guided_studio.stage_move_target,
            StageMoveTarget::SoundSource
        );
        harness.get_by_label("Mic").click();
        harness.step();
        assert_eq!(
            harness.state().session.guided_studio.stage_move_target,
            StageMoveTarget::Microphone
        );

        // Verify fixed-Cardioid baseline microphone (index 0) rejects unsupported Figure-8 override
        assert_eq!(
            harness.state().session.mics[0].supported_patterns(),
            vec![Pattern::Cardioid]
        );
        assert!(
            !harness
                .state_mut()
                .select_constrained_polar_pattern(Pattern::Figure8),
            "fixed Cardioid dynamic capsule must refuse unsupported Figure-8 selection"
        );

        // Select a multi-pattern large-diaphragm condenser supporting Omni / Cardioid / Figure-8
        let multi_idx = harness
            .state()
            .session
            .mics
            .iter()
            .position(|m| {
                let sp = m.supported_patterns();
                sp.contains(&Pattern::Omni)
                    && sp.contains(&Pattern::Cardioid)
                    && sp.contains(&Pattern::Figure8)
            })
            .expect("multi-pattern dual-diaphragm condenser present in 972 archive");
        harness.state_mut().select_guided_microphone(multi_idx);
        harness.step();
        harness.step();

        // Click visual Figure-8 polar-pattern chip directly in Card 3
        harness.get_by_label("Polar: Figure-8").click();
        harness.step();
        assert_eq!(
            harness
                .state()
                .session
                .rig
                .active_mic()
                .effective_pattern(&harness.state().session.mics),
            Pattern::Figure8
        );

        // Switching back to fixed-Cardioid mic index 0 automatically clears the Figure-8 override!
        harness.state_mut().select_guided_microphone(0);
        harness.step();
        assert_eq!(
            harness.state().session.rig.active_mic().pattern_override,
            None
        );
        assert_eq!(
            harness
                .state()
                .session
                .rig
                .active_mic()
                .effective_pattern(&harness.state().session.mics),
            Pattern::Cardioid
        );

        // Move Mic in Medium room + orient Aim to Back Wall 180 deg + Full Mix routing,
        // then switch doorway to Pro Surgical and verify ZERO state reset!
        harness.state_mut().set_room_preset(RoomPreset::Medium);
        harness
            .state_mut()
            .session
            .rig
            .set_active_mic_world_pos_m([2.1, 3.8, 1.5]);
        let mut rig_aim = harness.state().session.rig.clone();
        MicAimPreset::FaceBackWall180.apply_to_slot(rig_aim.active_mic_mut());
        harness.state_mut().session.set_rig(rig_aim).unwrap();
        harness.state_mut().session.guided_studio.source_routing =
            GuidedSourceRouting::FullMixStereoTrack;
        harness
            .state_mut()
            .refresh_guided_studio_live_audio(false, false);

        // Click Fair A/B monitor switch Raw Original -> Studio Result
        harness.get_by_label("Raw Original").click();
        harness.step();
        assert!(!harness.state().session.guided_studio.hear_studio_result);
        harness.get_by_label("Studio Result").click();
        harness.step();
        assert!(harness.state().session.guided_studio.hear_studio_result);

        let rig_before_switch = harness.state().session.rig.clone();
        let live_sha_before = harness
            .state()
            .session
            .live_graded_overlay
            .as_ref()
            .expect("Guided Studio live overlay built")
            .sha256
            .clone();

        // Click top-bar doorway switch -> Pro Surgical, then back -> Guided Studio
        harness.get_by_label("Pro Surgical").click();
        harness.step();
        harness.step();
        assert_eq!(harness.state().doorway_mode, StudioDoorwayMode::ProSurgical);
        assert_eq!(
            harness.state().session.rig,
            rig_before_switch,
            "switching between Guided Studio and Pro Surgical must never reset StudioRig"
        );
        assert_eq!(
            harness
                .state()
                .session
                .live_graded_overlay
                .as_ref()
                .unwrap()
                .sha256,
            live_sha_before,
            "switching doorway mode must preserve live audio overlay without reset"
        );

        harness.get_by_label("Guided Studio").click();
        harness.step();
        assert_eq!(
            harness.state().doorway_mode,
            StudioDoorwayMode::GuidedStudio
        );

        // Verify isometric 3-D cube projection symmetry (45 deg yaw, 35.264 deg pitch)
        let c = pos2(100.0, 100.0);
        let (p_left, _) = project_isometric_cube_point([-1.0, 0.0, 0.0], c, 20.0);
        let (p_right, _) = project_isometric_cube_point([1.0, 0.0, 0.0], c, 20.0);
        assert!(p_right.x > c.x && p_left.x < c.x);
        assert!(((p_right.x - c.x) - (c.x - p_left.x)).abs() < 1.0e-4);
    }
}
