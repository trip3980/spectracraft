#![forbid(unsafe_code)]
//! Pluggable User Discipline Cartridge & Archaeological Discipline Compiler (`v0.6`).
//!
//! Decouples CraftRig's immutable **Epistemic Convergence Logic** from any creator's
//! **Domain & Engineering Discipline** (`DisciplineCartridge`), while excluding dedicated
//! out-of-line test spokes (`*/tests.rs`, `*_tests.rs`, `*_tests_ext.rs`, `tests/*.rs`,
//! `examples/*.rs`, `build.rs`) from `banned_prod_patterns` so panic-free production scans
//! (`[".unwrap(", ".expect(", "todo!(", "unimplemented!(", "dbg!("]`) run with zero false positives.

use crate::lexer_and_tidy::{ScannedRustSource, scan_rust_source_balanced};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisciplineCartridge {
    pub profile_id: String,
    pub philosophy_summary: String,
    pub forbidden_file_suffixes: Vec<String>,
    pub banned_prod_patterns: Vec<String>,
    pub forbidden_layer_imports: Vec<(String, String)>,
    pub human_sensory_gates: Vec<String>,
}

impl Default for DisciplineCartridge {
    fn default() -> Self {
        Self {
            profile_id: "universal-minimal".to_string(),
            philosophy_summary:
                "Agnostic baseline: zero opinionated language bans until calibrated to user discipline."
                    .to_string(),
            forbidden_file_suffixes: Vec::new(),
            banned_prod_patterns: Vec::new(),
            forbidden_layer_imports: Vec::new(),
            human_sensory_gates: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompiledCorrectionPredicate {
    ForbiddenFileSuffix(String),
    BannedProdPattern(String),
    ForbiddenLayerImport {
        from_prefix: String,
        banned_token: String,
    },
    HumanSensoryGate(String),
}

impl DisciplineCartridge {
    /// Applies a compiled mid-project user correction directly into the active Discipline Cartridge
    /// so user preferences acquire permanent mechanical enforcement.
    pub fn apply_compiled_correction(&mut self, pred: CompiledCorrectionPredicate) {
        match pred {
            CompiledCorrectionPredicate::ForbiddenFileSuffix(ext) => {
                if !self.forbidden_file_suffixes.contains(&ext) {
                    self.forbidden_file_suffixes.push(ext);
                }
            }
            CompiledCorrectionPredicate::BannedProdPattern(pat) => {
                if !self.banned_prod_patterns.contains(&pat) {
                    self.banned_prod_patterns.push(pat);
                }
            }
            CompiledCorrectionPredicate::ForbiddenLayerImport {
                from_prefix,
                banned_token,
            } => {
                let pair = (from_prefix, banned_token);
                if !self.forbidden_layer_imports.contains(&pair) {
                    self.forbidden_layer_imports.push(pair);
                }
            }
            CompiledCorrectionPredicate::HumanSensoryGate(gate) => {
                if !self.human_sensory_gates.contains(&gate) {
                    self.human_sensory_gates.push(gate);
                }
            }
        }
    }
}

/// Returns `true` for standalone integration tests, split unit-test spokes (`#[cfg(test)] mod tests;`),
/// examples, and Cargo build scripts so `banned_prod_patterns` targets strictly shipped production code.
pub fn is_dedicated_test_or_build_file(rel_path: &str) -> bool {
    rel_path.contains("/tests/")
        || rel_path.starts_with("tests/")
        || rel_path.ends_with("/tests.rs")
        || rel_path.ends_with("_tests.rs")
        || rel_path.ends_with("_tests_ext.rs")
        || rel_path.contains("_tests_")
        || rel_path.contains("/examples/")
        || rel_path.starts_with("examples/")
        || rel_path.ends_with("/build.rs")
        || rel_path == "build.rs"
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisciplineAuditReport {
    pub profile_id: String,
    pub forbidden_file_hits: Vec<(String, String)>,
    pub banned_pattern_hits: Vec<(String, String)>,
    pub layer_import_violations: Vec<(String, String)>,
    pub usurped_human_gates: Vec<String>,
}

impl DisciplineAuditReport {
    pub fn total_violations(&self) -> usize {
        self.forbidden_file_hits.len()
            + self.banned_pattern_hits.len()
            + self.layer_import_violations.len()
            + self.usurped_human_gates.len()
    }
}

/// Evaluates all four predicate families of a user's `DisciplineCartridge` against workspace reality.
pub fn audit_workspace_against_discipline(
    cartridge: &DisciplineCartridge,
    all_relative_file_paths: &[String],
    scanned_code_files: &BTreeMap<String, ScannedRustSource>,
    state_ledger_texts: &[String],
) -> DisciplineAuditReport {
    let mut file_hits = Vec::new();
    let mut pattern_hits = Vec::new();
    let mut layer_hits = Vec::new();
    let mut usurped_gates = Vec::new();

    for rel in all_relative_file_paths {
        for suffix in &cartridge.forbidden_file_suffixes {
            if !suffix.is_empty() && rel.ends_with(suffix) {
                file_hits.push((rel.clone(), suffix.clone()));
            }
        }
    }

    for (rel, scanned) in scanned_code_files {
        if !is_dedicated_test_or_build_file(rel) {
            let compact_prod: String = scanned
                .sanitized_prod_code
                .chars()
                .filter(|c| !c.is_ascii_whitespace())
                .collect();

            for banned in &cartridge.banned_prod_patterns {
                let compact_ban: String = banned
                    .chars()
                    .filter(|c| !c.is_ascii_whitespace())
                    .collect();
                let hit = if banned.chars().any(|c| c.is_ascii_whitespace()) {
                    scanned.sanitized_prod_code.contains(banned)
                } else {
                    compact_prod.contains(&compact_ban)
                };
                if hit {
                    pattern_hits.push((rel.clone(), banned.clone()));
                }
            }
        }

        for (from_prefix, forbidden_tok) in &cartridge.forbidden_layer_imports {
            if rel.starts_with(from_prefix) && scanned.sanitized_prod_code.contains(forbidden_tok) {
                layer_hits.push((rel.clone(), format!("{from_prefix} -> {forbidden_tok}")));
            }
        }
    }

    for gate_key in &cartridge.human_sensory_gates {
        for ledger in state_ledger_texts {
            if ledger_marks_human_gate_auto_passed(ledger, gate_key)
                && !usurped_gates.contains(gate_key)
            {
                usurped_gates.push(gate_key.clone());
            }
        }
    }

    DisciplineAuditReport {
        profile_id: cartridge.profile_id.clone(),
        forbidden_file_hits: file_hits,
        banned_pattern_hits: pattern_hits,
        layer_import_violations: layer_hits,
        usurped_human_gates: usurped_gates,
    }
}

fn ledger_marks_human_gate_auto_passed(raw: &str, gate_key: &str) -> bool {
    let needle = format!("\"{gate_key}\"");
    let Some(pos) = raw.find(&needle) else {
        return false;
    };
    let window_end = (pos + needle.len() + 140).min(raw.len());
    let window = &raw[pos + needle.len()..window_end];
    let compact: String = window
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    compact.starts_with(":\"PASS\"")
        || compact.contains("\"status\":\"PASS\"")
        || compact.starts_with(":true")
}

pub const MAX_IGNITION_BOOT_CARD_BYTES: usize = 4_096;
pub const DEFAULT_IGNITION_BOOT_CARDS: [&str; 3] = ["AGENTS.md", ".agents/AGENTS.md", "GEMINI.md"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IgnitionBootCardAudit {
    pub max_card_bytes: usize,
    pub checked_cards: Vec<(String, usize)>,
    pub bloated_cards: Vec<(String, usize)>,
    pub missing_craftrig_delegation: Vec<String>,
    pub lighter_model_prod_edit_leaks: Vec<String>,
}

impl IgnitionBootCardAudit {
    pub fn is_clean(&self) -> bool {
        self.bloated_cards.is_empty()
            && self.missing_craftrig_delegation.is_empty()
            && self.lighter_model_prod_edit_leaks.is_empty()
    }

    pub fn total_bytes(&self) -> usize {
        self.checked_cards.iter().map(|(_, b)| *b).sum()
    }

    pub fn short_status_line(&self) -> String {
        if self.is_clean() {
            format!(
                "CLEAN (cards={}, total={} B, each <= {} B, lighter_models=OUTER_RIM_QUARANTINED)",
                self.checked_cards.len(),
                self.total_bytes(),
                self.max_card_bytes
            )
        } else {
            format!(
                "VIOLATION (bloated>{}B={:?}, missing_craftrig={:?}, lighter_model_prod_leaks={:?})",
                self.max_card_bytes,
                self.bloated_cards,
                self.missing_craftrig_delegation,
                self.lighter_model_prod_edit_leaks
            )
        }
    }
}

/// Law 18 mechanical referee: audits root and `.agents/` boot cards so `AGENTS.md` stays a lean
/// `<= 4,096 B` CraftRig ignition pointer rather than a context-rotting prose novel, and verifies
/// lighter models remain quarantined from load-bearing production `.rs` edits.
pub fn audit_ignition_boot_cards(repo_root: &Path, max_card_bytes: usize) -> IgnitionBootCardAudit {
    let limit = max_card_bytes.max(512);
    let mut checked_cards = Vec::new();
    let mut bloated_cards = Vec::new();
    let mut missing_craftrig_delegation = Vec::new();
    let mut lighter_model_prod_edit_leaks = Vec::new();

    for rel in DEFAULT_IGNITION_BOOT_CARDS {
        let full = repo_root.join(rel);
        let Ok(raw) = fs::read_to_string(&full) else {
            continue;
        };
        let byte_len = raw.len();
        checked_cards.push((rel.to_string(), byte_len));
        if byte_len > limit {
            bloated_cards.push((rel.to_string(), byte_len));
        }
        let lower = raw.to_ascii_lowercase();
        if !lower.contains("craft-rig") {
            missing_craftrig_delegation.push(rel.to_string());
        }
        let helium_prod_leak = lower.contains("gemini helium")
            && (lower.contains("persists every `.rs` fix")
                || lower.contains("tier-1 peon eliminator"));
        let neon_prod_leak = lower.contains("gemini neon")
            && (lower.contains("persists every `tier_2_structural` fix")
                || lower.contains("edits tier_2_structural")
                || lower.contains("twin-sync lieutenant"));
        if helium_prod_leak || neon_prod_leak {
            lighter_model_prod_edit_leaks.push(rel.to_string());
        }
    }

    IgnitionBootCardAudit {
        max_card_bytes: limit,
        checked_cards,
        bloated_cards,
        missing_craftrig_delegation,
        lighter_model_prod_edit_leaks,
    }
}

pub fn sweep_superseded_orphan_bloat(repo_root: &Path, paths: &[String]) -> usize {
    let mut swept = 0_usize;
    for rel in paths {
        let clean = rel.trim().trim_start_matches("./");
        if clean.is_empty()
            || clean.contains("..")
            || clean.starts_with('/')
            || clean == ".git"
            || clean.starts_with(".git/")
        {
            continue;
        }
        let full = repo_root.join(clean);
        if full.is_dir() {
            if fs::remove_dir_all(&full).is_ok() {
                swept += 1;
            }
        } else if full.is_file() && fs::remove_file(&full).is_ok() {
            swept += 1;
        }
    }
    swept
}

fn find_delim_end(slice: &str, open_idx: usize, open_b: u8, close_b: u8) -> Option<usize> {
    let bytes = slice.as_bytes();
    if bytes.get(open_idx).copied() != Some(open_b) {
        return None;
    }
    let mut depth = 0_usize;
    let mut in_str = false;
    let mut idx = open_idx;
    while idx < bytes.len() {
        let b = bytes[idx];
        if in_str {
            if b == 92_u8 {
                idx += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == open_b {
            depth += 1;
        } else if b == close_b {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx + 1);
            }
        }
        idx += 1;
    }
    None
}

pub fn harvest_closed_ids_from_baton_queues(
    baton_raw: &str,
    closed_ids: &mut std::collections::BTreeSet<String>,
) -> usize {
    let (_, _, unkeyed) = prune_or_harvest_baton_queues(baton_raw, closed_ids, false);
    unkeyed
}

pub fn prune_closed_cards_from_baton_queues(
    baton_raw: &str,
    closed_ids: &mut std::collections::BTreeSet<String>,
) -> (String, usize) {
    let (updated, pruned, _) = prune_or_harvest_baton_queues(baton_raw, closed_ids, true);
    (updated, pruned)
}

fn prune_or_harvest_baton_queues(
    baton_raw: &str,
    closed_ids: &mut std::collections::BTreeSet<String>,
    mutate: bool,
) -> (String, usize, usize) {
    use crate::config_and_json::extract_json_string;
    let mut updated = if mutate {
        baton_raw.to_string()
    } else {
        String::new()
    };
    let mut pruned_cnt = 0_usize;
    let mut unkeyed = 0_usize;
    for qk in [
        "tier1_peon_queue",
        "tier2_structural_queue",
        "tier3_kingpin_queue",
    ] {
        let src = if mutate { updated.as_str() } else { baton_raw };
        let needle = format!("\"{qk}\"");
        let Some(kpos) = src.find(&needle) else {
            continue;
        };
        let after_k = kpos + needle.len();
        let Some(arr_rel) = src[after_k..].find('[') else {
            continue;
        };
        let arr_start = after_k + arr_rel;
        let Some(arr_end) = find_delim_end(src, arr_start, b'[', b']') else {
            continue;
        };
        let arr_slice = &src[arr_start..arr_end];
        let mut kept: Vec<String> = Vec::new();
        let mut q_pruned = 0_usize;
        let mut cur = 0_usize;
        while let Some(obj_rel) = arr_slice[cur..].find('{') {
            let os = cur + obj_rel;
            let Some(oe) = find_delim_end(arr_slice, os, b'{', b'}') else {
                break;
            };
            let obj = &arr_slice[os..oe];
            let cid = extract_json_string(obj, "id");
            let st = extract_json_string(obj, "status");
            let closed = st
                .as_deref()
                .is_some_and(|s| matches!(s, "fixed" | "closed"))
                || cid.as_ref().is_some_and(|c| closed_ids.contains(c.trim()));
            if closed {
                if let Some(c) = cid.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                    closed_ids.insert(c.to_string());
                } else {
                    unkeyed += 1;
                }
                q_pruned += 1;
            } else if mutate {
                kept.push(obj.trim().to_string());
            }
            cur = oe;
        }
        if mutate && q_pruned > 0 {
            pruned_cnt += q_pruned;
            let rep = if kept.is_empty() {
                "[]".to_string()
            } else {
                format!("[\n    {}\n  ]", kept.join(",\n    "))
            };
            updated.replace_range(arr_start..arr_end, &rep);
        }
    }
    (updated, pruned_cnt, unkeyed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchaeologicalDiscovery {
    pub detected_extensions: BTreeMap<String, usize>,
    pub rust_files_count: usize,
    pub forbid_unsafe_files: usize,
    pub panic_free_prod_rust_files: usize,
    pub inferred_cartridge: DisciplineCartridge,
    pub socratic_calibration_questions: [String; 3],
}

/// Passively scans any existing or reference repository on disk to infer active engineering habits.
pub fn discover_discipline_archaeology(repo_root: &Path) -> ArchaeologicalDiscovery {
    let mut ext_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut rust_files = 0_usize;
    let mut forbid_unsafe = 0_usize;
    let mut panic_free = 0_usize;

    walk_archaeology(
        repo_root,
        repo_root,
        &mut ext_counts,
        &mut rust_files,
        &mut forbid_unsafe,
        &mut panic_free,
    );

    let has_py = ext_counts.contains_key("py") || ext_counts.contains_key("ipynb");
    let strict_forbid_unsafe = rust_files > 0 && (forbid_unsafe * 100 / rust_files) >= 75;
    let strict_panic_free = rust_files > 0 && (panic_free * 100 / rust_files) >= 85;

    let mut forbidden_suffixes = Vec::new();
    if rust_files > 0 && !has_py {
        forbidden_suffixes.push(".py".to_string());
        forbidden_suffixes.push(".ipynb".to_string());
    }

    let mut banned_patterns = Vec::new();
    if strict_panic_free {
        banned_patterns.push(".unwrap(".to_string());
        banned_patterns.push(".expect(".to_string());
    }
    if strict_forbid_unsafe {
        banned_patterns.push("unsafe {".to_string());
    }

    let dominant_lang = ext_counts
        .iter()
        .max_by_key(|(_, c)| *c)
        .map(|(k, _)| k.as_str())
        .unwrap_or("polyglot");

    let inferred = DisciplineCartridge {
        profile_id: format!("inferred-{dominant_lang}-discipline"),
        philosophy_summary: format!(
            "Archaeologically inferred from disk: dominant_ext=.{dominant_lang}, rust_files={rust_files}, forbid_unsafe={forbid_unsafe}/{rust_files}, panic_free_prod={panic_free}/{rust_files}."
        ),
        forbidden_file_suffixes: forbidden_suffixes,
        banned_prod_patterns: banned_patterns,
        forbidden_layer_imports: Vec::new(),
        human_sensory_gates: Vec::new(),
    };

    let questions = [
        format!(
            "Q1 (Red Lines): Disk scan found dominant `.{dominant_lang}` ({rust_files} `.rs` files, {panic_free}/{rust_files} free of production `.unwrap/.expect`). Which languages, dependencies, or patterns must NEVER enter this codebase?"
        ),
        "Q2 (Architectural Plug-In Seam): Which core spine crates/folders must stay UI- and I/O-free, and where must new user-facing features plug in (e.g., 3-pane shell spokes, ECS systems, CLI subcommands)?".to_string(),
        "Q3 (Human Sensory Ground-Truth Gate): What final human verification (`ear_listening`, `visual_frame_review`, `hardware_latency_bench`) must remain strictly human-signed so no AI model ever auto-marks completion?".to_string(),
    ];

    ArchaeologicalDiscovery {
        detected_extensions: ext_counts,
        rust_files_count: rust_files,
        forbid_unsafe_files: forbid_unsafe,
        panic_free_prod_rust_files: panic_free,
        inferred_cartridge: inferred,
        socratic_calibration_questions: questions,
    }
}

fn walk_archaeology(
    root: &Path,
    dir: &Path,
    ext_counts: &mut BTreeMap<String, usize>,
    rust_files: &mut usize,
    forbid_unsafe: &mut usize,
    panic_free: &mut usize,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if matches!(
            name,
            ".git" | "target" | "node_modules" | ".aistudio" | "craft-rig"
        ) {
            continue;
        }
        if path.is_dir() {
            walk_archaeology(
                root,
                &path,
                ext_counts,
                rust_files,
                forbid_unsafe,
                panic_free,
            );
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            *ext_counts.entry(ext.to_string()).or_insert(0) += 1;
            let rel_norm = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if ext == "rs"
                && !is_dedicated_test_or_build_file(&rel_norm)
                && let Ok(raw) = fs::read_to_string(&path)
            {
                *rust_files += 1;
                let scanned = scan_rust_source_balanced(&raw);
                if scanned.has_forbid_unsafe {
                    *forbid_unsafe += 1;
                }
                let compact: String = scanned
                    .sanitized_prod_code
                    .chars()
                    .filter(|c| !c.is_ascii_whitespace())
                    .collect();
                if !compact.contains(".unwrap(") && !compact.contains(".expect(") {
                    *panic_free += 1;
                }
            }
        }
    }
}
