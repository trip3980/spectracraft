// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Small cross-platform compatibility layer for VectraCraft.
//!
//! Responsibilities isolated here:
//! - Always-available host metadata & portable path helpers (Linux, Windows, macOS, and future mobile targets).
//! - Lock-free `AtomicRealtimeSliderBus` shared between UI faders and the streaming audio callback.
//! - Optional platform adapters behind fine-grained features (consumed by `apps/vectracraft-gpui`):
//!   - Native file dialogs (`#[cfg(feature = "dialogs")]`, `rfd`: Linux xdg-portal, Windows IFileDialog, macOS NSOpenPanel/NSSavePanel)
//!   - Native audio output device (`#[cfg(feature = "playback")]`, `rodio` / `cpal`: Linux ALSA, Windows WASAPI, macOS CoreAudio)
//!
//! Core audio stages (dry regeneration, surgical region editing, microphone, room, plugin slot)
//! MUST NOT depend on desktop platform APIs.

use crate::book_priors::{RealtimeSliderParams, SoloVectorStem};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

/// Target operating system family across desktop and mobile platforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostPlatform {
    Linux,
    Windows,
    MacOs,
    Ios,
    Android,
    Other,
}

impl HostPlatform {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linux => "Linux",
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Ios => "iOS",
            Self::Android => "Android",
            Self::Other => "Other",
        }
    }

    pub const fn is_mobile(self) -> bool {
        matches!(self, Self::Ios | Self::Android)
    }

    /// Map a Rust `std::env::consts::OS` string to a typed `HostPlatform`.
    pub fn for_target_os(os: &str) -> Self {
        match os {
            "linux" => Self::Linux,
            "windows" => Self::Windows,
            "macos" => Self::MacOs,
            "ios" => Self::Ios,
            "android" => Self::Android,
            _ => Self::Other,
        }
    }

    /// True when native Zed `gpui_platform` supports direct GPU windowing on this OS.
    pub const fn supports_native_gpui(self) -> bool {
        matches!(self, Self::Linux | Self::Windows | Self::MacOs)
    }
}

/// Native or headless shell connected to the shared `vectracraft-mono` Rust engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrontendShell {
    GpuiDesktop,
    TauriMobile,
    HeadlessCli,
}

impl FrontendShell {
    pub const fn label(self) -> &'static str {
        match self {
            Self::GpuiDesktop => "Native GPUI Desktop",
            Self::TauriMobile => "Tauri 2 Mobile (Shared Rust Core)",
            Self::HeadlessCli => "Headless Rust CLI",
        }
    }
}

/// Authoritative runtime capability summary shared across GPUI, Tauri mobile, and CLI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformCapabilities {
    pub platform: HostPlatform,
    pub os: String,
    pub arch: String,
    pub label: String,
    pub mobile: bool,
    pub supports_native_gpui: bool,
    pub recommended_shell: FrontendShell,
    pub gpu_backend: String,
    pub audio_backend: String,
    pub app_data_dir: String,
    pub temp_dir: String,
}

/// Declarative cross-platform delivery entry for Windows, Linux, macOS, iOS, and Android.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformTargetSpec {
    pub platform: HostPlatform,
    pub target_triples: Vec<String>,
    pub primary_shell: FrontendShell,
    pub secondary_shells: Vec<FrontendShell>,
    pub supports_native_gpui: bool,
    pub gpu_backend: String,
    pub audio_backend: String,
    pub shared_preset_format: String,
    pub notes: String,
}

/// Returns the current host OS family determined at compile time.
pub const fn current_platform() -> HostPlatform {
    if cfg!(target_os = "linux") {
        HostPlatform::Linux
    } else if cfg!(target_os = "windows") {
        HostPlatform::Windows
    } else if cfg!(target_os = "macos") {
        HostPlatform::MacOs
    } else if cfg!(target_os = "ios") {
        HostPlatform::Ios
    } else if cfg!(target_os = "android") {
        HostPlatform::Android
    } else {
        HostPlatform::Other
    }
}

/// Recommended GPU backend descriptor for `platform`.
pub const fn gpu_backend_for(platform: HostPlatform) -> &'static str {
    match platform {
        HostPlatform::Windows => "DirectX 11/12 (GPUI)",
        HostPlatform::Linux => "Vulkan / Wayland / X11 (GPUI)",
        HostPlatform::MacOs => "Metal (GPUI)",
        HostPlatform::Ios => "WKWebView / Metal (Tauri 2 iOS; gpui_platform is desktop-only)",
        HostPlatform::Android => "Android WebView (Tauri 2 Android; gpui_platform is desktop-only)",
        HostPlatform::Other => "Headless / Portable Core",
    }
}

/// Recommended audio backend descriptor for `platform`.
pub const fn audio_backend_for(platform: HostPlatform) -> &'static str {
    match platform {
        HostPlatform::Windows => "WASAPI (rodio / cpal)",
        HostPlatform::Linux => "ALSA (rodio / cpal)",
        HostPlatform::MacOs => "CoreAudio (rodio / cpal)",
        HostPlatform::Ios => "AVAudioSession / WebAudio (Tauri 2 iOS)",
        HostPlatform::Android => "AAudio / Oboe / WebAudio (Tauri 2 Android)",
        HostPlatform::Other => "Offline WAV / Portable Core",
    }
}

