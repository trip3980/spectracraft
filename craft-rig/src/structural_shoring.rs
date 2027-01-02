// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Project-Agnostic Structural Integrity Gauge, Shored Safe-Room Doorway Locks (`SHORED_ROOMS.json`),
//! and Pre-Computed Station-1 X-Ray Blueprints (`XRAY_BLUEPRINTS.json`) (`v1.0.0`).
//!
//! Replaces blind total-line monolith alarms with physical load-bearing classification:
//! 1. Separates executable production lines above `#[cfg(test)]` from bottom test suites and
//!    standalone `tests/` or `benches/` modules.
//! 2. Measures mutable state coupling (`&mut self` count) and downstream caller fan-out across
//!    the workspace.
//! 3. Certifies zero-load test suites, compact-production files (`prod_lines <= soft_warn_lines`),
//!    stateless pure-math/catalog modules (`mut_self_count == 0`), and borderline high-fan-out
//!    spines (`prod_lines <= soft_warn_lines + 120`) in `craft-rig/SHORED_ROOMS.json` keyed to
//!    `public_signature_sha256`.
//! 4. Isolates true load-bearing stateful monoliths (`prod_lines > soft_warn_lines + 120` and
//!    `mut_self_count > 0`) strictly for Station 4 (`gemini-4-carbon`) outside-in excavation,
//!    backed by pre-computed function-span and twin-diff maps in `craft-rig/XRAY_BLUEPRINTS.json`.

use crate::code_token_lock::{
    find_neuter_pronoun_comment_lines, scan_stress_testable_public_entrypoints,
    scan_undocumented_public_items, strip_rust_comments_preserving_code_tokens,
};
use crate::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const SHORED_ROOMS_REL: &str = "craft-rig/SHORED_ROOMS.json";
pub const XRAY_BLUEPRINTS_REL: &str = "craft-rig/XRAY_BLUEPRINTS.json";
pub const BORDERLINE_PROD_MARGIN_LINES: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructuralTier {
    CleanUnderCeiling,
    ZeroLoadTestSuite,
    ProductionCleanWithBottomTests,
    CertifiedStatelessOrBorderlineSound,
    TrueStatefulMonolith,
}

impl StructuralTier {
    pub fn is_certified_sound(self) -> bool {
        !matches!(self, Self::TrueStatefulMonolith)
    }

