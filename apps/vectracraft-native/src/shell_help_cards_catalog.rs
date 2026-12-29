// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Declarative Storytold ArtCraft Studio Guide & Architecture Help Cards (`PureDataBank`, `<= 24 KiB`).

#![forbid(unsafe_code)]

use crate::app::ShellCommandId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HamburgerQuickSettingSpec {
    pub section_group: &'static str,
    pub label: &'static str,
    pub shortcut_hint: &'static str,
    pub tooltip: &'static str,
    pub command: ShellCommandId,
}

/// ArtCraft top-right `☰ Quick Settings` drawer items (calm Mac/Adobe progressive disclosure).
pub const HAMBURGER_QUICK_SETTINGS_SPECS: &[HamburgerQuickSettingSpec] = &[
    HamburgerQuickSettingSpec {
        section_group: "Workspace & Appearance",
        label: "Preferences…",
        shortcut_hint: "Cmd/Ctrl+,",
        tooltip: "Open section-isolated workstation preferences",
        command: ShellCommandId::EditOpenPreferences,
    },
    HamburgerQuickSettingSpec {
        section_group: "Workspace & Appearance",
        label: "Switch Obsidian / Luxury Gold Theme",
        shortcut_hint: "",
        tooltip: "Toggle between ArtCraft Classic (Obsidian/Blue) and VX Luxury Gold",
        command: ShellCommandId::QuickSwitchStudioTheme,
    },
    HamburgerQuickSettingSpec {
        section_group: "Workspace & Appearance",
        label: "Toggle Left Workspace Rail",
        shortcut_hint: "",
        tooltip: "Collapse or expand the 232 px left ArtCraft workspace rail",
        command: ShellCommandId::QuickToggleLeftRail,
    },
    HamburgerQuickSettingSpec {
        section_group: "Studio Quick Access",
        label: "Loudness-Matched A/B Bypass",
        shortcut_hint: "B",
        tooltip: "Compare processed output against original at matched LUFS loudness",
        command: ShellCommandId::QuickToggleLoudnessBypass,
    },
    HamburgerQuickSettingSpec {
        section_group: "Studio Quick Access",
        label: "972-Microphone Locker…",
        shortcut_hint: "",
        tooltip: "Open 72-cartridge sharded reference microphone locker",
        command: ShellCommandId::CaptureOpen972MicLocker,
    },
    HamburgerQuickSettingSpec {
        section_group: "Help & Governance",
        label: "Keyboard Shortcuts",
        shortcut_hint: "? / Cmd/Ctrl+K",
        tooltip: "Open keyboard command reference",
        command: ShellCommandId::HelpOpenKeyboardShortcuts,
    },
    HamburgerQuickSettingSpec {
        section_group: "Help & Governance",
        label: "Offline Pin & Update Audit…",
        shortcut_hint: "",
        tooltip: "Inspect offline version pin status",
        command: ShellCommandId::ToolsOpenOfflineUpdateAudit,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellHelpCardSpec {
    pub tab_index: u8,
    pub heading: &'static str,
    pub body: &'static str,
}

/// Declarative Studio Guide & Architecture Help Cards (`tab_index` `0..=3` matching `HelpAboutTab`).
pub const SHELL_HELP_CARDS: &[ShellHelpCardSpec] = &[
    ShellHelpCardSpec {
        tab_index: 0,
        heading: "THE ILLUSTRATOR SHIFT FOR RECORDED SOUND",
        body: "Pixel paint editors store fixed grids of colored squares that blur whenever brushed, whereas vector illustration traces mathematical Bezier curves that remain crisp at any zoom. VectraCraft VX brings that exact mathematical discipline to recorded music, dialogue, and live concert audio.",
    },
    ShellHelpCardSpec {
        tab_index: 0,
        heading: "BANK-SWITCHED ROSETTA CARTRIDGES & TWO-STAGE DISPERSION DIGESTING",
        body: "Nine isolated per-family Rosetta instrument banks (204 canonical Bank-0 specimens locked under CRC-32 0x963BDB25 plus Bank 1..254 expansion slots) pair with a pitch-invariant two-stage physical-dispersion router and 72 sharded studio microphone cartridges—separating sustained air/bow columns, closed odd-mode reeds, glottal formants, double-decay pianos, stiff strings, and flexural bars cleanly.",
    },
    ShellHelpCardSpec {
        tab_index: 0,
        heading: "FIVE WORKSPACES IN ONE THREE-PANE ARTCRAFT SHELL",
        body: "Switch seamlessly via the 232 px left ArtCraft rail across: (1) Vector Studio, (2) VXD1 Recorder & Capture (Law 71 cold-start hum tomography & power-loss-safe Smart-WAV), (3) Concert PA & 5-OS Speaker Driver (Law 72 96 kHz 1.33 ms line-array hum shield, Milan-AVB & AES3 framing), (4) Docked VX Stage & Player (705.6 MHz flicks), and (5) Voice & Living 4-Kit OEM Hub.",
    },
    ShellHelpCardSpec {
        tab_index: 1,
        heading: "GAPLESS < 5.4 MS REAL-TIME VECTOR STEM MIXING",
        body: "Pre-split Law-29 vector stems stream through a lock-free atomic slider bus directly into the audio callback with zero dropouts, coalescing an entire slider scrub into a single Undo step while updating the concert-bloom contour live on the canvas.",
    },
    ShellHelpCardSpec {
        tab_index: 1,
        heading: "SOLO REMOVED AIR & HONEST EAR VERIFICATION",
        body: "Fullness & Depth couples strings to energy-conserving wooden body resonators; Pluck Clarity shapes millisecond attack articulation; Floor Cleanliness sets persistence gating; and Solo Removed Air auditions only the subtracted residual so human ears verify zero lost musical tone.",
    },
    ShellHelpCardSpec {
        tab_index: 2,
        heading: "LOCKED STAGE-1 ANCHORS & P1..P8 SURGICAL PINS",
        body: "Highlight any time span (or hold Shift + Drag for a 2-D Harmonic Thread Box) and apply Heal Glitch, Tighten Tail, Quiet Hiss, or Balance Body. Every pass solves from locked Stage-1 vector anchors—never re-filtering prior strokes—and any P1..P8 pin restores bit-identically when removed.",
    },
    ShellHelpCardSpec {
        tab_index: 3,
        heading: "BEZIER PITCH KNOTS, 4-BAND STREAMING & DAW BUNDLES",
        body: "Drag Bezier pitch knots or tangent handles on the spectrogram (Cmd/Ctrl = 12-TET semitone snap, Alt = corner inflection), stream 4-band stereo transducer splits, or export multi-track Law-29 vector stems + P1..P8 surgical markers to REAPER, Audacity, DaVinci Resolve, or Generic DAW bundles.",
    },
    ShellHelpCardSpec {
        tab_index: 3,
        heading: "MAC & WORKSTATION KEYBOARD SHORTCUTS",
        body: "Space: Play / Pause  |  B: Loudness-Matched A/B Bypass  |  ? or Cmd/Ctrl+K: Shortcut Overlay  |  Cmd/Ctrl+,: Preferences  |  Cmd/Ctrl+Z / Shift+Z: 64-Step Undo / Redo  |  = / - / 0: Zoom In / Out / Fit  |  1..4: Switch Take  |  F1: Help & White Pages  |  Esc: Close Menu, Drawer, or Modal.",
    },
];

pub fn help_cards_for_tab_index(tab_index: u8) -> impl Iterator<Item = &'static ShellHelpCardSpec> {
    SHELL_HELP_CARDS
        .iter()
        .filter(move |card| card.tab_index == tab_index)
}
