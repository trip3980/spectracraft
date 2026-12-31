// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! ArtCraft Shell Toast Queue (`Order::Tooltip`, `4_000 ms` deduplicated revision-tracked cards),
//! Storytold `craft_keymap` 56-Command Keymap & Platform Chord Formatter, and `craft_settings`
//! `Location::Dir` TOML Mirror (`<= 24 KiB` single-role UI cartridge).

#![forbid(unsafe_code)]

use crate::app::{
    HAMBURGER_QUICK_SETTINGS_SPECS, RADIUS, SHELL_MENU_CATALOG, ShellCommandId, StudioPalette,
};
use craft_keymap::{Binding, CommandDef, Keymap, Platform, Scope, Scopes};
use craft_settings::{Location, Settings, SettingsStore};
use craft_tracked::{Revision, Tracked};
use egui::{Align2, Context as EguiContext, Frame, Margin, Order, RichText, Stroke, Window, vec2};
use std::path::{Path, PathBuf};

/// Maximum concurrent non-blocking toast cards kept visible in the bottom-right overlay.
pub const MAX_VISIBLE_TOASTS: usize = 4;

/// Default auto-expire duration (`4 seconds`) once a toast card is first painted.
pub const DEFAULT_TOAST_TTL_MS: u64 = 4_000;

/// Visual severity category for a non-blocking workstation toast card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastSeverity {
    Info,
    Success,
    Warning,
}

impl ToastSeverity {
    const fn to_code(self) -> u8 {
        match self {
            Self::Info => 0,
            Self::Success => 1,
            Self::Warning => 2,
        }
    }

    const fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Success,
            2 => Self::Warning,
            _ => Self::Info,
        }
    }

    const fn badge_prefix(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Success => "OK",
            Self::Warning => "NOTICE",
        }
    }
}

/// Tuple storage `(toast_id, severity_code, message, expires_at_ms)` whose primitive fields
/// satisfy `craft_tracked::PlainData` without interior mutability.
type PlainToastRecord = (u64, u8, String, u64);

/// Revision-tracked, deduplicated 4-second non-blocking toast queue rendered at `Order::Tooltip`.
pub struct ToastQueue {
    entries: Tracked<Vec<PlainToastRecord>>,
    next_id: u64,
}

/// Compatibility alias preserving existing `ShellToastStack` references across workstation spokes.
pub type ShellToastStack = ToastQueue;

impl Default for ToastQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastQueue {
    /// Creates an empty revision-tracked toast queue.
    pub fn new() -> Self {
        Self {
            entries: Tracked::new(Vec::new()),
            next_id: 1,
        }
    }

    /// Returns the monotonic `craft_tracked::Revision` of the toast queue.
    pub fn revision(&self) -> Revision {
        self.entries.revision()
    }

    /// Returns the count of currently queued non-blocking toast cards.
    pub fn active_count(&self) -> usize {
        self.entries.len()
    }

    /// Returns the message text of the most recently pushed toast card, when present.
    pub fn latest_message(&self) -> Option<&str> {
        self.entries.last().map(|(_, _, msg, _)| msg.as_str())
    }

    /// Appends or deduplicates a non-blocking toast notification (refreshing the TTL of matching
    /// `(severity, message)` entries at the tail) and trims overflow beyond [`MAX_VISIBLE_TOASTS`].
    pub fn push_toast(&mut self, severity: ToastSeverity, message: impl Into<String>) -> u64 {
        let clean = message.into();
        let trimmed = clean.trim();
        if trimmed.is_empty() {
            return 0;
        }
        let text = trimmed.to_owned();
        let sev = severity.to_code();
        let existing_id = self
            .entries
            .iter()
            .find(|(_, code, msg, _)| *code == sev && *msg == text)
            .map(|(id, _, _, _)| *id);
        let assigned_id = if let Some(eid) = existing_id {
            eid
        } else {
            let fresh = self.next_id;
            self.next_id = self.next_id.wrapping_add(1).max(1);
            fresh
        };
        self.entries.edit(|list| {
            list.retain(|(_, code, msg, _)| !(*code == sev && *msg == text));
            list.push((assigned_id, sev, text, 0));
            if list.len() > MAX_VISIBLE_TOASTS {
                let overflow = list.len() - MAX_VISIBLE_TOASTS;
                list.drain(0..overflow);
            }
        });
        assigned_id
    }

    /// Dismisses a single toast card by numeric identifier.
    pub fn dismiss_toast(&mut self, toast_id: u64) {
        if self.entries.iter().any(|(id, _, _, _)| *id == toast_id) {
            self.entries
                .edit(|list| list.retain(|(id, _, _, _)| *id != toast_id));
        }
    }

