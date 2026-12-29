#![forbid(unsafe_code)]
//! Brace-balanced code lexer, non-test UI doorknob verifier, root-pinned `D1/D2/D3` dead/zombie
//! code classifier (v0.2: automatic `extern "C"`, `bin/`, `tests/`, `examples/` roots & `tidy_verified_keep`),
//! and Anti-"Charlotte's Web" spoke-ceiling & sideways-coupling auditor.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScannedRustSource {
    pub sanitized_prod_code: String,
    pub prod_identifiers: BTreeSet<String>,
    pub test_identifiers: BTreeSet<String>,
    pub declared_pub_symbols: Vec<String>,
    pub declared_extern_c_symbols: Vec<String>,
    pub declared_internal_fns: Vec<String>,
    pub has_allow_dead_code: bool,
    pub has_forbid_unsafe: bool,
    pub line_count: usize,
}

/// Strips `//` line comments, nested `/* ... */` block comments, `"..."` strings, and `r#"..."#`
/// raw strings while tracking exact `{ ... }` brace depth for mid-file `#[cfg(test)]` blocks
/// and recording `extern "C" fn` FFI boundaries.
pub fn scan_rust_source_balanced(src: &str) -> ScannedRustSource {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let line_count = if src.is_empty() {
        0
    } else {
        src.lines().count()
    };

    let mut i = 0_usize;
    let mut brace_depth = 0_usize;
    let mut pending_cfg_test = false;
    let mut pending_extern_abi = false;
    let mut test_entry_depth: Option<usize> = None;

    let mut sanitized_prod = String::with_capacity(n / 2);
    let mut prod_ids = BTreeSet::new();
    let mut test_ids = BTreeSet::new();
    let mut declared_pub = Vec::new();
    let mut declared_extern_c = Vec::new();
    let mut declared_internal = Vec::new();
    let mut has_allow_dead = false;
    let mut has_forbid_unsafe = false;

    let mut prev_tok_1 = String::new();
    let mut prev_tok_2 = String::new();

    while i < n {
        let b = bytes[i];
        let in_test_now = pending_cfg_test || test_entry_depth.is_some();

        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            let mut depth = 1_usize;
            i += 2;
            while i < n && depth > 0 {
                if bytes[i] == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < n && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }

        if b == b'r' && i + 1 < n && (bytes[i + 1] == b'"' || bytes[i + 1] == b'#') {
            let mut hashes = 0_usize;
            let mut k = i + 1;
            while k < n && bytes[k] == b'#' {
                hashes += 1;
                k += 1;
            }
            if k < n && bytes[k] == b'"' {
                if !in_test_now {
                    sanitized_prod.push_str("\"\"");
                }
                i = k + 1;
                while i < n {
                    if bytes[i] == b'"' {
                        let mut end_h = 0_usize;
                        while i + 1 + end_h < n && end_h < hashes && bytes[i + 1 + end_h] == b'#' {
                            end_h += 1;
                        }
                        if end_h == hashes {
                            i += 1 + hashes;
                            break;
                        }
                    }
                    i += 1;
                }
                continue;
            }
        }

        if b == b'"' {
            if prev_tok_1 == "extern" {
                pending_extern_abi = true;
            }
            if !in_test_now {
                sanitized_prod.push_str("\"\"");
            }
            i += 1;
            while i < n {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(n);
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }

        if b == b'\'' && i + 2 < n {
            if bytes[i + 1] == b'\\' && i + 3 < n && bytes[i + 3] == b'\'' {
                i += 4;
                continue;
            } else if bytes[i + 2] == b'\'' && bytes[i + 1] != b'\'' {
                i += 3;
                continue;
            }
        }

        if b == b'#'
            && (i + 1 < n
                && (bytes[i + 1] == b'['
                    || (bytes[i + 1] == b'!' && i + 2 < n && bytes[i + 2] == b'[')))
        {
            let start = i;
            let mut bracket_depth = 0_usize;
            while i < n {
                if bytes[i] == b'[' {
                    bracket_depth += 1;
                } else if bytes[i] == b']' {
                    bracket_depth = bracket_depth.saturating_sub(1);
                    if bracket_depth == 0 {
                        i += 1;
                        break;
                    }
                }
                i += 1;
            }
            let compact: String = src[start..i]
                .chars()
                .filter(|c| !c.is_ascii_whitespace())
                .collect();
            if (compact.contains("cfg(test)")
                || compact.ends_with("[test]")
                || compact.contains("::test]"))
                && test_entry_depth.is_none()
            {
                pending_cfg_test = true;
            }
            if compact.contains("allow(dead_code)") {
                has_allow_dead = true;
            }
            if compact.contains("forbid(unsafe_code)") {
                has_forbid_unsafe = true;
            }
            if compact.contains("no_mangle") {
                pending_extern_abi = true;
            }
            continue;
        }

        if b == b'{' {
            if pending_cfg_test && test_entry_depth.is_none() {
                test_entry_depth = Some(brace_depth);
                pending_cfg_test = false;
            } else if !in_test_now {
                sanitized_prod.push('{');
            }
            brace_depth += 1;
            i += 1;
            continue;
        }
        if b == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
            if test_entry_depth == Some(brace_depth) {
                test_entry_depth = None;
            } else if !in_test_now {
                sanitized_prod.push('}');
            }
            i += 1;
            continue;
        }
        if b == b';' {
            pending_extern_abi = false;
            if pending_cfg_test && test_entry_depth.is_none() {
                pending_cfg_test = false;
                i += 1;
                continue;
            }
        }

        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &src[start..i];
            let active_test = pending_cfg_test || test_entry_depth.is_some();

            if !active_test {
                sanitized_prod.push_str(ident);
                if prev_tok_1 == "fn" && (pending_extern_abi || prev_tok_2 == "extern") {
                    declared_extern_c.push(ident.to_string());
                    pending_extern_abi = false;
                } else if prev_tok_2 == "pub"
                    && matches!(prev_tok_1.as_str(), "fn" | "struct" | "enum" | "trait")
                {
                    declared_pub.push(ident.to_string());
                } else if prev_tok_1 == "fn" && ident != "main" {
                    declared_internal.push(ident.to_string());
                }
                prod_ids.insert(ident.to_string());
            } else {
                test_ids.insert(ident.to_string());
            }

            prev_tok_2 = prev_tok_1;
            prev_tok_1 = ident.to_string();
            continue;
        }

        if !in_test_now {
            sanitized_prod.push(b as char);
        }
        i += 1;
    }

    ScannedRustSource {
        sanitized_prod_code: sanitized_prod,
        prod_identifiers: prod_ids,
        test_identifiers: test_ids,
        declared_pub_symbols: declared_pub,
        declared_extern_c_symbols: declared_extern_c,
        declared_internal_fns: declared_internal,
        has_allow_dead_code: has_allow_dead,
        has_forbid_unsafe,
        line_count,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeadCodeClass {
    D1PhantomPublicOrphan,
    D2TestOnlyZombie,
    D3DeadShimMask,
    D4ExhaustedIntakeCartridge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeadCodeCandidate {
    pub symbol_or_file: String,
    pub declaring_file: String,
    pub class: DeadCodeClass,
}

#[derive(Clone, Debug)]
pub struct SymbolNode {
    pub id: String,
    pub declaring_file: String,
    pub is_test_item: bool,
    pub has_allow_dead_code: bool,
    pub prod_callees: Vec<String>,
    pub test_callees: Vec<String>,
}

/// Graph-level Root-Pinned Reachability Closure `R*(G, E_0)` protecting active `staged_roots`.
pub fn classify_graph_dead_and_zombie_code(
    symbols: &BTreeMap<String, SymbolNode>,
    live_roots: &BTreeSet<String>,
    staged_roots: &BTreeSet<String>,
) -> Vec<DeadCodeCandidate> {
    let mut live_prod = BTreeSet::new();
    let mut queue = VecDeque::new();

    for root in live_roots.union(staged_roots) {
        if symbols.contains_key(root) && live_prod.insert(root.clone()) {
            queue.push_back(root.clone());
        }
    }

    while let Some(curr) = queue.pop_front() {
        if let Some(node) = symbols.get(&curr)
            && !node.is_test_item
        {
            for callee in &node.prod_callees {
                if symbols.contains_key(callee) && live_prod.insert(callee.clone()) {
                    queue.push_back(callee.clone());
                }
            }
        }
    }

    let mut test_reach = BTreeSet::new();
    let mut tq = VecDeque::new();
    for node in symbols.values().filter(|n| n.is_test_item) {
        for callee in &node.test_callees {
            if test_reach.insert(callee.clone()) {
                tq.push_back(callee.clone());
            }
        }
    }
    while let Some(curr) = tq.pop_front() {
        if let Some(node) = symbols.get(&curr) {
            for callee in &node.prod_callees {
                if test_reach.insert(callee.clone()) {
                    tq.push_back(callee.clone());
                }
            }
        }
    }

    let mut out = Vec::new();
    for (id, node) in symbols {
        if node.is_test_item {
            continue;
        }
        if node.has_allow_dead_code {
            out.push(DeadCodeCandidate {
                symbol_or_file: id.clone(),
                declaring_file: node.declaring_file.clone(),
                class: DeadCodeClass::D3DeadShimMask,
            });
        } else if !live_prod.contains(id) {
            let class = if test_reach.contains(id) {
                DeadCodeClass::D2TestOnlyZombie
            } else {
                DeadCodeClass::D1PhantomPublicOrphan
            };
            out.push(DeadCodeCandidate {
                symbol_or_file: id.clone(),
                declaring_file: node.declaring_file.clone(),
                class,
            });
        }
    }
    out
}

fn is_external_entrypoint_file(rel_path: &str) -> bool {
    rel_path.contains("/tests/")
        || rel_path.starts_with("tests/")
        || rel_path.contains("/examples/")
        || rel_path.starts_with("examples/")
        || rel_path.contains("/src/bin/")
        || rel_path.ends_with("/main.rs")
}

fn matches_tidy_verified_keep(decl_path: &str, sym: &str, keep_rules: &[String]) -> bool {
    for rule in keep_rules {
        if let Some(path_pref) = rule.strip_prefix("path:") {
            if decl_path.starts_with(path_pref.trim()) {
                return true;
            }
        } else if let Some(sym_pref) = rule.strip_prefix("prefix:") {
            if sym.starts_with(sym_pref.trim()) {
                return true;
            }
        } else if rule == sym || rule == decl_path {
            return true;
        }
    }
    false
}

/// Workspace-wide cross-file token reachability scan (v0.2):
///   - Automatically protects `extern "C"` / `#[no_mangle]` FFI exports,
///   - Treats `tests/`, `examples/`, `src/bin/`, and `main.rs` files as live external roots,
///   - Honors `tidy_verified_keep` (`"SymbolName"`, `"prefix:ffi_"`, or `"path:crates/qa-suite/"`)
///     so reviewed public library surfaces clear `SafeDeadCodeTidy` cleanly down to 0!
pub fn scan_workspace_dead_code_candidates(
    scanned_files: &BTreeMap<String, ScannedRustSource>,
    sdk_prefixes: &[String],
    staged_symbols: &BTreeSet<String>,
    tidy_verified_keep: &[String],
) -> Vec<DeadCodeCandidate> {
    let mut candidates = Vec::new();

    for (path, info) in scanned_files {
        if info.has_allow_dead_code && !matches_tidy_verified_keep(path, path, tidy_verified_keep) {
            candidates.push(DeadCodeCandidate {
                symbol_or_file: path.clone(),
                declaring_file: path.clone(),
                class: DeadCodeClass::D3DeadShimMask,
            });
        }
    }

    // Gather all identifiers referenced by `tests/`, `examples/`, `src/bin/`, and `main.rs` roots
    let mut entrypoint_identifiers = BTreeSet::new();
    for (path, info) in scanned_files {
        if is_external_entrypoint_file(path) {
            entrypoint_identifiers.extend(info.prod_identifiers.iter().cloned());
            entrypoint_identifiers.extend(info.test_identifiers.iter().cloned());
        }
    }

    for (decl_path, info) in scanned_files {
        if is_external_entrypoint_file(decl_path)
            || sdk_prefixes.iter().any(|pref| decl_path.starts_with(pref))
        {
            continue;
        }
        let extern_c_set: BTreeSet<&str> = info
            .declared_extern_c_symbols
            .iter()
            .map(String::as_str)
            .collect();

        for sym in &info.declared_pub_symbols {
            if extern_c_set.contains(sym.as_str())
                || entrypoint_identifiers.contains(sym)
                || staged_symbols.contains(sym)
                || matches_tidy_verified_keep(decl_path, sym, tidy_verified_keep)
                || sym == "new"
                || sym == "default"
                || sym.len() < 6
            {
                continue;
            }
            let used_elsewhere_in_prod = scanned_files.iter().any(|(other_path, other_info)| {
                other_path != decl_path && other_info.prod_identifiers.contains(sym)
            });
            if used_elsewhere_in_prod {
                continue;
            }
            let self_prod_occurrences =
                count_whole_ident_occurrences(&info.sanitized_prod_code, sym);
            if self_prod_occurrences <= 1 {
                let referenced_in_any_test = scanned_files
                    .values()
                    .any(|f| f.test_identifiers.contains(sym));
                let class = if referenced_in_any_test {
                    DeadCodeClass::D2TestOnlyZombie
                } else {
                    DeadCodeClass::D1PhantomPublicOrphan
                };
                candidates.push(DeadCodeCandidate {
                    symbol_or_file: sym.clone(),
                    declaring_file: decl_path.clone(),
                    class,
                });
            }
        }
    }

    candidates
}

fn count_whole_ident_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    let mut count = 0_usize;
    let mut pos = 0_usize;
    while let Some(rel) = haystack[pos..].find(needle) {
        let idx = pos + rel;
        let left_ok = idx == 0 || !(hb[idx - 1].is_ascii_alphanumeric() || hb[idx - 1] == b'_');
        let end = idx + nb.len();
        let right_ok = end >= hb.len() || !(hb[end].is_ascii_alphanumeric() || hb[end] == b'_');
        if left_ok && right_ok {
            count += 1;
        }
        pos = idx + nb.len();
    }
    count
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorknobAuditResult {
    pub missing_enforced_tokens: Vec<String>,
    pub pending_staged_tokens: Vec<String>,
    pub dead_code_shim_files: Vec<String>,
}

pub fn verify_ui_doorknobs_balanced(
    ui_files_raw_and_scanned: &BTreeMap<String, (String, ScannedRustSource)>,
    enforced_tokens: &[String],
    staged_tokens: &[String],
) -> DoorknobAuditResult {
    let mut combined_sanitized = String::new();
    let mut combined_raw_pre_test = String::new();
    let mut shim_files = Vec::new();

    for (path, (raw, scanned)) in ui_files_raw_and_scanned {
        if scanned.has_allow_dead_code {
            shim_files.push(path.clone());
        }
        combined_sanitized.push('\n');
        combined_sanitized.push_str(&scanned.sanitized_prod_code);

        let pre_test = match raw.find("#[cfg(test)]") {
            Some(idx) => &raw[..idx],
            None => raw.as_str(),
        };
        combined_raw_pre_test.push('\n');
        combined_raw_pre_test.push_str(pre_test);
    }

    let token_present = |tok: &str| -> bool {
        let compact_tok: String = tok.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        let compact_san: String = combined_sanitized
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect();
        if compact_san.contains(&compact_tok) {
            return true;
        }
        !tok.contains('(') && !tok.contains("::") && combined_raw_pre_test.contains(tok)
    };

    let missing_enforced = enforced_tokens
        .iter()
        .filter(|tok| !token_present(tok))
        .cloned()
        .collect();
    let pending_staged = staged_tokens
        .iter()
        .filter(|tok| !token_present(tok))
        .cloned()
        .collect();

    DoorknobAuditResult {
        missing_enforced_tokens: missing_enforced,
        pending_staged_tokens: pending_staged,
        dead_code_shim_files: shim_files,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopologySpokeReport {
    pub soft_split_warnings: Vec<(String, usize)>,
    pub grandfathered_split_backlog: Vec<(String, usize, usize)>,
    pub hard_ceiling_violations: Vec<(String, usize, usize)>,
    pub sideways_spoke_imports: Vec<(String, String)>,
}

pub fn audit_spoke_ceilings_and_sideways_web(
    scanned_files: &BTreeMap<String, ScannedRustSource>,
    soft_warn_lines: usize,
    hard_ceiling_lines: usize,
    grandfathered_budgets: &BTreeMap<String, usize>,
    ui_spoke_dir_prefix: &str,
) -> TopologySpokeReport {
    let mut soft_warn = Vec::new();
    let mut backlog = Vec::new();
    let mut hard_viol = Vec::new();
    let mut sideways = Vec::new();

    let spoke_stems: BTreeMap<String, String> = scanned_files
        .keys()
        .filter(|p| {
            p.starts_with(ui_spoke_dir_prefix) && !p.ends_with("/mod.rs") && !p.ends_with("/app.rs")
        })
        .filter_map(|p| {
            let stem = p.rsplit('/').next()?.strip_suffix(".rs")?.to_string();
            Some((stem, p.clone()))
        })
        .collect();

    for (path, info) in scanned_files {
        if let Some(&budget) = grandfathered_budgets.get(path) {
            if info.line_count > budget {
                hard_viol.push((path.clone(), info.line_count, budget));
            } else if info.line_count > hard_ceiling_lines {
                backlog.push((path.clone(), info.line_count, budget));
            }
        } else if info.line_count > hard_ceiling_lines {
            hard_viol.push((path.clone(), info.line_count, hard_ceiling_lines));
        } else if info.line_count > soft_warn_lines {
            soft_warn.push((path.clone(), info.line_count));
        }

        if path.starts_with(ui_spoke_dir_prefix)
            && !path.ends_with("/mod.rs")
            && !path.ends_with("/app.rs")
        {
            for (other_stem, other_path) in &spoke_stems {
                if other_path != path {
                    let pattern_a = format!("crate::{other_stem}::");
                    let pattern_b = format!("super::{other_stem}::");
                    if info.sanitized_prod_code.contains(&pattern_a)
                        || info.sanitized_prod_code.contains(&pattern_b)
                    {
                        sideways.push((path.clone(), other_path.clone()));
                    }
                }
            }
        }
    }

    TopologySpokeReport {
        soft_split_warnings: soft_warn,
        grandfathered_split_backlog: backlog,
        hard_ceiling_violations: hard_viol,
        sideways_spoke_imports: sideways,
    }
}
