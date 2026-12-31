// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Thin compatibility wrapper around `craft-settings` (`storytold/craft-libs`).
//!
//! # Architectural Rule
//! All direct calls to `craft_settings` live in this module. The rest of VectraCraft
//! interacts only with `VectraCraftSettings`, `SettingsSnapshot`, and the helper functions
//! below. Unknown keys and comments in `config.toml` are preserved automatically by
//! `craft_settings` (`toml_edit::DocumentMut`) so future ArtCraft-wide schema additions
//! coexist without overwriting VectraCraft's own keys.
//!
//! # Exact `craft-settings` API Surface Currently Consumed
//! - `craft_settings::Settings` trait (`APP_ID`, `SCHEMA_VERSION`, `migrate`)
//! - `craft_settings::Location` (`Location::Auto`, `Location::Dir`, `Location::Memory`)
//! - `craft_settings::SettingsStore` (`open`, `get`, `set`, `flush`, `path`, `is_read_only`)
//! - `craft_settings::presets::PresetFolder` (`new`, `list`, `save`, `load`, `delete`)
//! - `craft_settings::DocumentMut` / `craft_settings::MigrateError`

use crate::reperform::VoicingControls;
use crate::Result;
use craft_settings::presets::PresetFolder;
use craft_settings::{DocumentMut, Location, MigrateError, Settings, SettingsStore};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

fn settings_io_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[cfg(test)]
pub(crate) fn test_env_lock() -> &'static Mutex<()> {
    static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    ENV_LOCK.get_or_init(|| Mutex::new(()))
}

/// Shared ArtCraft-scoped preferences. Kept in its own `[artcraft]` TOML table so
/// suite-wide schema updates can be adopted cleanly without rewriting VectraCraft keys.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtCraftSharedPrefs {
    /// Suite-wide theme preference (`"dark"` default; `"light"` optional).
    pub theme: String,
    /// When a user accepts an update, automatically incorporate updates to shared ArtCraft
    /// crates already pinned by VectraCraft (`craft-pdf`, `craft-atomic`, `craft-settings`)
    /// behind thin wrappers while leaving unused crates unlinked.
    pub auto_incorporate_shared_crates: bool,
}

impl Default for ArtCraftSharedPrefs {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            auto_incorporate_shared_crates: true,
        }
    }
}

/// Opt-in launch update check & user choice persistence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatePrefs {
    /// Whether to run a non-blocking background update check on launch.
    pub check_on_launch: bool,
    /// Check direct Cargo.toml dependencies in addition to craft-libs pins.
    pub check_direct_dependencies: bool,
    /// Last user choice: `"none" | "not_now" | "download_later" | "updated"`.
    pub last_action: String,
    /// Version notice fingerprint dismissed with "Not now" (cleared when a newer version appears).
    pub dismissed_notice_id: Option<String>,
    /// Revision or tag fetched via "Download and update later", awaiting explicit confirmation.
    pub pending_staged_target: Option<String>,
    /// Human-readable timestamp or note of last completed update.
    pub last_updated_at: Option<String>,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            check_on_launch: true,
            check_direct_dependencies: true,
            last_action: "none".into(),
            dismissed_notice_id: None,
            pending_staged_target: None,
            last_updated_at: None,
        }
    }
}

/// Before/After technical report & viewer preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportPrefs {
    /// Render the in-program technical report viewer in dark mode (default: true).
    pub dark_mode_viewer: bool,
    /// Default report export format: `"pdf" | "markdown" | "docx"`.
    pub default_export_format: String,
    /// Automatically open the report viewer once a blind report finishes generating.
    pub auto_open_viewer: bool,
}

impl Default for ReportPrefs {
    fn default() -> Self {
        Self {
            dark_mode_viewer: true,
            default_export_format: "pdf".into(),
            auto_open_viewer: true,
        }
    }
}

/// Local user-specific paths (stored only in local uncommitted `config.toml`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PathPrefs {
    pub last_input_dir: String,
    pub last_export_dir: String,
}