    /// Stamps newly queued toast cards with `now_ms + DEFAULT_TOAST_TTL_MS` and removes expired
    /// cards without mutating the `Tracked` revision on idle frames.
    pub fn stamp_and_prune_at_ms(&mut self, now_ms: u64) {
        let needs_stamp = self.entries.iter().any(|(_, _, _, exp)| *exp == 0);
        let needs_prune = self
            .entries
            .iter()
            .any(|(_, _, _, exp)| *exp > 0 && now_ms >= *exp);
        if needs_stamp || needs_prune {
            let expiry = now_ms.saturating_add(DEFAULT_TOAST_TTL_MS).max(1);
            self.entries.edit(|list| {
                for (_, _, _, exp) in list.iter_mut() {
                    if *exp == 0 {
                        *exp = expiry;
                    }
                }
                list.retain(|(_, _, _, exp)| now_ms < *exp);
            });
        }
    }
}

/// Renders non-blocking ArtCraft toast cards at `egui::Order::Tooltip` above modals and chrome.
pub fn render_shell_toast_stack(
    ctx: &EguiContext,
    stack: &mut ToastQueue,
    palette: &StudioPalette,
) {
    if stack.active_count() == 0 {
        return;
    }
    let now_ms = ctx.input(|i| {
        if i.time.is_finite() && i.time >= 0.0 {
            (i.time * 1000.0) as u64
        } else {
            0
        }
    });
    if now_ms > 0 {
        stack.stamp_and_prune_at_ms(now_ms);
    }
    if stack.active_count() == 0 {
        return;
    }
    let min_remaining_ms = stack
        .entries
        .iter()
        .map(|(_, _, _, expires_at_ms)| {
            if now_ms == 0 || *expires_at_ms == 0 {
                50_u64
            } else {
                expires_at_ms.saturating_sub(now_ms).max(16)
            }
        })
        .min();
    if let Some(delay_ms) = min_remaining_ms {
        ctx.request_repaint_after(std::time::Duration::from_millis(delay_ms));
    }

    let latest_summary = stack.latest_message().unwrap_or("").to_owned();
    let queue_rev = stack.revision();
    let snapshot: Vec<PlainToastRecord> = stack.entries.iter().cloned().collect();
    let mut dismissed_id: Option<u64> = None;

    Window::new("artcraft-nonblocking-toast-stack")
        .order(Order::Tooltip)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .anchor(Align2::RIGHT_BOTTOM, vec2(-14.0, -36.0))
        .frame(
            Frame::new()
                .fill(palette.chrome)
                .stroke(Stroke::new(1.0, palette.line))
                .corner_radius(RADIUS)
                .inner_margin(Margin::same(8)),
        )
        .show(ctx, |ui| {
            for (idx, (id, sev_code, msg, _)) in snapshot.iter().enumerate() {
                let sev = ToastSeverity::from_code(*sev_code);
                let badge_color = match sev {
                    ToastSeverity::Info => palette.accent_ink,
                    ToastSeverity::Success => palette.good,
                    ToastSeverity::Warning => palette.warning,
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(sev.badge_prefix())
                            .size(10.0)
                            .strong()
                            .monospace()
                            .color(badge_color),
                    )
                    .on_hover_text(format!("Queue {queue_rev:?} · Latest: {latest_summary}"));
                    ui.label(RichText::new(msg).size(11.5).color(palette.ink));
                    if ui.small_button("×").clicked() {
                        dismissed_id = Some(*id);
                    }
                });
                if idx + 1 < snapshot.len() {
                    ui.separator();
                }
            }
        });

    if let Some(target_id) = dismissed_id {
        stack.dismiss_toast(target_id);
    }
}

/// Resolved command row returned by [`collect_filtered_command_palette_rows`] across all 56
/// locked `ShellCommandId` commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteCommandRow {
    pub dotted_id: String,
    pub label: String,
    pub section_group: &'static str,
    pub chord_badge: String,
    pub requires_loaded_clip: bool,
    pub command: ShellCommandId,
}

type RawCommandTuple = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    bool,
    ShellCommandId,
);

const fn quick_command_dotted_id(cmd: ShellCommandId) -> &'static str {
    match cmd {
        ShellCommandId::QuickToggleLeftRail => "quick.toggle_left_rail",
        ShellCommandId::QuickSwitchStudioTheme => "quick.switch_studio_theme",
        ShellCommandId::QuickToggleLoudnessBypass => "quick.loudness_bypass",
        _ => "quick.command",
    }
}

fn collect_all_56_raw_commands() -> Vec<RawCommandTuple> {
    let mut rows = Vec::with_capacity(56);
    for entry in SHELL_MENU_CATALOG {
        rows.push((
            entry.dotted_keymap_id,
            entry.label,
            entry.section_group,
            entry.shortcut_hint,
            entry.requires_loaded_clip,
            entry.command,
        ));
    }
    for quick in HAMBURGER_QUICK_SETTINGS_SPECS {
        if !rows
            .iter()
            .any(|(_, _, _, _, _, cmd)| *cmd == quick.command)
        {
            rows.push((
                quick_command_dotted_id(quick.command),
                quick.label,
                quick.section_group,
                quick.shortcut_hint,
                false,
                quick.command,
            ));
        }
    }
    rows
}

