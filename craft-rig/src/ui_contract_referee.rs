#![forbid(unsafe_code)]
//! Pure-Rust Static UI Contract & Cross-Crate Wiring Referee (`v0.7`).
//!
//! Runs in `< 50 ms` with `0 MiB` external downloads so `<= 4.5 GiB` cloud sandboxes catch
//! GPUI and Tauri production **and** `#[cfg(test)]` regressions without cloning Zed's `1.1 GiB` repo:
//! 1. `GpuiStatefulDivReturnMismatch`: functions declared as `-> gpui::Div` or `-> Div` whose
//!    returned tail expression (or returned local variable) applies top-level `.id(...)`
//!    (`Stateful<Div>`) without wrapping inside an outer `div().child(...)` or `.into_any_element()`.
//! 2. `BrokenCrossCrateSymbolImport`: top-level or nested `use <first_party_crate>::...`
//!    imports (across both production code and `#[cfg(test)]` / `*_tests.rs` modules!) whose root
//!    symbol does not exist in that first-party crate.
//! 3. `RetiredOrUnknownStructFieldAccess`: retired member tokens (`.reconstructed_left`,
//!    `.reconstructed_right`) or `<var>.<field>` projections on variables explicitly typed as
//!    `<first_party_crate>::<StructName>` where `<field>` is absent from that `pub struct` definition.
//! 4. `GpuiTestHarnessContractViolation`: `#[cfg(test)]` / `*_tests.rs` modules inside GPUI that
//!    use `TestAppContext` / `VisualTestContext` with `.new(` without importing `gpui::AppContext`,
//!    or import non-trait symbols from first-party crates that remain completely unused in the file.