/// Recommended primary native shell for `platform`.
pub const fn recommended_shell_for(platform: HostPlatform) -> FrontendShell {
    if platform.supports_native_gpui() {
        FrontendShell::GpuiDesktop
    } else if platform.is_mobile() {
        FrontendShell::TauriMobile
    } else {
        FrontendShell::HeadlessCli
    }
}

/// Returns the current host's full cross-platform & GPUI capability descriptor.
pub fn current_capabilities() -> PlatformCapabilities {
    let platform = current_platform();
    PlatformCapabilities {
        platform,
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        label: platform.label().to_owned(),
        mobile: platform.is_mobile(),
        supports_native_gpui: platform.supports_native_gpui(),
        recommended_shell: recommended_shell_for(platform),
        gpu_backend: gpu_backend_for(platform).to_owned(),
        audio_backend: audio_backend_for(platform).to_owned(),
        app_data_dir: app_data_dir().display().to_string(),
        temp_dir: temp_dir().display().to_string(),
    }
}

/// Returns the canonical 5-platform delivery matrix connecting Windows, Linux, macOS, iOS, and Android
/// to the shared `vectracraft-mono` core engine and GPUI/Tauri shells.
pub fn supported_platform_matrix() -> Vec<PlatformTargetSpec> {
    let preset_fmt = "vectracraft_mono::app_session::SessionPreset (JSON v1)".to_owned();
    vec![
        PlatformTargetSpec {
            platform: HostPlatform::Windows,
            target_triples: vec!["x86_64-pc-windows-msvc".to_owned()],
            primary_shell: FrontendShell::GpuiDesktop,
            secondary_shells: vec![],
            supports_native_gpui: true,
            gpu_backend: gpu_backend_for(HostPlatform::Windows).to_owned(),
            audio_backend: audio_backend_for(HostPlatform::Windows).to_owned(),
            shared_preset_format: preset_fmt.clone(),
            notes: "Sole native desktop via GPUI (.exe/zip) + CLI.".to_owned(),
        },
        PlatformTargetSpec {
            platform: HostPlatform::Linux,
            target_triples: vec![
                "x86_64-unknown-linux-gnu".to_owned(),
                "aarch64-unknown-linux-gnu".to_owned(),
            ],
            primary_shell: FrontendShell::GpuiDesktop,
            secondary_shells: vec![],
            supports_native_gpui: true,
            gpu_backend: gpu_backend_for(HostPlatform::Linux).to_owned(),
            audio_backend: audio_backend_for(HostPlatform::Linux).to_owned(),
            shared_preset_format: preset_fmt.clone(),
            notes: "Sole native desktop via GPUI (Wayland/X11/Vulkan) + CLI.".to_owned(),
        },
        PlatformTargetSpec {
            platform: HostPlatform::MacOs,
            target_triples: vec![
                "aarch64-apple-darwin".to_owned(),
                "x86_64-apple-darwin".to_owned(),
            ],
            primary_shell: FrontendShell::GpuiDesktop,
            secondary_shells: vec![],
            supports_native_gpui: true,
            gpu_backend: gpu_backend_for(HostPlatform::MacOs).to_owned(),
            audio_backend: audio_backend_for(HostPlatform::MacOs).to_owned(),
            shared_preset_format: preset_fmt.clone(),
            notes: "Sole native desktop via GPUI (Metal + CoreAudio) + CLI.".to_owned(),
        },
        PlatformTargetSpec {
            platform: HostPlatform::Ios,
            target_triples: vec![
                "aarch64-apple-ios".to_owned(),
                "aarch64-apple-ios-sim".to_owned(),
            ],
            primary_shell: FrontendShell::TauriMobile,
            secondary_shells: vec![],
            supports_native_gpui: false,
            gpu_backend: gpu_backend_for(HostPlatform::Ios).to_owned(),
            audio_backend: audio_backend_for(HostPlatform::Ios).to_owned(),
            shared_preset_format: preset_fmt.clone(),
            notes: "Tauri 2 iOS shell over shared vectracraft-mono core (--no-default-features); upstream gpui_platform does not provide a UIKit backend."
                .to_owned(),
        },
        PlatformTargetSpec {
            platform: HostPlatform::Android,
            target_triples: vec![
                "aarch64-linux-android".to_owned(),
                "armv7-linux-androideabi".to_owned(),
                "x86_64-linux-android".to_owned(),
            ],
            primary_shell: FrontendShell::TauriMobile,
            secondary_shells: vec![],
            supports_native_gpui: false,
            gpu_backend: gpu_backend_for(HostPlatform::Android).to_owned(),
            audio_backend: audio_backend_for(HostPlatform::Android).to_owned(),
            shared_preset_format: preset_fmt,
            notes: "Tauri 2 Android shell over shared vectracraft-mono core (--no-default-features); upstream gpui_platform does not provide an Android surface backend."
                .to_owned(),
        },
    ]
}

/// Serialize `current_capabilities()` and `supported_platform_matrix()` to pretty JSON.
pub fn platform_report_json() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "current": current_capabilities(),
        "targets": supported_platform_matrix(),
    }))
    .unwrap_or_else(|_| "{}".to_owned())
}

