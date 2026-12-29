// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Project-Agnostic Executable-Code Byte Lock & Four-Station Physical Write Cages (`v1.0.0`).
//!
//! Enforces physical capability boundaries across the four model stations:
//! - `Station1XRayScout` (`gemini-4-hydrogen`): Zero `.rs` file edits and zero Cargo compiles;
//!   builds read-only structural blueprints and defect cards.
//! - `Station2CagedDocClerk` (`gemini-helium`): Updates `///` docstrings and comment clarity under
//!   an exact compiled-token hash lock (`executable_code_sha256(before) == executable_code_sha256(after)`).
//! - `Station3OutsideWallStressTester` (`gemini-4-neon`): Zero edits to `src/*.rs`; confined
//!   strictly to standalone `<crate_dir>/tests/craftrig_stress_*.rs` integration suites.
//! - `Station4MasterArchitectSurgeon` (`gemini-4-carbon`): Sole station authorized to edit
//!   executable `src/*.rs` production code, peel stateful monoliths outside-in, and sync twins.

use crate::sha256::sha256_hex;
use std::path::Path;

/// Maximum lines permitted in a Station 3 standalone stress-test file so test compilation remains
/// fast and bounded inside `< 4 GiB` RAM containers.
pub const STATION3_MAX_STRESS_TEST_LINES: usize = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationRole {
    Station1XRayScout,
    Station2CagedDocClerk,
    Station3OutsideWallStressTester,
    Station4MasterArchitectSurgeon,
}

impl StationRole {
    pub fn station_number(self) -> u8 {
        match self {
            Self::Station1XRayScout => 1,
            Self::Station2CagedDocClerk => 2,
            Self::Station3OutsideWallStressTester => 3,
            Self::Station4MasterArchitectSurgeon => 4,
        }
    }

    pub fn canonical_label(self) -> &'static str {
        match self {
            Self::Station1XRayScout => "Station1_XRayScout_ReadOnly",
            Self::Station2CagedDocClerk => "Station2_CagedDocClerk_ZeroRomMutation",
            Self::Station3OutsideWallStressTester => "Station3_OutsideWallStressTester_TestsOnly",
            Self::Station4MasterArchitectSurgeon => "Station4_MasterArchitectSurgeon_SoleSrcEditor",
        }
    }

    pub fn parse_flag(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "1" | "station1" | "scout" | "xray" | "hydrogen" => Some(Self::Station1XRayScout),
            "2" | "station2" | "doc" | "docs" | "clerk" | "helium" => {
                Some(Self::Station2CagedDocClerk)
            }
            "3" | "station3" | "stress" | "tests" | "neon" => {
                Some(Self::Station3OutsideWallStressTester)
            }
            "4" | "station4" | "architect" | "surgeon" | "carbon" => {
                Some(Self::Station4MasterArchitectSurgeon)
            }
            _ => None,
        }
    }
}

/// Maps a Gemini model identifier directly to the model's highest permitted physical station.
/// Unknown or unapproved identifiers default conservatively to read-only `Station1XRayScout`.
pub fn station_for_model_id(model_id: &str) -> StationRole {
    let lower = model_id
        .trim()
        .trim_start_matches("models/")
        .to_ascii_lowercase();
    if lower.contains("flash") || lower.contains("argon") {
        return StationRole::Station1XRayScout;
    }
    if lower.contains("carbon") {
        StationRole::Station4MasterArchitectSurgeon
    } else if lower.contains("neon") {
        StationRole::Station3OutsideWallStressTester
    } else if lower.contains("helium") {
        StationRole::Station2CagedDocClerk
    } else {
        StationRole::Station1XRayScout
    }
}

fn is_rust_punct_delimiter(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b';' | b',')
}

fn push_collapsed_space(out: &mut Vec<u8>) {
    if let Some(&last) = out.last()
        && last != b' '
        && !is_rust_punct_delimiter(last)
    {
        out.push(b' ');
    }
}