use crate::lexer_and_tidy::ScannedRustSource;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiContractViolationKind {
    GpuiStatefulDivReturnMismatch,
    BrokenCrossCrateSymbolImport,
    RetiredOrUnknownStructFieldAccess,
    GpuiTestHarnessContractViolation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiContractViolation {
    pub file_path: String,
    pub kind: UiContractViolationKind,
    pub subject: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UiContractAuditReport {
    pub scanned_ui_files: usize,
    pub indexed_crates: usize,
    pub indexed_public_structs: usize,
    pub violations: Vec<UiContractViolation>,
}

impl UiContractAuditReport {
    pub fn violations_for_prefix(&self, path_prefix: &str) -> usize {
        self.violations
            .iter()
            .filter(|v| v.file_path.starts_with(path_prefix))
            .count()
    }
}

#[derive(Clone, Debug, Default)]
struct CrateExportIndex {
    exported_symbols: BTreeSet<String>,
    exported_traits: BTreeSet<String>,
    struct_fields: BTreeMap<String, BTreeSet<String>>,
}

fn crate_ident_from_rel_path(rel_path: &str) -> Option<String> {
    if let Some(rest) = rel_path.strip_prefix("crates/") {
        let dir_name = rest.split('/').next()?;
        if !dir_name.is_empty() {
            return Some(dir_name.replace('-', "_"));
        }
    }
    let parts: Vec<&str> = rel_path.split('/').collect();
    if parts.len() >= 3
        && parts[1] == "src"
        && !parts[0].is_empty()
        && !matches!(
            parts[0],
            "apps" | "src-tauri" | "craft-rig" | "research" | "tests" | "benches"
        )
    {
        return Some(parts[0].replace('-', "_"));
    }
    None
}

fn is_ui_or_tauri_source(rel_path: &str, ui_src_dir: &str) -> bool {
    rel_path.starts_with(ui_src_dir)
        || rel_path.starts_with("apps/")
        || rel_path.starts_with("src-tauri/src/")
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn build_workspace_crate_index(
    all_scanned: &BTreeMap<String, ScannedRustSource>,
) -> BTreeMap<String, CrateExportIndex> {
    let mut index: BTreeMap<String, CrateExportIndex> = BTreeMap::new();

    for (rel_path, scanned) in all_scanned {
        let Some(crate_name) = crate_ident_from_rel_path(rel_path) else {
            continue;
        };
        let entry = index.entry(crate_name).or_default();

        if let Some(file_stem) = rel_path
            .rsplit('/')
            .next()
            .and_then(|f| f.strip_suffix(".rs"))
            && file_stem != "lib"
            && file_stem != "main"
            && file_stem != "mod"
        {
            entry.exported_symbols.insert(file_stem.to_string());
        }
        let parts: Vec<&str> = rel_path.split('/').collect();
        if parts.len() >= 4 && parts.last() == Some(&"mod.rs") {
            let parent_mod = parts[parts.len() - 2];
            if parent_mod != "src" {
                entry.exported_symbols.insert(parent_mod.to_string());
            }
        }

        for sym in &scanned.declared_pub_symbols {
            entry.exported_symbols.insert(sym.clone());
        }
        extract_extra_pub_exports_and_structs(&scanned.sanitized_prod_code, entry);
    }

    index
}

fn extract_extra_pub_exports_and_structs(code: &str, out: &mut CrateExportIndex) {
    let keywords = [
        "pub struct ",
        "pub enum ",
        "pub trait ",
        "pub type ",
        "pub const ",
        "pub static ",
        "pub mod ",
        "pub fn ",
        "pub async fn ",
    ];

    for kw in keywords {
        let mut cursor = 0_usize;
        while let Some(pos) = code[cursor..].find(kw) {
            let after_kw = cursor + pos + kw.len();
            if let Some(ident) = read_leading_ident(&code[after_kw..]) {
                out.exported_symbols.insert(ident.clone());
                if kw == "pub trait " {
                    out.exported_traits.insert(ident.clone());
                }
                if kw == "pub struct "
                    && let Some(fields) =
                        parse_braced_struct_fields(&code[after_kw + ident.len()..])
                {
                    out.struct_fields.entry(ident).or_default().extend(fields);
                }
            }
            cursor = after_kw;
        }
    }

    let mut u_cursor = 0_usize;
    while let Some(pos) = code[u_cursor..].find("pub use ") {
        let stmt_start = u_cursor + pos + "pub use ".len();
        let Some(semi_rel) = code[stmt_start..].find(';') else {
            break;
        };
        let stmt = code[stmt_start..stmt_start + semi_rel].trim();
        collect_use_tree_terminal_exports(stmt, &mut out.exported_symbols);
        u_cursor = stmt_start + semi_rel + 1;
    }
}

fn collect_use_tree_terminal_exports(tree: &str, exported: &mut BTreeSet<String>) {
    if let Some(open_b) = tree.find('{')
        && let Some(close_b) = tree.rfind('}')
        && close_b > open_b
    {
        for part in split_top_level(&tree[open_b + 1..close_b], b',') {
            let trimmed = part.trim();
            if trimmed.is_empty() || trimmed == "self" || trimmed == "*" {
                continue;
            }
            collect_use_tree_terminal_exports(trimmed, exported);
        }
        return;
    }
    if let Some((_, alias)) = tree.split_once(" as ") {
        if let Some(id) = read_leading_ident(alias.trim())
            && id != "_"
        {
            exported.insert(id);
        }
    } else if let Some(last_seg) = tree.rsplit("::").next()
        && last_seg.trim() != "*"
        && last_seg.trim() != "self"
        && let Some(id) = read_leading_ident(last_seg.trim())
    {
        exported.insert(id);
    }
}

fn read_leading_ident(s: &str) -> Option<String> {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return None;
    }
    let mut end = 1_usize;
    while end < bytes.len() && is_ident_char(bytes[end]) {
        end += 1;
    }
    Some(trimmed[..end].to_string())
}

fn find_balanced_block(s: &str, open_ch: u8, close_ch: u8) -> Option<(usize, usize)> {
    let bytes = s.as_bytes();
    let open_pos = bytes.iter().position(|&b| b == open_ch)?;
    let mut depth = 0_usize;
    for (idx, &b) in bytes.iter().enumerate().skip(open_pos) {
        if b == open_ch {
            depth += 1;
        } else if b == close_ch {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some((open_pos, idx));
            }
        }
    }
    None
}

fn parse_braced_struct_fields(after_struct_name: &str) -> Option<BTreeSet<String>> {
    let mut angle_depth = 0_usize;
    let mut paren_depth = 0_usize;
    let mut open_brace_idx = None;
    for (idx, b) in after_struct_name.bytes().enumerate() {
        match b {
            b'<' => angle_depth += 1,
            b'>' => angle_depth = angle_depth.saturating_sub(1),
            b'(' if angle_depth == 0 => paren_depth += 1,
            b')' if angle_depth == 0 => paren_depth = paren_depth.saturating_sub(1),
            b';' if angle_depth == 0 && paren_depth == 0 => return None,
            b'{' if angle_depth == 0 && paren_depth == 0 => {
                open_brace_idx = Some(idx);
                break;
            }
            _ => {}
        }
    }
    let start_b = open_brace_idx?;
    let (_, close_rel) = find_balanced_block(&after_struct_name[start_b..], b'{', b'}')?;
    let body = &after_struct_name[start_b + 1..start_b + close_rel];

    let mut fields = BTreeSet::new();
    for raw_entry in split_top_level(body, b',') {
        let cleaned = strip_leading_attributes(raw_entry.trim());
        let without_vis = strip_visibility_prefix(cleaned);
        if let Some((lhs, _ty)) = without_vis.split_once(':')
            && let Some(field_id) = read_leading_ident(lhs.trim())
        {
            fields.insert(field_id);
        }
    }
    if fields.is_empty() {
        None
    } else {
        Some(fields)
    }
}

fn strip_leading_attributes(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim_start();
        if trimmed.starts_with("#[")
            && let Some((_, close_idx)) = find_balanced_block(trimmed, b'[', b']')
        {
            s = &trimmed[close_idx + 1..];
            continue;
        }
        return trimmed;
    }
}