/// Portable OS temporary directory (never hardcodes `/tmp`).
pub fn temp_dir() -> PathBuf {
    std::env::temp_dir()
}

fn clean_env_path(key: &str) -> Option<PathBuf> {
    let raw = std::env::var_os(key)?;
    if let Some(text) = raw.to_str() {
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return None;
        }
        Some(PathBuf::from(trimmed))
    } else if raw.is_empty() {
        None
    } else {
        Some(PathBuf::from(raw))
    }
}

/// Best-effort user home directory across Linux, macOS, Windows, iOS, and Android without external crates.
pub fn user_home_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        if let Some(p) = clean_env_path("USERPROFILE") {
            return Some(p);
        }
        if let (Some(drive), Some(path)) =
            (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH"))
        {
            let mut combined = drive;
            combined.push(path);
            if let Some(text) = combined.to_str() {
                let trimmed = text.trim();
                if !trimmed.is_empty() && !trimmed.chars().any(char::is_control) {
                    return Some(PathBuf::from(trimmed));
                }
            } else if !combined.is_empty() {
                return Some(PathBuf::from(combined));
            }
        }
        None
    } else {
        clean_env_path("HOME")
    }
}

/// Standard per-OS user application data directory for VectraCraft sessions and preferences.
pub fn app_data_dir() -> PathBuf {
    if let Some(override_dir) = clean_env_path("VECTRACRAFT_DATA_DIR") {
        return override_dir;
    }
    if cfg!(any(target_os = "macos", target_os = "ios")) {
        if let Some(home) = user_home_dir() {
            return home
                .join("Library")
                .join("Application Support")
                .join("VectraCraft");
        }
    } else if cfg!(target_os = "windows") {
        if let Some(appdata) = clean_env_path("APPDATA") {
            return appdata.join("VectraCraft");
        }
        if let Some(home) = user_home_dir() {
            return home.join("AppData").join("Roaming").join("VectraCraft");
        }
    } else {
        if let Some(xdg) = clean_env_path("XDG_DATA_HOME") {
            return xdg.join("vectracraft");
        }
        if let Some(home) = user_home_dir() {
            return home.join(".local").join("share").join("vectracraft");
        }
    }
    temp_dir().join("vectracraft")
}

/// Normalizes a path pasted or typed by a user across Windows, macOS, and Linux:
/// - trims surrounding whitespace
/// - strips matching surrounding single or double quotes (e.g. Windows Explorer "Copy as path")
/// - expands a leading `~/` or `~\` against `user_home_dir()`
pub fn normalize_user_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let unquoted = if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    if let Some(rest) = unquoted
        .strip_prefix("~/")
        .or_else(|| unquoted.strip_prefix("~\\"))
    {
        if let Some(home) = user_home_dir() {
            return home.join(rest);
        }
    } else if unquoted == "~" {
        if let Some(home) = user_home_dir() {
            return home;
        }
    }
    PathBuf::from(unquoted)
}

/// Validates a local project/DAW asset path or `file://` URL using `craft-docpath`,
/// rejecting remote UNC/SMB shares, device paths, Windows ADS colons, and non-file schemes.
pub fn validate_safe_local_asset_path(
    raw: &str,
    anchor_doc: Option<&std::path::Path>,
) -> std::result::Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err("Empty or control-character local asset path".to_owned());
    }
    let decoded_owned;
    let candidate = if trimmed.to_ascii_lowercase().starts_with("file:") {
        decoded_owned = craft_docpath::read_file_url(trimmed)
            .map_err(|r| format!("Refused file URL ({r:?})"))?;
        decoded_owned.as_str()
    } else {
        trimmed
    };
    if craft_docpath::classify(candidate) != craft_docpath::PathKind::Local
        || !craft_docpath::is_local(candidate)
    {
        return Err(format!(
            "Refused non-local or unsafe asset path: {candidate}"
        ));
    }
    craft_docpath::resolve_absolute(candidate, anchor_doc)
        .map_err(|r| format!("Refused asset path ({r:?}): {candidate}"))
}

/// Clamp an optional `[start_sample, end_sample)` audio playback/viewport slice safely within `total_len`.
pub fn clamp_playback_slice(
    total_len: usize,
    start_sample: usize,
    end_sample: Option<usize>,
) -> (usize, usize) {
    let end = end_sample.unwrap_or(total_len).min(total_len);
    let start = start_sample.min(end);
    (start, end)
}

fn solo_stem_to_u8(stem: SoloVectorStem) -> u8 {
    match stem {
        SoloVectorStem::FullMix => 0,
        SoloVectorStem::PluckDetail => 1,
        SoloVectorStem::DryStrings => 2,
        SoloVectorStem::WoodenBody => 3,
        SoloVectorStem::StageDepth => 4,
        SoloVectorStem::RemovedAir => 5,
    }
}

fn solo_stem_from_u8(code: u8) -> SoloVectorStem {
    match code {
        1 => SoloVectorStem::PluckDetail,
        2 => SoloVectorStem::DryStrings,
        3 => SoloVectorStem::WoodenBody,
        4 => SoloVectorStem::StageDepth,
        5 => SoloVectorStem::RemovedAir,
        _ => SoloVectorStem::FullMix,
    }
}

fn sanitize_slider_coord(v: f64, default_v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        default_v
    }
}