    pub fn code_label(self) -> &'static str {
        match self {
            Self::CleanUnderCeiling => "CLEAN_UNDER_CEILING",
            Self::ZeroLoadTestSuite => "CERTIFIED_ZERO_LOAD_TEST_SUITE",
            Self::ProductionCleanWithBottomTests => "CERTIFIED_PROD_CLEAN_WITH_BOTTOM_TESTS",
            Self::CertifiedStatelessOrBorderlineSound => "CERTIFIED_STATELESS_OR_BORDERLINE_SOUND",
            Self::TrueStatefulMonolith => "RED_TAGGED_TRUE_STATEFUL_MONOLITH",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProdTestLineSplit {
    pub is_standalone_test_or_bench: bool,
    pub total_lines: usize,
    pub prod_lines: usize,
    pub inline_test_lines: usize,
    pub cfg_test_start_line_1based: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionWindowBlueprint {
    pub fn_name: String,
    pub start_line_1based: usize,
    pub end_line_1based: usize,
    pub line_span: usize,
    pub is_stateless_leaf: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShoredSafeRoom {
    pub room_id: String,
    pub rel_path: String,
    pub room_kind: String,
    pub start_line_1based: usize,
    pub end_line_1based: usize,
    pub line_span: usize,
    pub before_doorway_sha256: String,
    pub room_body_sha256: String,
    pub after_doorway_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuralFileProfile {
    pub rel_path: String,
    pub tier: StructuralTier,
    pub total_lines: usize,
    pub prod_lines: usize,
    pub inline_test_lines: usize,
    pub cfg_test_start_line_1based: Option<usize>,
    pub mut_self_count: usize,
    pub pub_fn_count: usize,
    pub downstream_caller_files: usize,
    pub public_signature_sha256: String,
    pub outside_in_blueprint_hint: String,
    pub function_windows: Vec<FunctionWindowBlueprint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwinDiffBlueprint {
    pub left_path: String,
    pub right_path: String,
    pub left_lines: usize,
    pub right_lines: usize,
    pub first_diff_line_1based: usize,
    pub differing_line_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Station2DocTarget {
    pub rel_path: String,
    pub pronoun_comment_lines: Vec<usize>,
    pub undocumented_pub_items: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Station3StressTarget {
    pub crate_dir: String,
    pub sample_source_file: String,
    pub numeric_entrypoint_count: usize,
    pub sample_signatures: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StructuralShoringReport {
    pub total_scanned_files: usize,
    pub clean_under_ceiling_count: usize,
    pub certified_over_ceiling_files: Vec<StructuralFileProfile>,
    pub red_tagged_stateful_monoliths: Vec<StructuralFileProfile>,
    pub green_shored_rooms: Vec<ShoredSafeRoom>,
    pub twin_diff_blueprints: Vec<TwinDiffBlueprint>,
    pub station2_doc_targets: Vec<Station2DocTarget>,
    pub station3_stress_targets: Vec<Station3StressTarget>,
}

impl StructuralShoringReport {
    pub fn certified_or_clean_total(&self) -> usize {
        self.clean_under_ceiling_count + self.certified_over_ceiling_files.len()
    }

    pub fn is_file_certified_sound(&self, rel_path: &str) -> bool {
        !self
            .red_tagged_stateful_monoliths
            .iter()
            .any(|m| m.rel_path == rel_path)
    }
}

fn json_esc(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

pub fn is_standalone_test_or_bench_path(rel_path: &str) -> bool {
    let norm = rel_path.trim().replace('\\', "/");
    norm.starts_with("tests/")
        || norm.contains("/tests/")
        || norm.starts_with("benches/")
        || norm.contains("/benches/")
        || norm.ends_with("_tests.rs")
        || norm.ends_with("/tests.rs")
}

/// Splits a `.rs` file into executable production lines vs. bottom `#[cfg(test)]` lines.
pub fn split_production_and_test_lines(rel_path: &str, raw_src: &str) -> ProdTestLineSplit {
    let lines: Vec<&str> = raw_src.lines().collect();
    let total_lines = lines.len();
    if is_standalone_test_or_bench_path(rel_path) {
        return ProdTestLineSplit {
            is_standalone_test_or_bench: true,
            total_lines,
            prod_lines: 0,
            inline_test_lines: total_lines,
            cfg_test_start_line_1based: if total_lines > 0 { Some(1) } else { None },
        };
    }

    let mut cfg_test_idx: Option<usize> = None;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed == "#[cfg(test)]" {
            let mut look = idx + 1;
            while look < total_lines && look <= idx + 5 {
                let next_trim = lines[look].trim();
                if next_trim.is_empty()
                    || next_trim.starts_with("#[")
                    || next_trim.starts_with("//")
                {
                    look += 1;
                    continue;
                }
                if next_trim.starts_with("mod ") || next_trim.starts_with("pub mod ") {
                    cfg_test_idx = Some(idx);
                }
                break;
            }
            if cfg_test_idx.is_some() {
                break;
            }
        }
    }

    match cfg_test_idx {
        Some(cut) => ProdTestLineSplit {
            is_standalone_test_or_bench: false,
            total_lines,
            prod_lines: cut,
            inline_test_lines: total_lines.saturating_sub(cut),
            cfg_test_start_line_1based: Some(cut + 1),
        },
        None => ProdTestLineSplit {
            is_standalone_test_or_bench: false,
            total_lines,
            prod_lines: total_lines,
            inline_test_lines: 0,
            cfg_test_start_line_1based: None,
        },
    }
}

/// Computes `(before_doorway_sha256, room_body_sha256, after_doorway_sha256)` for a 1-based
/// inclusive line range `[start_line_1based..=end_line_1based]`.
pub fn compute_room_doorway_digests(
    raw_src: &str,
    start_line_1based: usize,
    end_line_1based: usize,
) -> (String, String, String) {
    let lines: Vec<&str> = raw_src.lines().collect();
    let n = lines.len();
    if n == 0
        || start_line_1based == 0
        || start_line_1based > end_line_1based
        || start_line_1based > n
    {
        let empty_sha = sha256_hex(b"");
        return (empty_sha.clone(), empty_sha.clone(), empty_sha);
    }
    let st_0 = start_line_1based - 1;
    let end_0 = end_line_1based.min(n);
    let before = lines[..st_0].join("\n");
    let body = lines[st_0..end_0].join("\n");
    let after = if end_0 < n {
        lines[end_0..].join("\n")
    } else {
        String::new()
    };
    (
        sha256_hex(before.as_bytes()),
        sha256_hex(body.as_bytes()),
        sha256_hex(after.as_bytes()),
    )
}

/// Verifies that edits confined to a `ShoredSafeRoom` left all lines above `room.start_line_1based`
/// and all lines below `new_end_line_1based` 100% byte-identical.
pub fn verify_shored_room_doorway_intact(
    candidate_after_src: &str,
    room: &ShoredSafeRoom,
    new_end_line_1based: usize,
) -> Result<(), String> {
    let (cand_before, _, cand_after) = compute_room_doorway_digests(
        candidate_after_src,
        room.start_line_1based,
        new_end_line_1based,
    );
    if cand_before != room.before_doorway_sha256 {
        return Err(format!(
            "SHORED_ROOM_UPPER_DOORWAY_BREACH: lines 1..{} above `{}` changed (`{}` != `{}`)",
            room.start_line_1based,
            room.room_id,
            &cand_before[..16],
            &room.before_doorway_sha256[..16]
        ));
    }
    if cand_after != room.after_doorway_sha256 {
        return Err(format!(
            "SHORED_ROOM_LOWER_DOORWAY_BREACH: lines after `{}` (below line {}) changed (`{}` != `{}`)",
            room.room_id,
            new_end_line_1based,
            &cand_after[..16],
            &room.after_doorway_sha256[..16]
        ));
    }
    Ok(())
}

fn extract_prod_public_signatures_and_symbols(prod_lines: &[&str]) -> (String, usize, Vec<String>) {
    let mut sigs: Vec<String> = Vec::new();
    let mut symbols: Vec<String> = Vec::new();
    let mut pub_fn_count = 0_usize;

    for raw in prod_lines {
        let trimmed = raw.trim();
        let rest_opt = if let Some(r) = trimmed.strip_prefix("pub fn ") {
            pub_fn_count += 1;
            Some(("fn", r))
        } else if let Some(r) = trimmed.strip_prefix("pub const fn ") {
            pub_fn_count += 1;
            Some(("const_fn", r))
        } else if let Some(r) = trimmed.strip_prefix("pub struct ") {
            Some(("struct", r))
        } else if let Some(r) = trimmed.strip_prefix("pub enum ") {
            Some(("enum", r))
        } else if let Some(r) = trimmed.strip_prefix("pub trait ") {
            Some(("trait", r))
        } else {
            trimmed.strip_prefix("pub type ").map(|r| ("type", r))
        };

        if let Some((kind, rest)) = rest_opt {
            let ident: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if ident.len() >= 4 && !symbols.contains(&ident) {
                symbols.push(ident);
            }
            let sig_head = trimmed.split('{').next().unwrap_or(trimmed).trim();
            sigs.push(format!("{kind}:{sig_head}"));
        }
    }
    sigs.sort();
    let joined = sigs.join("\n");
    (sha256_hex(joined.as_bytes()), pub_fn_count, symbols)
}

/// Scans production lines for top-level / impl function spans (`fn <name>`) and marks whether each
/// function body is a pure stateless leaf (zero `&mut self` and zero `self.` field access).
pub fn scan_production_function_windows(prod_lines: &[&str]) -> Vec<FunctionWindowBlueprint> {
    let mut windows = Vec::new();
    let n = prod_lines.len();
    let mut idx = 0_usize;

    while idx < n {
        let trimmed = prod_lines[idx].trim();
        let fn_rest = trimmed
            .strip_prefix("pub fn ")
            .or_else(|| trimmed.strip_prefix("pub const fn "))
            .or_else(|| trimmed.strip_prefix("pub(crate) fn "))
            .or_else(|| trimmed.strip_prefix("fn "))
            .or_else(|| trimmed.strip_prefix("const fn "));
        let Some(rest) = fn_rest else {
            idx += 1;
            continue;
        };
        if trimmed.ends_with(';') && !trimmed.contains('{') {
            idx += 1;
            continue;
        }
        let fn_name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if fn_name.is_empty() {
            idx += 1;
            continue;
        }

        let start_0 = idx;
        let mut brace_depth = 0_i32;
        let mut opened = false;
        let mut end_0 = idx;

        while end_0 < n {
            let clean_line = strip_rust_comments_preserving_code_tokens(prod_lines[end_0]);
            for b in clean_line.bytes() {
                if b == b'{' {
                    brace_depth += 1;
                    opened = true;
                } else if b == b'}' {
                    brace_depth -= 1;
                }
            }
            if opened && brace_depth <= 0 {
                break;
            }
            end_0 += 1;
        }
        let clamped_end_0 = end_0.min(n.saturating_sub(1));
        let body_joined = prod_lines[start_0..=clamped_end_0].join("\n");
        let clean_body = strip_rust_comments_preserving_code_tokens(&body_joined);
        let uses_self = clean_body.contains("&mut self")
            || clean_body.contains("&self")
            || clean_body.contains("self.");
        let start_1 = start_0 + 1;
        let end_1 = clamped_end_0 + 1;
        windows.push(FunctionWindowBlueprint {
            fn_name,
            start_line_1based: start_1,
            end_line_1based: end_1,
            line_span: end_1.saturating_sub(start_1) + 1,
            is_stateless_leaf: !uses_self,
        });
        idx = clamped_end_0 + 1;
    }
    windows
}

fn build_outside_in_excavation_hint(
    rel_path: &str,
    split: &ProdTestLineSplit,
    windows: &[FunctionWindowBlueprint],
) -> (String, Option<(String, usize, usize)>) {
    // Priority A: Outer-rim bottom `#[cfg(test)]` suite (`>= 120` lines, `0` production callers).
    if let Some(cfg_start) = split.cfg_test_start_line_1based
        && split.inline_test_lines >= 120
    {
        let hint = format!(
            "Step A (Zero-Caller Bottom Tests): Extract bottom `#[cfg(test)]` block L{cfg_start}..=L{} ({} lines) from `{rel_path}` into a sibling `*_tests.rs` module.",
            split.total_lines, split.inline_test_lines
        );
        return (
            hint,
            Some((
                "bottom_cfg_test_suite".to_string(),
                cfg_start,
                split.total_lines,
            )),
        );
    }

    // Priority B: Largest contiguous cluster of stateless leaf functions (`120..=380` lines).
    let mut best_cluster: Option<(usize, usize, usize, String, String)> = None;
    let mut i = 0_usize;
    while i < windows.len() {
        if !windows[i].is_stateless_leaf {
            i += 1;
            continue;
        }
        let st = windows[i].start_line_1based;
        let first_fn = windows[i].fn_name.clone();
        let mut j = i;
        while j < windows.len() && windows[j].is_stateless_leaf {
            let end = windows[j].end_line_1based;
            let span = end.saturating_sub(st) + 1;
            if span > 420 && j > i {
                break;
            }
            if span >= 90 {
                let replace = match &best_cluster {
                    None => true,
                    Some((best_span, _, _, _, _)) => span > *best_span && span <= 420,
                };
                if replace {
                    best_cluster =
                        Some((span, st, end, first_fn.clone(), windows[j].fn_name.clone()));
                }
            }
            j += 1;
        }
        i += 1;
    }

    if let Some((span, st, end, f_first, f_last)) = best_cluster {
        let hint = format!(
            "Step B (Stateless Leaf Cluster, 0 `&mut self`): Extract stateless functions `{f_first}`..`{f_last}` at L{st}..=L{end} ({span} lines) into a sibling helper module.",
        );
        return (
            hint,
            Some(("stateless_function_cluster".to_string(), st, end)),
        );
    }

    (
        format!(
            "Step C (Stateful Core Inspection): `{rel_path}` carries tightly coupled `&mut self` methods; peel pure data structs/enums above `impl` blocks only under Station 4 (`gemini-4-carbon`)."
        ),
        None,
    )
}

fn crate_dir_from_source_path(rel_path: &str) -> Option<String> {
    let norm = rel_path.trim().replace('\\', "/");
    let (prefix, _) = norm.split_once("/src/")?;
    if prefix.is_empty() || prefix.starts_with("craft-rig") {
        None
    } else {
        Some(prefix.to_string())
    }
}

/// Analyzes the entire workspace to produce the 4-tier structural classification, doorway-locked
/// safe rooms, twin-diff blueprints, Station 2 doc targets, and Station 3 stress-test targets.
pub fn analyze_workspace_structural_shoring(
    raw_files: &BTreeMap<String, String>,
    twin_pairs: &[(String, String)],
    soft_warn_lines: usize,
    forbid_neuter_pronouns: bool,
) -> StructuralShoringReport {
    let mut report = StructuralShoringReport {
        total_scanned_files: raw_files.len(),
        ..StructuralShoringReport::default()
    };

    // Pre-strip comments once per file so caller fan-out & `&mut self` scans are 100% token-accurate.
    let mut stripped_map: BTreeMap<String, String> = BTreeMap::new();
    for (rel, raw) in raw_files {
        stripped_map.insert(rel.clone(), strip_rust_comments_preserving_code_tokens(raw));
    }

    let mut crate_stress_accum: BTreeMap<String, (String, usize, Vec<String>)> = BTreeMap::new();

    for (rel_path, raw_src) in raw_files {
        let split = split_production_and_test_lines(rel_path, raw_src);
        let all_lines: Vec<&str> = raw_src.lines().collect();
        let prod_slice = &all_lines[..split.prod_lines.min(all_lines.len())];
        let prod_joined = prod_slice.join("\n");
        let prod_stripped = strip_rust_comments_preserving_code_tokens(&prod_joined);
        let mut_self_count = prod_stripped.matches("&mut self").count();
        let (pub_sig_sha, pub_fn_count, exported_syms) =
            extract_prod_public_signatures_and_symbols(prod_slice);

        // Station 2 doc & noun-clarity inventory (skip craft-rig internal tests).
        if !rel_path.starts_with("craft-rig/") && !split.is_standalone_test_or_bench {
            let pronoun_lines = if forbid_neuter_pronouns {
                find_neuter_pronoun_comment_lines(raw_src)
            } else {
                Vec::new()
            };
            let undoc_count = scan_undocumented_public_items(raw_src).len();
            if !pronoun_lines.is_empty() || undoc_count > 0 {
                report.station2_doc_targets.push(Station2DocTarget {
                    rel_path: rel_path.clone(),
                    pronoun_comment_lines: pronoun_lines,
                    undocumented_pub_items: undoc_count,
                });
            }
        }

        // Station 3 numeric/byte-slice public entrypoint inventory per crate.
        if let Some(crate_dir) = crate_dir_from_source_path(rel_path)
            && !split.is_standalone_test_or_bench
        {
            let numeric_eps = scan_stress_testable_public_entrypoints(raw_src);
            if !numeric_eps.is_empty() {
                let entry = crate_stress_accum
                    .entry(crate_dir)
                    .or_insert_with(|| (rel_path.clone(), 0, Vec::new()));
                entry.1 += numeric_eps.len();
                for (_, sig) in numeric_eps {
                    if entry.2.len() < 6 && !entry.2.contains(&sig) {
                        entry.2.push(sig);
                    }
                }
            }
        }

        if split.total_lines <= soft_warn_lines {
            report.clean_under_ceiling_count += 1;
            continue;
        }

        // Compute downstream workspace caller fan-out for oversized files.
        let file_stem = Path::new(rel_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let mut needle_tokens: BTreeSet<&str> = BTreeSet::new();
        if file_stem.len() >= 4 && !matches!(file_stem, "lib" | "main" | "mod" | "tests") {
            needle_tokens.insert(file_stem);
        }
        for sym in exported_syms.iter().take(16) {
            needle_tokens.insert(sym.as_str());
        }
        let mut caller_files = 0_usize;
        if !split.is_standalone_test_or_bench && !needle_tokens.is_empty() {
            for (other_rel, other_stripped) in &stripped_map {
                if other_rel == rel_path {
                    continue;
                }
                if needle_tokens.iter().any(|tok| other_stripped.contains(tok)) {
                    caller_files += 1;
                }
            }
        }

        let exec_code_lines =
            crate::causal_bundle_and_repair_guards::measure_code_and_comment_lines(
                rel_path, raw_src,
            )
            .prod_executable_code_lines;
        let tier = if split.is_standalone_test_or_bench {
            StructuralTier::ZeroLoadTestSuite
        } else if exec_code_lines <= soft_warn_lines {
            StructuralTier::ProductionCleanWithBottomTests
        } else if mut_self_count == 0
            || exec_code_lines <= soft_warn_lines.saturating_add(BORDERLINE_PROD_MARGIN_LINES)
        {
            StructuralTier::CertifiedStatelessOrBorderlineSound
        } else {
            StructuralTier::TrueStatefulMonolith
        };

        let windows = if matches!(tier, StructuralTier::TrueStatefulMonolith) {
            scan_production_function_windows(prod_slice)
        } else {
            Vec::new()
        };

        let (hint, room_candidate) = if matches!(tier, StructuralTier::TrueStatefulMonolith) {
            build_outside_in_excavation_hint(rel_path, &split, &windows)
        } else {
            (
                format!(
                    "Certified structurally sound (`{}`: prod={}L, test={}L, mut_self={}, callers={}); zero monolith split required.",
                    tier.code_label(),
                    split.prod_lines,
                    split.inline_test_lines,
                    mut_self_count,
                    caller_files
                ),
                split
                    .cfg_test_start_line_1based
                    .filter(|_| {
                        split.inline_test_lines >= 120 && !split.is_standalone_test_or_bench
                    })
                    .map(|st| ("bottom_cfg_test_suite".to_string(), st, split.total_lines)),
            )
        };

        if let Some((room_kind, st_1, end_1)) = room_candidate {
            let (before_sha, body_sha, after_sha) =
                compute_room_doorway_digests(raw_src, st_1, end_1);
            report.green_shored_rooms.push(ShoredSafeRoom {
                room_id: format!("{rel_path}#L{st_1}..L{end_1}"),
                rel_path: rel_path.clone(),
                room_kind,
                start_line_1based: st_1,
                end_line_1based: end_1,
                line_span: end_1.saturating_sub(st_1) + 1,
                before_doorway_sha256: before_sha,
                room_body_sha256: body_sha,
                after_doorway_sha256: after_sha,
            });
        }

        let profile = StructuralFileProfile {
            rel_path: rel_path.clone(),
            tier,
            total_lines: split.total_lines,
            prod_lines: split.prod_lines,
            inline_test_lines: split.inline_test_lines,
            cfg_test_start_line_1based: split.cfg_test_start_line_1based,
            mut_self_count,
            pub_fn_count,
            downstream_caller_files: caller_files,
            public_signature_sha256: pub_sig_sha,
            outside_in_blueprint_hint: hint,
            function_windows: windows,
        };

        if tier.is_certified_sound() {
            report.certified_over_ceiling_files.push(profile);
        } else {
            report.red_tagged_stateful_monoliths.push(profile);
        }
    }

    report.red_tagged_stateful_monoliths.sort_by(|a, b| {
        b.prod_lines
            .cmp(&a.prod_lines)
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });
    report.certified_over_ceiling_files.sort_by(|a, b| {
        b.total_lines
            .cmp(&a.total_lines)
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });
    report.station2_doc_targets.sort_by(|a, b| {
        b.pronoun_comment_lines
            .len()
            .cmp(&a.pronoun_comment_lines.len())
            .then_with(|| b.undocumented_pub_items.cmp(&a.undocumented_pub_items))
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });

    for (crate_dir, (sample_file, count, sigs)) in crate_stress_accum {
        report.station3_stress_targets.push(Station3StressTarget {
            crate_dir,
            sample_source_file: sample_file,
            numeric_entrypoint_count: count,
            sample_signatures: sigs,
        });
    }
    report.station3_stress_targets.sort_by(|a, b| {
        b.numeric_entrypoint_count
            .cmp(&a.numeric_entrypoint_count)
            .then_with(|| a.crate_dir.cmp(&b.crate_dir))
    });

    // Twin-mirror line-diff blueprints for Station 4 (`gemini-4-carbon`).
    for (left_rel, right_rel) in twin_pairs {
        if !left_rel.ends_with(".rs") || !right_rel.ends_with(".rs") {
            continue;
        }
        if let (Some(left_raw), Some(right_raw)) =
            (raw_files.get(left_rel), raw_files.get(right_rel))
        {
            if sha256_hex(left_raw.as_bytes()) == sha256_hex(right_raw.as_bytes()) {
                continue;
            }
            let l_lines: Vec<&str> = left_raw.lines().collect();
            let r_lines: Vec<&str> = right_raw.lines().collect();
            let max_len = l_lines.len().max(r_lines.len());
            let mut first_diff = 1_usize;
            let mut found_first = false;
            let mut diff_cnt = 0_usize;
            for idx in 0..max_len {
                if l_lines.get(idx) != r_lines.get(idx) {
                    if !found_first {
                        first_diff = idx + 1;
                        found_first = true;
                    }
                    diff_cnt += 1;
                }
            }
            report.twin_diff_blueprints.push(TwinDiffBlueprint {
                left_path: left_rel.clone(),
                right_path: right_rel.clone(),
                left_lines: l_lines.len(),
                right_lines: r_lines.len(),
                first_diff_line_1based: first_diff,
                differing_line_count: diff_cnt,
            });
        }
    }

    report
}

/// Persists `craft-rig/SHORED_ROOMS.json` and `craft-rig/XRAY_BLUEPRINTS.json` so all four model
/// stations operate from deterministic pre-computed structural coordinates without re-scanning.
pub fn write_shored_rooms_and_xray_blueprints(
    repo_root: &Path,
    rep: &StructuralShoringReport,
) -> Result<(usize, usize), String> {
    let rig_dir = repo_root.join("craft-rig");
    fs::create_dir_all(&rig_dir).map_err(|e| e.to_string())?;

    let certified_entries: Vec<String> = rep
        .certified_over_ceiling_files
        .iter()
        .map(|f| {
            format!(
                "    {{\"path\": \"{}\", \"tier\": \"{}\", \"total_lines\": {}, \"prod_lines\": {}, \"inline_test_lines\": {}, \"mut_self_count\": {}, \"downstream_caller_files\": {}, \"public_signature_sha256\": \"{}\"}}",
                json_esc(&f.rel_path),
                f.tier.code_label(),
                f.total_lines,
                f.prod_lines,
                f.inline_test_lines,
                f.mut_self_count,
                f.downstream_caller_files,
                f.public_signature_sha256
            )
        })
        .collect();

    let red_entries: Vec<String> = rep
        .red_tagged_stateful_monoliths
        .iter()
        .map(|f| {
            format!(
                "    {{\"path\": \"{}\", \"tier\": \"{}\", \"total_lines\": {}, \"prod_lines\": {}, \"inline_test_lines\": {}, \"mut_self_count\": {}, \"downstream_caller_files\": {}, \"station_owner\": \"Station4_Carbon_Only\", \"outside_in_plan\": \"{}\"}}",
                json_esc(&f.rel_path),
                f.tier.code_label(),
                f.total_lines,
                f.prod_lines,
                f.inline_test_lines,
                f.mut_self_count,
                f.downstream_caller_files,
                json_esc(&f.outside_in_blueprint_hint)
            )
        })
        .collect();

    let room_entries: Vec<String> = rep
        .green_shored_rooms
        .iter()
        .map(|r| {
            format!(
                "    {{\"room_id\": \"{}\", \"path\": \"{}\", \"kind\": \"{}\", \"start_line\": {}, \"end_line\": {}, \"line_span\": {}, \"before_doorway_sha256\": \"{}\", \"room_body_sha256\": \"{}\", \"after_doorway_sha256\": \"{}\"}}",
                json_esc(&r.room_id),
                json_esc(&r.rel_path),
                json_esc(&r.room_kind),
                r.start_line_1based,
                r.end_line_1based,
                r.line_span,
                r.before_doorway_sha256,
                r.room_body_sha256,
                r.after_doorway_sha256
            )
        })
        .collect();

    let shored_json = format!(
        "{{\n  \"schema_version\": 1,\n  \"total_scanned_files\": {},\n  \"clean_under_ceiling_count\": {},\n  \"certified_sound_over_ceiling_count\": {},\n  \"red_tagged_stateful_monoliths_count\": {},\n  \"green_shored_rooms_count\": {},\n  \"red_tagged_stateful_monoliths\": [\n{}\n  ],\n  \"certified_sound_files\": [\n{}\n  ],\n  \"green_shored_rooms\": [\n{}\n  ]\n}}\n",
        rep.total_scanned_files,
        rep.clean_under_ceiling_count,
        rep.certified_over_ceiling_files.len(),
        rep.red_tagged_stateful_monoliths.len(),
        rep.green_shored_rooms.len(),
        red_entries.join(",\n"),
        certified_entries.join(",\n"),
        room_entries.join(",\n")
    );
    fs::write(repo_root.join(SHORED_ROOMS_REL), shored_json.as_bytes())
        .map_err(|e| e.to_string())?;

    let monolith_bps: Vec<String> = rep
        .red_tagged_stateful_monoliths
        .iter()
        .map(|m| {
            let fns: Vec<String> = m
                .function_windows
                .iter()
                .take(24)
                .map(|w| {
                    format!(
                        "        {{\"fn\": \"{}\", \"start\": {}, \"end\": {}, \"span\": {}, \"stateless_leaf\": {}}}",
                        json_esc(&w.fn_name),
                        w.start_line_1based,
                        w.end_line_1based,
                        w.line_span,
                        w.is_stateless_leaf
                    )
                })
                .collect();
            format!(
                "    {{\n      \"path\": \"{}\",\n      \"prod_lines\": {},\n      \"inline_test_lines\": {},\n      \"mut_self_count\": {},\n      \"recommended_cut\": \"{}\",\n      \"function_windows\": [\n{}\n      ]\n    }}",
                json_esc(&m.rel_path),
                m.prod_lines,
                m.inline_test_lines,
                m.mut_self_count,
                json_esc(&m.outside_in_blueprint_hint),
                fns.join(",\n")
            )
        })
        .collect();

    let twin_bps: Vec<String> = rep
        .twin_diff_blueprints
        .iter()
        .map(|t| {
            format!(
                "    {{\"left\": \"{}\", \"left_lines\": {}, \"right\": \"{}\", \"right_lines\": {}, \"first_diff_line\": {}, \"differing_lines\": {}}}",
                json_esc(&t.left_path),
                t.left_lines,
                json_esc(&t.right_path),
                t.right_lines,
                t.first_diff_line_1based,
                t.differing_line_count
            )
        })
        .collect();

    let doc_bps: Vec<String> = rep
        .station2_doc_targets
        .iter()
        .take(25)
        .map(|d| {
            let plines: Vec<String> = d
                .pronoun_comment_lines
                .iter()
                .map(|n| n.to_string())
                .collect();
            format!(
                "    {{\"path\": \"{}\", \"pronoun_comment_lines\": [{}], \"undocumented_pub_items\": {}}}",
                json_esc(&d.rel_path),
                plines.join(", "),
                d.undocumented_pub_items
            )
        })
        .collect();

    let stress_bps: Vec<String> = rep
        .station3_stress_targets
        .iter()
        .take(20)
        .map(|s| {
            let sigs: Vec<String> = s
                .sample_signatures
                .iter()
                .map(|sig| format!("\"{}\"", json_esc(sig)))
                .collect();
            format!(
                "    {{\"crate_dir\": \"{}\", \"sample_source_file\": \"{}\", \"numeric_entrypoints\": {}, \"sample_signatures\": [{}]}}",
                json_esc(&s.crate_dir),
                json_esc(&s.sample_source_file),
                s.numeric_entrypoint_count,
                sigs.join(", ")
            )
        })
        .collect();

    let xray_json = format!(
        "{{\n  \"schema_version\": 1,\n  \"station4_monolith_blueprints\": [\n{}\n  ],\n  \"station4_twin_diff_blueprints\": [\n{}\n  ],\n  \"station2_doc_clerk_targets\": [\n{}\n  ],\n  \"station3_stress_test_targets\": [\n{}\n  ]\n}}\n",
        monolith_bps.join(",\n"),
        twin_bps.join(",\n"),
        doc_bps.join(",\n"),
        stress_bps.join(",\n")
    );
    fs::write(repo_root.join(XRAY_BLUEPRINTS_REL), xray_json.as_bytes())
        .map_err(|e| e.to_string())?;

    Ok((
        rep.certified_over_ceiling_files.len(),
        rep.red_tagged_stateful_monoliths.len(),
    ))
}
