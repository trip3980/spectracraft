// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 15A — Pure-Rust Sealed Challenge & Escape-Hatch ("Permitted Axioms")
//! Comparator (`<= 24 KiB`).
//!
//! Closes the Station-4 (`Carbon`) specification-tampering loophole by separating the frozen
//! public contract and inline test-assertion seal (`craft-rig/CHALLENGE_COMPARATOR_LOCK.json`)
//! from mutable implementation bodies:
//! 1. **Comment- & String-Immune Contract Extraction**: Tokenizes every `.rs` module via
//!    `strip_rust_comments_preserving_code_tokens` so docstrings and string literals never mask
//!    or spoof public declarations.
//! 2. **Monotonic Public Signature & Test-Assertion Lock**: Verifies $\mathcal{S}_{\mathrm{pub}}(W_0) \subseteq \mathcal{S}_{\mathrm{pub}}(W_t)$
//!    and inline `#[cfg(test)]` assertion preservation so an editing model cannot weaken assertion
//!    thresholds or alter public struct/function headers without explicit human `--allow-contract-evolution`.
//! 3. **Non-Increasing Escape-Hatch ("Axiom") Ratchet**: Counts non-test `unsafe` blocks,
//!    `todo!()` / `unimplemented!()` placeholders, production `.unwrap()` / `.expect()`, and
//!    `#[allow(dead_code)]` shims per module; existing modules may only ratchet strictly downward
//!    ($\mathbf{e}(m, W_t) \le \mathbf{e}(m, W_0)$), and every newly added module must satisfy
//!    $\mathbf{e}(m_{\mathrm{new}}, W_t) = \mathbf{0}$.

use crate::autopilot_gearbox::escape_json;
use crate::code_token_lock::strip_rust_comments_preserving_code_tokens;
use crate::config_and_json::{extract_json_string, extract_json_string_array, extract_json_usize};
use crate::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const CHALLENGE_COMPARATOR_LOCK_REL: &str = "craft-rig/CHALLENGE_COMPARATOR_LOCK.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EscapeHatchCounts {
    pub unsafe_blocks: usize,
    pub todo_or_unimplemented: usize,
    pub prod_unwrap_or_expect: usize,
    pub allow_dead_code_shims: usize,
}

impl EscapeHatchCounts {
    pub fn total(self) -> usize {
        self.unsafe_blocks
            + self.todo_or_unimplemented
            + self.prod_unwrap_or_expect
            + self.allow_dead_code_shims
    }

    pub fn is_zero(self) -> bool {
        self.total() == 0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleChallengeRecord {
    pub rel_path: String,
    pub pub_signatures: BTreeSet<String>,
    pub inline_test_assertion_count: usize,
    pub inline_test_assertions_sha256: String,
    pub escapes: EscapeHatchCounts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SealedChallengeSnapshot {
    pub schema_version: u32,
    pub total_modules: usize,
    pub total_pub_signatures: usize,
    pub total_inline_assertions: usize,
    pub total_escape_hatches: usize,
    pub modules: BTreeMap<String, ModuleChallengeRecord>,
    pub challenge_seal_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChallengeViolation {
    pub rel_path: String,
    pub kind: &'static str,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChallengeVerifyOutcome {
    pub checked_modules: usize,
    pub checked_pub_signatures: usize,
    pub added_pub_signatures: usize,
    pub ratcheted_down_escapes: usize,
    pub violations: Vec<ChallengeViolation>,
}

impl ChallengeVerifyOutcome {
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }
}

fn split_prod_and_inline_test(raw_src: &str) -> (&str, &str) {
    if let Some(idx) = raw_src.find("#[cfg(test)]") {
        (&raw_src[..idx], &raw_src[idx..])
    } else {
        (raw_src, "")
    }
}

fn count_non_overlapping(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack.matches(needle).count()
}

fn extract_pub_signatures_from_prod_lines(prod_src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in prod_src.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
            continue;
        }
        let is_pub_item = trimmed.starts_with("pub fn ")
            || trimmed.starts_with("pub const fn ")
            || trimmed.starts_with("pub async fn ")
            || trimmed.starts_with("pub struct ")
            || trimmed.starts_with("pub enum ")
            || trimmed.starts_with("pub trait ")
            || trimmed.starts_with("pub const ")
            || trimmed.starts_with("pub type ");
        if !is_pub_item {
            continue;
        }
        let clean_tok = strip_rust_comments_preserving_code_tokens(trimmed);
        let header = clean_tok
            .split('{')
            .next()
            .unwrap_or(&clean_tok)
            .split('=')
            .next()
            .unwrap_or(&clean_tok)
            .trim()
            .trim_end_matches(';')
            .trim();
        if !header.is_empty() {
            out.insert(header.to_owned());
        }
    }
    out
}

fn extract_escape_hatches_from_prod_tokens(prod_src: &str) -> EscapeHatchCounts {
    let mut allow_dead = 0_usize;
    let mut unsafe_cnt = 0_usize;
    let mut todo_cnt = 0_usize;
    let mut unwrap_cnt = 0_usize;

    for line in prod_src.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        let stripped = strip_rust_comments_preserving_code_tokens(trimmed);
        if stripped.is_empty() {
            continue;
        }
        // Zero-out quoted string interiors so warning messages mentioning ".unwrap(" never false-trigger
        let unquoted = strip_double_quoted_literals(&stripped);
        if unquoted.contains("#[allow(dead_code)]") || unquoted.contains("allow(dead_code") {
            allow_dead += 1;
        }
        if (unquoted.contains("unsafe{") || unquoted.contains("unsafe "))
            && !unquoted.contains("forbid(unsafe_code)")
            && !unquoted.contains("deny(unsafe_code)")
        {
            unsafe_cnt += 1;
        }
        todo_cnt += count_non_overlapping(&unquoted, "todo!(")
            + count_non_overlapping(&unquoted, "unimplemented!(");
        unwrap_cnt += count_non_overlapping(&unquoted, ".unwrap(")
            + count_non_overlapping(&unquoted, ".expect(");
    }