/// Wait-free, zero-allocation atomic parameter bus connecting UI slider drags directly to the
/// real-time audio playback thread so fader scrubs audition gaplessly without restarting OS streams.
#[derive(Debug)]
pub struct AtomicRealtimeSliderBus {
    fullness_bits: AtomicU64,
    pluck_bits: AtomicU64,
    cleanliness_bits: AtomicU64,
    solo_removed_air: AtomicBool,
    pro_solo_stem: AtomicU8,
}

impl Default for AtomicRealtimeSliderBus {
    fn default() -> Self {
        Self::new(RealtimeSliderParams::default())
    }
}

impl AtomicRealtimeSliderBus {
    pub fn new(initial: RealtimeSliderParams) -> Self {
        let bus = Self {
            fullness_bits: AtomicU64::new(0.35_f64.to_bits()),
            pluck_bits: AtomicU64::new(0.53_f64.to_bits()),
            cleanliness_bits: AtomicU64::new(0.50_f64.to_bits()),
            solo_removed_air: AtomicBool::new(false),
            pro_solo_stem: AtomicU8::new(0),
        };
        bus.store(initial);
        bus
    }

    #[inline]
    pub fn store(&self, params: RealtimeSliderParams) {
        let f = sanitize_slider_coord(params.fullness_and_depth_0_to_1, 0.35);
        let p = sanitize_slider_coord(params.pluck_clarity_0_to_1, 0.53);
        let c = sanitize_slider_coord(params.floor_cleanliness_0_to_1, 0.50);
        self.fullness_bits.store(f.to_bits(), Ordering::Relaxed);
        self.pluck_bits.store(p.to_bits(), Ordering::Relaxed);
        self.cleanliness_bits.store(c.to_bits(), Ordering::Relaxed);
        self.solo_removed_air
            .store(params.solo_removed_air, Ordering::Relaxed);
        self.pro_solo_stem
            .store(solo_stem_to_u8(params.pro_solo_stem), Ordering::Relaxed);
    }

    #[inline]
    pub fn load(&self) -> RealtimeSliderParams {
        let f = sanitize_slider_coord(
            f64::from_bits(self.fullness_bits.load(Ordering::Relaxed)),
            0.35,
        );
        let p = sanitize_slider_coord(
            f64::from_bits(self.pluck_bits.load(Ordering::Relaxed)),
            0.53,
        );
        let c = sanitize_slider_coord(
            f64::from_bits(self.cleanliness_bits.load(Ordering::Relaxed)),
            0.50,
        );
        RealtimeSliderParams {
            fullness_and_depth_0_to_1: f,
            pluck_clarity_0_to_1: p,
            floor_cleanliness_0_to_1: c,
            solo_removed_air: self.solo_removed_air.load(Ordering::Relaxed),
            pro_solo_stem: solo_stem_from_u8(self.pro_solo_stem.load(Ordering::Relaxed)),
        }
    }
}

/// Native desktop file dialogs (Linux xdg-portal, Windows IFileDialog, macOS NSOpenPanel/NSSavePanel).
#[cfg(feature = "dialogs")]
pub mod dialogs {
    use std::path::PathBuf;

    pub fn pick_wav_file() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("WAV", &["wav"])
            .pick_file()
    }

    pub fn pick_sampler_or_library_file() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter(
                "Open Sampler & Zero-Copy Library (.dslibrary / .dspreset / .sfz / .sf2 / .exs / .wav)",
                &["dslibrary", "dspreset", "sfz", "sf2", "exs", "wav", "dsproduct"],
            )
            .pick_file()
    }

    pub fn save_wav_file(default_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("WAV", &["wav"])
            .save_file()
    }

    pub fn pick_session_file() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("VectraCraft Session", &["json"])
            .pick_file()
    }

    pub fn save_session_file(default_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("VectraCraft Session", &["json"])
            .save_file()
    }

    pub fn pick_export_folder() -> Option<PathBuf> {
        rfd::FileDialog::new().pick_folder()
    }

    pub fn save_report_file(default_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter(
                "VectraCraft Report (PDF / DOCX / Markdown)",
                &["pdf", "docx", "md"],
            )
            .save_file()
    }
}

/// Native desktop mono audio playback handle backed by `rodio` / `cpal`
/// (Linux ALSA, Windows WASAPI, macOS CoreAudio).
///
/// Owns `rodio::OutputStream` on a dedicated stream-owner thread so opening or tearing down
/// OS audio endpoints never contends with UI-thread COM/STA apartments (e.g. Windows GPUI STA
/// vs WASAPI), and guarantees `rodio::Sink` is stopped and dropped strictly before
/// `rodio::OutputStream` is dropped on its creation thread (`RD-PLAT-001`).
#[cfg(feature = "playback")]
pub struct AudioPlayback {
    pub(crate) sink: Option<rodio::Sink>,
    pub(crate) shutdown_tx: Option<std::sync::mpsc::SyncSender<()>>,
    pub(crate) stream_owner: Option<std::thread::JoinHandle<()>>,
    pub(crate) started_at: f64,
}

