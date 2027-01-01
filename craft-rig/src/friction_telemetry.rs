// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.4.0` Stage-1 Friction Primitives, Two-Tier 64-Bit `FNV-1a` Fingerprinter, Dormant
//! Known-Pattern Registry, and Atomic Sharded Receipt Ring Buffer (`<= 24 KiB`).

use crate::autopilot_gearbox::escape_json;
use crate::code_token_lock::executable_code_sha256;
use crate::config_and_json::{extract_json_bool, extract_json_string, extract_json_usize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use crate::friction_observer_and_drag::{
    FrictionClusterSummary, TicketAttemptVerdict, begin_in_flight_gate_marker,
    check_passive_wrapper_stall_between_calls, clear_in_flight_gate_marker,
    cluster_receipts_by_engineering_drag, compute_total_engineering_drag_secs,
    evaluate_and_persist_ticket_progress, reap_orphaned_in_flight_marker,
    resolve_active_ticket_and_unlock_tuple,
};

pub const CRAFT_RIG_VERSION_TAG: &str = "1.5.0";
pub const TELEMETRY_DIR_REL: &str = "craft-rig/.runtime-telemetry";
pub const RECEIPTS_SUBDIR: &str = "receipts";
pub const IN_FLIGHT_MARKER_FILE: &str = "in_flight_gate.json";
pub const TICKET_OBSERVER_FILE: &str = "ticket_observer.json";
pub const KNOWN_FINGERPRINTS_FILE: &str = "known_fingerprints.json";
pub const RIG_REFINEMENT_REPORT_REL: &str = "craft-rig/RIG_REFINEMENT_REPORT.md";

pub const VIEWER_TRUNCATION_CLIFF_BYTES: usize = 46_080;
pub const SAFE_GREEN_FILE_CEILING_BYTES: usize = 32_000;
pub const MAX_RECEIPT_RING_FILES: usize = 128;
pub const WRAPPER_STALL_GAP_THRESHOLD_SECS: u64 = 180;

const FNV1A_64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a_64(bytes))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteCliffZone {
    GreenSafe,
    YellowNearCliff,
    RedTruncationCliff,
}