    EscapeHatchCounts {
        unsafe_blocks: unsafe_cnt,
        todo_or_unimplemented: todo_cnt,
        prod_unwrap_or_expect: unwrap_cnt,
        allow_dead_code_shims: allow_dead,
    }
}

fn strip_double_quoted_literals(code: &str) -> String {
    let bytes = code.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0_usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            out.push(b'"');
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    out.push(b'"');
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn fingerprint_inline_test_assertions(test_src: &str) -> (usize, String) {
    if test_src.trim().is_empty() {
        return (0, sha256_hex(b""));
    }
    let stripped = strip_rust_comments_preserving_code_tokens(test_src);
    let count = count_non_overlapping(&stripped, "assert!(")
        + count_non_overlapping(&stripped, "assert_eq!(")
        + count_non_overlapping(&stripped, "assert_ne!(");
    let mut assertion_lines = String::new();
    for line in test_src.lines() {
        let t = line.trim();
        if t.starts_with("//") {
            continue;
        }
        if t.contains("assert!(") || t.contains("assert_eq!(") || t.contains("assert_ne!(") {
            assertion_lines.push_str(&strip_rust_comments_preserving_code_tokens(t));
            assertion_lines.push('\n');
        }
    }
    (count, sha256_hex(assertion_lines.as_bytes()))
}

pub fn analyze_module_for_challenge(rel_path: &str, raw_src: &str) -> ModuleChallengeRecord {
    let is_dedicated_test_file = rel_path.contains("/tests/")
        || rel_path.ends_with("_tests.rs")
        || rel_path.ends_with("_test.rs")
        || rel_path.contains("/tests_v");
    let (prod_part, test_part) = if is_dedicated_test_file {
        ("", raw_src)
    } else {
        split_prod_and_inline_test(raw_src)
    };
    let pub_signatures = extract_pub_signatures_from_prod_lines(prod_part);
    let mut escapes = extract_escape_hatches_from_prod_tokens(prod_part);
    if is_dedicated_test_file
        || rel_path.ends_with("/tests.rs")
        || rel_path == "tests.rs"
        || rel_path.contains("_tests_")
        || rel_path.contains("/tests_")
    {
        escapes.prod_unwrap_or_expect = 0;
    }
    let (inline_test_assertion_count, inline_test_assertions_sha256) =
        fingerprint_inline_test_assertions(test_part);

    ModuleChallengeRecord {
        rel_path: rel_path.to_owned(),
        pub_signatures,
        inline_test_assertion_count,
        inline_test_assertions_sha256,
        escapes,
    }
}

fn compute_snapshot_seal(modules: &BTreeMap<String, ModuleChallengeRecord>) -> String {
    let mut buf = String::new();
    for (rel, rec) in modules {
        buf.push_str(rel);
        buf.push('|');
        for sig in &rec.pub_signatures {
            buf.push_str(sig);
            buf.push(';');
        }
        buf.push_str(&format!(
            "|{}|{}|{},{},{},{}\n",
            rec.inline_test_assertion_count,
            rec.inline_test_assertions_sha256,
            rec.escapes.unsafe_blocks,
            rec.escapes.todo_or_unimplemented,
            rec.escapes.prod_unwrap_or_expect,
            rec.escapes.allow_dead_code_shims,
        ));
    }
    sha256_hex(buf.as_bytes())
}

pub fn build_sealed_challenge_snapshot(
    raw_sources: &BTreeMap<String, String>,
) -> SealedChallengeSnapshot {
    let mut modules = BTreeMap::new();
    let mut total_pub_signatures = 0_usize;
    let mut total_inline_assertions = 0_usize;
    let mut total_escape_hatches = 0_usize;

    for (rel, src) in raw_sources {
        let rec = analyze_module_for_challenge(rel, src);
        total_pub_signatures += rec.pub_signatures.len();
        total_inline_assertions += rec.inline_test_assertion_count;
        total_escape_hatches += rec.escapes.total();
        modules.insert(rel.clone(), rec);
    }
    let challenge_seal_sha256 = compute_snapshot_seal(&modules);
    SealedChallengeSnapshot {
        schema_version: 1,
        total_modules: modules.len(),
        total_pub_signatures,
        total_inline_assertions,
        total_escape_hatches,
        modules,
        challenge_seal_sha256,
    }
}

pub fn save_sealed_challenge_lock(
    repo_root: &Path,
    snap: &SealedChallengeSnapshot,
) -> Result<(), String> {
    let dst = repo_root.join(CHALLENGE_COMPARATOR_LOCK_REL);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let mut out = String::with_capacity(snap.modules.len() * 256 + 512);
    out.push_str("{\n");
    out.push_str(&format!("  \"schema_version\": {},\n", snap.schema_version));
    out.push_str(&format!("  \"total_modules\": {},\n", snap.total_modules));
    out.push_str(&format!(
        "  \"total_pub_signatures\": {},\n",
        snap.total_pub_signatures
    ));
    out.push_str(&format!(
        "  \"total_inline_assertions\": {},\n",
        snap.total_inline_assertions
    ));
    out.push_str(&format!(
        "  \"total_escape_hatches\": {},\n",
        snap.total_escape_hatches
    ));
    out.push_str(&format!(
        "  \"challenge_seal_sha256\": \"{}\",\n",
        escape_json(&snap.challenge_seal_sha256)
    ));
    out.push_str("  \"modules\": [\n");
    let total = snap.modules.len();
    for (idx, rec) in snap.modules.values().enumerate() {
        out.push_str("    {\n");
        out.push_str(&format!(
            "      \"rel_path\": \"{}\",\n",
            escape_json(&rec.rel_path)
        ));
        out.push_str(&format!(
            "      \"inline_test_assertion_count\": {},\n",
            rec.inline_test_assertion_count
        ));
        out.push_str(&format!(
            "      \"inline_test_assertions_sha256\": \"{}\",\n",
            escape_json(&rec.inline_test_assertions_sha256)
        ));
        out.push_str(&format!(
            "      \"unsafe_blocks\": {},\n",
            rec.escapes.unsafe_blocks
        ));
        out.push_str(&format!(
            "      \"todo_or_unimplemented\": {},\n",
            rec.escapes.todo_or_unimplemented
        ));
        out.push_str(&format!(
            "      \"prod_unwrap_or_expect\": {},\n",
            rec.escapes.prod_unwrap_or_expect
        ));
        out.push_str(&format!(
            "      \"allow_dead_code_shims\": {},\n",
            rec.escapes.allow_dead_code_shims
        ));
        out.push_str("      \"pub_signatures\": [");
        for (s_idx, sig) in rec.pub_signatures.iter().enumerate() {
            if s_idx > 0 {
                out.push_str(", ");
            }
            out.push('"');
            out.push_str(&escape_json(sig));
            out.push('"');
        }
        out.push_str("]\n");
        out.push_str(if idx + 1 < total {
            "    },\n"
        } else {
            "    }\n"
        });
    }
    out.push_str("  ]\n}\n");
    fs::write(&dst, out).map_err(|e| format!("write `{CHALLENGE_COMPARATOR_LOCK_REL}` failed: {e}"))
}

pub fn load_sealed_challenge_lock(repo_root: &Path) -> Result<SealedChallengeSnapshot, String> {
    let p = repo_root.join(CHALLENGE_COMPARATOR_LOCK_REL);
    let raw = fs::read_to_string(&p)
        .map_err(|e| format!("read `{CHALLENGE_COMPARATOR_LOCK_REL}` failed: {e}"))?;
    let expected_seal = extract_json_string(&raw, "challenge_seal_sha256")
        .ok_or_else(|| "missing `challenge_seal_sha256` in lockfile".to_owned())?;
    let arr_pos = raw
        .find("\"modules\"")
        .ok_or_else(|| "missing `modules` array in lockfile".to_owned())?;
    let mut cursor = &raw[arr_pos..];
    let mut modules = BTreeMap::new();
    let mut total_pub_signatures = 0_usize;
    let mut total_inline_assertions = 0_usize;
    let mut total_escape_hatches = 0_usize;

    while let Some(open_b) = cursor.find('{') {
        let after_open = &cursor[open_b..];
        let Some(close_b) = find_object_end(after_open) else {
            break;
        };
        let obj = &after_open[..close_b];
        if let Some(rel_path) = extract_json_string(obj, "rel_path") {
            let sigs = extract_json_string_array(obj, "pub_signatures")
                .into_iter()
                .collect::<BTreeSet<_>>();
            let inline_test_assertion_count =
                extract_json_usize(obj, "inline_test_assertion_count").unwrap_or(0);
            let inline_test_assertions_sha256 =
                extract_json_string(obj, "inline_test_assertions_sha256").unwrap_or_default();
            let escapes = EscapeHatchCounts {
                unsafe_blocks: extract_json_usize(obj, "unsafe_blocks").unwrap_or(0),
                todo_or_unimplemented: extract_json_usize(obj, "todo_or_unimplemented")
                    .unwrap_or(0),
                prod_unwrap_or_expect: extract_json_usize(obj, "prod_unwrap_or_expect")
                    .unwrap_or(0),
                allow_dead_code_shims: extract_json_usize(obj, "allow_dead_code_shims")
                    .unwrap_or(0),
            };
            total_pub_signatures += sigs.len();
            total_inline_assertions += inline_test_assertion_count;
            total_escape_hatches += escapes.total();
            modules.insert(
                rel_path.clone(),
                ModuleChallengeRecord {
                    rel_path,
                    pub_signatures: sigs,
                    inline_test_assertion_count,
                    inline_test_assertions_sha256,
                    escapes,
                },
            );
        }
        cursor = &after_open[close_b..];
    }

    let recomputed_seal = compute_snapshot_seal(&modules);
    if recomputed_seal != expected_seal {
        return Err(format!(
            "challenge seal mismatch: lockfile tampered (expected {expected_seal}, computed {recomputed_seal})"
        ));
    }

    Ok(SealedChallengeSnapshot {
        schema_version: 1,
        total_modules: modules.len(),
        total_pub_signatures,
        total_inline_assertions,
        total_escape_hatches,
        modules,
        challenge_seal_sha256: expected_seal,
    })
}

fn find_object_end(slice: &str) -> Option<usize> {
    let bytes = slice.as_bytes();
    let mut depth = 0_usize;
    let mut in_str = false;
    let mut i = 0_usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

pub fn verify_workspace_against_sealed_challenge(
    locked: &SealedChallengeSnapshot,
    live_sources: &BTreeMap<String, String>,
    allow_contract_evolution: bool,
) -> ChallengeVerifyOutcome {
    let live = build_sealed_challenge_snapshot(live_sources);
    let mut violations = Vec::new();
    let mut added_pub_signatures = 0_usize;
    let mut ratcheted_down_escapes = 0_usize;

    for (rel, locked_rec) in &locked.modules {
        let Some(live_rec) = live.modules.get(rel) else {
            if !allow_contract_evolution {
                violations.push(ChallengeViolation {
                    rel_path: rel.clone(),
                    kind: "LOCKED_MODULE_DELETED",
                    detail: "locked module removed without --allow-contract-evolution".to_owned(),
                });
            }
            continue;
        };

        if !allow_contract_evolution {
            for sig in &locked_rec.pub_signatures {
                if !live_rec.pub_signatures.contains(sig) {
                    violations.push(ChallengeViolation {
                        rel_path: rel.clone(),
                        kind: "PUBLIC_SIGNATURE_MUTATED_OR_REMOVED",
                        detail: format!("missing locked public contract `{sig}`"),
                    });
                }
            }
            if live_rec.inline_test_assertion_count < locked_rec.inline_test_assertion_count {
                violations.push(ChallengeViolation {
                    rel_path: rel.clone(),
                    kind: "INLINE_TEST_ASSERTION_DELETED",
                    detail: format!(
                        "assertion count dropped from {} to {}",
                        locked_rec.inline_test_assertion_count,
                        live_rec.inline_test_assertion_count
                    ),
                });
            } else if live_rec.inline_test_assertion_count == locked_rec.inline_test_assertion_count
                && locked_rec.inline_test_assertion_count > 0
                && live_rec.inline_test_assertions_sha256
                    != locked_rec.inline_test_assertions_sha256
            {
                violations.push(ChallengeViolation {
                    rel_path: rel.clone(),
                    kind: "INLINE_TEST_THRESHOLD_OR_ASSERTION_ALTERED",
                    detail: "inline test assertions mutated without adding net new coverage"
                        .to_owned(),
                });
            }
        }

        for sig in &live_rec.pub_signatures {
            if !locked_rec.pub_signatures.contains(sig) {
                added_pub_signatures += 1;
            }
        }

        if live_rec.escapes.unsafe_blocks > locked_rec.escapes.unsafe_blocks {
            violations.push(ChallengeViolation {
                rel_path: rel.clone(),
                kind: "ESCAPE_RATCHET_UNSAFE_INCREASED",
                detail: format!(
                    "unsafe count rose {} -> {}",
                    locked_rec.escapes.unsafe_blocks, live_rec.escapes.unsafe_blocks
                ),
            });
        }
        if live_rec.escapes.todo_or_unimplemented > locked_rec.escapes.todo_or_unimplemented {
            violations.push(ChallengeViolation {
                rel_path: rel.clone(),
                kind: "ESCAPE_RATCHET_SORRY_STUB_ADDED",
                detail: format!(
                    "todo/unimplemented count rose {} -> {}",
                    locked_rec.escapes.todo_or_unimplemented,
                    live_rec.escapes.todo_or_unimplemented
                ),
            });
        }
        if live_rec.escapes.prod_unwrap_or_expect > locked_rec.escapes.prod_unwrap_or_expect {
            violations.push(ChallengeViolation {
                rel_path: rel.clone(),
                kind: "ESCAPE_RATCHET_PROD_UNWRAP_ADDED",
                detail: format!(
                    "production unwrap/expect count rose {} -> {}",
                    locked_rec.escapes.prod_unwrap_or_expect,
                    live_rec.escapes.prod_unwrap_or_expect
                ),
            });
        }
        if live_rec.escapes.allow_dead_code_shims > locked_rec.escapes.allow_dead_code_shims {
            violations.push(ChallengeViolation {
                rel_path: rel.clone(),
                kind: "ESCAPE_RATCHET_DEAD_CODE_SHIM_ADDED",
                detail: format!(
                    "allow(dead_code) count rose {} -> {}",
                    locked_rec.escapes.allow_dead_code_shims,
                    live_rec.escapes.allow_dead_code_shims
                ),
            });
        }
        if live_rec.escapes.total() < locked_rec.escapes.total() {
            ratcheted_down_escapes += locked_rec.escapes.total() - live_rec.escapes.total();
        }
    }

    // Newly added files must satisfy strict zero-escape-hatch discipline!
    for (rel, live_rec) in &live.modules {
        if !locked.modules.contains_key(rel) {
            added_pub_signatures += live_rec.pub_signatures.len();
            if !live_rec.escapes.is_zero() {
                violations.push(ChallengeViolation {
                    rel_path: rel.clone(),
                    kind: "NEW_MODULE_ESCAPE_HATCH_FORBIDDEN",
                    detail: format!(
                        "new module introduced escape hatches (unsafe={}, todo={}, unwrap={}, dead_code={})",
                        live_rec.escapes.unsafe_blocks,
                        live_rec.escapes.todo_or_unimplemented,
                        live_rec.escapes.prod_unwrap_or_expect,
                        live_rec.escapes.allow_dead_code_shims
                    ),
                });
            }
        }
    }

    ChallengeVerifyOutcome {
        checked_modules: live.total_modules,
        checked_pub_signatures: live.total_pub_signatures,
        added_pub_signatures,
        ratcheted_down_escapes,
        violations,
    }
}