#[cfg(feature = "playback")]
impl AudioPlayback {
    /// Opens the default OS audio output device on a dedicated stream-owner thread and starts mono playback at `sample_rate`.
    pub fn play_mono(
        sample_rate: u32,
        mut samples: Vec<f32>,
        started_at: f64,
    ) -> std::result::Result<Self, String> {
        let safe_rate = sample_rate.clamp(8_000, 384_000);
        for s in &mut samples {
            if !s.is_finite() || s.abs() < f32::MIN_POSITIVE {
                *s = 0.0;
            }
        }
        let safe_started_at = if started_at.is_finite() {
            started_at.max(0.0)
        } else {
            0.0
        };
        let (init_tx, init_rx) =
            std::sync::mpsc::sync_channel::<std::result::Result<rodio::Sink, String>>(1);
        let (shutdown_tx, shutdown_rx) = std::sync::mpsc::sync_channel::<()>(1);

        let owner = std::thread::Builder::new()
            .name("vectracraft-audio-stream".to_owned())
            .spawn(move || {
                let init_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let (stream, handle) =
                        rodio::OutputStream::try_default().map_err(|e| format!("{e}"))?;
                    let sink = rodio::Sink::try_new(&handle).map_err(|e| format!("{e}"))?;
                    sink.append(rodio::buffer::SamplesBuffer::new(1, safe_rate, samples));
                    Ok::<(rodio::OutputStream, rodio::Sink), String>((stream, sink))
                }));

                match init_result {
                    Ok(Ok((stream, sink))) => {
                        if init_tx.send(Ok(sink)).is_ok() {
                            let _ = shutdown_rx.recv();
                        }
                        drop(stream);
                    }
                    Ok(Err(err)) => {
                        let _ = init_tx.send(Err(err));
                    }
                    Err(_) => {
                        let _ = init_tx.send(Err(
                            "Audio output driver panicked during initialization".to_owned(),
                        ));
                    }
                }
            })
            .map_err(|e| format!("failed to spawn audio stream thread: {e}"))?;

        match init_rx.recv() {
            Ok(Ok(sink)) => Ok(Self {
                sink: Some(sink),
                shutdown_tx: Some(shutdown_tx),
                stream_owner: Some(owner),
                started_at: safe_started_at,
            }),
            Ok(Err(err)) => {
                let _ = owner.join();
                Err(err)
            }
            Err(_) => {
                let _ = owner.join();
                Err("Audio output stream thread exited unexpectedly".to_owned())
            }
        }
    }

    /// Starts mono playback from only the requested `[start_sample, end_sample)` slice without copying the full track.
    pub fn play_mono_slice(
        sample_rate: u32,
        samples: &[f32],
        start_sample: usize,
        end_sample: Option<usize>,
        started_at: f64,
    ) -> std::result::Result<Self, String> {
        let (s0, s1) = clamp_playback_slice(samples.len(), start_sample, end_sample);
        Self::play_mono(sample_rate, samples[s0..s1].to_vec(), started_at)
    }

    /// Starts gapless real-time streaming mono playback mixed in 256-sample blocks directly from
    /// `CachedHdrVectorStems` and `AtomicRealtimeSliderBus` (`0` heap allocations per audio block,
    /// `< 5.4 ms` fader response at 48 kHz, and `0` stream restarts while dragging sliders).
    pub fn play_live_vector_stems_slice(
        stems: std::sync::Arc<crate::book_priors::CachedHdrVectorStems>,
        bus: std::sync::Arc<AtomicRealtimeSliderBus>,
        start_sample: usize,
        end_sample: Option<usize>,
        started_at: f64,
    ) -> std::result::Result<Self, String> {
        let safe_started_at = if started_at.is_finite() {
            started_at.max(0.0)
        } else {
            0.0
        };
        let total_len = stems.len();
        let (s0, s1) = clamp_playback_slice(total_len, start_sample, end_sample);
        let source = LiveVectorStemSource::new(stems, bus, s0, s1);

        let (init_tx, init_rx) =
            std::sync::mpsc::sync_channel::<std::result::Result<rodio::Sink, String>>(1);
        let (shutdown_tx, shutdown_rx) = std::sync::mpsc::sync_channel::<()>(1);

        let owner = std::thread::Builder::new()
            .name("vectracraft-audio-stream".to_owned())
            .spawn(move || {
                let init_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let (stream, handle) =
                        rodio::OutputStream::try_default().map_err(|e| format!("{e}"))?;
                    let sink = rodio::Sink::try_new(&handle).map_err(|e| format!("{e}"))?;
                    sink.append(source);
                    Ok::<(rodio::OutputStream, rodio::Sink), String>((stream, sink))
                }));

                match init_result {
                    Ok(Ok((stream, sink))) => {
                        if init_tx.send(Ok(sink)).is_ok() {
                            let _ = shutdown_rx.recv();
                        }
                        drop(stream);
                    }
                    Ok(Err(err)) => {
                        let _ = init_tx.send(Err(err));
                    }
                    Err(_) => {
                        let _ = init_tx.send(Err(
                            "Audio output driver panicked during initialization".to_owned(),
                        ));
                    }
                }
            })
            .map_err(|e| format!("failed to spawn audio stream thread: {e}"))?;

        match init_rx.recv() {
            Ok(Ok(sink)) => Ok(Self {
                sink: Some(sink),
                shutdown_tx: Some(shutdown_tx),
                stream_owner: Some(owner),
                started_at: safe_started_at,
            }),
            Ok(Err(err)) => {
                let _ = owner.join();
                Err(err)
            }
            Err(_) => {
                let _ = owner.join();
                Err("Audio output stream thread exited unexpectedly".to_owned())
            }
        }
    }

    /// Returns true once the queued audio buffer has finished playing.
    pub fn is_finished(&self) -> bool {
        self.sink.as_ref().is_none_or(rodio::Sink::empty)
    }

    /// Returns the playback-owned timeline cursor position in seconds.
    pub fn position_secs(&self) -> f64 {
        self.started_at
            + self
                .sink
                .as_ref()
                .map_or(0.0, |s| s.get_pos().as_secs_f64())
    }

    fn teardown(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
            drop(sink);
        }
        drop(self.shutdown_tx.take());
        if let Some(owner) = self.stream_owner.take() {
            let _ = owner.join();
        }
    }

    /// Stops playback and returns the final cursor position (falling back to `fallback_cursor` if finished).
    pub fn stop(mut self, fallback_cursor: f64) -> f64 {
        let pos = if self.is_finished() {
            fallback_cursor
        } else {
            self.position_secs()
        };
        self.teardown();
        pos
    }
}