/// Optional integration metadata (stores only environment variable name, never raw secrets).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationPrefs {
    /// Environment variable inspected for optional AI-assist capability (never committed or echoed).
    pub ai_assist_env_var: String,
}

impl Default for IntegrationPrefs {
    fn default() -> Self {
        Self {
            ai_assist_env_var: "GEMINI_API_KEY".into(),
        }
    }
}

/// First-launch `VCSAL-1.0` Clickwrap EULA & SHA-256 receipt persisted inside `[eula]`
/// of `config.toml` (`Location::Auto` / `Location::Dir` / `Location::Memory`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EulaAcceptancePrefs {
    /// Accepted license identifier (e.g. `"VCSAL-1.0"`).
    pub accepted_version: String,
    /// Lowercase 64-character SHA-256 hex digest of the exact `LICENSE` text accepted.
    pub accepted_license_sha256: String,
    /// UTC Unix epoch seconds when the user affirmatively accepted `VCSAL-1.0`.
    pub accepted_unix_epoch: u64,
    /// Surface that recorded acceptance (`"gpui_first_launch_clickwrap"`, `"cli_accept_eula_flag"`, etc.).
    pub acceptance_channel: String,
}

/// ArtCraft-style workspace panel, spectral display, and blend preferences (`[workspace]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspacePrefs {
    pub show_waveform: bool,
    pub show_spectrogram: bool,
    /// Continuous waveform/spectrogram height & visibility blend (`0.0` = Spec only, `1.0` = Wave only, `0.36` = balanced split).
    pub wave_spec_blend: f32,
    /// Display-only frequency axis scale (`"linear" | "log" | "mel"`).
    pub frequency_scale: String,
    /// Display-only spectrogram dynamic-range floor in dBFS (`-120.0..=-35.0`, default `-90.0`).
    pub spectrum_floor_db: f32,
    /// Display-only spectrogram frequency ceiling in Hz (`150.0..=48000.0`, default `12000.0`).
    pub display_max_hz: f32,
    /// Display-only spectrogram color palette (`"spectra_dark" | "viridis" | "magma" | "monochrome"`).
    pub color_map: String,
    /// Display-only spectrogram resolution mode (`"balanced" | "fine_pitch" | "fast_transient" | "adaptive_sparse"`).
    pub spectrogram_resolution: String,
    /// Optional MIDI octave / pitch-guide frequency overlay on spectrogram (`false` default).
    pub show_piano_roll_overlay: bool,
    pub show_inspector: bool,
    pub show_right_panel: bool,
    pub right_panel_tab: String,
    pub show_room_views: bool,
    pub show_diagnostics_dock: bool,
    pub show_tool_rail: bool,
    pub show_transport: bool,
    pub spatial_mode: String,
}

impl Default for WorkspacePrefs {
    fn default() -> Self {
        Self {
            show_waveform: true,
            show_spectrogram: true,
            wave_spec_blend: 0.36,
            frequency_scale: "linear".into(),
            spectrum_floor_db: -90.0,
            display_max_hz: 12_000.0,
            color_map: "spectra_dark".into(),
            spectrogram_resolution: "balanced".into(),
            show_piano_roll_overlay: false,
            show_inspector: true,
            show_right_panel: true,
            right_panel_tab: "inspector".into(),
            show_room_views: false,
            show_diagnostics_dock: false,
            show_tool_rail: true,
            show_transport: false,
            spatial_mode: "plans".into(),
        }
    }
}

/// Persisted defaults for Stage 1 Render / Reconstruct (`[reconstruct]`).
/// Applied only to newly initialized sessions; never mutates active running jobs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ReconstructPrefs {
    pub default_pitch_placement_on: bool,
    pub default_note_consistency: bool,
    pub default_seed: u64,
}

/// Named Stage 1 Render / Reconstruct preset stored in `<config>/presets/reconstruct/<name>.json`
/// via `craft_settings::presets::PresetFolder` (intentionally omits `format` and `version` fields
/// because `PresetFolder` manages the envelope keys).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReconstructPreset {
    pub label: String,
    pub voicing: VoicingControls,
    #[serde(default)]
    pub seed: u64,
}

