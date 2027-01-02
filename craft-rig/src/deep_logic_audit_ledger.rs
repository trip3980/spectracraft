// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 23: Anti-Rubber-Stamp Two-Tier Truth (`Tier A` Surface Hygiene vs.
//! `Tier B` Single-File `Carbon` Deep Logic Falsification) & Risk-Ranked Four-Vector Proof Ledger.

use crate::autopilot_gearbox::escape_json;
use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::config_and_json::{CraftRigRepoConfig, extract_json_string};
use crate::sha256::sha256_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const DEEP_LOGIC_AUDIT_LEDGER_REL: &str = "craft-rig/state/DEEP_LOGIC_AUDIT_LEDGER.json";
pub const DEFAULT_DEEP_AUDIT_FILES_PER_LEG: usize = 4;
pub const MIN_FALSIFICATION_VECTOR_CHARS: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeepLogicAuditEntry {
    pub rel_path: String,
    pub file_sha256: String,
    pub symmetry_inventory: String,
    pub boundary_and_tail_drain: String,
    pub numeric_and_rate_bounds: String,
    pub proof_test_or_tickets: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedProductionTarget {
    pub rel_path: String,
    pub file_sha256: String,
    pub line_count: usize,
    pub byte_count: usize,
    pub risk_score: u32,
    pub mut_self_count: usize,
    pub clamp_or_cast_count: usize,
    pub match_arm_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeepAuditCoverageReport {
    pub total_production_files: usize,
    pub verified_production_files: usize,
    pub stale_sha_production_files: usize,
    pub pending_production_files: usize,
    pub next_leg_targets: Vec<RankedProductionTarget>,
}

/// Filters out dedicated test suites and example harnesses so `Tier B` Deep Logic Falsification
/// focuses strictly on load-bearing production `.rs` modules.
pub fn is_production_audit_module(rel_path: &str) -> bool {
    let norm = rel_path.replace('\\', "/");
    !(norm.contains("/tests/")
        || norm.contains("/examples/")
        || norm == "tests.rs"
        || norm.ends_with("/tests.rs")
        || norm.ends_with("_tests.rs")
        || norm.ends_with("_test.rs")
        || norm.contains("_tests_")
        || norm.contains("/tests_"))
}

/// Computes a deterministic, 100% project-agnostic stateful bug-risk score so `Carbon` audits
/// real-time I/O, lookahead buffers, sync clocks, and worker-outcome state machines before static banks.
pub fn score_production_module_bug_risk(rel_path: &str, src: &str) -> RankedProductionTarget {
    let lines = src.lines().count();
    let bytes = src.len();
    let sha = sha256_hex(src.as_bytes());
    let mut_self = src.matches("&mut self").count() + src.matches("mut self").count();
    let clamps = src.matches(".clamp(").count()
        + src.matches("saturating_").count()
        + src.matches(" as i32").count()
        + src.matches(" as i16").count()
        + src.matches(" as u64").count();
    let arms = src.matches(" => ").count();

    let lower_path = rel_path.to_ascii_lowercase();
    let lower_src = src.to_ascii_lowercase();
    let mut domain_bonus = 0_u32;
    for kw in [
        "session",
        "wav",
        "declip",
        "hermite",
        "sync",
        "ltc",
        "outcomes",
        "io_and",
        "bridge",
        "transport",
        "healer",
        "splicer",
        "decoder",
        "recorder",
        "epoch",
        "clickwrap",
    ] {
        if lower_path.contains(kw) {
            domain_bonus = domain_bonus.saturating_add(110);
        } else if lower_src.contains(kw) {
            domain_bonus = domain_bonus.saturating_add(35);
        }
    }

    let mut score = 20_u32
        .saturating_add((mut_self.min(25) as u32) * 16)
        .saturating_add((clamps.min(35) as u32) * 6)
        .saturating_add((arms.min(50) as u32) * 4)
        .saturating_add((lines.min(1400) as u32) / 12)
        .saturating_add(domain_bonus.min(550));

    if lower_path.contains("catalog_banks/")
        || lower_path.ends_with("/theme.rs")
        || (lines < 50 && mut_self == 0)
    {
        score /= 4;
    }

    RankedProductionTarget {
        rel_path: rel_path.to_string(),
        file_sha256: sha,
        line_count: lines,
        byte_count: bytes,
        risk_score: score,
        mut_self_count: mut_self,
        clamp_or_cast_count: clamps,
        match_arm_count: arms,
    }
}

pub fn load_deep_logic_audit_entries(repo_root: &Path) -> BTreeMap<String, DeepLogicAuditEntry> {
    let mut out = BTreeMap::new();
    let Ok(raw) = fs::read_to_string(repo_root.join(DEEP_LOGIC_AUDIT_LEDGER_REL)) else {
        return out;
    };
    let Some(arr_pos) = raw.find("\"entries\"") else {
        return out;
    };
    let rest = &raw[arr_pos..];
    let mut cursor = 0_usize;
    while let Some(open_rel) = rest[cursor..].find('{') {
        let obj_start = cursor + open_rel;
        let Some(close_rel) = rest[obj_start..].find('}') else {
            break;
        };
        let obj = &rest[obj_start..=obj_start + close_rel];
        if let (Some(rel), Some(sha)) = (
            extract_json_string(obj, "rel_path"),
            extract_json_string(obj, "file_sha256"),
        ) {
            out.insert(
                rel.clone(),
                DeepLogicAuditEntry {
                    rel_path: rel,
                    file_sha256: sha,
                    symmetry_inventory: extract_json_string(obj, "symmetry_inventory")
                        .unwrap_or_default(),
                    boundary_and_tail_drain: extract_json_string(obj, "boundary_and_tail_drain")
                        .unwrap_or_default(),
                    numeric_and_rate_bounds: extract_json_string(obj, "numeric_and_rate_bounds")
                        .unwrap_or_default(),
                    proof_test_or_tickets: extract_json_string(obj, "proof_test_or_tickets")
                        .unwrap_or_default(),
                },
            );
        }
        cursor = obj_start + close_rel + 1;
    }
    out
}

pub fn save_deep_logic_audit_entries(
    repo_root: &Path,
    total_production_files: usize,
    entries: &BTreeMap<String, DeepLogicAuditEntry>,
) -> Result<(), String> {
    let path = repo_root.join(DEEP_LOGIC_AUDIT_LEDGER_REL);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let rows: Vec<String> = entries
        .values()
        .map(|e| {
            format!(
                "    {{\n      \"rel_path\": \"{}\",\n      \"file_sha256\": \"{}\",\n      \"symmetry_inventory\": \"{}\",\n      \"boundary_and_tail_drain\": \"{}\",\n      \"numeric_and_rate_bounds\": \"{}\",\n      \"proof_test_or_tickets\": \"{}\"\n    }}",
                escape_json(&e.rel_path),
                escape_json(&e.file_sha256),
                escape_json(&e.symmetry_inventory),
                escape_json(&e.boundary_and_tail_drain),
                escape_json(&e.numeric_and_rate_bounds),
                escape_json(&e.proof_test_or_tickets),
            )
        })
        .collect();
    let arr_body = if rows.is_empty() {
        String::new()
    } else {
        format!("{}\n", rows.join(",\n"))
    };
    let json = format!(
        "{{\n  \"schema_version\": \"craftrig.deep_logic_audit.v1\",\n  \"total_production_modules\": {total_production_files},\n  \"verified_production_modules\": {},\n  \"entries\": [\n{arr_body}  ]\n}}\n",
        entries.len()
    );
    fs::write(&path, json.as_bytes()).map_err(|e| e.to_string())
}

pub fn ensure_seeded_deep_logic_audit_ledger(
    repo_root: &Path,
    raw_files: &BTreeMap<String, String>,
) -> Result<DeepAuditCoverageReport, String> {
    let entries = load_deep_logic_audit_entries(repo_root);
    let cov = evaluate_deep_audit_coverage_from_entries(
        raw_files,
        &entries,
        DEFAULT_DEEP_AUDIT_FILES_PER_LEG,
    );
    if !repo_root.join(DEEP_LOGIC_AUDIT_LEDGER_REL).is_file() {
        save_deep_logic_audit_entries(repo_root, cov.total_production_files, &entries)?;
    }
    Ok(cov)
}

pub fn evaluate_deep_audit_coverage(
    repo_root: &Path,
    raw_files: &BTreeMap<String, String>,
    leg_size: usize,
) -> DeepAuditCoverageReport {
    let entries = load_deep_logic_audit_entries(repo_root);
    evaluate_deep_audit_coverage_from_entries(raw_files, &entries, leg_size)
}

pub fn evaluate_deep_audit_coverage_for_repo(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> DeepAuditCoverageReport {
    let (raw_only, _, _) = collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    evaluate_deep_audit_coverage(repo_root, &raw_only, DEFAULT_DEEP_AUDIT_FILES_PER_LEG)
}

fn evaluate_deep_audit_coverage_from_entries(
    raw_files: &BTreeMap<String, String>,
    entries: &BTreeMap<String, DeepLogicAuditEntry>,
    leg_size: usize,
) -> DeepAuditCoverageReport {
    let mut total_prod = 0_usize;
    let mut verified = 0_usize;
    let mut stale = 0_usize;
    let mut pending_ranked = Vec::new();

    for (rel, src) in raw_files {
        if !is_production_audit_module(rel) {
            continue;
        }
        total_prod += 1;
        let ranked = score_production_module_bug_risk(rel, src);
        match entries.get(rel) {
            Some(e) if e.file_sha256 == ranked.file_sha256 => {
                verified += 1;
            }
            Some(_) => {
                stale += 1;
                pending_ranked.push(ranked);
            }
            None => {
                pending_ranked.push(ranked);
            }
        }
    }

    pending_ranked.sort_by(|a, b| {
        b.risk_score
            .cmp(&a.risk_score)
            .then_with(|| b.line_count.cmp(&a.line_count))
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });
    let pending_count = pending_ranked.len();
    let cap = leg_size.clamp(1, 8);
    pending_ranked.truncate(cap);

    DeepAuditCoverageReport {
        total_production_files: total_prod,
        verified_production_files: verified,
        stale_sha_production_files: stale,
        pending_production_files: pending_count,
        next_leg_targets: pending_ranked,
    }
}

fn contains_rubber_stamp_boilerplate(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "verified 400-line",
        "surface-hygiene room",
        "looks good",
        "no issues found",
        "no bugs found",
        "lgtm",
        "checked room",
        "all good",
    ]
    .iter()
    .any(|bad| lower.contains(bad))
}

fn proof_anchor_exists_on_disk(
    raw_files: &BTreeMap<String, String>,
    baton_raw: &str,
    proof: &str,
) -> bool {
    for token in proof
        .split(|c: char| c.is_ascii_whitespace() || matches!(c, ',' | ';' | '`' | '(' | ')'))
        .map(str::trim)
        .filter(|t| t.len() >= 4)
    {
        let fn_pat = format!("fn {token}");
        let mod_tail = token.rsplit("::").next().unwrap_or(token);
        let tail_pat = format!("fn {mod_tail}");
        if raw_files
            .values()
            .any(|src| src.contains(&fn_pat) || (mod_tail.len() >= 4 && src.contains(&tail_pat)))
        {
            return true;
        }
        let quoted_ticket = format!("\"{token}\"");
        if baton_raw.contains(&quoted_ticket) {
            return true;
        }
    }
    false
}

/// Mechanically validates all Four Falsification Vectors + on-disk `#[test]` or `FLEET_BATON.json`
/// ticket anchor before recording a production module at live `sha256`.
pub fn validate_and_record_deep_logic_audit(
    repo_root: &Path,
    raw_files: &BTreeMap<String, String>,
    rel_path: &str,
    symmetry_inventory: &str,
    boundary_and_tail_drain: &str,
    numeric_and_rate_bounds: &str,
    proof_test_or_tickets: &str,
) -> Result<DeepAuditCoverageReport, String> {
    let clean_rel = rel_path.trim().trim_start_matches("./").replace('\\', "/");
    if !is_production_audit_module(&clean_rel) {
        return Err(format!(
            "`{clean_rel}` is a test/example file; Tier-B deep logic audits target production modules only"
        ));
    }
    let Some(src) = raw_files.get(&clean_rel) else {
        return Err(format!(
            "production module `{clean_rel}` not found in scan_roots"
        ));
    };

    for (label, val) in [
        ("symmetry", symmetry_inventory),
        ("tail-drain", boundary_and_tail_drain),
        ("bounds", numeric_and_rate_bounds),
    ] {
        let t = val.trim();
        if t.len() < MIN_FALSIFICATION_VECTOR_CHARS {
            return Err(format!(
                "Law-23 rejection: `--{label}` falsification note must be >= {MIN_FALSIFICATION_VECTOR_CHARS} chars naming concrete symbols/lines"
            ));
        }
        if contains_rubber_stamp_boilerplate(t) {
            return Err(format!(
                "Law-23 anti-rubber-stamp rejection: `--{label}` contains generic boilerplate phrasing"
            ));
        }
    }
    if symmetry_inventory.trim() == boundary_and_tail_drain.trim()
        || boundary_and_tail_drain.trim() == numeric_and_rate_bounds.trim()
        || symmetry_inventory.trim() == numeric_and_rate_bounds.trim()
    {
        return Err(
            "Law-23 rejection: `--symmetry`, `--tail-drain`, and `--bounds` must analyze distinct failure vectors"
                .to_string(),
        );
    }

    crate::causal_bundle_and_repair_guards::audit_git_head_comment_shaving_for_file(
        repo_root, &clean_rel, src,
    )?;
    let baton_raw = fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")).unwrap_or_default();
    if !proof_anchor_exists_on_disk(raw_files, &baton_raw, proof_test_or_tickets.trim()) {
        return Err(format!(
            "Law-23 proof rejection: `{}` does not match any live `fn <test_name>` in workspace `.rs` files or ticket ID in `docs/FLEET_BATON.json`",
            proof_test_or_tickets.trim()
        ));
    }

    let mut entries = load_deep_logic_audit_entries(repo_root);
    let live_sha = sha256_hex(src.as_bytes());
    entries.insert(
        clean_rel.clone(),
        DeepLogicAuditEntry {
            rel_path: clean_rel,
            file_sha256: live_sha,
            symmetry_inventory: symmetry_inventory.trim().to_string(),
            boundary_and_tail_drain: boundary_and_tail_drain.trim().to_string(),
            numeric_and_rate_bounds: numeric_and_rate_bounds.trim().to_string(),
            proof_test_or_tickets: proof_test_or_tickets.trim().to_string(),
        },
    );
    let total_prod = raw_files
        .keys()
        .filter(|p| is_production_audit_module(p))
        .count();
    let valid_only: BTreeMap<String, DeepLogicAuditEntry> = entries
        .into_iter()
        .filter(|(k, v)| {
            raw_files
                .get(k)
                .is_some_and(|s| sha256_hex(s.as_bytes()) == v.file_sha256)
        })
        .collect();
    save_deep_logic_audit_entries(repo_root, total_prod, &valid_only)?;
    Ok(evaluate_deep_audit_coverage_from_entries(
        raw_files,
        &valid_only,
        DEFAULT_DEEP_AUDIT_FILES_PER_LEG,
    ))
}

pub fn execute_deep_audit_cli_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Result<String, String> {
    let (raw_only, _, _) = collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    let find_arg = |flag: &str| -> Option<&str> {
        args.windows(2)
            .find(|w| w[0] == flag)
            .map(|w| w[1].as_str())
    };
    match cmd {
        "record-deep-audit" => {
            let file =
                find_arg("--file").ok_or_else(|| "missing `--file <rel_path>`".to_string())?;
            let sym = find_arg("--symmetry")
                .ok_or_else(|| "missing `--symmetry '<sibling/enum guard check>'`".to_string())?;
            let tail = find_arg("--tail-drain").ok_or_else(|| {
                "missing `--tail-drain '<startup/rollover/finalize check>'`".to_string()
            })?;
            let bnd = find_arg("--bounds").ok_or_else(|| {
                "missing `--bounds '<scaling/headroom/rate ceiling check>'`".to_string()
            })?;
            let prf = find_arg("--proof")
                .or_else(|| find_arg("--proof-test"))
                .ok_or_else(|| "missing `--proof <test_fn_or_ticket_id>`".to_string())?;
            let cov = validate_and_record_deep_logic_audit(
                repo_root, &raw_only, file, sym, tail, bnd, prf,
            )?;
            let note = format!(
                "Law-23 Deep Logic Falsification recorded on `{file}` ({}/{} production modules verified at live SHA).",
                cov.verified_production_files, cov.total_production_files
            );
            let _ =
                crate::phase_continuity_and_leg_governor::seed_or_refresh_continuity_baton_for_repo(
                    repo_root,
                    cfg,
                    Some(&note),
                );
            let next_hint = cov.next_leg_targets.first().map_or_else(
                || "ALL_PRODUCTION_MODULES_VERIFIED".to_string(),
                |t| t.rel_path.clone(),
            );
            Ok(format!(
                "CRAFT-RIG v1.6 LAW-23 DEEP LOGIC AUDIT RECORDED: `{file}` -> {}/{} production modules falsified (pending={} | next=`{next_hint}`)\n",
                cov.verified_production_files,
                cov.total_production_files,
                cov.pending_production_files
            ))
        }
        _ => {
            let leg_sz = find_arg("--leg-size")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(DEFAULT_DEEP_AUDIT_FILES_PER_LEG);
            let cov = evaluate_deep_audit_coverage(repo_root, &raw_only, leg_sz);
            let mut out = format!(
                "========================================================================\nCRAFT-RIG v1.6 LAW-23 TWO-TIER TRUTH & CARBON SINGLE-FILE DEEP LOGIC QUEUE\n========================================================================\nTIER B DEEP LOGIC: {}/{} production `.rs` modules falsified at live SHA (pending={} | stale_after_edit={})\nLEG PACE BUDGET  : Audit 1 single file thoroughly per step ({} files per Breathing-Room Leg, Carbon only)\n------------------------------------------------------------------------\n",
                cov.verified_production_files,
                cov.total_production_files,
                cov.pending_production_files,
                cov.stale_sha_production_files,
                leg_sz.clamp(1, 8)
            );
            if let Some(primary) = cov.next_leg_targets.first() {
                let bundle = crate::causal_bundle_and_repair_guards::build_causal_thread_bundle(
                    &primary.rel_path,
                    &raw_only,
                    &cfg.twin_mirror_pairs,
                    crate::causal_bundle_and_repair_guards::MAX_CAUSAL_BUNDLE_FILES,
                );
                let primary_src = raw_only
                    .get(&primary.rel_path)
                    .map(String::as_str)
                    .unwrap_or("");
                let lm = crate::causal_bundle_and_repair_guards::measure_code_and_comment_lines(
                    &primary.rel_path,
                    primary_src,
                );
                out.push_str(&format!(
                    "PRIMARY SINGLE-FILE TARGET : `{}` ({}L total, {}L exec code, {}L comments, {} B, risk_score={}, sha={})\n  Hotspots : `&mut self`={} | `.clamp/cast/sat`={} | `match =>`={}\n  Law-24 Causal Bundle : 1 primary + {} peer(s) (`<= 4` files; {} cross-crate signature-twin pairs in repo, {} undeclared)\n",
                    primary.rel_path,
                    primary.line_count,
                    lm.prod_executable_code_lines,
                    lm.prod_comment_lines,
                    primary.byte_count,
                    primary.risk_score,
                    &primary.file_sha256[..12],
                    primary.mut_self_count,
                    primary.clamp_or_cast_count,
                    primary.match_arm_count,
                    bundle.peers.len(),
                    bundle.total_workspace_signature_twin_pairs,
                    bundle.undeclared_workspace_signature_twin_pairs
                ));
                for peer in &bundle.peers {
                    let preview: Vec<&str> = peer
                        .shared_or_called_symbols
                        .iter()
                        .take(5)
                        .map(String::as_str)
                        .collect();
                    out.push_str(&format!(
                        "    + [{}] `{}` (shared/called={}: {})\n",
                        peer.role_label,
                        peer.rel_path,
                        peer.shared_or_called_symbols.len(),
                        preview.join(", ")
                    ));
                }
                out.push_str(&format!(
                    "  Law-24 Pacing & Guards: Audit & repair ONLY this 1 Causal-Thread Bundle (`~16..22m`), sync any attached twin in lockstep, keep `/var/tmp` `cargo/git/db` intact, NEVER shave comments (exec-code ceiling `1,200L` + `+120L` repair cushion = `1,320L`), follow `{}`, and exit cleanly BEFORE `~25m` context compaction!\n  Vector 1 (Symmetry)   : Enumerate ALL sibling entry points / enum arms for identical clickwrap, auth & epoch guards.\n  Vector 2 (Tail/Drain) : Trace lookahead delay startup, multi-segment rollover carry, and finalize/Drop tail draining.\n  Vector 3 (Bounds)     : Check encode/decode scaling symmetry, peak headroom preservation, and hardware/panel ceilings.\n  Vector 4 (Proof)      : Write/run a concrete boundary `#[test]` (or file `FLEET_BATON.json` card) and stamp:\n    `craft-rig record-deep-audit --file {} --symmetry '<checked_siblings>' --tail-drain '<checked_buffers>' --bounds '<checked_math>' --proof <test_fn_or_ticket_id>`\n",
                    crate::causal_bundle_and_repair_guards::PURE_NATIVE_NO_BROWSER_TOKEN,
                    primary.rel_path
                ));
                if cov.next_leg_targets.len() > 1 {
                    out.push_str("UPCOMING IN THIS BREATHING-ROOM LEG:\n");
                    for (idx, t) in cov.next_leg_targets.iter().enumerate().skip(1) {
                        out.push_str(&format!(
                            "  [Leg File {}/{}] `{}` ({}L, risk_score={})\n",
                            idx + 1,
                            cov.next_leg_targets.len(),
                            t.rel_path,
                            t.line_count,
                            t.risk_score
                        ));
                    }
                }
            } else {
                out.push_str("ALL PRODUCTION MODULES FALSIFIED AT LIVE SHA -> `[Slot 0]` green halt unlocked!\n");
            }
            out.push_str(
                "========================================================================\n",
            );
            Ok(out)
        }
    }
}