fn strip_visibility_prefix(s: &str) -> &str {
    let trimmed = s.trim_start();
    if let Some(rest) = trimmed.strip_prefix("pub") {
        let rest_trim = rest.trim_start();
        if rest_trim.starts_with('(')
            && let Some((_, close_p)) = find_balanced_block(rest_trim, b'(', b')')
        {
            return rest_trim[close_p + 1..].trim_start();
        }
        if rest.starts_with(char::is_whitespace) {
            return rest_trim;
        }
    }
    trimmed
}

fn split_top_level(s: &str, sep: u8) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut parts = Vec::new();
    let mut angle = 0_usize;
    let mut paren = 0_usize;
    let mut brace = 0_usize;
    let mut bracket = 0_usize;
    let mut last = 0_usize;

    for (idx, &b) in bytes.iter().enumerate() {
        match b {
            b'<' => angle += 1,
            b'>' => angle = angle.saturating_sub(1),
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'{' => brace += 1,
            b'}' => brace = brace.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            _ if b == sep && angle == 0 && paren == 0 && brace == 0 && bracket == 0 => {
                parts.push(&s[last..idx]);
                last = idx + 1;
            }
            _ => {}
        }
    }
    if last <= bytes.len() {
        parts.push(&s[last..]);
    }
    parts
}