/// Checks whether `bytes[pos..]` starts a Rust raw string literal (`r"..."`, `r#"..."#`,
/// `br#"..."#`, `cr#"..."#`) and returns `(prefix_len_to_opening_quote, pound_count)`.
/// Returns `None` on raw identifiers such as `r#type` where `#` is not followed by `"`.
fn detect_raw_string_prefix(bytes: &[u8], pos: usize) -> Option<(usize, usize)> {
    let n = bytes.len();
    if pos >= n {
        return None;
    }
    let r_offset = if bytes[pos] == b'r' {
        0_usize
    } else if (bytes[pos] == b'b' || bytes[pos] == b'c') && pos + 1 < n && bytes[pos + 1] == b'r' {
        1_usize
    } else {
        return None;
    };
    if pos > 0 {
        let prev = bytes[pos - 1];
        if prev.is_ascii_alphanumeric() || prev == b'_' {
            return None;
        }
    }
    let mut cursor = pos + r_offset + 1;
    let mut pounds = 0_usize;
    while cursor < n && bytes[cursor] == b'#' {
        pounds += 1;
        cursor += 1;
    }
    if cursor < n && bytes[cursor] == b'"' {
        Some((cursor - pos + 1, pounds))
    } else {
        None
    }
}

/// Checks whether `bytes[pos..]` is a character literal (`'a'`, `'\n'`, `'\x7f'`, `'\u{1234}'`)
/// rather than a lifetime label (`'a`, `'static`, `'_`). Returns the byte index right after the
/// closing `'` when a valid character literal is present.
fn scan_char_literal_end(bytes: &[u8], quote_pos: usize) -> Option<usize> {
    let n = bytes.len();
    if quote_pos + 2 >= n || bytes[quote_pos] != b'\'' {
        return None;
    }
    if quote_pos > 0 {
        let prev = bytes[quote_pos - 1];
        if prev.is_ascii_alphanumeric() || prev == b'_' {
            return None;
        }
    }
    let next = bytes[quote_pos + 1];
    if next == b'\\' {
        let mut cursor = quote_pos + 2;
        if cursor >= n {
            return None;
        }
        if bytes[cursor] == b'u' && cursor + 1 < n && bytes[cursor + 1] == b'{' {
            cursor += 2;
            while cursor < n && bytes[cursor] != b'}' && bytes[cursor] != b'\n' {
                cursor += 1;
            }
            if cursor + 1 < n && bytes[cursor] == b'}' && bytes[cursor + 1] == b'\'' {
                return Some(cursor + 2);
            }
            return None;
        }
        if bytes[cursor] == b'x' && cursor + 3 < n && bytes[cursor + 3] == b'\'' {
            return Some(cursor + 4);
        }
        if cursor + 1 < n && bytes[cursor + 1] == b'\'' {
            return Some(cursor + 2);
        }
        None
    } else if next != b'\'' && next != b'\n' && next != b'\r' {
        let s = std::str::from_utf8(&bytes[quote_pos + 1..]).ok()?;
        let first_ch = s.chars().next()?;
        let after_ch = quote_pos + 1 + first_ch.len_utf8();
        if after_ch < n && bytes[after_ch] == b'\'' {
            Some(after_ch + 1)
        } else {
            None
        }
    } else {
        None
    }
}