impl ByteCliffZone {
    pub const fn from_bytes(total_bytes: usize) -> Self {
        if total_bytes > VIEWER_TRUNCATION_CLIFF_BYTES {
            Self::RedTruncationCliff
        } else if total_bytes > SAFE_GREEN_FILE_CEILING_BYTES {
            Self::YellowNearCliff
        } else {
            Self::GreenSafe
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GreenSafe => "GREEN_SAFE_LE_32KB",
            Self::YellowNearCliff => "YELLOW_HAZARD_32KB_TO_46080B",
            Self::RedTruncationCliff => "RED_TRUNCATION_GT_46080B",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileGeometryProfile {
    pub rel_path: String,
    pub total_bytes: usize,
    pub total_lines: usize,
    pub cliff_zone: ByteCliffZone,
    pub import_fan_out: usize,
    pub compiled_token_sha256: String,
}

pub fn inspect_rs_file_geometry(rel_path: &str, raw_src: &str) -> FileGeometryProfile {
    let total_bytes = raw_src.len();
    let total_lines = raw_src.lines().count();
    let import_fan_out = raw_src
        .lines()
        .filter(|line| {
            let t = line.trim_start();
            t.starts_with("use ") || t.starts_with("pub use ")
        })
        .count();
    FileGeometryProfile {
        rel_path: rel_path.to_string(),
        total_bytes,
        total_lines,
        cliff_zone: ByteCliffZone::from_bytes(total_bytes),
        import_fan_out,
        compiled_token_sha256: executable_code_sha256(raw_src),
    }
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn read_host_boot_id() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown-boot-id".to_string())
}

pub(crate) fn write_atomic_file(dest: &Path, content: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("tmp_atomic");
    let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(content).map_err(|e| e.to_string())?;
    let _ = f.sync_all();
    drop(f);
    fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

/// Redirects `/tmp/...` `CARGO_TARGET_DIR` overrides onto disk-backed `/var/tmp/...` inside
/// `< 6 GiB` RAM containers so RAM-backed `/tmp` `tmpfs` never exhausts container memory.
pub fn resolve_safe_disk_backed_target_dir(
    explicit_cargo_target_dir: Option<&str>,
    total_container_ram_mib: f64,
    var_tmp_root: &Path,
) -> (PathBuf, bool) {
    if let Some(raw) = explicit_cargo_target_dir {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let under_ram_tmp = trimmed == "/tmp" || trimmed.starts_with("/tmp/");
            if under_ram_tmp && total_container_ram_mib < 6144.0 && var_tmp_root.is_dir() {
                let suffix = trimmed
                    .strip_prefix("/tmp/")
                    .filter(|s| !s.is_empty())
                    .unwrap_or("craftrig-gate-target");
                return (var_tmp_root.join(suffix), true);
            }
            return (PathBuf::from(trimmed), false);
        }
    }
    if var_tmp_root.is_dir() {
        (var_tmp_root.join("craftrig-gate-target"), false)
    } else {
        (std::env::temp_dir().join("craftrig-gate-target"), false)
    }
}

/// Filters the ~70% benign non-zero exit codes in coding sessions (`exit 75` time-slice yield,
/// `rg`/`grep` exit `1` no-match probes, `git diff --quiet` exit `1`, Law-9 negative proofs).
pub fn is_benign_command_outcome(
    program: &str,
    cmd_args: &[String],
    exit_code: Option<i32>,
    gate_label: &str,
) -> bool {
    if exit_code == Some(0) || exit_code == Some(75) {
        return true;
    }
    let label_lower = gate_label.to_ascii_lowercase();
    if label_lower.contains("law-9") || label_lower.contains("negative-mutation") {
        return true;
    }
    let prog_base = Path::new(program)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(program);
    if exit_code == Some(1) && matches!(prog_base, "rg" | "grep" | "egrep" | "fgrep") {
        return true;
    }
    exit_code == Some(1)
        && prog_base == "git"
        && cmd_args.iter().any(|a| a == "diff")
        && cmd_args
            .iter()
            .any(|a| a == "--quiet" || a == "--exit-code")
}

fn is_rust_primitive_type(tok: &str) -> bool {
    matches!(
        tok,
        "u8" | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "f32"
            | "f64"
            | "bool"
            | "char"
            | "str"
            | "()"
            | "!"
    )
}

fn is_rust_type_or_path_span(inner: &str, prev_word: &str) -> bool {
    if matches!(
        prev_word,
        "expected" | "found" | "trait" | "type" | "struct" | "enum" | "impl"
    ) {
        return true;
    }
    let stripped = inner
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim();
    if is_rust_primitive_type(stripped)
        || stripped.contains("::")
        || stripped.contains('<')
        || stripped.contains('[')
        || stripped.starts_with('(')
    {
        return true;
    }
    stripped
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_uppercase())
}

pub fn normalize_diagnostic_two_tier(raw: &str) -> (String, String) {
    let mut strict_tokens = Vec::new();
    let mut coarse_tokens = Vec::new();
    let mut prev_word = "";
    for raw_tok in raw.split_whitespace() {
        let trimmed = raw_tok.trim_matches(|c: char| matches!(c, ',' | ';'));
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("/tmp/") || trimmed.starts_with("/var/tmp/") {
            strict_tokens.push("<SCRATCH_PATH>".to_string());
            coarse_tokens.push("<SCRATCH_PATH>".to_string());
            prev_word = "<SCRATCH_PATH>";
            continue;
        }
        if let Some(rs_idx) = trimmed.find(".rs:") {
            let clean_path = trimmed[..rs_idx + 3].trim_start_matches("./");
            strict_tokens.push(format!("{clean_path}:<L>:<C>"));
            coarse_tokens.push("<RS_FILE>:<L>:<C>".to_string());
            prev_word = "<RS_FILE>";
            continue;
        }
        if trimmed.starts_with("error[E")
            || trimmed.starts_with("clippy::")
            || matches!(trimmed, "ENOSPC" | "SIGKILL" | "137" | "OOM")
        {
            strict_tokens.push(trimmed.to_string());
            coarse_tokens.push(trimmed.to_string());
            prev_word = trimmed;
            continue;
        }
        if trimmed.chars().all(|c| c.is_ascii_digit())
            || (trimmed.len() >= 8 && trimmed.chars().all(|c| c.is_ascii_hexdigit()))
        {
            strict_tokens.push("<N>".to_string());
            coarse_tokens.push("<N>".to_string());
            prev_word = "<N>";
            continue;
        }
        if trimmed.starts_with('`') && trimmed.ends_with('`') && trimmed.len() > 2 {
            let inner = &trimmed[1..trimmed.len() - 1];
            if is_rust_type_or_path_span(inner, prev_word) {
                strict_tokens.push(trimmed.to_string());
                coarse_tokens.push("`<TYPE>`".to_string());
            } else {
                strict_tokens.push("`<LOCAL>`".to_string());
                coarse_tokens.push("`<LOCAL>`".to_string());
            }
            prev_word = trimmed;
            continue;
        }
        strict_tokens.push(trimmed.to_string());
        coarse_tokens.push(trimmed.to_string());
        prev_word = trimmed;
    }
    (strict_tokens.join(" "), coarse_tokens.join(" "))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RustcDiagnosticSummary {
    pub error_count: usize,
    pub primary_line: String,
    pub strict_template: String,
    pub coarse_template: String,
    pub fp_strict_hex: String,
    pub fp_coarse_hex: String,
}

pub fn extract_rustc_diagnostic_summary(
    captured_output: &str,
    fallback_label: &str,
) -> RustcDiagnosticSummary {
    let mut error_lines = Vec::new();
    for line in captured_output.lines() {
        let t = line.trim();
        let relevant = t.starts_with("error[E")
            || t.starts_with("error:")
            || t.contains("clippy::")
            || t.contains("ENOSPC")
            || t.contains("Killed");
        if relevant
            && !t.starts_with("error: could not compile")
            && !t.starts_with("error: aborting due to")
        {
            error_lines.push(t.to_string());
        }
    }
    let error_count = error_lines.len().max(1);
    let primary_line = error_lines
        .first()
        .cloned()
        .unwrap_or_else(|| fallback_label.to_string());
    let (strict_template, coarse_template) = normalize_diagnostic_two_tier(&primary_line);
    let fp_strict_hex = fnv1a_64_hex(strict_template.as_bytes());
    let fp_coarse_hex = fnv1a_64_hex(coarse_template.as_bytes());
    RustcDiagnosticSummary {
        error_count,
        primary_line,
        strict_template,
        coarse_template,
        fp_strict_hex,
        fp_coarse_hex,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownPatternEntry {
    pub pattern_id: String,
    pub fp_coarse_or_strict_hex: String,
    pub canonical_substring: String,
    pub resolved_in_version: Option<String>,
    pub stage2_defense_class: String,
    pub jit_remedy_hint: String,
}

pub fn builtin_dormant_known_patterns() -> Vec<KnownPatternEntry> {
    [
        (
            "KP_01_TMPFS_RAM_EXHAUSTION",
            "CONTAINER_OOM_OR_RESET",
            Some("1.4.0"),
            "SCRATCH_DISK_TMPFS_GUARD",
            "Keep CARGO_TARGET_DIR on disk-backed /var/tmp/craftrig-gate-target (never /tmp tmpfs) and run CARGO_BUILD_JOBS=1.",
        ),
        (
            "KP_02_VIEWER_46KB_BYTE_CLIFF",
            "VIEWER_BYTE_CLIFF_SUSPECT",
            None,
            "TIER1_ATOMIC_LEAF_PEEL",
            "Target .rs file exceeds 32..46 KiB viewer window; read bounded 200-line slices (StartLine..EndLine) and schedule a Tier-1 bottom #[cfg(test)] or stateless leaf peel.",
        ),
        (
            "KP_03_WRAPPER_SEARCH_ANCHOR_STALL",
            "WRAPPER_ANCHOR_OR_READ_STALL",
            None,
            "BOUNDED_LINE_WINDOW_READ",
            "Re-read exact target line window before editing so search-and-replace anchors match current disk state verbatim.",
        ),
        (
            "KP_04_SUBMODULE_PATH_ATTR_DRIFT",
            "error[E0583]: file not found for module",
            Some("1.3.1"),
            "BOTTOM_OF_FILE_CLIFF_GUARD",
            "Verify #[path = \"...\"] attributes near file bottom match exact renamed submodule filenames on disk.",
        ),
    ]
    .into_iter()
    .map(|(id, canonical, resolved, defense, hint)| {
        let (_, coarse) = normalize_diagnostic_two_tier(canonical);
        KnownPatternEntry {
            pattern_id: id.to_string(),
            fp_coarse_or_strict_hex: fnv1a_64_hex(coarse.as_bytes()),
            canonical_substring: canonical.to_string(),
            resolved_in_version: resolved.map(str::to_string),
            stage2_defense_class: defense.to_string(),
            jit_remedy_hint: hint.to_string(),
        }
    })
    .collect()
}

pub fn lookup_dormant_known_pattern(
    repo_root: &Path,
    fp_strict_hex: &str,
    fp_coarse_hex: &str,
    raw_or_kind: &str,
) -> Option<(KnownPatternEntry, bool)> {
    let mut table = builtin_dormant_known_patterns();
    let custom_path = repo_root
        .join(TELEMETRY_DIR_REL)
        .join(KNOWN_FINGERPRINTS_FILE);
    if let Ok(raw) = fs::read_to_string(&custom_path) {
        for line in raw.lines() {
            let t = line.trim();
            if t.starts_with('{')
                && let (Some(pid), Some(fp), Some(sub), Some(hint)) = (
                    extract_json_string(t, "pattern_id"),
                    extract_json_string(t, "fp_hex"),
                    extract_json_string(t, "canonical_substring"),
                    extract_json_string(t, "jit_remedy_hint"),
                )
            {
                table.push(KnownPatternEntry {
                    pattern_id: pid,
                    fp_coarse_or_strict_hex: fp,
                    canonical_substring: sub,
                    resolved_in_version: extract_json_string(t, "resolved_in_version")
                        .filter(|s| !s.is_empty()),
                    stage2_defense_class: extract_json_string(t, "stage2_defense_class")
                        .unwrap_or_else(|| "DORMANT_FINGERPRINT_GUARD".to_string()),
                    jit_remedy_hint: hint,
                });
            }
        }
    }
    for entry in table {
        let hash_hit = entry.fp_coarse_or_strict_hex == fp_strict_hex
            || entry.fp_coarse_or_strict_hex == fp_coarse_hex;
        if hash_hit || raw_or_kind.contains(&entry.canonical_substring) {
            let is_regression = entry.resolved_in_version.is_some();
            return Some((entry, is_regression));
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrictionReceipt {
    pub seq: usize,
    pub epoch_secs: u64,
    pub kind: String,
    pub ticket_id: String,
    pub cassette_bite_id: String,
    pub target_file: String,
    pub target_bytes: usize,
    pub target_lines: usize,
    pub byte_cliff_zone: String,
    pub import_fan_out: usize,
    pub command_summary: String,
    pub exit_code: i32,
    pub wasted_wall_secs: u64,
    pub mem_avail_mib: usize,
    pub shmem_tmp_mib: usize,
    pub container_reset: bool,
    pub non_progress_strikes: usize,
    pub stage2_breaker_advisory: String,
    pub unlock_tuple: String,
    pub fp_strict_hex: String,
    pub fp_coarse_hex: String,
    pub strict_template: String,
    pub coarse_template: String,
    pub primary_diagnostic: String,
    pub matched_pattern_id: String,
    pub known_pattern_regression: bool,
    pub recommended_defense: String,
}

pub fn write_atomic_friction_receipt(
    repo_root: &Path,
    mut rec: FrictionReceipt,
) -> Result<PathBuf, String> {
    let dir = repo_root.join(TELEMETRY_DIR_REL).join(RECEIPTS_SUBDIR);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut existing: Vec<PathBuf> = fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    existing.sort();
    let ephemeral_max_seq = existing
        .last()
        .and_then(|p| p.file_stem().and_then(|s| s.to_str()))
        .and_then(|stem| stem.split('-').next())
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(0);
    let durable_max_seq = crate::friction_history_ring::max_durable_ring_seq(repo_root);
    let next_seq = ephemeral_max_seq.max(durable_max_seq) + 1;
    rec.seq = next_seq;
    while existing.len() >= MAX_RECEIPT_RING_FILES {
        let oldest = existing.remove(0);
        let _ = fs::remove_file(oldest);
    }
    let fp_short = &rec.fp_strict_hex[..12.min(rec.fp_strict_hex.len())];
    let dest = dir.join(format!("{next_seq:05}-{fp_short}.json"));
    let json = format!(
        "{{\n  \"seq\": {},\n  \"epoch_secs\": {},\n  \"kind\": \"{}\",\n  \"ticket_id\": \"{}\",\n  \"cassette_bite_id\": \"{}\",\n  \"target_file\": \"{}\",\n  \"target_bytes\": {},\n  \"target_lines\": {},\n  \"byte_cliff_zone\": \"{}\",\n  \"import_fan_out\": {},\n  \"command_summary\": \"{}\",\n  \"exit_code\": {},\n  \"wasted_wall_secs\": {},\n  \"mem_avail_mib\": {},\n  \"shmem_tmp_mib\": {},\n  \"container_reset\": {},\n  \"non_progress_strikes\": {},\n  \"stage2_breaker_advisory\": \"{}\",\n  \"unlock_tuple\": \"{}\",\n  \"fp_strict_hex\": \"{}\",\n  \"fp_coarse_hex\": \"{}\",\n  \"strict_template\": \"{}\",\n  \"coarse_template\": \"{}\",\n  \"primary_diagnostic\": \"{}\",\n  \"matched_pattern_id\": \"{}\",\n  \"known_pattern_regression\": {},\n  \"recommended_defense\": \"{}\"\n}}\n",
        rec.seq,
        rec.epoch_secs,
        escape_json(&rec.kind),
        escape_json(&rec.ticket_id),
        escape_json(&rec.cassette_bite_id),
        escape_json(&rec.target_file),
        rec.target_bytes,
        rec.target_lines,
        escape_json(&rec.byte_cliff_zone),
        rec.import_fan_out,
        escape_json(&rec.command_summary),
        rec.exit_code,
        rec.wasted_wall_secs,
        rec.mem_avail_mib,
        rec.shmem_tmp_mib,
        rec.container_reset,
        rec.non_progress_strikes,
        escape_json(&rec.stage2_breaker_advisory),
        escape_json(&rec.unlock_tuple),
        escape_json(&rec.fp_strict_hex),
        escape_json(&rec.fp_coarse_hex),
        escape_json(&rec.strict_template),
        escape_json(&rec.coarse_template),
        escape_json(&rec.primary_diagnostic),
        escape_json(&rec.matched_pattern_id),
        rec.known_pattern_regression,
        escape_json(&rec.recommended_defense),
    );
    write_atomic_file(&dest, json.as_bytes())?;
    let _ = crate::friction_history_ring::append_friction_receipt_to_durable_ring(repo_root, &rec);
    Ok(dest)
}

pub fn load_all_friction_receipts(repo_root: &Path) -> Vec<FrictionReceipt> {
    let durable = crate::friction_history_ring::load_durable_friction_history_ring(repo_root);
    let dir = repo_root.join(TELEMETRY_DIR_REL).join(RECEIPTS_SUBDIR);
    let Ok(entries) = fs::read_dir(&dir) else {
        return durable;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for p in paths {
        let Ok(raw) = fs::read_to_string(&p) else {
            continue;
        };
        out.push(FrictionReceipt {
            seq: extract_json_usize(&raw, "seq").unwrap_or(0),
            epoch_secs: extract_json_usize(&raw, "epoch_secs").unwrap_or(0) as u64,
            kind: extract_json_string(&raw, "kind").unwrap_or_default(),
            ticket_id: extract_json_string(&raw, "ticket_id").unwrap_or_default(),
            cassette_bite_id: extract_json_string(&raw, "cassette_bite_id").unwrap_or_default(),
            target_file: extract_json_string(&raw, "target_file").unwrap_or_default(),
            target_bytes: extract_json_usize(&raw, "target_bytes").unwrap_or(0),
            target_lines: extract_json_usize(&raw, "target_lines").unwrap_or(0),
            byte_cliff_zone: extract_json_string(&raw, "byte_cliff_zone").unwrap_or_default(),
            import_fan_out: extract_json_usize(&raw, "import_fan_out").unwrap_or(0),
            command_summary: extract_json_string(&raw, "command_summary").unwrap_or_default(),
            exit_code: extract_json_usize(&raw, "exit_code").map_or(1, |v| v as i32),
            wasted_wall_secs: extract_json_usize(&raw, "wasted_wall_secs").unwrap_or(0) as u64,
            mem_avail_mib: extract_json_usize(&raw, "mem_avail_mib").unwrap_or(0),
            shmem_tmp_mib: extract_json_usize(&raw, "shmem_tmp_mib").unwrap_or(0),
            container_reset: extract_json_bool(&raw, "container_reset").unwrap_or(false),
            non_progress_strikes: extract_json_usize(&raw, "non_progress_strikes").unwrap_or(0),
            stage2_breaker_advisory: extract_json_string(&raw, "stage2_breaker_advisory")
                .unwrap_or_default(),
            unlock_tuple: extract_json_string(&raw, "unlock_tuple").unwrap_or_default(),
            fp_strict_hex: extract_json_string(&raw, "fp_strict_hex").unwrap_or_default(),
            fp_coarse_hex: extract_json_string(&raw, "fp_coarse_hex").unwrap_or_default(),
            strict_template: extract_json_string(&raw, "strict_template").unwrap_or_default(),
            coarse_template: extract_json_string(&raw, "coarse_template").unwrap_or_default(),
            primary_diagnostic: extract_json_string(&raw, "primary_diagnostic").unwrap_or_default(),
            matched_pattern_id: extract_json_string(&raw, "matched_pattern_id").unwrap_or_default(),
            known_pattern_regression: extract_json_bool(&raw, "known_pattern_regression")
                .unwrap_or(false),
            recommended_defense: extract_json_string(&raw, "recommended_defense")
                .unwrap_or_default(),
        });
    }
    crate::friction_history_ring::merge_ephemeral_and_durable_receipts(out, durable)
}
