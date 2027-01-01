// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Thin compatibility isolation layer for all `storytold/craft-libs` usage in VectraCraft.
//!
//! # Architectural Rule
//! Every call into `craft-libs` crates MUST live in this module. The rest of VectraCraft
//! (`technical_report`, `pipeline`, CLI binaries, tests) talks exclusively to the functions
//! exposed here. If a future `craft-libs` bump changes an upstream API, only this file needs
//! to be updated.
//!
//! # Exact `craft-libs` API Surface Currently Consumed (pinned Git rev `96cf105d3ab38cb435426856d7dc7daa442517b5`)
//! - Crate `craft-pdf` (`default-features = false`): `craft_pdf::classic::Writer::{with_capacity, object, stream, finish}`, `Error`
//! - Crate `craft-atomic`: `craft_atomic::{atomic_write, write_new, written_but_not_flushed}`
//! - Crate `craft-audio-dsp` (feature `loudness`): `craft_audio_dsp::loudness::LoudnessMeter`
//! - Crate `craft-docpath`: `craft_docpath::{PathKind, classify, is_local, read_file_url, resolve_absolute}`
//! - Crate `craft-naming`: `craft_naming::{NameInput, expand, replace_reserved, split_ext}`
//! - Crate `craft-zip` (feature `bench`, `default-features = false`): `craft_zip::{has_traversal_component, sanitize_path}`
//! - Crate `craft-ease` (`features = ["serde"]`), `craft-geom`, `craft-pathops` (via `vc-reperform::vector_bezier`)
//! - Crates `craft-wordmodel` + `craft-docx` (feature `docx`): `Document`, `CoreProps`, `set_application_name`, `write`, `read`
//! - Crate `craft-midi` (`default-features = false`): `Note`, `PPQ`, `Sequence`, `Smf`, `SmfTrack`, `read_smf`, `write_smf`
//!
//! # UI Framework Guardrail
//! `vectracraft-mono` stays strictly headless: `craft-ui`, `craft-ui-*`, `craft-window`, `egui`,
//! and `eframe` are excluded from this headless spine crate. VectraCraft's sole native desktop
//! workstation (`apps/vectracraft-native`) links `egui 0.36.2` + `eframe 0.36.2` and `craft-ui`
//! crates separately.
//!
//! # Maintenance Policy
//! Pins are explicit Git commits (or release tags once published on `storytold/craft-libs`),
//! never floating branches. See `CRAFT_LIBS_MAINTENANCE.md` for the deliberate update check,
//! bump procedure, and mandatory 20 Hz–20 kHz sweep verification gate.

#[cfg(feature = "docx")]
use crate::technical_report::EvidenceTag;
use crate::technical_report::{CraftLibsIntegration, ExportReceipt, TechnicalReport};
use crate::{digest, Result};
use serde::Serialize;
use std::fmt::Write as _;
use std::path::Path;

pub const CRAFT_LIBS_REPO: &str = "https://github.com/storytold/craft-libs";
pub const CRAFT_LIBS_PIN_KIND: &str = "rev";
pub const CRAFT_LIBS_PIN: &str = "96cf105d3ab38cb435426856d7dc7daa442517b5";
pub const CRAFT_LIBS_PIN_SHORT: &str = "96cf105d";

#[derive(Clone, Debug, Serialize)]
pub struct CraftLibsPinInfo {
    pub crate_name: &'static str,
    pub git: &'static str,
    pub pin_kind: &'static str,
    pub pin_value: &'static str,
    pub features: &'static str,
    pub symbols_used: &'static [&'static str],
}

#[derive(Clone, Debug, Serialize)]
pub struct ArtCraftSharedCratePoint {
    pub crate_name: &'static str,
    pub target_domain: &'static str,
    pub status_in_vectracraft: &'static str,
    pub guidance: &'static str,
}