/// Strips all Rust comments (`//`, `///`, `//!`, and nested `/* ... */`) and normalizes
/// surrounding ASCII whitespace while preserving every executable Rust code token, attribute,
/// character literal, normal string literal, byte/C string literal, and raw string literal
/// byte-for-byte.
///
/// NOTE: `#[doc = "..."]` macro attributes are intentionally preserved as attributes so Station 2
/// writes standard `///` / `//!` doc comments and cannot smuggle procedural attributes.
pub fn strip_rust_comments_preserving_code_tokens(src: &str) -> String {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut out: Vec<u8> = Vec::with_capacity(n);
    let mut i = 0_usize;

    while i < n {
        // 1. Line comments (`//`, `///`, `//!`)
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            push_collapsed_space(&mut out);
            continue;
        }

        // 2. Nested block comments (`/* ... */`)
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let mut depth = 1_usize;
            i += 2;
            while i < n && depth > 0 {
                if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < n && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            push_collapsed_space(&mut out);
            continue;
        }

        // 3. Raw string literals (`r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`)
        if let Some((prefix_len, pounds)) = detect_raw_string_prefix(bytes, i) {
            let end_prefix = i + prefix_len;
            out.extend_from_slice(&bytes[i..end_prefix]);
            i = end_prefix;
            while i < n {
                out.push(bytes[i]);
                if bytes[i] == b'"' {
                    let mut matched_pounds = 0_usize;
                    while matched_pounds < pounds
                        && i + 1 + matched_pounds < n
                        && bytes[i + 1 + matched_pounds] == b'#'
                    {
                        matched_pounds += 1;
                    }
                    if matched_pounds == pounds {
                        for k in 0..pounds {
                            out.push(bytes[i + 1 + k]);
                        }
                        i += 1 + pounds;
                        break;
                    }
                }
                i += 1;
            }
            continue;
        }

        // 4. Byte or C character literal (`b'x'`)
        if bytes[i] == b'b'
            && i + 1 < n
            && bytes[i + 1] == b'\''
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'))
            && let Some(end_idx) = scan_char_literal_end(bytes, i + 1)
        {
            out.extend_from_slice(&bytes[i..end_idx]);
            i = end_idx;
            continue;
        }

        // 5. Normal character literal (`'x'`, `'\''`, `'\u{...}'`)
        if bytes[i] == b'\''
            && let Some(end_idx) = scan_char_literal_end(bytes, i)
        {
            out.extend_from_slice(&bytes[i..end_idx]);
            i = end_idx;
            continue;
        }

        // 6. Standard / byte / C string literal (`"..."`, `b"..."`, `c"..."`)
        if bytes[i] == b'"' {
            out.push(b'"');
            i += 1;
            while i < n {
                let b = bytes[i];
                out.push(b);
                if b == b'\\' && i + 1 < n {
                    out.push(bytes[i + 1]);
                    i += 2;
                    continue;
                }
                i += 1;
                if b == b'"' {
                    break;
                }
            }
            continue;
        }

        // 7. Collapse ASCII whitespace outside literals
        if bytes[i].is_ascii_whitespace() {
            push_collapsed_space(&mut out);
            i += 1;
            continue;
        }

        if is_rust_punct_delimiter(bytes[i]) && out.last() == Some(&b' ') {
            out.pop();
        }
        out.push(bytes[i]);
        i += 1;
    }

    while out.last() == Some(&b' ') {
        out.pop();
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Computes the SHA-256 fingerprint of all executable Rust code tokens in `src`, ignoring pure
/// line/block comments and non-semantic whitespace reflow.
pub fn executable_code_sha256(src: &str) -> String {
    let stripped = strip_rust_comments_preserving_code_tokens(src);
    sha256_hex(stripped.as_bytes())
}

fn contains_standalone_neuter_pronoun(comment_text: &str) -> bool {
    let bytes = comment_text.as_bytes();
    let n = bytes.len();
    let mut i = 0_usize;
    while i < n {
        if bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < n
                && (bytes[i].is_ascii_alphabetic()
                    || (bytes[i] == b'\'' && i + 1 < n && bytes[i + 1].is_ascii_alphabetic()))
            {
                i += 1;
            }
            let word = comment_text[start..i].to_ascii_lowercase();
            if matches!(
                word.as_str(),
                concat!("i", "t")
                    | concat!("i", "ts")
                    | concat!("i", "t's")
                    | concat!("i", "tself")
            ) {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

/// Scans only Rust comments (`//`, `///`, `//!`, `/* ... */`) and returns 1-based line numbers
/// where standalone third-person neuter pronoun tokens appear.
pub fn find_neuter_pronoun_comment_lines(src: &str) -> Vec<usize> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0_usize;
    let mut line_1based = 1_usize;
    let mut hits: Vec<usize> = Vec::new();

    while i < n {
        if bytes[i] == b'\n' {
            line_1based += 1;
            i += 1;
            continue;
        }
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            let comment_line = line_1based;
            let start = i + 2;
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            if contains_standalone_neuter_pronoun(&src[start..i]) && !hits.contains(&comment_line) {
                hits.push(comment_line);
            }
            continue;
        }
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let mut depth = 1_usize;
            i += 2;
            let mut seg_start = i;
            let mut seg_line = line_1based;
            while i < n && depth > 0 {
                if bytes[i] == b'\n' {
                    if contains_standalone_neuter_pronoun(&src[seg_start..i])
                        && !hits.contains(&seg_line)
                    {
                        hits.push(seg_line);
                    }
                    line_1based += 1;
                    i += 1;
                    seg_start = i;
                    seg_line = line_1based;
                } else if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < n && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    if depth == 0
                        && contains_standalone_neuter_pronoun(&src[seg_start..i])
                        && !hits.contains(&seg_line)
                    {
                        hits.push(seg_line);
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if let Some((prefix_len, pounds)) = detect_raw_string_prefix(bytes, i) {
            i += prefix_len;
            while i < n {
                if bytes[i] == b'\n' {
                    line_1based += 1;
                } else if bytes[i] == b'"' {
                    let mut matched = 0_usize;
                    while matched < pounds && i + 1 + matched < n && bytes[i + 1 + matched] == b'#'
                    {
                        matched += 1;
                    }
                    if matched == pounds {
                        i += 1 + pounds;
                        break;
                    }
                }
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'\''
            && let Some(end_idx) = scan_char_literal_end(bytes, i)
        {
            i = end_idx;
            continue;
        }
        if bytes[i] == b'"' {
            i += 1;
            while i < n {
                if bytes[i] == b'\n' {
                    line_1based += 1;
                }
                if bytes[i] == b'\\' && i + 1 < n {
                    if bytes[i + 1] == b'\n' {
                        line_1based += 1;
                    }
                    i += 2;
                    continue;
                }
                let ch = bytes[i];
                i += 1;
                if ch == b'"' {
                    break;
                }
            }
            continue;
        }
        i += 1;
    }
    hits
}

/// Scans production lines (stopping at `#[cfg(test)]`) for undocumented public items (`pub fn`,
/// `pub struct`, `pub enum`, `pub trait`) to feed Station 2 (`CagedDocClerk`).
pub fn scan_undocumented_public_items(src: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = Vec::new();
    for (idx, raw_line) in lines.iter().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }
        let is_pub_decl = trimmed.starts_with("pub fn ")
            || trimmed.starts_with("pub const fn ")
            || trimmed.starts_with("pub struct ")
            || trimmed.starts_with("pub enum ")
            || trimmed.starts_with("pub trait ");
        if !is_pub_decl {
            continue;
        }
        let mut cursor = idx;
        let mut has_doc = false;
        while cursor > 0 {
            cursor -= 1;
            let prev = lines[cursor].trim();
            if prev.starts_with("///") || prev.starts_with("#[doc") {
                has_doc = true;
                break;
            }
            if prev.starts_with("#[") {
                continue;
            }
            break;
        }
        if !has_doc {
            let sig = trimmed
                .split('{')
                .next()
                .unwrap_or(trimmed)
                .trim()
                .chars()
                .take(96)
                .collect::<String>();
            out.push((idx + 1, sig));
        }
    }
    out
}

/// Scans production lines for public function signatures accepting floating-point (`f32`, `f64`),
/// byte-slice (`[u8]`), or sample-rate/count (`u32`, `usize`) inputs suitable for Station 3
/// (`OutsideWallStressTester`) adversarial boundary testing.
pub fn scan_stress_testable_public_entrypoints(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (idx, raw_line) in src.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }
        if (trimmed.starts_with("pub fn ") || trimmed.starts_with("pub const fn "))
            && (trimmed.contains("f32")
                || trimmed.contains("f64")
                || trimmed.contains("[u8]")
                || trimmed.contains("usize")
                || trimmed.contains("u32"))
        {
            let sig = trimmed
                .split('{')
                .next()
                .unwrap_or(trimmed)
                .trim()
                .chars()
                .take(110)
                .collect::<String>();
            out.push((idx + 1, sig));
        }
    }
    out
}

fn is_safe_relative_rs_path(rel_path: &str) -> bool {
    let clean = rel_path.trim().replace('\\', "/");
    if clean.is_empty() || clean.starts_with('/') || clean.contains("..") || !clean.ends_with(".rs")
    {
        return false;
    }
    for forbidden in [
        ".github/",
        "craft-rig/",
        "scripts/",
        "docs/",
        "public/",
        "node_modules/",
    ] {
        if clean.starts_with(forbidden) {
            return false;
        }
    }
    true
}

/// Verifies a proposed candidate write set against the physical write cage of `station`:
/// - Station 1: rejects ALL `.rs` candidate writes (`0` source writes).
/// - Station 2: permits strictly 1 file (`== target_file`), requires `original_target_source` to
///   exist, enforces `executable_code_sha256(before) == executable_code_sha256(after)`, and
///   prevents introducing neuter comment pronouns when `forbid_neuter_pronouns` is enabled.
/// - Station 3: rejects ALL `src/` paths; permits strictly 1 standalone
///   `<crate_dir>/tests/craftrig_stress_<slug>.rs` file (`<= 240` lines, `#![forbid(unsafe_code)]`).
/// - Station 4: permits `target_file` plus cohesive sibling `.rs` module(s) inside `target_file`'s
///   parent directory (or `allowed_twin_counterpart` during twin-mirror synchronization).
pub fn verify_station_write_cage(
    station: StationRole,
    target_file: &str,
    original_target_source: Option<&str>,
    candidate_writes: &[(String, String)],
    forbid_neuter_pronouns: bool,
    allowed_twin_counterpart: Option<&str>,
) -> Result<(), String> {
    match station {
        StationRole::Station1XRayScout => {
            if candidate_writes.is_empty() {
                Ok(())
            } else {
                Err(format!(
                    "STATION_1_CAGE_VIOLATION: Station 1 (`XRayScout`) is strictly read-only (`0` `.rs` writes allowed; attempted {} file write(s))",
                    candidate_writes.len()
                ))
            }
        }
        StationRole::Station2CagedDocClerk => {
            if candidate_writes.len() != 1 {
                return Err(format!(
                    "STATION_2_CAGE_VIOLATION: Station 2 (`CagedDocClerk`) must emit strictly 1 target `.rs` file (got {})",
                    candidate_writes.len()
                ));
            }
            let (cand_path, cand_body) = &candidate_writes[0];
            let norm_cand = cand_path.trim().replace('\\', "/");
            let norm_target = target_file.trim().replace('\\', "/");
            if !is_safe_relative_rs_path(&norm_cand) || norm_cand != norm_target {
                return Err(format!(
                    "STATION_2_CAGE_VIOLATION: path `{norm_cand}` does not match locked target `{norm_target}`"
                ));
            }
            let Some(before_src) = original_target_source else {
                return Err(
                    "STATION_2_CAGE_VIOLATION: Station 2 cannot create new `.rs` files".to_string(),
                );
            };
            let before_code_sha = executable_code_sha256(before_src);
            let after_code_sha = executable_code_sha256(cand_body);
            if before_code_sha != after_code_sha {
                return Err(format!(
                    "STATION_2_ROM_MUTATION_REJECTED: compiled executable Rust tokens changed (`before={}` != `after={}`); Station 2 may edit comments and `///` docstrings only",
                    &before_code_sha[..16],
                    &after_code_sha[..16]
                ));
            }
            if forbid_neuter_pronouns {
                let before_pronouns = find_neuter_pronoun_comment_lines(before_src).len();
                let after_lines = find_neuter_pronoun_comment_lines(cand_body);
                if after_lines.len() > before_pronouns
                    || (!after_lines.is_empty() && before_pronouns > 0)
                {
                    return Err(format!(
                        "STATION_2_NOUN_CLARITY_REJECTED: comment lines {:?} still contain neuter pronouns; name explicit nouns instead",
                        after_lines
                    ));
                }
            }
            Ok(())
        }
        StationRole::Station3OutsideWallStressTester => {
            if candidate_writes.len() != 1 {
                return Err(format!(
                    "STATION_3_CAGE_VIOLATION: Station 3 (`OutsideWallStressTester`) must emit strictly 1 standalone integration test file (got {})",
                    candidate_writes.len()
                ));
            }
            let (cand_path, cand_body) = &candidate_writes[0];
            let norm = cand_path.trim().replace('\\', "/");
            if !is_safe_relative_rs_path(&norm) {
                return Err(format!(
                    "STATION_3_CAGE_VIOLATION: unsafe relative path `{norm}`"
                ));
            }
            if norm.contains("/src/") || norm.starts_with("src/") {
                return Err(format!(
                    "STATION_3_SRC_WRITE_BLOCKED: Station 3 is physically barred from editing `src/` production file `{norm}`"
                ));
            }
            let file_name = Path::new(&norm)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            let parent_name = Path::new(&norm)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if parent_name != "tests"
                || !file_name.starts_with("craftrig_stress_")
                || !file_name.ends_with(".rs")
            {
                return Err(format!(
                    "STATION_3_CAGE_VIOLATION: path `{norm}` must be `<crate_dir>/tests/craftrig_stress_<slug>.rs`"
                ));
            }
            let target_crate_prefix = target_file
                .trim()
                .replace('\\', "/")
                .split("/src/")
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .to_string();
            let expected_prefix = if target_crate_prefix.is_empty() {
                "tests/craftrig_stress_".to_string()
            } else {
                format!("{target_crate_prefix}/tests/craftrig_stress_")
            };
            if !norm.starts_with(&expected_prefix) {
                return Err(format!(
                    "STATION_3_CAGE_VIOLATION: `{norm}` does not reside under target crate prefix `{expected_prefix}`"
                ));
            }
            let line_count = cand_body.lines().count();
            if line_count > STATION3_MAX_STRESS_TEST_LINES {
                return Err(format!(
                    "STATION_3_SIZE_CAP_EXCEEDED: `{norm}` has {line_count} lines (max {STATION3_MAX_STRESS_TEST_LINES} lines)"
                ));
            }
            if cand_body.contains("unsafe ") || cand_body.contains("unsafe{") {
                return Err(format!(
                    "STATION_3_UNSAFE_REJECTED: `{norm}` must remain 100% safe Rust"
                ));
            }
            Ok(())
        }
        StationRole::Station4MasterArchitectSurgeon => {
            if candidate_writes.is_empty() || candidate_writes.len() > 3 {
                return Err(format!(
                    "STATION_4_CAGE_VIOLATION: Station 4 slice must emit 1..=3 complete `.rs` files (got {})",
                    candidate_writes.len()
                ));
            }
            let norm_target = target_file.trim().replace('\\', "/");
            let target_parent = Path::new(&norm_target).parent();
            let norm_twin = allowed_twin_counterpart.map(|t| t.trim().replace('\\', "/"));
            let mut touches_target = false;
            for (cand_path, _) in candidate_writes {
                let norm = cand_path.trim().replace('\\', "/");
                if !is_safe_relative_rs_path(&norm) {
                    return Err(format!(
                        "STATION_4_CAGE_VIOLATION: disallowed write path `{norm}`"
                    ));
                }
                if norm == norm_target {
                    touches_target = true;
                    continue;
                }
                if norm_twin.as_deref() == Some(norm.as_str()) {
                    continue;
                }
                let cand_parent = Path::new(&norm).parent();
                if target_parent.is_none() || cand_parent != target_parent {
                    return Err(format!(
                        "STATION_4_CAGE_VIOLATION: sibling spoke `{norm}` escapes target directory of `{norm_target}`"
                    ));
                }
            }
            if !touches_target {
                return Err(format!(
                    "STATION_4_CAGE_VIOLATION: candidate set omitted primary target `{norm_target}`"
                ));
            }
            Ok(())
        }
    }
}