impl ReconstructPreset {
    pub fn sanitized(mut self) -> Self {
        let cleaned: String = self
            .label
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        self.label = craft_naming::replace_reserved(&cleaned)
            .chars()
            .take(64)
            .collect();
        if self.label.is_empty() {
            self.label = "Preset".into();
        }
        if !self.voicing.profile_guidance_strength.is_finite() {
            self.voicing.profile_guidance_strength = 0.25;
        } else {
            self.voicing.profile_guidance_strength =
                self.voicing.profile_guidance_strength.clamp(0.0, 1.0);
        }
        self.voicing.noise_reduction_override = self
            .voicing
            .noise_reduction_override
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 1.0));
        self.voicing.smooth_hf_override = self
            .voicing
            .smooth_hf_override
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 1.0));
        self.voicing.pitch_interpretation = self.voicing.pitch_interpretation.validated();
        if self.seed == 0 {
            self.seed = 1;
        }
        self
    }
}

/// Top-level versioned ArtCraft settings document for VectraCraft (`config.toml`).
/// Intentionally omits `#[serde(deny_unknown_fields)]` per `craft-settings` convention so
/// future ArtCraft-wide keys survive untouched.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct VectraCraftSettings {
    pub artcraft: ArtCraftSharedPrefs,
    pub updates: UpdatePrefs,
    pub report: ReportPrefs,
    pub workspace: WorkspacePrefs,
    pub reconstruct: ReconstructPrefs,
    pub paths: PathPrefs,
    pub integration: IntegrationPrefs,
    pub eula: EulaAcceptancePrefs,
}

impl VectraCraftSettings {
    /// Clamp and normalize user-editable fields to valid documented ranges.
    pub fn sanitize(&mut self) {
        self.artcraft.theme = match self.artcraft.theme.to_ascii_lowercase().as_str() {
            "light" => "light".into(),
            "vx-luxury-gold" | "vx luxury gold" => "vx-luxury-gold".into(),
            _ => "dark".into(),
        };
        self.updates.last_action = match self.updates.last_action.to_ascii_lowercase().as_str() {
            "not_now" => "not_now".into(),
            "download_later" => "download_later".into(),
            "updated" => "updated".into(),
            _ => "none".into(),
        };
        self.report.default_export_format = match self
            .report
            .default_export_format
            .to_ascii_lowercase()
            .as_str()
        {
            "markdown" | "md" => "markdown".into(),
            "docx" => "docx".into(),
            _ => "pdf".into(),
        };
        let env_clean: String = self
            .integration
            .ai_assist_env_var
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(64)
            .collect();
        self.integration.ai_assist_env_var = if is_allowed_ai_assist_env_var(&env_clean) {
            env_clean
        } else {
            "GEMINI_API_KEY".into()
        };
        self.workspace.wave_spec_blend = if self.workspace.wave_spec_blend.is_finite() {
            self.workspace.wave_spec_blend.clamp(0.0, 1.0)
        } else {
            0.36
        };
        self.workspace.frequency_scale =
            match self.workspace.frequency_scale.to_ascii_lowercase().as_str() {
                "log" => "log".into(),
                "mel" => "mel".into(),
                _ => "linear".into(),
            };
        self.workspace.spectrum_floor_db = if self.workspace.spectrum_floor_db.is_finite() {
            self.workspace.spectrum_floor_db.clamp(-120.0, -35.0)
        } else {
            -90.0
        };
        self.workspace.display_max_hz = if self.workspace.display_max_hz.is_finite() {
            self.workspace.display_max_hz.clamp(150.0, 48_000.0)
        } else {
            12_000.0
        };
        self.workspace.color_map = match self.workspace.color_map.to_ascii_lowercase().as_str() {
            "viridis" => "viridis".into(),
            "magma" => "magma".into(),
            "monochrome" | "mono" => "monochrome".into(),
            _ => "spectra_dark".into(),
        };
        self.workspace.spectrogram_resolution = match self
            .workspace
            .spectrogram_resolution
            .to_ascii_lowercase()
            .as_str()
        {
            "fine_pitch" | "fine" => "fine_pitch".into(),
            "fast_transient" | "fast" => "fast_transient".into(),
            "adaptive_sparse" | "sparse" => "adaptive_sparse".into(),
            _ => "balanced".into(),
        };
        self.workspace.spatial_mode =
            match self.workspace.spatial_mode.to_ascii_lowercase().as_str() {
                "3d" => "3d".into(),
                "split" => "split".into(),
                _ => "plans".into(),
            };
        self.workspace.right_panel_tab =
            match self.workspace.right_panel_tab.to_ascii_lowercase().as_str() {
                "diagnostics" => "diagnostics".into(),
                "report" => "report".into(),
                "room" => "room".into(),
                _ => "inspector".into(),
            };
        self.paths.last_input_dir = sanitize_path_pref(&self.paths.last_input_dir);
        self.paths.last_export_dir = sanitize_path_pref(&self.paths.last_export_dir);
        self.eula.accepted_version = sanitize_eula_token(&self.eula.accepted_version, 64);
        self.eula.accepted_license_sha256 = self
            .eula
            .accepted_license_sha256
            .trim()
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .take(64)
            .collect::<String>()
            .to_ascii_lowercase();
        self.eula.acceptance_channel = sanitize_eula_token(&self.eula.acceptance_channel, 64);
    }