#[cfg(feature = "playback")]
impl Drop for AudioPlayback {
    fn drop(&mut self) {
        self.teardown();
    }
}

pub const LIVE_STEM_CHUNK_FRAMES: usize = 256;

/// Zero-allocation streaming audio iterator (and `rodio::Source` under `playback`) mixing
/// pre-split `CachedHdrVectorStems` in 256-frame blocks using live parameters from `AtomicRealtimeSliderBus`.
pub struct LiveVectorStemSource {
    stems: std::sync::Arc<crate::book_priors::CachedHdrVectorStems>,
    bus: std::sync::Arc<AtomicRealtimeSliderBus>,
    sample_rate: u32,
    start_sample: usize,
    end_sample: usize,
    next_frame: usize,
    chunk_buf: [f32; LIVE_STEM_CHUNK_FRAMES],
    chunk_len: usize,
    chunk_idx: usize,
}

impl LiveVectorStemSource {
    pub fn new(
        stems: std::sync::Arc<crate::book_priors::CachedHdrVectorStems>,
        bus: std::sync::Arc<AtomicRealtimeSliderBus>,
        start_sample: usize,
        end_sample: usize,
    ) -> Self {
        let total = stems.len();
        let (s0, s1) = clamp_playback_slice(total, start_sample, end_sample.into());
        let sample_rate = stems.sample_rate.clamp(8_000, 384_000);
        Self {
            stems,
            bus,
            sample_rate,
            start_sample: s0,
            end_sample: s1,
            next_frame: s0,
            chunk_buf: [0.0; LIVE_STEM_CHUNK_FRAMES],
            chunk_len: 0,
            chunk_idx: 0,
        }
    }

    #[inline]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate
    }

    #[inline]
    pub const fn total_frames(&self) -> usize {
        self.end_sample.saturating_sub(self.start_sample)
    }

    #[inline]
    fn refill_chunk(&mut self) -> bool {
        if self.next_frame >= self.end_sample {
            return false;
        }
        let n = (self.end_sample - self.next_frame).min(LIVE_STEM_CHUNK_FRAMES);
        let sliders = self.bus.load();
        crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_slice_into(
            &self.stems,
            &sliders,
            self.next_frame,
            &mut self.chunk_buf[..n],
        );
        for s in &mut self.chunk_buf[..n] {
            if !s.is_finite() || s.abs() < 1.0e-15 {
                *s = 0.0;
            }
        }
        self.next_frame += n;
        self.chunk_len = n;
        self.chunk_idx = 0;
        true
    }
}

impl Iterator for LiveVectorStemSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.chunk_idx >= self.chunk_len && !self.refill_chunk() {
            return None;
        }
        let sample = self.chunk_buf[self.chunk_idx];
        self.chunk_idx += 1;
        Some(sample)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let buffered = self.chunk_len.saturating_sub(self.chunk_idx);
        let unmixed = self.end_sample.saturating_sub(self.next_frame);
        let rem = buffered.saturating_add(unmixed);
        (rem, Some(rem))
    }
}

