// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Cross-platform native `egui 0.36` + `eframe 0.36` desktop entry point for VectraCraft VX
//! (Windows, macOS, Linux).
//!
//! Launches the Storytold ArtCraft three-pane desktop studio with optional `VX Luxury Gold`
//! theme (`--theme luxury`), embedded `192 x 192` transparent `VX` monogram icon, and shared
//! `vectracraft-mono` / `vx-system-spine` / `vx-stage-player` engines.

#![forbid(unsafe_code)]
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod artcraft_studio_icons;
mod artcraft_studio_widgets;
mod audio_canvas;
mod audio_canvas_layer_geometry;
mod audio_canvas_stereo_layers;
mod bridge;
mod guided_orientation_cube;
mod guided_studio_cascades;
mod guided_studio_deck;
mod guided_studio_stage_canvas;
mod help_about;
mod inspector;
mod live_grade_inspector;
mod shell_help_cards_catalog;
mod shell_menu_and_help_catalog;
mod shell_toasts;
mod spectral_console_bars;
mod theme;
mod transport;
mod volume_v_intent_spokes;
mod volume_v_spokes;
mod vx_voice_foundation;
mod workstation_panels;
mod zero_scroll_drawer;

use app::VectraCraftNativeApp;
use bridge::BridgeShutdownHandle;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use theme::StudioThemeMode;
use vectracraft_mono::platform;
use vx_stage_player::{EMBEDDED_EMBLEM_HEIGHT, EMBEDDED_EMBLEM_WIDTH, decode_embedded_emblem_rgba};

enum LaunchMode {
    PrintPlatformInfo,
    RunGui {
        initial_wav: Option<PathBuf>,
        load_reference: bool,
        initial_theme: StudioThemeMode,
    },
}

fn parse_launch_args<I>(args: I) -> LaunchMode
where
    I: IntoIterator<Item = String>,
{
    let mut initial_wav: Option<PathBuf> = None;
    let mut load_reference = false;
    let mut initial_theme = StudioThemeMode::ArtCraftClassic;
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--platform-info" | "--self-check" => return LaunchMode::PrintPlatformInfo,
            "--reference" | "--demo" => load_reference = true,
            "--luxury" => initial_theme = StudioThemeMode::VxLuxuryHeritage,
            "--theme" => {
                if let Some(val) = iter.next()
                    && (val.eq_ignore_ascii_case("luxury") || val.eq_ignore_ascii_case("vx"))
                {
                    initial_theme = StudioThemeMode::VxLuxuryHeritage;
                }
            }
            "--open" => {
                if let Some(p) = iter.next() {
                    initial_wav = Some(platform::normalize_user_path(&p));
                }
            }
            other if !other.starts_with('-') && initial_wav.is_none() => {
                initial_wav = Some(platform::normalize_user_path(other));
            }
            _ => {}
        }
    }
    LaunchMode::RunGui {
        initial_wav,
        load_reference,
        initial_theme,
    }
}

fn build_vx_window_icon() -> Option<Arc<egui::IconData>> {
    let rgba = decode_embedded_emblem_rgba(255).ok()?;
    Some(Arc::new(egui::IconData {
        rgba,
        width: EMBEDDED_EMBLEM_WIDTH,
        height: EMBEDDED_EMBLEM_HEIGHT,
    }))
}

fn main() {
    match parse_launch_args(std::env::args()) {
        LaunchMode::PrintPlatformInfo => {
            println!("{}", platform::platform_report_json());
        }
        LaunchMode::RunGui {
            initial_wav,
            load_reference,
            initial_theme,
        } => {
            let shutdown_handles: Arc<Mutex<Vec<BridgeShutdownHandle>>> =
                Arc::new(Mutex::new(Vec::new()));
            let sink_for_app = Arc::clone(&shutdown_handles);

            let mut viewport = egui::ViewportBuilder::default()
                .with_inner_size([1360.0, 860.0])
                .with_min_inner_size([960.0, 620.0])
                .with_title("VectraCraft VX — Native ArtCraft Studio (egui 0.36)");
            if let Some(icon) = build_vx_window_icon() {
                viewport = viewport.with_icon(icon);
            }

            let native_options = eframe::NativeOptions {
                viewport,
                ..Default::default()
            };

            let run_res = eframe::run_native(
                "VectraCraft VX Studio",
                native_options,
                Box::new(move |cc| {
                    theme::apply_studio_theme(&cc.egui_ctx, initial_theme);
                    let mut app = VectraCraftNativeApp::new();
                    app.theme_mode = initial_theme;
                    app.theme_initialized = true;
                    app.egui_ctx = Some(cc.egui_ctx.clone());
                    app.vx_emblem_texture = theme::load_vx_emblem_texture(&cc.egui_ctx);
                    app.attach_shutdown_sink(Arc::clone(&sink_for_app));
                    if let Some(wav_path) = initial_wav {
                        app.open_wav_path(wav_path);
                    } else if load_reference {
                        app.load_builtin_reference();
                    }
                    Ok(Box::new(app))
                }),
            );

            if let Err(err) = run_res {
                eprintln!("VectraCraft VX Studio error: failed launching eframe window: {err}");
            }

            if let Ok(mut handles) = shutdown_handles.lock() {
                for handle in handles.drain(..) {
                    handle.join();
                }
            }
        }
    }
}