/// Strips line comments, nested block comments, and string literals across an entire `.rs` file
/// while preserving **both** production and `#[cfg(test)]` code tokens!
pub fn strip_comments_and_strings_keep_tests(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0_usize;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let mut depth = 1_usize;
            i += 2;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        // Raw string `r#"..."#`
        if bytes[i] == b'r' && i + 1 < bytes.len() && (bytes[i + 1] == b'"' || bytes[i + 1] == b'#')
        {
            let mut hashes = 0_usize;
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] == b'#' {
                hashes += 1;
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                i = j + 1;
                while i < bytes.len() {
                    if bytes[i] == b'"' {
                        let mut k = 0_usize;
                        while k < hashes && i + 1 + k < bytes.len() && bytes[i + 1 + k] == b'#' {
                            k += 1;
                        }
                        if k == hashes {
                            i += 1 + hashes;
                            break;
                        }
                    }
                    i += 1;
                }
                out.push_str("\"\"");
                continue;
            }
        }
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push_str("\"\"");
            continue;
        }
        let ch = src[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Backward-compatible entry point (audits `sanitized_prod_code`).
pub fn audit_ui_contracts_and_cross_crate_wiring(
    all_scanned: &BTreeMap<String, ScannedRustSource>,
    ui_src_dir: &str,
    retired_ui_member_tokens: &[String],
) -> UiContractAuditReport {
    let empty_raw = BTreeMap::new();
    audit_ui_contracts_with_test_blocks(
        all_scanned,
        &empty_raw,
        ui_src_dir,
        retired_ui_member_tokens,
    )
}

/// Full `v0.7` entry point auditing both production GPUI/Tauri code AND `#[cfg(test)]` / `*_tests.rs` blocks!
pub fn audit_ui_contracts_with_test_blocks(
    all_scanned: &BTreeMap<String, ScannedRustSource>,
    raw_sources: &BTreeMap<String, String>,
    ui_src_dir: &str,
    retired_ui_member_tokens: &[String],
) -> UiContractAuditReport {
    let crate_index = build_workspace_crate_index(all_scanned);
    let indexed_public_structs: usize = crate_index.values().map(|c| c.struct_fields.len()).sum();

    let mut violations = Vec::new();
    let mut scanned_ui_files = 0_usize;

    for (rel_path, scanned) in all_scanned {
        if !is_ui_or_tauri_source(rel_path, ui_src_dir) {
            continue;
        }
        scanned_ui_files += 1;
        let prod_code = &scanned.sanitized_prod_code;

        let full_code_with_tests = raw_sources
            .get(rel_path)
            .map(|raw| strip_comments_and_strings_keep_tests(raw));
        let active_full_code = full_code_with_tests
            .as_deref()
            .unwrap_or(prod_code.as_str());

        let mut retired_bare_names = BTreeSet::new();
        let compact_code: String = active_full_code
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect();
        for tok in retired_ui_member_tokens {
            let compact_tok: String = tok.chars().filter(|c| !c.is_ascii_whitespace()).collect();
            if !compact_tok.is_empty() && compact_code.contains(&compact_tok) {
                if let Some(bare) = compact_tok.strip_prefix('.') {
                    retired_bare_names.insert(bare.to_string());
                }
                violations.push(UiContractViolation {
                    file_path: rel_path.clone(),
                    kind: UiContractViolationKind::RetiredOrUnknownStructFieldAccess,
                    subject: tok.clone(),
                    detail: format!(
                        "UI/Tauri source references retired or banned member token `{tok}`"
                    ),
                });
            }
        }

        if rel_path.contains("gpui") || rel_path.starts_with(ui_src_dir) {
            audit_gpui_div_return_signatures(rel_path, prod_code, &mut violations);
            audit_gpui_test_harness_contracts(
                rel_path,
                active_full_code,
                &crate_index,
                &mut violations,
            );
        }

        // Check `use vx_*::...` across BOTH production and `#[cfg(test)]` code!
        audit_cross_crate_imports_and_struct_fields(
            rel_path,
            active_full_code,
            &crate_index,
            &retired_bare_names,
            &mut violations,
        );
    }

    UiContractAuditReport {
        scanned_ui_files,
        indexed_crates: crate_index.len(),
        indexed_public_structs,
        violations,
    }
}

fn count_standalone_ident_occurrences(code: &str, ident: &str) -> usize {
    if ident.is_empty() {
        return 0;
    }
    let bytes = code.as_bytes();
    let mut count = 0_usize;
    let mut cursor = 0_usize;
    while let Some(rel) = code[cursor..].find(ident) {
        let pos = cursor + rel;
        let end = pos + ident.len();
        let prev_ok = pos == 0 || !is_ident_char(bytes[pos - 1]);
        let next_ok = end >= bytes.len() || !is_ident_char(bytes[end]);
        if prev_ok && next_ok {
            count += 1;
        }
        cursor = end;
    }
    count
}

fn audit_gpui_test_harness_contracts(
    rel_path: &str,
    full_code: &str,
    crate_index: &BTreeMap<String, CrateExportIndex>,
    violations: &mut Vec<UiContractViolation>,
) {
    // 1. `TestAppContext` / `VisualTestContext` calling `.new(` requires `AppContext` trait in scope!
    let uses_test_cx =
        full_code.contains("TestAppContext") || full_code.contains("VisualTestContext");
    let calls_cx_new = full_code.contains(".new(");
    let imports_app_context = count_standalone_ident_occurrences(full_code, "AppContext") > 0
        || full_code.contains("gpui::*")
        || full_code.contains("prelude::*");
    if uses_test_cx && calls_cx_new && !imports_app_context {
        violations.push(UiContractViolation {
            file_path: rel_path.to_string(),
            kind: UiContractViolationKind::GpuiTestHarnessContractViolation,
            subject: "gpui::AppContext".to_string(),
            detail: "GPUI test uses `TestAppContext`/`VisualTestContext` with `.new(...)` without bringing `gpui::AppContext` trait into scope".to_string(),
        });
    }

    // 2. Unused non-trait cross-crate imports inside dedicated `*_tests.rs` files or `#[cfg(test)]` modules!
    let is_dedicated_test_file = rel_path.ends_with("_tests.rs") || rel_path.ends_with("/tests.rs");
    let test_slices: Vec<&str> = if is_dedicated_test_file {
        vec![full_code]
    } else {
        extract_cfg_test_blocks(full_code)
    };

    for slice in test_slices {
        let mut cursor = 0_usize;
        while let Some(u_rel) = slice[cursor..].find("use ") {
            let u_pos = cursor + u_rel;
            let is_pub_use = u_pos >= 4 && &slice[u_pos - 4..u_pos] == "pub ";
            if is_pub_use || (u_pos > 0 && is_ident_char(slice.as_bytes()[u_pos - 1])) {
                cursor = u_pos + 4;
                continue;
            }
            let stmt_start = u_pos + 4;
            let Some(semi_rel) = slice[stmt_start..].find(';') else {
                break;
            };
            let stmt = slice[stmt_start..stmt_start + semi_rel].trim();
            if let Some((crate_seg, _)) = stmt.split_once("::") {
                let crate_clean = crate_seg.trim().trim_start_matches("::");
                if let Some(c_idx) = crate_index.get(crate_clean) {
                    let mut terminals = BTreeSet::new();
                    collect_use_tree_terminal_exports(stmt, &mut terminals);
                    for sym in terminals {
                        // Skip traits (whose methods can be invoked without repeating the trait name)!
                        if c_idx.exported_traits.contains(&sym) {
                            continue;
                        }
                        if count_standalone_ident_occurrences(full_code, &sym) <= 1 {
                            violations.push(UiContractViolation {
                                file_path: rel_path.to_string(),
                                kind: UiContractViolationKind::GpuiTestHarnessContractViolation,
                                subject: format!("unused import `{sym}`"),
                                detail: format!(
                                    "test import `{sym}` from `{crate_clean}` is never referenced in `{rel_path}` (fails `-D warnings` on CI)"
                                ),
                            });
                        }
                    }
                }
            }
            cursor = stmt_start + semi_rel + 1;
        }
    }
}

fn extract_cfg_test_blocks(full_code: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut cursor = 0_usize;
    while let Some(pos) = full_code[cursor..].find("#[cfg(test)]") {
        let after_attr = cursor + pos + "#[cfg(test)]".len();
        if let Some((open_rel, close_rel)) =
            find_balanced_block(&full_code[after_attr..], b'{', b'}')
        {
            blocks.push(&full_code[after_attr + open_rel..=after_attr + close_rel]);
            cursor = after_attr + close_rel + 1;
        } else {
            break;
        }
    }
    blocks
}

fn audit_gpui_div_return_signatures(
    rel_path: &str,
    code: &str,
    violations: &mut Vec<UiContractViolation>,
) {
    let mut cursor = 0_usize;
    while let Some(fn_rel) = code[cursor..].find("fn ") {
        let fn_pos = cursor + fn_rel;
        if fn_pos > 0 && is_ident_char(code.as_bytes()[fn_pos - 1]) {
            cursor = fn_pos + 3;
            continue;
        }
        let after_fn = fn_pos + 3;
        let Some(fn_name) = read_leading_ident(&code[after_fn..]) else {
            cursor = after_fn;
            continue;
        };
        let sig_slice = &code[after_fn + fn_name.len()..];
        let Some(body_open_rel) = find_fn_body_open_brace(sig_slice) else {
            cursor = after_fn + fn_name.len();
            continue;
        };
        let header = &sig_slice[..body_open_rel];
        let returns_plain_div = header_returns_plain_gpui_div(header);

        let body_start = after_fn + fn_name.len() + body_open_rel;
        let Some((_, body_close_rel)) = find_balanced_block(&code[body_start..], b'{', b'}') else {
            break;
        };
        let body_inner = &code[body_start + 1..body_start + body_close_rel];

        if returns_plain_div && body_returns_top_level_stateful_id(body_inner) {
            violations.push(UiContractViolation {
                file_path: rel_path.to_string(),
                kind: UiContractViolationKind::GpuiStatefulDivReturnMismatch,
                subject: fn_name,
                detail: "function signature returns `gpui::Div` / `Div`, yet tail return expression applies top-level `.id(...)` (`Stateful<Div>`) without outer `div().child(...)` or `.into_any_element()`".to_string(),
            });
        }

        cursor = body_start + body_close_rel + 1;
    }
}

fn find_fn_body_open_brace(sig_slice: &str) -> Option<usize> {
    let mut paren = 0_usize;
    let mut angle = 0_usize;
    let bytes = sig_slice.as_bytes();
    let mut idx = 0_usize;
    while idx < bytes.len() {
        let b = bytes[idx];
        if b == b'-' && idx + 1 < bytes.len() && bytes[idx + 1] == b'>' {
            idx += 2;
            continue;
        }
        match b {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'<' if paren == 0 => angle += 1,
            b'>' if paren == 0 => angle = angle.saturating_sub(1),
            b';' if paren == 0 && angle == 0 => return None,
            b'{' if paren == 0 && angle == 0 => return Some(idx),
            _ => {}
        }
        idx += 1;
    }
    None
}

fn header_returns_plain_gpui_div(header: &str) -> bool {
    let Some((_, ret_part)) = header.split_once("->") else {
        return false;
    };
    let ret_before_where = ret_part.split("where").next().unwrap_or(ret_part).trim();
    ret_before_where == "gpui::Div" || ret_before_where == "Div"
}

fn expr_has_top_level_dot_id_without_any_element(expr: &str) -> bool {
    let compact: String = expr.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if compact.is_empty() {
        return false;
    }
    let bytes = compact.as_bytes();
    let mut paren = 0_usize;
    let mut brace = 0_usize;
    let mut bracket = 0_usize;
    let mut saw_top_level_id = false;
    let mut saw_top_level_into_any = false;

    let mut idx = 0_usize;
    while idx < bytes.len() {
        match bytes[idx] {
            b'(' => paren += 1,
            b')' => paren = paren.saturating_sub(1),
            b'{' => brace += 1,
            b'}' => brace = brace.saturating_sub(1),
            b'[' => bracket += 1,
            b']' => bracket = bracket.saturating_sub(1),
            b'.' if paren == 0 && brace == 0 && bracket == 0 => {
                let rest = &compact[idx..];
                if rest.starts_with(".id(") {
                    saw_top_level_id = true;
                } else if rest.starts_with(".into_any_element(") || rest.starts_with(".into_any(") {
                    saw_top_level_into_any = true;
                }
            }
            _ => {}
        }
        idx += 1;
    }
    saw_top_level_id && !saw_top_level_into_any
}

fn body_returns_top_level_stateful_id(body_inner: &str) -> bool {
    let stmts = split_top_level(body_inner, b';');
    let mut stateful_locals: BTreeSet<String> = BTreeSet::new();

    for stmt in &stmts[..stmts.len().saturating_sub(1)] {
        let trimmed = stmt.trim();
        if let Some(after_let) = trimmed.strip_prefix("let ") {
            let after_mut = after_let
                .trim_start()
                .strip_prefix("mut ")
                .unwrap_or(after_let.trim_start());
            if let Some((pat, rhs)) = after_mut.split_once('=') {
                let var_part = pat.split(':').next().unwrap_or(pat).trim();
                if let Some(var_name) = read_leading_ident(var_part)
                    && expr_has_top_level_dot_id_without_any_element(rhs)
                {
                    stateful_locals.insert(var_name);
                }
            }
        } else if let Some((lhs, rhs)) = trimmed.split_once('=')
            && !rhs.starts_with('=')
            && let Some(var_name) = read_leading_ident(lhs.trim())
            && expr_has_top_level_dot_id_without_any_element(rhs)
        {
            stateful_locals.insert(var_name);
        } else if let Some(ret_expr) = trimmed.strip_prefix("return ")
            && tail_expr_is_stateful(ret_expr, &stateful_locals)
        {
            return true;
        }
    }

    let Some(tail_raw) = stmts.last() else {
        return false;
    };
    let tail = tail_raw.trim();
    let tail_unwrapped = tail.strip_prefix("return ").unwrap_or(tail).trim();
    tail_expr_is_stateful(tail_unwrapped, &stateful_locals)
}

fn tail_expr_is_stateful(tail_expr: &str, stateful_locals: &BTreeSet<String>) -> bool {
    if expr_has_top_level_dot_id_without_any_element(tail_expr) {
        return true;
    }
    if let Some(leading_var) = read_leading_ident(tail_expr)
        && stateful_locals.contains(&leading_var)
    {
        let rest = tail_expr.trim_start()[leading_var.len()..].trim_start();
        if rest.is_empty()
            || (rest.starts_with('.')
                && !rest.contains(".into_any_element(")
                && !rest.contains(".into_any("))
        {
            return true;
        }
    }
    false
}

fn audit_cross_crate_imports_and_struct_fields(
    rel_path: &str,
    code: &str,
    crate_index: &BTreeMap<String, CrateExportIndex>,
    already_flagged_retired_fields: &BTreeSet<String>,
    violations: &mut Vec<UiContractViolation>,
) {
    let mut cursor = 0_usize;
    while let Some(u_rel) = code[cursor..].find("use ") {
        let u_pos = cursor + u_rel;
        if u_pos > 0 && is_ident_char(code.as_bytes()[u_pos - 1]) {
            cursor = u_pos + 4;
            continue;
        }
        let stmt_start = u_pos + 4;
        let Some(semi_rel) = code[stmt_start..].find(';') else {
            break;
        };
        let stmt = code[stmt_start..stmt_start + semi_rel].trim();
        verify_use_statement_against_crates(rel_path, stmt, crate_index, violations);
        cursor = stmt_start + semi_rel + 1;
    }

    let typed_vars = collect_explicitly_typed_cross_crate_vars(code, crate_index);
    for (var_name, (crate_name, struct_name)) in &typed_vars {
        let Some(c_idx) = crate_index.get(crate_name) else {
            continue;
        };
        let Some(valid_fields) = c_idx.struct_fields.get(struct_name) else {
            continue;
        };
        let needle = format!("{var_name}.");
        let mut f_cur = 0_usize;
        while let Some(hit_rel) = code[f_cur..].find(&needle) {
            let hit_pos = f_cur + hit_rel;
            let prev_is_ident = hit_pos > 0 && is_ident_char(code.as_bytes()[hit_pos - 1]);
            let after_dot = hit_pos + needle.len();
            if !prev_is_ident && let Some(member) = read_leading_ident(&code[after_dot..]) {
                let after_member = code[after_dot + member.len()..].trim_start();
                if !after_member.starts_with('(')
                    && !valid_fields.contains(&member)
                    && !already_flagged_retired_fields.contains(&member)
                {
                    violations.push(UiContractViolation {
                        file_path: rel_path.to_string(),
                        kind: UiContractViolationKind::RetiredOrUnknownStructFieldAccess,
                        subject: format!("{var_name}.{member}"),
                        detail: format!(
                            "`{var_name}` has type `{crate_name}::{struct_name}`, which declares fields {:?} (missing `{member}`)",
                            valid_fields
                        ),
                    });
                }
            }
            f_cur = after_dot;
        }
    }
}

fn verify_use_statement_against_crates(
    rel_path: &str,
    stmt: &str,
    crate_index: &BTreeMap<String, CrateExportIndex>,
    violations: &mut Vec<UiContractViolation>,
) {
    let Some((crate_seg, rest)) = stmt.split_once("::") else {
        return;
    };
    let crate_clean = crate_seg.trim().trim_start_matches("::");
    let Some(c_idx) = crate_index.get(crate_clean) else {
        return;
    };
    if c_idx.exported_symbols.is_empty() {
        return;
    }

    let mut symbols_to_check = Vec::new();
    let rest_trim = rest.trim();
    if let Some(open_b) = rest_trim.strip_prefix('{') {
        if let Some(close_idx) = open_b.rfind('}') {
            // Top-level comma split preserves nested `reperform::{self, Performance}` braces!
            for item in split_top_level(&open_b[..close_idx], b',') {
                let first_seg = item
                    .trim()
                    .split("::")
                    .next()
                    .unwrap_or("")
                    .split(" as ")
                    .next()
                    .unwrap_or("")
                    .trim();
                if !first_seg.is_empty() && first_seg != "self" && first_seg != "*" {
                    symbols_to_check.push(first_seg.to_string());
                }
            }
        }
    } else {
        let first_seg = rest_trim
            .split("::")
            .next()
            .unwrap_or("")
            .split(" as ")
            .next()
            .unwrap_or("")
            .trim();
        if !first_seg.is_empty() && first_seg != "self" && first_seg != "*" {
            symbols_to_check.push(first_seg.to_string());
        }
    }

    for sym in symbols_to_check {
        if !c_idx.exported_symbols.contains(&sym) {
            violations.push(UiContractViolation {
                file_path: rel_path.to_string(),
                kind: UiContractViolationKind::BrokenCrossCrateSymbolImport,
                subject: format!("{crate_clean}::{sym}"),
                detail: format!(
                    "symbol `{sym}` not found among public exports/modules of crate `{crate_clean}`"
                ),
            });
        }
    }
}

fn collect_explicitly_typed_cross_crate_vars(
    code: &str,
    crate_index: &BTreeMap<String, CrateExportIndex>,
) -> BTreeMap<String, (String, String)> {
    let mut map = BTreeMap::new();
    let bytes = code.as_bytes();
    let mut idx = 0_usize;

    while idx < bytes.len() {
        if bytes[idx] == b':'
            && (idx + 1 >= bytes.len() || bytes[idx + 1] != b':')
            && (idx == 0 || bytes[idx - 1] != b':')
        {
            let left = code[..idx].trim_end();
            if let Some(var_name) = rfind_trailing_ident(left) {
                let mut rhs = code[idx + 1..].trim_start();
                while let Some(stripped) = rhs
                    .strip_prefix('&')
                    .or_else(|| rhs.strip_prefix("mut "))
                    .or_else(|| strip_leading_lifetime(rhs))
                {
                    rhs = stripped.trim_start();
                }
                if let Some(crate_id) = read_leading_ident(rhs)
                    && crate_index.contains_key(&crate_id)
                {
                    let after_crate = rhs[crate_id.len()..].trim_start();
                    if let Some(after_colons) = after_crate.strip_prefix("::") {
                        let mut seg_cursor = after_colons.trim_start();
                        let mut last_ident = None;
                        while let Some(seg_id) = read_leading_ident(seg_cursor) {
                            let next_s = seg_cursor[seg_id.len()..].trim_start();
                            last_ident = Some(seg_id);
                            if let Some(more) = next_s.strip_prefix("::") {
                                seg_cursor = more.trim_start();
                            } else {
                                break;
                            }
                        }
                        if let Some(struct_id) = last_ident
                            && crate_index[&crate_id]
                                .struct_fields
                                .contains_key(&struct_id)
                        {
                            map.insert(var_name, (crate_id, struct_id));
                        }
                    }
                }
            }
        }
        idx += 1;
    }
    map
}

fn rfind_trailing_ident(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || !is_ident_char(*bytes.last()?) {
        return None;
    }
    let mut start = bytes.len() - 1;
    while start > 0 && is_ident_char(bytes[start - 1]) {
        start -= 1;
    }
    if !(bytes[start].is_ascii_alphabetic() || bytes[start] == b'_') {
        return None;
    }
    Some(s[start..].to_string())
}

fn strip_leading_lifetime(s: &str) -> Option<&str> {
    let rest = s.strip_prefix('\'')?;
    let bytes = rest.as_bytes();
    if bytes.is_empty() || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return None;
    }
    let mut end = 1_usize;
    while end < bytes.len() && is_ident_char(bytes[end]) {
        end += 1;
    }
    Some(&rest[end..])
}