pub const CRAFT_LIBS_PINS: &[CraftLibsPinInfo] = &[
    CraftLibsPinInfo {
        crate_name: "craft-pdf",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default-features = false",
        symbols_used: &[
            "craft_pdf::classic::Writer::with_capacity",
            "craft_pdf::classic::Writer::object",
            "craft_pdf::classic::Writer::stream",
            "craft_pdf::classic::Writer::finish",
            "craft_pdf::classic::Error",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-atomic",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default",
        symbols_used: &[
            "craft_atomic::atomic_write",
            "craft_atomic::write_new",
            "craft_atomic::written_but_not_flushed",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-wordmodel",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "optional (default feature `docx`)",
        symbols_used: &[
            "craft_wordmodel::Document::new",
            "craft_wordmodel::CoreProps",
            "craft_wordmodel::{Block, Paragraph, ParaProps, CharProps, Rgb, TextColor}",
            "craft_wordmodel::{Table, Row, Cell, para_block}",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-docx",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "optional (default feature `docx`)",
        symbols_used: &[
            "craft_docx::set_application_name",
            "craft_docx::write",
            "craft_docx::DocxError",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-midi",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default-features = false",
        symbols_used: &[
            "craft_midi::PPQ",
            "craft_midi::{Smf, SmfTrack, Sequence, Note}",
            "craft_midi::{write_smf, read_smf}",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-settings",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default",
        symbols_used: &[
            "craft_settings::Settings",
            "craft_settings::Location",
            "craft_settings::SettingsStore::{open, get, set, flush, path, is_read_only}",
            "craft_settings::DocumentMut",
            "craft_settings::MigrateError",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-audio-dsp",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "optional (feature `loudness`)",
        symbols_used: &[
            "craft_audio_dsp::loudness::LoudnessMeter::{new, process_interleaved, end_program, integrated, max_short_term, loudness_range, true_peak_dbtp}",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-docpath",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default",
        symbols_used: &[
            "craft_docpath::{PathKind, classify, is_local, read_file_url, resolve_absolute}",
        ],
    },
    CraftLibsPinInfo {
        crate_name: "craft-naming",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default",
        symbols_used: &["craft_naming::{NameInput, expand, replace_reserved, split_ext}"],
    },
    CraftLibsPinInfo {
        crate_name: "craft-zip",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "optional (feature `bench`, default-features = false)",
        symbols_used: &["craft_zip::{has_traversal_component, sanitize_path}"],
    },
    CraftLibsPinInfo {
        crate_name: "craft-ease",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "serde (via vc-reperform)",
        symbols_used: &["craft_ease::{CustomEase, EasePoint, Handle, MAX_EASE_Y}"],
    },
    CraftLibsPinInfo {
        crate_name: "craft-geom",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default (via vc-reperform)",
        symbols_used: &["craft_geom::{Anchor, AnchorKind, CubicBez, Point, Vec2}"],
    },
    CraftLibsPinInfo {
        crate_name: "craft-pathops",
        git: CRAFT_LIBS_REPO,
        pin_kind: CRAFT_LIBS_PIN_KIND,
        pin_value: CRAFT_LIBS_PIN,
        features: "default (via vc-reperform)",
        symbols_used: &["craft_pathops::fit_cubics_through"],
    },
];

pub const ARTCRAFT_SHARED_INTEGRATION_POINTS: &[ArtCraftSharedCratePoint] = &[
    ArtCraftSharedCratePoint {
        crate_name: "craft-pdf",
        target_domain: "PDF export & inspection",
        status_in_vectracraft: "Active (pinned Git dependency via report_export.rs)",
        guidance: "Use for dark-mode technical white-paper PDF output; keep all calls isolated in report_export.rs.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-atomic",
        target_domain: "Crash-safe atomic writes",
        status_in_vectracraft: "Active (pinned Git dependency via report_export.rs)",
        guidance: "Use for all WAV, JSON, PDF, DOCX, MIDI, and Markdown artifact writes through report_export::atomic_write_bytes.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-wordmodel",
        target_domain: "Shared structured document model (ArtCraft / WordCraft / DeckCraft)",
        status_in_vectracraft: "Active (pinned Git dependency via report_export.rs, feature `docx`)",
        guidance: "Builds structured white-paper headings, metadata, and tables for native OOXML .docx export while keeping `plugin-ffi` minimal.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-docx",
        target_domain: "Word (.docx) report export",
        status_in_vectracraft: "Active (pinned Git dependency via report_export.rs, feature `docx`)",
        guidance: "Serializes OOXML .docx technical reports atomically; minimal `--no-default-features` C-ABI builds fall back cleanly to Markdown.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-midi",
        target_domain: "Standard MIDI File (960-PPQ SMF) cue & marker interchange",
        status_in_vectracraft: "Active (pinned Git dependency via report_export.rs)",
        guidance: "Emits sample-accurate SMF Format-1 cue and marker files (`cues-markers.mid`) in DAW interchange bundles with zero UI dependencies.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-timeline",
        target_domain: "Shared timeline tracks & clips (FilmCraft / VectraCraft)",
        status_in_vectracraft: "Future integration point (not yet linked)",
        guidance: "Prefer craft-timeline headless data models (never `features = [\"ui\"]`) if VectraCraft expands into multi-clip timelines.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-ui",
        target_domain: "Shared ArtCraft desktop widgets & theming",
        status_in_vectracraft: "Active in apps/vectracraft-native (egui 0.36.2 + eframe 0.36.2); excluded from headless vectracraft-mono",
        guidance: "Keep vectracraft-mono headless without craft-ui, craft-window, or egui; UI crates live solely in apps/vectracraft-native.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-settings",
        target_domain: "Shared user preferences & schema persistence",
        status_in_vectracraft: "Active (pinned Git dependency via settings_store.rs)",
        guidance: "Stores local uncommitted config.toml with atomic saves, backups, defaults, reset, and unknown ArtCraft key preservation.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-audio-dsp",
        target_domain: "Zero-dependency BS.1770-4 / EBU R128 loudness metering",
        status_in_vectracraft: "Active (pinned Git dependency via metrics.rs & room_bench.rs, feature `loudness`)",
        guidance: "Replaces external ebur128 while preserving VectraCraft Stage 1 dry physics invariants.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-docpath",
        target_domain: "Lexical local-path and file:// URL validation",
        status_in_vectracraft: "Active (pinned Git dependency via report_export.rs & platform.rs)",
        guidance: "Blocks UNC/SMB, device, ADS, and non-file schemes across project and DAW paths.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-naming",
        target_domain: "Cross-platform safe filename sanitization",
        status_in_vectracraft: "Active (pinned Git dependency via report_export.rs & settings_store.rs)",
        guidance: "Sanitizes user preset and export filenames without OS-reserved characters.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-zip",
        target_domain: "Untrusted ZIP path-traversal safety & unified zip 9.8.2",
        status_in_vectracraft: "Active (pinned Git dependency via bench.rs, feature `bench`)",
        guidance: "Routes archive entry checks through has_traversal_component and sanitize_path.",
    },
    ArtCraftSharedCratePoint {
        crate_name: "craft-ease / craft-geom / craft-pathops",
        target_domain: "Editable cubic Bezier curves & contour fitting",
        status_in_vectracraft: "Active (pinned Git dependency via vc-reperform::vector_bezier)",
        guidance: "Represents and fits Base-Spine + Micro-Residual note pitch/harmonic/bloom curves without hand-rolled fitting math.",
    },
];

/// Crash-safe file write wrapper around `craft_atomic::atomic_write`.
/// Automatically ensures parent directories exist before writing and treats
/// container/overlayfs parent-directory fsync refusals as completed writes.
pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    match craft_atomic::atomic_write(path, bytes) {
        Ok(()) => Ok(()),
        Err(err) if craft_atomic::written_but_not_flushed(&err) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Crash-safe exclusive-create file write wrapper around `craft_atomic::write_new`
/// (fails with `AlreadyExists` if the target file already exists).
pub fn atomic_write_new_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    match craft_atomic::write_new(path, bytes) {
        Ok(()) => Ok(()),
        Err(err) if craft_atomic::written_but_not_flushed(&err) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Sanitizes an export or preset filename stem for all OS filesystems via `craft-naming`
/// (replacing reserved/control characters, trimming leading/trailing dots & whitespace, collapsing
/// `..` traversal sequences, and neutralizing Windows device names such as `CON`, `NUL`, `LPT1`).
pub fn sanitize_export_filename(raw: &str) -> String {
    let cleaned: String = raw.trim().chars().filter(|c| !c.is_control()).collect();
    let (stem, ext) = craft_naming::split_ext(&cleaned);
    let mut pre_stem = craft_naming::replace_reserved(stem);
    while pre_stem.contains("..") {
        pre_stem = pre_stem.replace("..", "-");
    }
    let pre_stem = pre_stem.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let safe_stem = if pre_stem.is_empty() {
        "untitled".to_owned()
    } else {
        craft_naming::expand("{name}", &craft_naming::NameInput::new(pre_stem), 1)
    };
    let ext_no_dot = ext.strip_prefix('.').unwrap_or(ext);
    let mut safe_ext = craft_naming::replace_reserved(ext_no_dot);
    while safe_ext.contains("..") {
        safe_ext = safe_ext.replace("..", "-");
    }
    let safe_ext = safe_ext.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if safe_ext.is_empty() {
        safe_stem
    } else {
        format!("{safe_stem}.{safe_ext}")
    }
}

/// Validates that `raw` names a local file path (blocking UNC/SMB, device, ADS, and remote URLs)
/// via `craft-docpath`.
pub fn validate_local_document_path(
    raw: &str,
    base_doc: Option<&Path>,
) -> Result<std::path::PathBuf> {
    if craft_docpath::classify(raw) != craft_docpath::PathKind::Local
        || !craft_docpath::is_local(raw)
    {
        return Err(format!("Refused non-local or unsafe document path: {raw}").into());
    }
    craft_docpath::resolve_absolute(raw, base_doc)
        .map_err(|reason| format!("Refused document path ({reason:?}): {raw}").into())
}

/// Parsed refs returned by `git ls-remote --tags --heads` against `CRAFT_LIBS_REPO`.
pub struct CraftLibsRemoteRefs {
    pub tags: Vec<(String, String)>,
    pub main_rev: Option<String>,
}

/// Query `storytold/craft-libs` remote tags and `main` HEAD once for both
/// `check_craft_libs_status` and `update_manager::run_update_check`.
pub fn query_craft_libs_remote_refs() -> std::result::Result<CraftLibsRemoteRefs, String> {
    use std::io::Read as _;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let mut child = std::process::Command::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "ls-remote",
            "--tags",
            "--heads",
            &format!("{CRAFT_LIBS_REPO}.git"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("Unable to invoke git ls-remote: {err}"))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let stderr_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_handle.join();
                    let _ = stderr_handle.join();
                    return Err(
                        "git ls-remote timed out after 15 s; skipping online comparison.".into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(format!("Unable to wait on git ls-remote: {err}"));
            }
        }
    };

    let stdout_bytes = stdout_handle.join().unwrap_or_default();
    let _stderr_bytes = stderr_handle.join().unwrap_or_default();
    if !status.success() {
        return Err(format!(
            "git ls-remote returned non-zero status ({status}); skipping online comparison."
        ));
    }
    let stdout = String::from_utf8_lossy(&stdout_bytes);
    let mut tags = Vec::new();
    let mut main_rev = None;
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        let (Some(sha), Some(refname)) = (parts.next(), parts.next()) else {
            continue;
        };
        if refname == "refs/heads/main" {
            main_rev = Some(sha.to_string());
        } else if let Some(tag) = refname.strip_prefix("refs/tags/") {
            if !tag.ends_with("^{}") {
                tags.push((tag.to_string(), sha.to_string()));
            }
        }
    }
    Ok(CraftLibsRemoteRefs { tags, main_rev })
}

/// Summary embedded in every `TechnicalReport` describing active `craft-libs` crates and fallbacks.
pub fn craft_libs_integration_summary() -> CraftLibsIntegration {
    #[allow(unused_mut)]
    let mut crates_used = vec![
        format!(
            "craft-pdf (pinned Git {CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT} from storytold/craft-libs, isolated in report_export.rs)"
        ),
        format!(
            "craft-atomic (pinned Git {CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT} from storytold/craft-libs, isolated in report_export.rs)"
        ),
        format!(
            "craft-midi (pinned Git {CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT} from storytold/craft-libs, isolated in report_export.rs)"
        ),
        format!(
            "craft-settings (pinned Git {CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT} from storytold/craft-libs, isolated in settings_store.rs)"
        ),
    ];
    #[cfg(feature = "docx")]
    {
        crates_used.insert(
            2,
            format!(
                "craft-wordmodel + craft-docx (pinned Git {CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT} from storytold/craft-libs, isolated in report_export.rs)"
            ),
        );
    }

    #[allow(unused_mut)]
    let mut unavailable_fallbacks = vec![
        "craft-ui not linked inside headless vectracraft-mono (native desktop shell lives in apps/vectracraft-native on egui 0.36.2 + eframe 0.36.2); in-program viewer renders directly in VectraCraft UI.".into(),
    ];
    #[cfg(not(feature = "docx"))]
    {
        unavailable_fallbacks.insert(
            0,
            "craft-docx disabled in minimal --no-default-features build; DOCX export falls back to readable Markdown white paper.".into(),
        );
    }

    CraftLibsIntegration {
        crates_used,
        unavailable_fallbacks,
    }
}

/// Build an informational JSON report for `vectracraft-qa check-craft-libs [--online]`.
/// Never modifies files and never returns an error merely because a newer upstream tag exists.
pub fn check_craft_libs_status(online: bool) -> serde_json::Value {
    let mut upstream_tags: Vec<String> = Vec::new();
    let mut upstream_main_rev: Option<String> = None;
    let mut online_note: String =
        "Offline mode (pass --online to query storytold/craft-libs via git ls-remote).".into();
    let mut update_available: Option<bool> = None;

    if online {
        match query_craft_libs_remote_refs() {
            Ok(refs) => {
                upstream_main_rev = refs.main_rev;
                upstream_tags = refs
                    .tags
                    .into_iter()
                    .map(|(tag, sha)| {
                        let short_sha: String = sha.chars().take(8).collect();
                        format!("{tag} ({short_sha})")
                    })
                    .collect();
                let newer_main = upstream_main_rev
                    .as_deref()
                    .map(|sha| sha != CRAFT_LIBS_PIN)
                    .unwrap_or(false);
                update_available = Some(newer_main || !upstream_tags.is_empty());
                online_note = if upstream_tags.is_empty() {
                    if newer_main {
                        "No release tags published yet on storytold/craft-libs; main has newer commits than pinned rev (informational only).".into()
                    } else {
                        "No release tags published yet on storytold/craft-libs; pinned rev matches current main.".into()
                    }
                } else {
                    "Release tags detected on storytold/craft-libs; review changelog before manually bumping Cargo.toml pins.".into()
                };
            }
            Err(note) => {
                online_note = note;
            }
        }
    }

    serde_json::json!({
        "repository": CRAFT_LIBS_REPO,
        "isolation_module": "vectracraft-mono/src/report_export.rs",
        "ui_framework_guardrail": "Headless vectracraft-mono excludes craft-ui / egui; native desktop uses apps/vectracraft-native (egui 0.36.2 + eframe 0.36.2)",
        "auto_update_enabled": false,
        "fail_build_on_newer_tag": false,
        "current_pins": CRAFT_LIBS_PINS,
        "online_checked": online,
        "upstream_tags": upstream_tags,
        "upstream_main_rev": upstream_main_rev,
        "update_available": update_available,
        "note": online_note,
        "artcraft_shared_integration_points": ARTCRAFT_SHARED_INTEGRATION_POINTS,
        "manual_bump_steps": [
            "1. Inspect tags/commits: git ls-remote --tags --heads https://github.com/storytold/craft-libs.git",
            "2. Diff consumed symbols in vectracraft-mono/src/report_export.rs and settings_store.rs against upstream changelog.",
            "3. Update explicit rev/tag pins for headless craft-* crates (craft-atomic, craft-audio-dsp, craft-docpath, craft-docx, craft-ease, craft-geom, craft-midi, craft-naming, craft-pathops, craft-pdf, craft-settings, craft-wordmodel, craft-zip) across Cargo.toml, src-tauri/Cargo.toml, apps/vectracraft-native/Cargo.toml, and CRAFT_LIBS_PIN in report_export.rs (keeping vectracraft-mono headless without craft-ui or egui).",
            "4. Run: cargo update -p craft-pdf -p craft-atomic -p craft-wordmodel -p craft-docx -p craft-midi -p craft-settings",
            "5. Rebuild release binaries and regenerate SOURCE-SHA256.json: cargo build --release --locked && ./target/release/vectracraft-qa source-inventory vectracraft-mono > vectracraft-mono/SOURCE-SHA256.json",
            "6. Run mandatory verification gate: cargo test --locked --release -p vectracraft-mono --test technical_report_sweep && cargo test --locked -p vectracraft-mono --lib && npx --yes tsx --test src/lib/*.test.ts"
        ]
    })
}

const MAX_SPECTROGRAM_DIM: usize = 2048;

fn safe_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

fn ordered_db_range(range: [f32; 2]) -> (f32, f32) {
    let lo = safe_f32(range[0], -96.0);
    let hi = safe_f32(range[1], 0.0);
    if lo <= hi {
        (lo, hi)
    } else {
        (hi, lo)
    }
}

#[cfg(feature = "docx")]
fn safe_f64(v: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

mod docx_and_markdown;
pub use self::docx_and_markdown::*;

mod pdf_export;
pub use self::pdf_export::export_report_pdf_craft;

#[cfg(test)]
mod tests;
