//! Small cross-platform compatibility layer for SpectraCraft.
//!
//! Responsibilities isolated here:
//! - Always-available host metadata & portable path helpers (Linux, Windows, macOS, and future mobile targets).
//! - Optional platform adapters behind fine-grained features (consumed by `apps/spectracraft-gpui`):
//!   - Native file dialogs (`#[cfg(feature = "dialogs")]`, `rfd`: Linux xdg-portal, Windows IFileDialog, macOS NSOpenPanel/NSSavePanel)
//!   - Native audio output device (`#[cfg(feature = "playback")]`, `rodio` / `cpal`: Linux ALSA, Windows WASAPI, macOS CoreAudio)
//!
//! Core audio stages (dry regeneration, surgical region editing, microphone, room, plugin slot)
//! MUST NOT depend on desktop platform APIs.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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

/// Native or headless shell connected to the shared `spectracraft-mono` Rust engine.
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
/// to the shared `spectracraft-mono` core engine and GPUI/Tauri shells.
pub fn supported_platform_matrix() -> Vec<PlatformTargetSpec> {
    let preset_fmt = "spectracraft_mono::app_session::SessionPreset (JSON v1)".to_owned();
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
            notes: "Tauri 2 iOS shell over shared spectracraft-mono core (--no-default-features); upstream gpui_platform does not provide a UIKit backend."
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
            notes: "Tauri 2 Android shell over shared spectracraft-mono core (--no-default-features); upstream gpui_platform does not provide an Android surface backend."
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

/// Best-effort user home directory across Linux, macOS, Windows, iOS, and Android without external crates.
pub fn user_home_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        if let Some(p) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(p));
        }
        if let (Some(drive), Some(path)) =
            (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH"))
        {
            let mut combined = drive;
            combined.push(path);
            if !combined.is_empty() {
                return Some(PathBuf::from(combined));
            }
        }
        None
    } else {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }
}

/// Standard per-OS user application data directory for SpectraCraft sessions and preferences.
pub fn app_data_dir() -> PathBuf {
    if let Some(override_dir) = std::env::var_os("SPECTRACRAFT_DATA_DIR").filter(|v| !v.is_empty())
    {
        return PathBuf::from(override_dir);
    }
    if cfg!(any(target_os = "macos", target_os = "ios")) {
        if let Some(home) = user_home_dir() {
            return home
                .join("Library")
                .join("Application Support")
                .join("SpectraCraft");
        }
    } else if cfg!(target_os = "windows") {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(appdata).join("SpectraCraft");
        }
        if let Some(home) = user_home_dir() {
            return home.join("AppData").join("Roaming").join("SpectraCraft");
        }
    } else {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("spectracraft");
        }
        if let Some(home) = user_home_dir() {
            return home.join(".local").join("share").join("spectracraft");
        }
    }
    temp_dir().join("spectracraft")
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

/// Native desktop file dialogs (Linux xdg-portal, Windows IFileDialog, macOS NSOpenPanel/NSSavePanel).
#[cfg(feature = "dialogs")]
pub mod dialogs {
    use std::path::PathBuf;

    pub fn pick_wav_file() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("WAV", &["wav"])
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
            .add_filter("SpectraCraft Session", &["json"])
            .pick_file()
    }

    pub fn save_session_file(default_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("SpectraCraft Session", &["json"])
            .save_file()
    }

    pub fn pick_export_folder() -> Option<PathBuf> {
        rfd::FileDialog::new().pick_folder()
    }

    pub fn save_report_file(default_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter(
                "SpectraCraft Report (PDF / DOCX / Markdown)",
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
    sink: Option<rodio::Sink>,
    shutdown_tx: Option<std::sync::mpsc::SyncSender<()>>,
    stream_owner: Option<std::thread::JoinHandle<()>>,
    started_at: f64,
}

#[cfg(feature = "playback")]
impl AudioPlayback {
    /// Opens the default OS audio output device on a dedicated stream-owner thread and starts mono playback at `sample_rate`.
    pub fn play_mono(
        sample_rate: u32,
        samples: Vec<f32>,
        started_at: f64,
    ) -> std::result::Result<Self, String> {
        let (init_tx, init_rx) =
            std::sync::mpsc::sync_channel::<std::result::Result<rodio::Sink, String>>(1);
        let (shutdown_tx, shutdown_rx) = std::sync::mpsc::sync_channel::<()>(1);

        let owner = std::thread::Builder::new()
            .name("spectracraft-audio-stream".to_owned())
            .spawn(move || {
                let init_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let (stream, handle) =
                        rodio::OutputStream::try_default().map_err(|e| format!("{e}"))?;
                    let sink = rodio::Sink::try_new(&handle).map_err(|e| format!("{e}"))?;
                    sink.append(rodio::buffer::SamplesBuffer::new(1, sample_rate, samples));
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
                started_at,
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
}