#[cfg(feature = "playback")]
impl rodio::Source for LiveVectorStemSource {
    fn current_frame_len(&self) -> Option<usize> {
        let buffered = self.chunk_len.saturating_sub(self.chunk_idx);
        if buffered > 0 {
            Some(buffered)
        } else {
            let unmixed = self.end_sample.saturating_sub(self.next_frame);
            (unmixed > 0).then(|| unmixed.min(LIVE_STEM_CHUNK_FRAMES))
        }
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        let frames = self.end_sample.saturating_sub(self.start_sample);
        Some(std::time::Duration::from_secs_f64(
            (frames as f64) / f64::from(self.sample_rate.max(1)),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_user_path_handles_whitespace_and_windows_quotes() {
        assert_eq!(
            normalize_user_path("  \"C:\\Audio\\take 1.wav\"  "),
            PathBuf::from("C:\\Audio\\take 1.wav")
        );
        assert_eq!(
            normalize_user_path("'/Users/artist/take.wav'"),
            PathBuf::from("/Users/artist/take.wav")
        );
        assert_eq!(
            normalize_user_path("relative/take.wav"),
            PathBuf::from("relative/take.wav")
        );
    }

    #[test]
    fn normalize_user_path_expands_tilde_when_home_available() {
        if let Some(home) = user_home_dir() {
            assert_eq!(normalize_user_path("~/take.wav"), home.join("take.wav"));
            assert_eq!(normalize_user_path("~"), home);
        }
    }

    #[test]
    fn host_paths_and_platform_label_are_populated() {
        assert!(!temp_dir().as_os_str().is_empty());
        assert!(!app_data_dir().as_os_str().is_empty());
        assert!(!current_platform().label().is_empty());
    }

    #[test]
    fn clamp_playback_slice_bounds_ranges_safely() {
        assert_eq!(clamp_playback_slice(1000, 250, None), (250, 1000));
        assert_eq!(clamp_playback_slice(1000, 250, Some(600)), (250, 600));
        assert_eq!(clamp_playback_slice(1000, 1500, Some(2000)), (1000, 1000));
        assert_eq!(clamp_playback_slice(1000, 800, Some(400)), (400, 400));
    }

    #[test]
    fn platform_matrix_connects_all_five_platforms_with_honest_gpui_and_mobile_shells() {
        let matrix = supported_platform_matrix();
        assert_eq!(matrix.len(), 5);
        for (os, expected_gpui, expected_mobile, expected_shell) in [
            ("windows", true, false, FrontendShell::GpuiDesktop),
            ("linux", true, false, FrontendShell::GpuiDesktop),
            ("macos", true, false, FrontendShell::GpuiDesktop),
            ("ios", false, true, FrontendShell::TauriMobile),
            ("android", false, true, FrontendShell::TauriMobile),
        ] {
            let p = HostPlatform::for_target_os(os);
            assert_eq!(p.supports_native_gpui(), expected_gpui);
            assert_eq!(p.is_mobile(), expected_mobile);
            assert_eq!(recommended_shell_for(p), expected_shell);
            let spec = matrix
                .iter()
                .find(|entry| entry.platform == p)
                .expect("target platform present in matrix");
            assert!(!spec.target_triples.is_empty());
            assert_eq!(spec.supports_native_gpui, expected_gpui);
            assert_eq!(spec.primary_shell, expected_shell);
            assert!(spec.secondary_shells.is_empty());
        }

        let report_json = platform_report_json();
        let parsed: serde_json::Value = serde_json::from_str(&report_json).unwrap();
        assert_eq!(parsed["targets"].as_array().map(|a| a.len()), Some(5));
        assert!(!parsed["current"]["os"].as_str().unwrap_or("").is_empty());
    }

    #[test]
    fn validate_safe_local_asset_path_blocks_hostile_paths_and_schemes() {
        for bad in [
            "",
            "   ",
            "\\\\attacker\\share\\track.wav",
            "//attacker/share/track.wav",
            "http://example.com/a.wav",
            "https://example.com/a.wav",
            "smb://server/share/a.wav",
            "ms-settings:privacy",
            "file.wav:stream",
            "bad\x00name.wav",
            "bad\nname.wav",
        ] {
            assert!(
                validate_safe_local_asset_path(bad, None).is_err(),
                "expected hostile path to be rejected: {bad:?}"
            );
        }
    }

    #[test]
    fn atomic_realtime_slider_bus_roundtrips_and_sanitizes_non_finite_values() {
        let bus = AtomicRealtimeSliderBus::default();
        assert_eq!(bus.load(), RealtimeSliderParams::default());

        let custom = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.82,
            pluck_clarity_0_to_1: 0.27,
            floor_cleanliness_0_to_1: 0.91,
            solo_removed_air: true,
            pro_solo_stem: SoloVectorStem::WoodenBody,
        };
        bus.store(custom);
        assert_eq!(bus.load(), custom);

        bus.store(RealtimeSliderParams {
            fullness_and_depth_0_to_1: f64::NAN,
            pluck_clarity_0_to_1: f64::INFINITY,
            floor_cleanliness_0_to_1: -3.0,
            solo_removed_air: false,
            pro_solo_stem: SoloVectorStem::StageDepth,
        });
        let sanitized = bus.load();
        assert!((sanitized.fullness_and_depth_0_to_1 - 0.35).abs() < 1.0e-12);
        assert!((sanitized.pluck_clarity_0_to_1 - 0.53).abs() < 1.0e-12);
        assert!((sanitized.floor_cleanliness_0_to_1 - 0.0).abs() < 1.0e-12);
        assert!(!sanitized.solo_removed_air);
        assert_eq!(sanitized.pro_solo_stem, SoloVectorStem::StageDepth);

        bus.store(RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.35,
            pluck_clarity_0_to_1: 4.5,
            floor_cleanliness_0_to_1: 0.50,
            solo_removed_air: false,
            pro_solo_stem: SoloVectorStem::FullMix,
        });
        assert!((bus.load().pluck_clarity_0_to_1 - 1.0).abs() < 1.0e-12);
    }

    #[test]
    fn live_vector_stem_source_responds_to_mid_stream_slider_bus_scrub_within_256_samples() {
        let rate = 48_000_u32;
        let frames = 640_usize;
        let input: Vec<f32> = (0..frames)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                (0.35 * (std::f64::consts::TAU * 220.0 * t).sin()
                    + 0.15 * (std::f64::consts::TAU * 880.0 * t).sin()) as f32
            })
            .collect();
        let controls = crate::book_priors::HdrSolidGradingControls {
            max_waves_per_slice: 16,
            ..Default::default()
        };
        let stems = std::sync::Arc::new(
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &input,
                rate,
                &crate::book_priors::CATALOG_204[0],
                &[],
                &controls,
            ),
        );
        let s_initial = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.10,
            pluck_clarity_0_to_1: 0.25,
            floor_cleanliness_0_to_1: 0.50,
            solo_removed_air: false,
            pro_solo_stem: SoloVectorStem::FullMix,
        };
        let s_updated = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.95,
            pluck_clarity_0_to_1: 0.85,
            floor_cleanliness_0_to_1: 0.20,
            solo_removed_air: false,
            pro_solo_stem: SoloVectorStem::WoodenBody,
        };
        let bus = std::sync::Arc::new(AtomicRealtimeSliderBus::new(s_initial));
        let mut src = LiveVectorStemSource::new(stems.clone(), bus.clone(), 0, frames);
        assert_eq!(src.sample_rate_hz(), rate);
        assert_eq!(src.total_frames(), frames);

        // Pull first 256-sample quantum with initial sliders.
        let chunk0: Vec<f32> = src.by_ref().take(LIVE_STEM_CHUNK_FRAMES).collect();
        assert_eq!(chunk0.len(), LIVE_STEM_CHUNK_FRAMES);
        let mut expected0 = [0.0_f32; LIVE_STEM_CHUNK_FRAMES];
        crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_slice_into(
            &stems,
            &s_initial,
            0,
            &mut expected0,
        );
        assert_eq!(chunk0.as_slice(), expected0.as_slice());

        // Mutate atomic bus mid-stream without restarting the source; very next 256-sample quantum
        // (< 5.4 ms at 48 kHz) must mix with s_updated bit-identically!
        bus.store(s_updated);
        let chunk1: Vec<f32> = src.by_ref().take(LIVE_STEM_CHUNK_FRAMES).collect();
        assert_eq!(chunk1.len(), LIVE_STEM_CHUNK_FRAMES);
        let mut expected1 = [0.0_f32; LIVE_STEM_CHUNK_FRAMES];
        crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_slice_into(
            &stems,
            &s_updated,
            LIVE_STEM_CHUNK_FRAMES,
            &mut expected1,
        );
        assert_eq!(chunk1.as_slice(), expected1.as_slice());
        assert_ne!(chunk1.as_slice(), &expected0[..]);

        // Drain tail frames (640 - 512 = 128).
        let tail: Vec<f32> = src.collect();
        assert_eq!(tail.len(), frames - 2 * LIVE_STEM_CHUNK_FRAMES);
    }

    #[test]
    fn live_vector_stem_source_handles_micro_slices_extreme_rates_and_flushes_subnormals() {
        let controls = crate::book_priors::HdrSolidGradingControls {
            max_waves_per_slice: 16,
            ..Default::default()
        };
        let mut raw_stems =
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &[0.25_f32, -0.20_f32, 0.15_f32],
                8_000,
                &crate::book_priors::CATALOG_204[0],
                &[],
                &controls,
            );
        raw_stems.sample_rate = 0;
        raw_stems.dry_core_strings_mono = vec![0.25_f32, f32::NAN, 1.0e-40_f32];
        raw_stems.discarded_trash_bin_mono = vec![f32::INFINITY, -1.0e-39_f32, 0.5_f32];
        let bus = std::sync::Arc::new(AtomicRealtimeSliderBus::default());

        // 0 Hz clamps cleanly to 8_000 Hz; inverted [3, 1] slice yields 0 frames without panic.
        let stems_zero_rate = std::sync::Arc::new(raw_stems.clone());
        let mut empty_src = LiveVectorStemSource::new(stems_zero_rate.clone(), bus.clone(), 3, 1);
        assert_eq!(empty_src.sample_rate_hz(), 8_000);
        assert_eq!(empty_src.total_frames(), 0);
        assert_eq!(empty_src.next(), None);

        // 1-frame and 3-frame micro-buffers flush NaN and subnormals (< 1.0e-15) to exact 0.0.
        let one_src: Vec<f32> =
            LiveVectorStemSource::new(stems_zero_rate.clone(), bus.clone(), 0, 1).collect();
        assert_eq!(one_src.len(), 1);
        assert!(one_src[0].is_finite());

        bus.store(RealtimeSliderParams {
            solo_removed_air: true,
            ..RealtimeSliderParams::default()
        });
        let three_src: Vec<f32> =
            LiveVectorStemSource::new(stems_zero_rate, bus.clone(), 0, 3).collect();
        assert_eq!(three_src, vec![0.0_f32, 0.0_f32, 0.5_f32]);

        // Above-ceiling sample rates clamp cleanly to 384_000 Hz.
        raw_stems.sample_rate = 768_000;
        let hi_src = LiveVectorStemSource::new(std::sync::Arc::new(raw_stems), bus, 0, 0);
        assert_eq!(hi_src.sample_rate_hz(), 384_000);
    }
}