    /// Converts persisted `[eula]` fields into a `vc_codec::VxEulaAcceptanceReceipt` when
    /// non-empty, or `None` when the user has not yet accepted `VCSAL-1.0`.
    pub fn to_vx_eula_receipt(&self) -> Option<vc_codec::VxEulaAcceptanceReceipt> {
        if self.eula.accepted_version.trim().is_empty()
            || self.eula.accepted_license_sha256.trim().is_empty()
        {
            return None;
        }
        Some(vc_codec::VxEulaAcceptanceReceipt {
            accepted_version: self.eula.accepted_version.clone(),
            accepted_license_sha256: self.eula.accepted_license_sha256.clone(),
            accepted_unix_epoch: self.eula.accepted_unix_epoch,
            acceptance_channel: self.eula.acceptance_channel.clone(),
        })
    }

    /// Evaluates current offline clickwrap status against the compile-time `LICENSE` SHA-256
    /// digest and optional `VECTRACRAFT_ACCEPT_EULA` / `VECTRACRAFT_VX_LICENSE_KEY` variables.
    pub fn clickwrap_eula_status(&self) -> vc_codec::VxClickwrapStatus {
        let receipt = self.to_vx_eula_receipt();
        let env_accept = std::env::var(vc_codec::VX_ACCEPT_EULA_ENV_VAR).ok();
        let vx_key = std::env::var(vc_codec::VX_LICENSE_ENV_VAR).ok();
        vc_codec::evaluate_clickwrap_eula_gate(
            receipt.as_ref(),
            false,
            env_accept.as_deref(),
            vx_key.as_deref(),
        )
    }

    /// Records affirmative user assent to the current embedded `VCSAL-1.0` `LICENSE` text.
    pub fn record_affirmative_eula_assent(&mut self, channel: &str) {
        let now_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|dur| dur.as_secs())
            .unwrap_or(1_775_000_000);
        let receipt = vc_codec::mint_eula_acceptance_receipt(channel, now_epoch);
        self.eula = EulaAcceptancePrefs {
            accepted_version: receipt.accepted_version,
            accepted_license_sha256: receipt.accepted_license_sha256,
            accepted_unix_epoch: receipt.accepted_unix_epoch,
            acceptance_channel: receipt.acceptance_channel,
        };
    }
}

fn sanitize_eula_token(raw: &str, max_chars: usize) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control() && c.is_ascii())
        .take(max_chars)
        .collect()
}

fn sanitize_path_pref(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect()
}

