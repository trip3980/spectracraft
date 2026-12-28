// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Cross-platform native GPUI desktop entry point for VectraCraft (Windows, macOS, Linux).
//!
//! Launches a standalone GPUI workstation backed by shared `vectracraft-mono`
//! session, worker, visualization, blind reporting, DAW interchange, and playback operations.
//! Mobile targets (iOS / Android) connect to the exact same `vectracraft-mono` engine and
//! `SessionPreset` format through the Tauri 2 shell (`src-tauri/`).

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod audio_canvas;
mod bridge;
mod help_about;
mod inspector;
mod inspector_pro_spokes;
mod inspector_stage1_and_review_spokes;
mod theme;
mod transport;
mod volume_v_intent_spokes;
mod volume_v_spokes;
mod vx_voice_foundation;
mod workstation_panels;

use app::{VectraCraftGpuiApp, register_keybindings};
use bridge::BridgeShutdownHandle;
use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vectracraft_mono::platform;

enum LaunchMode {
    PrintPlatformInfo,
    RunGui {
        initial_wav: Option<PathBuf>,
        load_reference: bool,
    },
}

fn parse_launch_args<I>(args: I) -> LaunchMode
where
    I: IntoIterator<Item = String>,
{
    let mut initial_wav: Option<PathBuf> = None;
    let mut load_reference = false;
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--platform-info" | "--self-check" => return LaunchMode::PrintPlatformInfo,
            "--reference" | "--demo" => load_reference = true,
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
    }
}

fn main() {
    match parse_launch_args(std::env::args()) {
        LaunchMode::PrintPlatformInfo => {
            println!("{}", platform::platform_report_json());
        }
        LaunchMode::RunGui {
            initial_wav,
            load_reference,
        } => {
            let shutdown_handles: Arc<Mutex<Vec<BridgeShutdownHandle>>> =
                Arc::new(Mutex::new(Vec::new()));
            let shutdown_sink = Arc::clone(&shutdown_handles);

            application().run(move |cx: &mut App| {
                register_keybindings(cx);

                let bounds = Bounds::centered(None, size(px(1320.0), px(860.0)), cx);
                let initial_wav_for_window = initial_wav.clone();
                let sink_for_app = Arc::clone(&shutdown_sink);

                let window_handle = match cx.open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        titlebar: Some(TitlebarOptions {
                            title: Some("VectraCraft — Native GPUI Workstation".into()),
                            ..Default::default()
                        }),
                        focus: true,
                        ..Default::default()
                    },
                    move |_window, cx| {
                        cx.new(|cx| {
                            let mut app = VectraCraftGpuiApp::new(cx);
                            app.attach_shutdown_sink(Arc::clone(&sink_for_app));
                            if let Some(wav_path) = initial_wav_for_window {
                                app.open_wav_path(wav_path, cx);
                            } else if load_reference {
                                app.load_builtin_reference(cx);
                            }
                            app
                        })
                    },
                ) {
                    Ok(handle) => handle,
                    Err(err) => {
                        eprintln!(
                            "VectraCraft GPUI error: failed to open workstation window: {err}"
                        );
                        cx.quit();
                        return;
                    }
                };

                let weak_app = window_handle.entity(cx).ok().map(|e| e.downgrade());
                cx.on_window_closed(move |cx, _window_id| {
                    if let Some(weak) = &weak_app {
                        let _ = weak.update(cx, |app, _cx| {
                            app.schedule_shutdown();
                        });
                    }
                    cx.quit();
                })
                .detach();
                cx.activate(true);
            });

            // Join all background worker handles strictly outside the GPUI UI event loop
            // while retaining ownership until every writer finishes cleanly (F10).
            if let Ok(mut handles) = shutdown_handles.lock() {
                for handle in handles.drain(..) {
                    handle.join();
                }
            }
        }
    }
}