fn normalize_shortcut_hint_for_keymap(shortcut_hint: &str) -> Option<String> {
    let trimmed = shortcut_hint.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains("Cmd/Ctrl+K") {
        return Some("Cmd+K".to_owned());
    }
    Some(trimmed.replace("Cmd/Ctrl+", "Cmd+"))
}

/// Formats a catalog shortcut hint (`"Cmd/Ctrl+O"`, `"B"`, `"F1"`) into the host platform chord
/// badge using Storytold `craft_keymap::Binding::parse`.
pub fn format_platform_chord_badge(shortcut_hint: &str, platform: Platform) -> String {
    let Some(norm) = normalize_shortcut_hint_for_keymap(shortcut_hint) else {
        return String::new();
    };
    match Binding::parse(&norm) {
        Ok(binding) => binding.trigger.display(platform),
        Err(_) => shortcut_hint.trim().to_owned(),
    }
}

/// Builds the full 56-command Storytold `craft_keymap::Keymap` from `SHELL_MENU_CATALOG` plus
/// unique `HAMBURGER_QUICK_SETTINGS_SPECS` quick commands.
pub fn build_studio_command_keymap(platform: Platform) -> Keymap {
    let raw_rows = collect_all_56_raw_commands();
    let mut catalog = Vec::with_capacity(raw_rows.len());
    for (dotted_id, label, section_group, shortcut_hint, _, _) in raw_rows {
        let mut def = CommandDef::new(dotted_id, label, Scope::app())
            .with_path(vec![section_group.to_owned(), label.to_owned()]);
        if let Some(norm) = normalize_shortcut_hint_for_keymap(shortcut_hint)
            && let Ok(binding) = Binding::parse(&norm)
        {
            def = def.with_default(binding);
        }
        catalog.push(def);
    }
    Keymap::new(catalog, Scopes::new(), platform)
}

/// Filters all 56 workstation commands live using Storytold `craft_keymap::editor::search`.
pub fn collect_filtered_command_palette_rows(
    query: &str,
    platform: Platform,
) -> Vec<PaletteCommandRow> {
    let raw_rows = collect_all_56_raw_commands();
    let keymap = build_studio_command_keymap(platform);
    craft_keymap::editor::search(&keymap, query, platform)
        .into_iter()
        .filter_map(|def| {
            let (dotted_id, label, section_group, shortcut_hint, requires_loaded_clip, command) =
                raw_rows
                    .iter()
                    .copied()
                    .find(|(id, _, _, _, _, _)| *id == def.command.id.as_str())?;
            let chord_badge = keymap
                .bindings(&def.command)
                .first()
                .map(|b| b.trigger.display(platform))
                .unwrap_or_else(|| format_platform_chord_badge(shortcut_hint, platform));
            Some(PaletteCommandRow {
                dotted_id: dotted_id.to_owned(),
                label: label.to_owned(),
                section_group,
                chord_badge,
                requires_loaded_clip,
                command,
            })
        })
        .collect()
}

/// Typed Storytold `craft_settings::Settings` TOML mirror persisted via `Location::Dir` alongside
/// `VectraCraftSettings`.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ArtCraftShellPrefsMirror {
    pub theme: String,
    pub left_sidebar_open: bool,
    pub preferred_sample_rate_hz: u32,
    pub show_waveform: bool,
    pub show_spectrogram: bool,
    pub show_12tet_guides: bool,
}

impl Default for ArtCraftShellPrefsMirror {
    fn default() -> Self {
        Self {
            theme: "ArtCraft Classic".to_owned(),
            left_sidebar_open: true,
            preferred_sample_rate_hz: 48_000,
            show_waveform: true,
            show_spectrogram: true,
            show_12tet_guides: false,
        }
    }
}

impl Settings for ArtCraftShellPrefsMirror {
    const APP_ID: &'static str = "vectracraft";
    const SCHEMA_VERSION: u32 = 1;
}

/// Persists [`ArtCraftShellPrefsMirror`] atomically into `<dir>/config.toml` via Storytold
/// `craft_settings::SettingsStore::open(Location::Dir(...))`.
pub fn mirror_shell_prefs_to_craft_settings_dir(
    dir: &Path,
    mirror: &ArtCraftShellPrefsMirror,
) -> Result<PathBuf, String> {
    let (mut store, _report) =
        SettingsStore::<ArtCraftShellPrefsMirror>::open(Location::Dir(dir.to_path_buf()));
    store.set(mirror.clone());
    store
        .flush()
        .map_err(|err| format!("craft_settings TOML flush failed: {err}"))?;
    Ok(dir.join(craft_settings::store::CONFIG_FILE))
}