impl Settings for VectraCraftSettings {
    const APP_ID: &'static str = "vectracraft";
    const SCHEMA_VERSION: u32 = 1;

    fn migrate(from: u32, _doc: &mut DocumentMut) -> std::result::Result<(), MigrateError> {
        let _ = from;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SettingsSnapshot {
    pub app_id: &'static str,
    pub schema_version: u32,
    pub backend_crate: &'static str,
    pub config_path: Option<String>,
    pub location_rule: String,
    pub load_source: String,
    pub read_only: bool,
    pub ai_assist_key_present: bool,
    pub settings: VectraCraftSettings,
}

fn resolve_location(dir_override: Option<&Path>) -> Location {
    match dir_override {
        Some(dir) => Location::Dir(dir.to_path_buf()),
        None => Location::Auto,
    }
}

fn resolve_config_dir_locked(dir_override: Option<&Path>) -> Option<PathBuf> {
    if let Some(d) = dir_override {
        return Some(d.to_path_buf());
    }
    let (store, _) = SettingsStore::<VectraCraftSettings>::open(Location::Auto);
    store.path().and_then(|p| p.parent().map(Path::to_path_buf))
}

/// Allowlist of host environment variable names that VectraCraft is permitted to
/// inspect for presence (boolean only; values are never read or serialized).
pub fn is_allowed_ai_assist_env_var(env_var: &str) -> bool {
    matches!(
        env_var,
        "GEMINI_API_KEY" | "GOOGLE_API_KEY" | "OPENAI_API_KEY" | "ANTHROPIC_API_KEY"
    ) || (env_var.starts_with("VECTRACRAFT_")
        && env_var.len() > "VECTRACRAFT_".len()
        && env_var.len() <= 64
        && env_var
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
}

fn check_env_key_present(env_var: &str) -> bool {
    is_allowed_ai_assist_env_var(env_var)
        && std::env::var(env_var)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
}

fn snapshot_from_store(
    store: &SettingsStore<VectraCraftSettings>,
    rule: String,
    source: String,
) -> SettingsSnapshot {
    let mut settings = store.get().clone();
    settings.sanitize();
    let ai_assist_key_present = check_env_key_present(&settings.integration.ai_assist_env_var);
    SettingsSnapshot {
        app_id: VectraCraftSettings::APP_ID,
        schema_version: VectraCraftSettings::SCHEMA_VERSION,
        backend_crate: "craft-settings (storytold/craft-libs, isolated in settings_store.rs)",
        config_path: store.path().map(|p| p.display().to_string()),
        location_rule: rule,
        load_source: source,
        read_only: store.is_read_only(),
        ai_assist_key_present,
        settings,
    }
}

/// Load current VectraCraft settings from the local uncommitted `craft-settings` store.
pub fn load_settings(dir_override: Option<&Path>) -> SettingsSnapshot {
    let _guard = settings_io_lock().lock().unwrap_or_else(|p| p.into_inner());
    let (store, report) =
        SettingsStore::<VectraCraftSettings>::open(resolve_location(dir_override));
    snapshot_from_store(&store, report.rule, format!("{:?}", report.source))
}

/// Atomically persist updated settings via `craft-settings` (preserving unknown ArtCraft keys).
pub fn save_settings(
    dir_override: Option<&Path>,
    mut next: VectraCraftSettings,
) -> Result<SettingsSnapshot> {
    let _guard = settings_io_lock().lock().unwrap_or_else(|p| p.into_inner());
    next.sanitize();
    let (mut store, report) =
        SettingsStore::<VectraCraftSettings>::open(resolve_location(dir_override));
    store.set(next);
    store.flush()?;
    Ok(snapshot_from_store(
        &store,
        report.rule,
        format!("{:?}", report.source),
    ))
}

/// Apply an in-place mutation to persisted settings atomically.
pub fn mutate_settings(
    dir_override: Option<&Path>,
    f: impl FnOnce(&mut VectraCraftSettings),
) -> Result<SettingsSnapshot> {
    let _guard = settings_io_lock().lock().unwrap_or_else(|p| p.into_inner());
    let (mut store, report) =
        SettingsStore::<VectraCraftSettings>::open(resolve_location(dir_override));
    let mut next = store.get().clone();
    f(&mut next);
    next.sanitize();
    store.set(next);
    store.flush()?;
    Ok(snapshot_from_store(
        &store,
        report.rule,
        format!("{:?}", report.source),
    ))
}

/// Reset all VectraCraft settings to documented defaults and flush atomically.
pub fn reset_settings(dir_override: Option<&Path>) -> Result<SettingsSnapshot> {
    save_settings(dir_override, VectraCraftSettings::default())
}

/// List saved Stage 1 Render / Reconstruct presets managed by `craft_settings::presets::PresetFolder`.
pub fn list_reconstruct_presets(dir_override: Option<&Path>) -> Vec<String> {
    let _guard = settings_io_lock().lock().unwrap_or_else(|p| p.into_inner());
    let cfg_dir = resolve_config_dir_locked(dir_override);
    let folder = PresetFolder::<ReconstructPreset>::new(cfg_dir.as_deref(), "reconstruct");
    folder.list()
}

/// Atomically save a Stage 1 Render / Reconstruct preset via `craft_settings::presets::PresetFolder`.
pub fn save_reconstruct_preset(
    dir_override: Option<&Path>,
    name: &str,
    preset: &ReconstructPreset,
) -> Result<()> {
    let _guard = settings_io_lock().lock().unwrap_or_else(|p| p.into_inner());
    let cfg_dir = resolve_config_dir_locked(dir_override);
    let folder = PresetFolder::<ReconstructPreset>::new(cfg_dir.as_deref(), "reconstruct");
    let clean = preset.clone().sanitized();
    folder
        .save(name, &clean)
        .map_err(|e| format!("Reconstruct preset save failed: {e}").into())
}

/// Load a Stage 1 Render / Reconstruct preset by name via `craft_settings::presets::PresetFolder`.
pub fn load_reconstruct_preset(
    dir_override: Option<&Path>,
    name: &str,
) -> Result<ReconstructPreset> {
    let _guard = settings_io_lock().lock().unwrap_or_else(|p| p.into_inner());
    let cfg_dir = resolve_config_dir_locked(dir_override);
    let folder = PresetFolder::<ReconstructPreset>::new(cfg_dir.as_deref(), "reconstruct");
    let loaded = folder
        .load(name)
        .map_err(|e| format!("Reconstruct preset load failed: {e}"))?;
    Ok(loaded.sanitized())
}

/// Delete a Stage 1 Render / Reconstruct preset by name via `craft_settings::presets::PresetFolder`.
pub fn delete_reconstruct_preset(dir_override: Option<&Path>, name: &str) -> Result<()> {
    let _guard = settings_io_lock().lock().unwrap_or_else(|p| p.into_inner());
    let cfg_dir = resolve_config_dir_locked(dir_override);
    let folder = PresetFolder::<ReconstructPreset>::new(cfg_dir.as_deref(), "reconstruct");
    folder
        .delete(name)
        .map_err(|e| format!("Reconstruct preset delete failed: {e}").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reperform::PitchPlacementMode;

    fn temp_settings_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vectracraft_settings_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn settings_survive_restart_and_reset_restores_defaults() {
        let dir = temp_settings_dir("roundtrip");
        let initial = load_settings(Some(&dir));
        assert!(initial.settings.report.dark_mode_viewer);
        assert!(initial.settings.updates.check_on_launch);
        assert_eq!(initial.settings.report.default_export_format, "pdf");
        assert!(initial.settings.workspace.show_waveform);
        assert!(initial.settings.workspace.show_spectrogram);
        assert!((initial.settings.workspace.wave_spec_blend - 0.36).abs() < 1e-5);
        assert_eq!(initial.settings.workspace.frequency_scale, "linear");
        assert!((initial.settings.workspace.spectrum_floor_db - (-90.0)).abs() < 1e-5);
        assert!(initial.settings.workspace.show_tool_rail);
        assert!(initial.settings.workspace.show_right_panel);
        assert_eq!(initial.settings.workspace.right_panel_tab, "inspector");
        assert!(!initial.settings.workspace.show_room_views);
        assert!(!initial.settings.workspace.show_diagnostics_dock);

        let mut edited = initial.settings.clone();
        edited.artcraft.theme = "vx-luxury-gold".into();
        edited.report.dark_mode_viewer = false;
        edited.report.default_export_format = "markdown".into();
        edited.updates.check_on_launch = false;
        edited.updates.dismissed_notice_id = Some("craft-libs:v0.2.0".into());
        edited.workspace.wave_spec_blend = 0.65;
        edited.workspace.frequency_scale = "mel".into();
        edited.workspace.spectrum_floor_db = -105.0;
        edited.workspace.display_max_hz = 16_000.0;
        edited.workspace.show_tool_rail = false;
        edited.workspace.show_right_panel = false;
        edited.workspace.right_panel_tab = "report".into();
        edited.workspace.show_room_views = true;
        edited.workspace.show_diagnostics_dock = true;
        edited.workspace.show_transport = true;
        edited.workspace.spatial_mode = "split".into();
        edited.reconstruct.default_pitch_placement_on = true;
        edited.reconstruct.default_note_consistency = true;
        edited.reconstruct.default_seed = 42;
        edited.paths.last_export_dir = "/tmp/exports".into();
        save_settings(Some(&dir), edited.clone()).unwrap();

        // Reopen fresh store to verify persistence across restarts.
        let reloaded = load_settings(Some(&dir));
        assert_eq!(reloaded.settings, edited);
        assert_eq!(reloaded.settings.artcraft.theme, "vx-luxury-gold");

        // Reset to defaults restores sensible documented defaults.
        let reset = reset_settings(Some(&dir)).unwrap();
        assert_eq!(reset.settings, VectraCraftSettings::default());
        assert!(reset.settings.report.dark_mode_viewer);
        assert!(reset.settings.workspace.show_tool_rail);
        assert!(reset.settings.workspace.show_right_panel);
        assert_eq!(reset.settings.workspace.right_panel_tab, "inspector");
        assert!(!reset.settings.workspace.show_room_views);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn craft_settings_preset_folder_roundtrips_reconstruct_presets() {
        let dir = temp_settings_dir("preset_folder");
        assert!(list_reconstruct_presets(Some(&dir)).is_empty());

        let voicing = VoicingControls {
            pitch_placement_mode: PitchPlacementMode::On,
            pitch_interpretation: crate::reperform::PitchInterpretationConfig {
                note_consistency_enabled: true,
                ..Default::default()
            },
            profile_guidance_strength: 0.45,
            ..VoicingControls::default()
        };
        let preset = ReconstructPreset {
            label: "Context A1 + Consistency".into(),
            voicing: voicing.clone(),
            seed: 777,
        };
        save_reconstruct_preset(Some(&dir), "Studio A1", &preset).unwrap();
        assert_eq!(list_reconstruct_presets(Some(&dir)), vec!["Studio A1"]);

        let loaded = load_reconstruct_preset(Some(&dir), "studio a1").unwrap();
        assert_eq!(loaded.voicing.pitch_placement_mode, PitchPlacementMode::On);
        assert!(loaded.voicing.pitch_interpretation.note_consistency_enabled);
        assert_eq!(loaded.seed, 777);

        delete_reconstruct_preset(Some(&dir), "Studio A1").unwrap();
        assert!(list_reconstruct_presets(Some(&dir)).is_empty());

        // Reject path-traversal / empty / control-char preset names and malformed JSON cleanly.
        assert!(save_reconstruct_preset(Some(&dir), "../escape", &preset).is_err());
        assert!(save_reconstruct_preset(Some(&dir), "   ", &preset).is_err());
        assert!(load_reconstruct_preset(Some(&dir), "../escape").is_err());
        let presets_sub = dir.join("presets").join("reconstruct");
        std::fs::create_dir_all(&presets_sub).unwrap();
        std::fs::write(presets_sub.join("corrupt.json"), b"{not valid json").unwrap();
        assert!(load_reconstruct_preset(Some(&dir), "corrupt").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_artcraft_suite_keys_survive_vectracraft_writes() {
        let dir = temp_settings_dir("preserve_unknown");
        let cfg = dir.join("config.toml");
        crate::report_export::atomic_write_bytes(
            &cfg,
            b"schema_version = 1\n\n[artcraft_future]\nshared_palette = \"studio-midnight\"\n\n[report]\ndark_mode_viewer = true\n",
        )
        .unwrap();

        mutate_settings(Some(&dir), |s| {
            s.report.default_export_format = "markdown".into();
        })
        .unwrap();

        let raw = std::fs::read_to_string(&cfg).unwrap();
        assert!(
            raw.contains("shared_palette = \"studio-midnight\""),
            "Unknown ArtCraft keys must survive round-trip: {raw}"
        );
        assert!(raw.contains("default_export_format = \"markdown\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_blocks_arbitrary_env_probing_and_handles_multibyte_utf8_paths() {
        assert!(is_allowed_ai_assist_env_var("GEMINI_API_KEY"));
        assert!(is_allowed_ai_assist_env_var("VECTRACRAFT_AI_KEY"));
        assert!(!is_allowed_ai_assist_env_var("PATH"));
        assert!(!is_allowed_ai_assist_env_var("AWS_SECRET_ACCESS_KEY"));
        assert!(!check_env_key_present("PATH"));

        let mut s = VectraCraftSettings::default();
        s.integration.ai_assist_env_var = "PATH".into();
        // 300 3-byte UTF-8 chars (900 bytes > 512) + control chars: must not panic
        s.paths.last_input_dir = format!("/tmp/\n\r{}", "音".repeat(600));
        s.paths.last_export_dir = format!("/tmp/\0{}", "♪".repeat(600));
        s.sanitize();

        assert_eq!(s.integration.ai_assist_env_var, "GEMINI_API_KEY");
        assert_eq!(s.paths.last_input_dir.chars().count(), 512);
        assert!(!s.paths.last_input_dir.chars().any(|c| c.is_control()));
        assert_eq!(s.paths.last_export_dir.chars().count(), 512);
        assert!(!s.paths.last_export_dir.chars().any(|c| c.is_control()));
    }

    #[test]
    fn eula_clickwrap_receipt_blocks_until_assent_and_roundtrips_in_memory_and_disk() {
        let _env_guard = test_env_lock().lock().unwrap_or_else(|p| p.into_inner());
        let (mut mem_store, _) = SettingsStore::<VectraCraftSettings>::open(Location::Memory);
        assert!(mem_store.get().to_vx_eula_receipt().is_none());
        if std::env::var(vc_codec::VX_ACCEPT_EULA_ENV_VAR).is_err()
            && std::env::var(vc_codec::VX_LICENSE_ENV_VAR).is_err()
        {
            assert!(!mem_store.get().clickwrap_eula_status().is_accepted());
        }

        let mut accepted = mem_store.get().clone();
        accepted.record_affirmative_eula_assent("gpui_first_launch_clickwrap");
        assert!(accepted.clickwrap_eula_status().is_accepted());
        assert_eq!(
            accepted.eula.accepted_license_sha256,
            vc_codec::embedded_vcsal_license_sha256_hex()
        );
        mem_store.set(accepted.clone());
        assert!(mem_store.get().clickwrap_eula_status().is_accepted());

        let dir = temp_settings_dir("eula_receipt");
        save_settings(Some(&dir), accepted).unwrap();
        let reloaded = load_settings(Some(&dir));
        assert!(reloaded.settings.clickwrap_eula_status().is_accepted());
        assert_eq!(
            reloaded.settings.eula.accepted_license_sha256,
            vc_codec::embedded_vcsal_license_sha256_hex()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
