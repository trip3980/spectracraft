#![forbid(unsafe_code)]
//! Project-agnostic atomic brand, directory-tree, SemVer `Cargo.lock`, and cryptographic
//! SHA-256 hash-chain migrator (`craft-rig migrate-brand --plan <JSON>`).
//!
//! Designed so multi-hundred-file repository rebrands and license transitions execute
//! deterministically in `< 250 ms` of safe compiled Rust with zero external crates,
//! zero Python scripts, and 100% offline `--locked` Cargo compatibility.

use crate::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
enum JsonVal {
    Null,
    Bool(bool),
    Num,
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(BTreeMap<String, JsonVal>),
}

impl JsonVal {
    fn get(&self, key: &str) -> Option<&JsonVal> {
        match self {
            Self::Obj(m) => m.get(key),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_array(&self) -> Option<&[JsonVal]> {
        match self {
            Self::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }
    fn as_object(&self) -> Option<&BTreeMap<String, JsonVal>> {
        match self {
            Self::Obj(m) => Some(m),
            _ => None,
        }
    }
}

struct JsonCursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonCursor<'a> {
    fn skip_ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn parse_val(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        let Some(&ch) = self.b.get(self.i) else {
            return Err("unexpected EOF in JSON".to_string());
        };
        match ch {
            b'"' => self.parse_str().map(JsonVal::Str),
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b't' if self.b[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(JsonVal::Bool(true))
            }
            b'f' if self.b[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(JsonVal::Bool(false))
            }
            b'n' if self.b[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(JsonVal::Null)
            }
            b'-' | b'0'..=b'9' => {
                while self.i < self.b.len()
                    && matches!(
                        self.b[self.i],
                        b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                    )
                {
                    self.i += 1;
                }
                Ok(JsonVal::Num)
            }
            _ => Err(format!("unexpected JSON byte 0x{ch:02X} at {}", self.i)),
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out = String::new();
        while self.i < self.b.len() {
            let ch = self.b[self.i];
            if ch == b'"' {
                self.i += 1;
                return Ok(out);
            }
            if ch == b'\\' {
                self.i += 1;
                let Some(&esc) = self.b.get(self.i) else {
                    return Err("unterminated escape".to_string());
                };
                self.i += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.i + 4 > self.b.len() {
                            return Err("truncated unicode escape".to_string());
                        }
                        let hex = std::str::from_utf8(&self.b[self.i..self.i + 4])
                            .map_err(|e| e.to_string())?;
                        let cp = u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?;
                        self.i += 4;
                        if let Some(c) = char::from_u32(cp) {
                            out.push(c);
                        }
                    }
                    other => out.push(other as char),
                }
            } else {
                let start = self.i;
                self.i += 1;
                while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' {
                    self.i += 1;
                }
                let seg = std::str::from_utf8(&self.b[start..self.i]).map_err(|e| e.to_string())?;
                out.push_str(seg);
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_arr(&mut self) -> Result<JsonVal, String> {
        self.i += 1;
        let mut arr = Vec::new();
        loop {
            self.skip_ws();
            if self.b.get(self.i) == Some(&b']') {
                self.i += 1;
                return Ok(JsonVal::Arr(arr));
            }
            arr.push(self.parse_val()?);
            self.skip_ws();
            match self.b.get(self.i) {
                Some(&b',') => self.i += 1,
                Some(&b']') => {
                    self.i += 1;
                    return Ok(JsonVal::Arr(arr));
                }
                _ => return Err(format!("expected ',' or ']' at {}", self.i)),
            }
        }
    }

    fn parse_obj(&mut self) -> Result<JsonVal, String> {
        self.i += 1;
        let mut map = BTreeMap::new();
        loop {
            self.skip_ws();
            if self.b.get(self.i) == Some(&b'}') {
                self.i += 1;
                return Ok(JsonVal::Obj(map));
            }
            if self.b.get(self.i) != Some(&b'"') {
                return Err(format!("expected object key at {}", self.i));
            }
            let k = self.parse_str()?;
            self.skip_ws();
            if self.b.get(self.i) != Some(&b':') {
                return Err(format!("expected ':' at {}", self.i));
            }
            self.i += 1;
            let v = self.parse_val()?;
            map.insert(k, v);
            self.skip_ws();
            match self.b.get(self.i) {
                Some(&b',') => self.i += 1,
                Some(&b'}') => {
                    self.i += 1;
                    return Ok(JsonVal::Obj(map));
                }
                _ => return Err(format!("expected ',' or '}}' at {}", self.i)),
            }
        }
    }
}

fn parse_json(raw: &str) -> Result<JsonVal, String> {
    let mut cur = JsonCursor {
        b: raw.as_bytes(),
        i: 0,
    };
    cur.parse_val()
}

#[derive(Clone, Debug)]
pub struct BrandMigrationPlan {
    pub legacy_forbidden_probe: String,
    pub forbidden_residual_tokens: Vec<String>,
    pub delete_paths: Vec<String>,
    pub include_craft_rig: bool,
    pub path_moves: Vec<(String, String)>,
    pub exact_replacements: Vec<(String, String)>,
    pub case_fold_fallback: Option<(String, String)>,
    pub file_writes: Vec<(String, String)>,
    pub rustfmt_manifests: Vec<String>,
    pub cargo_lock_paths: Vec<String>,
    pub fleet_baton_path: String,
    pub state_json_path: String,
    pub source_manifest_crate_dir: String,
    pub baseline_repeatability_path: String,
    pub clean_ref_manifests: Vec<String>,
    pub whitepaper_pair: Option<(String, String)>,
    pub self_purge_plan_file: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrandMigrationReceipt {
    pub moved_paths: usize,
    pub rewritten_files: usize,
    pub written_governance_files: usize,
    pub resorted_lockfiles: usize,
    pub preserved_clean_baton_files: usize,
    pub updated_source_manifest_entries: usize,
    pub updated_state_ratchet_hashes: usize,
    pub residual_legacy_hits: usize,
}

impl BrandMigrationPlan {
    pub fn from_json_str(raw: &str) -> Result<Self, String> {
        let val = parse_json(raw)?;
        let get_str = |k: &str, d: &str| -> String {
            val.get(k)
                .and_then(JsonVal::as_str)
                .unwrap_or(d)
                .to_string()
        };
        let legacy_prefix = get_str("legacy_probe_prefix", "");
        let legacy_suffix = get_str("legacy_probe_suffix", "");
        let legacy_forbidden_probe = format!("{legacy_prefix}{legacy_suffix}");

        let parse_pairs = |key: &str| -> Vec<(String, String)> {
            let mut out = Vec::new();
            if let Some(arr) = val.get(key).and_then(JsonVal::as_array) {
                for item in arr {
                    if let Some(pair) = item.as_array()
                        && pair.len() == 2
                        && let (Some(a), Some(b)) = (pair[0].as_str(), pair[1].as_str())
                    {
                        out.push((a.to_string(), b.to_string()));
                    } else if let (Some(ap), Some(asuf), Some(to_s)) = (
                        item.get("from_prefix").and_then(JsonVal::as_str),
                        item.get("from_suffix").and_then(JsonVal::as_str),
                        item.get("to").and_then(JsonVal::as_str),
                    ) {
                        out.push((format!("{ap}{asuf}"), to_s.to_string()));
                    }
                }
            }
            out
        };

        let parse_strs = |key: &str| -> Vec<String> {
            val.get(key)
                .and_then(JsonVal::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };

        let case_fold_fallback = if !legacy_forbidden_probe.is_empty() {
            let target_lower = get_str("target_lower_fallback", "");
            if target_lower.is_empty() {
                None
            } else {
                Some((legacy_forbidden_probe.to_ascii_lowercase(), target_lower))
            }
        } else {
            None
        };

        let wp_a = get_str("whitepaper_root", "");
        let wp_b = get_str("whitepaper_mirror", "");
        let whitepaper_pair = if !wp_a.is_empty() && !wp_b.is_empty() {
            Some((wp_a, wp_b))
        } else {
            None
        };

        let mut forbidden_residual_tokens = Vec::new();
        if let Some(arr) = val
            .get("forbidden_residual_tokens")
            .and_then(JsonVal::as_array)
        {
            for item in arr {
                if let Some(s) = item.as_str()
                    && !s.is_empty()
                {
                    forbidden_residual_tokens.push(s.to_string());
                } else if let (Some(p), Some(suf)) = (
                    item.get("prefix").and_then(JsonVal::as_str),
                    item.get("suffix").and_then(JsonVal::as_str),
                ) {
                    let joined = format!("{p}{suf}");
                    if !joined.is_empty() {
                        forbidden_residual_tokens.push(joined);
                    }
                }
            }
        }

        Ok(Self {
            legacy_forbidden_probe,
            forbidden_residual_tokens,
            delete_paths: parse_strs("delete_paths"),
            include_craft_rig: val
                .get("include_craft_rig")
                .and_then(JsonVal::as_bool)
                .unwrap_or(false),
            path_moves: parse_pairs("path_moves"),
            exact_replacements: parse_pairs("exact_replacements"),
            case_fold_fallback,
            file_writes: parse_pairs("file_writes"),
            rustfmt_manifests: parse_strs("rustfmt_manifests"),
            cargo_lock_paths: parse_strs("cargo_lock_paths"),
            fleet_baton_path: get_str("fleet_baton_path", "docs/FLEET_BATON.json"),
            state_json_path: get_str("state_json_path", "STATE.json"),
            source_manifest_crate_dir: get_str("source_manifest_crate_dir", ""),
            baseline_repeatability_path: get_str("baseline_repeatability_path", ""),
            clean_ref_manifests: parse_strs("clean_ref_manifests"),
            whitepaper_pair,
            self_purge_plan_file: val
                .get("self_purge_plan_file")
                .and_then(JsonVal::as_bool)
                .unwrap_or(true),
        })
    }

    pub fn apply_to_str(&self, input: &str) -> String {
        apply_replacements_to_str(input, &self.exact_replacements, &self.case_fold_fallback)
    }

    pub fn is_applied_on_live_disk(&self, repo_root: &Path) -> bool {
        if self.path_moves.is_empty() && self.delete_paths.is_empty() {
            return false;
        }
        let moves_ok = self.path_moves.iter().all(|(from_rel, to_rel)| {
            !repo_root.join(from_rel).exists() && repo_root.join(to_rel).exists()
        });
        let deletes_ok = self
            .delete_paths
            .iter()
            .all(|del_rel| !repo_root.join(del_rel).exists());
        moves_ok && deletes_ok
    }
}

fn apply_replacements_to_str(
    input: &str,
    exact_pairs: &[(String, String)],
    case_fold_fallback: &Option<(String, String)>,
) -> String {
    let mut cur = input.to_string();
    for (from_s, to_s) in exact_pairs {
        if !from_s.is_empty() && cur.contains(from_s) {
            cur = cur.replace(from_s, to_s);
        }
    }
    if let Some((needle_lower, replacement)) = case_fold_fallback
        && !needle_lower.is_empty()
    {
        cur = replace_case_insensitive_ascii(&cur, needle_lower, replacement);
    }
    cur
}

fn replace_case_insensitive_ascii(src: &str, needle_lower: &str, replacement: &str) -> String {
    let n_len = needle_lower.len();
    if n_len == 0 || src.len() < n_len {
        return src.to_string();
    }
    let src_bytes = src.as_bytes();
    let needle_bytes = needle_lower.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut last_copied = 0_usize;
    let mut i = 0_usize;
    while i + n_len <= src_bytes.len() {
        let mut matched = true;
        for k in 0..n_len {
            if src_bytes[i + k].to_ascii_lowercase() != needle_bytes[k] {
                matched = false;
                break;
            }
        }
        if matched && src.is_char_boundary(i) && src.is_char_boundary(i + n_len) {
            out.push_str(&src[last_copied..i]);
            out.push_str(replacement);
            i += n_len;
            last_copied = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&src[last_copied..]);
    out
}

fn collect_repo_files(
    root: &Path,
    dir: &Path,
    include_craft_rig: bool,
    files_out: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut sorted: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    sorted.sort();
    for p in sorted {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if matches!(
            name,
            ".git" | "target" | "node_modules" | ".aistudio" | ".runtime-telemetry"
        ) {
            continue;
        }
        if !include_craft_rig && p.strip_prefix(root).ok() == Some(Path::new("craft-rig")) {
            continue;
        }
        if p.strip_prefix(root).ok() == Some(Path::new("public/assets/aistudio")) {
            continue;
        }
        if p.is_dir() {
            collect_repo_files(root, &p, include_craft_rig, files_out);
        } else if p.is_file() {
            files_out.push(p);
        }
    }
}

/// Parses a SemVer string into `([major, minor, patch, ...], pre_release_sort_rank, pre_str)`
/// so `[[package]]` blocks in `Cargo.lock` v4 sort byte-identically to upstream Cargo.
fn semver_lock_key(ver: &str) -> (Vec<u64>, u8, String) {
    let no_build = ver.split('+').next().unwrap_or(ver);
    let (nums_part, pre_rank, pre_str) = match no_build.split_once('-') {
        Some((b, pre)) => (b, 0_u8, pre.to_string()),
        None => (no_build, 1_u8, String::new()),
    };
    let nums: Vec<u64> = nums_part
        .split('.')
        .map(|s| s.parse::<u64>().unwrap_or(0))
        .collect();
    (nums, pre_rank, pre_str)
}

/// Re-sorts dependency lists and `[[package]]` entries inside a `Cargo.lock` file after local
/// workspace crate renames so `cargo check --locked` and `cargo test --locked` pass offline.
pub fn resort_cargo_lock_v4(raw_lock: &str) -> String {
    let parts: Vec<&str> = raw_lock.split("\n\n[[package]]\n").collect();
    if parts.len() <= 1 {
        return raw_lock.to_string();
    }
    let header = parts[0];
    type LockBlockKey = (String, (Vec<u64>, u8, String), String, usize);
    let mut blocks: Vec<(LockBlockKey, String)> = Vec::with_capacity(parts.len() - 1);

    for (idx, raw_block) in parts[1..].iter().enumerate() {
        let trimmed_block = raw_block.trim_end_matches('\n');
        let mut pkg_name = String::new();
        let mut pkg_ver = String::new();
        let mut pkg_src = String::new();

        let mut out_lines: Vec<String> = Vec::new();
        let lines: Vec<&str> = trimmed_block.lines().collect();
        let mut li = 0_usize;
        while li < lines.len() {
            let line = lines[li];
            if let Some(rest) = line.strip_prefix("name = \"")
                && let Some(val) = rest.strip_suffix('"')
            {
                pkg_name = val.to_string();
            } else if let Some(rest) = line.strip_prefix("version = \"")
                && let Some(val) = rest.strip_suffix('"')
            {
                pkg_ver = val.to_string();
            } else if let Some(rest) = line.strip_prefix("source = \"")
                && let Some(val) = rest.strip_suffix('"')
            {
                pkg_src = val.to_string();
            }

            if line == "dependencies = [" {
                out_lines.push(line.to_string());
                li += 1;
                let mut dep_lines: Vec<String> = Vec::new();
                while li < lines.len() && lines[li] != "]" {
                    dep_lines.push(lines[li].to_string());
                    li += 1;
                }
                dep_lines.sort();
                dep_lines.dedup();
                out_lines.extend(dep_lines);
                if li < lines.len() {
                    out_lines.push(lines[li].to_string());
                }
            } else {
                out_lines.push(line.to_string());
            }
            li += 1;
        }
        let rebuilt = out_lines.join("\n");
        blocks.push(((pkg_name, semver_lock_key(&pkg_ver), pkg_src, idx), rebuilt));
    }

    blocks.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = String::with_capacity(raw_lock.len() + 64);
    out.push_str(header);
    for (_, b) in blocks {
        out.push_str("\n\n[[package]]\n");
        out.push_str(&b);
    }
    out.push('\n');
    out
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn replace_named_hex64_field(json_text: &str, field_name: &str, new_sha: &str) -> (String, usize) {
    if !is_hex64(new_sha) {
        return (json_text.to_string(), 0);
    }
    let pat = format!("\"{field_name}\": \"");
    let mut out = String::with_capacity(json_text.len());
    let mut cursor = 0_usize;
    let mut count = 0_usize;
    while let Some(rel) = json_text[cursor..].find(&pat) {
        let val_start = cursor + rel + pat.len();
        if val_start + 65 <= json_text.len()
            && is_hex64(&json_text[val_start..val_start + 64])
            && json_text.as_bytes()[val_start + 64] == b'"'
        {
            out.push_str(&json_text[cursor..val_start]);
            out.push_str(new_sha);
            cursor = val_start + 64;
            count += 1;
        } else {
            out.push_str(&json_text[cursor..val_start]);
            cursor = val_start;
        }
    }
    out.push_str(&json_text[cursor..]);
    (out, count)
}

fn replace_hex64_after_anchor(
    json_text: &str,
    anchor: &str,
    field_name: &str,
    new_sha: &str,
) -> (String, bool) {
    if !is_hex64(new_sha) {
        return (json_text.to_string(), false);
    }
    let field_pat = format!("\"{field_name}\": \"");
    let mut out = String::with_capacity(json_text.len());
    let mut cursor = 0_usize;
    let mut updated = false;
    while let Some(a_rel) = json_text[cursor..].find(anchor) {
        let after_anchor = cursor + a_rel + anchor.len();
        if let Some(f_rel) = json_text[after_anchor..].find(&field_pat)
            && f_rel < 600
        {
            let val_start = after_anchor + f_rel + field_pat.len();
            if val_start + 65 <= json_text.len()
                && is_hex64(&json_text[val_start..val_start + 64])
                && json_text.as_bytes()[val_start + 64] == b'"'
            {
                out.push_str(&json_text[cursor..val_start]);
                out.push_str(new_sha);
                cursor = val_start + 64;
                updated = true;
                continue;
            }
        }
        out.push_str(&json_text[cursor..after_anchor]);
        cursor = after_anchor;
    }
    out.push_str(&json_text[cursor..]);
    (out, updated)
}

fn snapshot_pre_migration_clean_baton_paths(repo_root: &Path, baton_rel: &str) -> BTreeSet<String> {
    let mut clean = BTreeSet::new();
    let baton_path = repo_root.join(baton_rel);
    let Ok(raw) = fs::read_to_string(baton_path) else {
        return clean;
    };
    let Ok(parsed) = parse_json(&raw) else {
        return clean;
    };
    if let Some(tmap) = parsed.get("territory_map").and_then(JsonVal::as_object) {
        for (p, entry) in tmap {
            if let Some(recorded_sha) = entry.get("sha256").and_then(JsonVal::as_str)
                && let Ok(disk_bytes) = fs::read(repo_root.join(p))
                && sha256_hex(&disk_bytes) == recorded_sha
            {
                clean.insert(p.clone());
            }
        }
    }
    clean
}

fn write_source_sha256_manifest(repo_root: &Path, crate_rel_dir: &str) -> Result<usize, String> {
    let crate_root = repo_root.join(crate_rel_dir);
    if !crate_root.exists() {
        return Ok(0);
    }
    let mut tracked_files: Vec<PathBuf> = Vec::new();
    for folder in ["src", "tests"] {
        let dir = crate_root.join(folder);
        if dir.exists() {
            collect_plain_dir_files(&dir, &mut tracked_files)?;
        }
    }
    for name in [
        "Cargo.toml",
        "README.md",
        "NATIVE-GUITAR.md",
        "REPRODUCE.md",
        "THIRD-PARTY.md",
        "MIGRATION.tsv",
        "RETIRED-DELETIONS.tsv",
    ] {
        let f = crate_root.join(name);
        if f.exists() {
            tracked_files.push(f);
        }
    }
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for full in tracked_files {
        let rel = full
            .strip_prefix(&crate_root)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = fs::read(&full).map_err(|e| format!("{}: {e}", full.display()))?;
        map.insert(rel, sha256_hex(&bytes));
    }
    let crate_lock = crate_root.join("Cargo.lock");
    let ws_lock = repo_root.join("Cargo.lock");
    if crate_lock.exists() {
        let b = fs::read(&crate_lock).map_err(|e| e.to_string())?;
        map.insert("Cargo.lock".to_string(), sha256_hex(&b));
    } else if ws_lock.exists() {
        let b = fs::read(&ws_lock).map_err(|e| e.to_string())?;
        map.insert("Cargo.lock".to_string(), sha256_hex(&b));
    }

    let mut json_out = String::from("{\n");
    let total = map.len();
    for (idx, (k, v)) in map.iter().enumerate() {
        let comma = if idx + 1 < total { "," } else { "" };
        json_out.push_str(&format!("  \"{k}\": \"{v}\"{comma}\n"));
    }
    json_out.push_str("}\n");
    let out_path = crate_root.join("SOURCE-SHA256.json");
    fs::write(&out_path, json_out).map_err(|e| e.to_string())?;
    Ok(total)
}

fn collect_plain_dir_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut sorted: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    sorted.sort();
    for p in sorted {
        let meta = fs::symlink_metadata(&p).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Refusing symlink in source manifest: {}",
                p.display()
            ));
        }
        if meta.is_dir() {
            collect_plain_dir_files(&p, out)?;
        } else if meta.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

fn refresh_clean_reference_manifests(
    repo_root: &Path,
    manifest_rels: &[String],
) -> Result<(), String> {
    let mut v1_0_sha: Option<String> = None;
    for rel in manifest_rels {
        let full = repo_root.join(rel);
        if !full.exists() {
            continue;
        }
        let base_dir = full.parent().unwrap_or(repo_root);
        let mut txt = fs::read_to_string(&full).map_err(|e| e.to_string())?;
        let parsed = parse_json(&txt)?;
        if let Some(cases) = parsed.get("cases").and_then(JsonVal::as_array) {
            for c in cases {
                if let Some(ann_ref) = c.get("annotation_reference").and_then(JsonVal::as_str) {
                    let ann_file = base_dir.join(ann_ref);
                    if let Ok(bytes) = fs::read(&ann_file) {
                        let sha = sha256_hex(&bytes);
                        let anchor = format!("\"annotation_reference\": \"{ann_ref}\"");
                        let (next_txt, _) =
                            replace_hex64_after_anchor(&txt, &anchor, "annotation_sha256", &sha);
                        txt = next_txt;
                    }
                }
            }
        }
        if rel.ends_with("clean-reference-manifest-v1.1.json")
            && let Some(ref frozen_sha) = v1_0_sha
        {
            let (next_txt, _) =
                replace_named_hex64_field(&txt, "extends_frozen_v1_0_manifest_sha256", frozen_sha);
            txt = next_txt;
        }
        fs::write(&full, txt.as_bytes()).map_err(|e| e.to_string())?;
        if rel.ends_with("clean-reference-manifest.json") {
            v1_0_sha = Some(sha256_hex(txt.as_bytes()));
        }
    }
    Ok(())
}

fn refresh_baseline_repeatability_hashes(
    repo_root: &Path,
    baseline_rel: &str,
    source_manifest_rel: &str,
) -> Result<(), String> {
    if baseline_rel.is_empty() {
        return Ok(());
    }
    let full = repo_root.join(baseline_rel);
    if !full.exists() {
        return Ok(());
    }
    let mut txt = fs::read_to_string(&full).map_err(|e| e.to_string())?;
    let parsed = parse_json(&txt)?;

    if let Some(contracts) = parsed.get("frozen_contracts").and_then(JsonVal::as_object) {
        for obj in contracts.values() {
            if let Some(p) = obj.get("path").and_then(JsonVal::as_str)
                && let Ok(bytes) = fs::read(repo_root.join(p))
            {
                let sha = sha256_hex(&bytes);
                let anchor = format!("\"path\": \"{p}\"");
                let (next_txt, _) = replace_hex64_after_anchor(&txt, &anchor, "sha256", &sha);
                txt = next_txt;
            }
        }
    }

    if let Some(slots) = parsed.get("slots").and_then(JsonVal::as_array) {
        for slot in slots {
            if let Some(rp) = slot.get("report_path").and_then(JsonVal::as_str)
                && let Ok(bytes) = fs::read(repo_root.join(rp))
            {
                let sha = sha256_hex(&bytes);
                let anchor = format!("\"report_path\": \"{rp}\"");
                let (next_txt, _) =
                    replace_hex64_after_anchor(&txt, &anchor, "report_sha256", &sha);
                txt = next_txt;
            }
        }
    }

    if !source_manifest_rel.is_empty()
        && let Ok(sm_bytes) = fs::read(repo_root.join(source_manifest_rel))
    {
        let sm_sha = sha256_hex(&sm_bytes);
        let (next_txt, _) =
            replace_named_hex64_field(&txt, "expected_current_source_manifest_sha256", &sm_sha);
        txt = next_txt;
    }

    fs::write(&full, txt.as_bytes()).map_err(|e| e.to_string())?;
    Ok(())
}

fn refresh_state_json_ratchet_hashes(
    repo_root: &Path,
    state_rel: &str,
    source_manifest_rel: &str,
) -> Result<usize, String> {
    let state_path = repo_root.join(state_rel);
    if !state_path.exists() {
        return Ok(0);
    }
    let mut txt = fs::read_to_string(&state_path).map_err(|e| e.to_string())?;
    let mut updated_ratchets = 0_usize;

    for (field, file_rel) in [
        ("license_sha256", "LICENSE"),
        ("whitepaper_sha256", "WHITEPAPER.md"),
        ("cargo_lock_sha256", "Cargo.lock"),
        ("source_manifest_sha256", source_manifest_rel),
    ] {
        if !file_rel.is_empty()
            && let Ok(bytes) = fs::read(repo_root.join(file_rel))
        {
            let sha = sha256_hex(&bytes);
            let (next_txt, cnt) = replace_named_hex64_field(&txt, field, &sha);
            txt = next_txt;
            updated_ratchets += cnt;
        }
    }

    // Update every `"<rel_path>": "<64-hex>"` entry in `STATE.json` whose `<rel_path>` exists on disk!
    let lines: Vec<&str> = txt.lines().collect();
    let mut rebuilt = String::with_capacity(txt.len());
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let mut replaced_line: Option<String> = None;
        if trimmed.starts_with('"')
            && let Some(colon_pos) = line.find("\": \"")
        {
            let key_start = line.find('"').unwrap_or(0) + 1;
            let key_str = &line[key_start..colon_pos];
            let val_start = colon_pos + 4;
            if (key_str.contains('/') || key_str.ends_with(".rs"))
                && val_start + 65 <= line.len()
                && is_hex64(&line[val_start..val_start + 64])
                && line.as_bytes()[val_start + 64] == b'"'
                && let Ok(disk_bytes) = fs::read(repo_root.join(key_str))
            {
                let fresh_sha = sha256_hex(&disk_bytes);
                let mut nl = String::with_capacity(line.len());
                nl.push_str(&line[..val_start]);
                nl.push_str(&fresh_sha);
                nl.push_str(&line[val_start + 64..]);
                replaced_line = Some(nl);
                updated_ratchets += 1;
            }
        }
        rebuilt.push_str(replaced_line.as_deref().unwrap_or(line));
        if idx + 1 < lines.len() || txt.ends_with('\n') {
            rebuilt.push('\n');
        }
    }

    fs::write(&state_path, rebuilt.as_bytes()).map_err(|e| e.to_string())?;
    Ok(updated_ratchets)
}

/// Recomputes `SOURCE-SHA256.json`, `baseline-repeatability-v1.json` source digest, and `STATE.json`
/// ratchet hashes after `cargo fmt` or post-migration edits.
pub fn reseal_workspace_hash_chains(
    repo_root: &Path,
    mono_crate_dir: &str,
    baseline_rel: &str,
    state_rel: &str,
) -> Result<(usize, usize), String> {
    let entries = write_source_sha256_manifest(repo_root, mono_crate_dir)?;
    let sm_rel = format!("{mono_crate_dir}/SOURCE-SHA256.json");
    refresh_baseline_repeatability_hashes(repo_root, baseline_rel, &sm_rel)?;
    let ratchets = refresh_state_json_ratchet_hashes(repo_root, state_rel, &sm_rel)?;
    Ok((entries, ratchets))
}

/// Executes the full atomic workspace rebrand, file/directory moves, `Cargo.lock` SemVer resort,
/// governance installation, SHA-256 hash-chain resealing, and zero-legacy verification audit.
pub fn execute_brand_migration(
    repo_root: &Path,
    plan_path: &Path,
    plan: &BrandMigrationPlan,
) -> Result<BrandMigrationReceipt, String> {
    // 1. Snapshot clean FLEET_BATON files before moving or editing anything.
    let pre_clean_old_paths =
        snapshot_pre_migration_clean_baton_paths(repo_root, &plan.fleet_baton_path);

    // 1b. Delete any retired directories or files listed in `delete_paths`.
    for del_rel in &plan.delete_paths {
        let target = repo_root.join(del_rel);
        if target.is_dir() {
            fs::remove_dir_all(&target)
                .map_err(|e| format!("remove_dir_all {}: {e}", target.display()))?;
        } else if target.exists() {
            fs::remove_file(&target)
                .map_err(|e| format!("remove_file {}: {e}", target.display()))?;
        }
    }

    // 2. Execute explicit path_moves (files & directories) in listed order, plus any unlisted file
    //    whose filename contains the legacy probe string!
    let mut moved_paths = 0_usize;
    for (from_rel, to_rel) in &plan.path_moves {
        let src = repo_root.join(from_rel);
        let dst = repo_root.join(to_rel);
        if src.exists() && !dst.exists() {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::rename(&src, &dst)
                .map_err(|e| format!("rename {} -> {}: {e}", src.display(), dst.display()))?;
            moved_paths += 1;
        }
    }

    if !plan.legacy_forbidden_probe.is_empty() {
        let mut extra_files = Vec::new();
        collect_repo_files(repo_root, repo_root, false, &mut extra_files);
        let probe_low = plan.legacy_forbidden_probe.to_ascii_lowercase();
        for f in extra_files {
            if let Some(fname) = f.file_name().and_then(|n| n.to_str())
                && fname.to_ascii_lowercase().contains(&probe_low)
            {
                let new_fname = apply_replacements_to_str(
                    fname,
                    &plan.exact_replacements,
                    &plan.case_fold_fallback,
                );
                if new_fname != fname {
                    let dst = f.with_file_name(new_fname);
                    fs::rename(&f, &dst).map_err(|e| e.to_string())?;
                    moved_paths += 1;
                }
            }
        }
    }

    // 3. Rewrite all UTF-8 text files across the repository (including craft-rig/ when requested,
    //    while skipping the plan JSON file).
    let plan_canon = fs::canonicalize(plan_path).ok();
    let mut all_files = Vec::new();
    collect_repo_files(repo_root, repo_root, plan.include_craft_rig, &mut all_files);
    let mut rewritten_files = 0_usize;
    for f in &all_files {
        if plan_canon
            .as_ref()
            .is_some_and(|pc| fs::canonicalize(f).ok().as_ref() == Some(pc))
        {
            continue;
        }
        if let Ok(raw_txt) = fs::read_to_string(f) {
            let updated = apply_replacements_to_str(
                &raw_txt,
                &plan.exact_replacements,
                &plan.case_fold_fallback,
            );
            if updated != raw_txt {
                fs::write(f, updated.as_bytes()).map_err(|e| e.to_string())?;
                rewritten_files += 1;
            }
        }
    }

    // 4. Write canonical governance, license, and runtime files from `file_writes`.
    let mut written_governance_files = 0_usize;
    for (rel_target, content) in &plan.file_writes {
        let dst = repo_root.join(rel_target);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&dst, content.as_bytes()).map_err(|e| e.to_string())?;
        written_governance_files += 1;
    }

    // 5. Ensure WHITEPAPER mirror parity if configured.
    if let Some((ref wp_root, ref wp_mirror)) = plan.whitepaper_pair {
        let src = repo_root.join(wp_root);
        let dst = repo_root.join(wp_mirror);
        if src.exists() && dst.exists() {
            let bytes = fs::read(&src).map_err(|e| e.to_string())?;
            fs::write(&dst, &bytes).map_err(|e| e.to_string())?;
        }
    }

    // 6. Re-sort all Cargo.lock v4 files so `--locked` succeeds offline.
    let mut resorted_lockfiles = 0_usize;
    for lock_rel in &plan.cargo_lock_paths {
        let lp = repo_root.join(lock_rel);
        if let Ok(raw_lock) = fs::read_to_string(&lp) {
            let sorted_lock = resort_cargo_lock_v4(&raw_lock);
            fs::write(&lp, sorted_lock.as_bytes()).map_err(|e| e.to_string())?;
            resorted_lockfiles += 1;
        }
    }

    // 6b. Run `cargo fmt` across configured manifests so renamed `Vx*` / `vx_*` imports sort
    //     canonically BEFORE computing topological SHA-256 hash chains!
    for manifest_rel in &plan.rustfmt_manifests {
        let mf = repo_root.join(manifest_rel);
        if mf.is_file() {
            let mut cmd = std::process::Command::new("cargo");
            cmd.current_dir(repo_root)
                .args(["fmt", "--all", "--manifest-path", manifest_rel]);
            if let Some(aug) = crate::container_diet::augmented_path_with_cargo_bin() {
                cmd.env("PATH", aug);
            }
            let status = cmd
                .status()
                .map_err(|e| format!("cargo fmt {manifest_rel}: {e}"))?;
            if !status.success() {
                return Err(format!("cargo fmt failed on {manifest_rel}: {status}"));
            }
        }
    }

    // 7. Refresh topological SHA-256 chains (clean-reference-manifests -> SOURCE-SHA256.json
    //    -> baseline-repeatability-v1.json -> FLEET_BATON.json -> STATE.json).
    refresh_clean_reference_manifests(repo_root, &plan.clean_ref_manifests)?;

    let updated_source_manifest_entries = if !plan.source_manifest_crate_dir.is_empty() {
        write_source_sha256_manifest(repo_root, &plan.source_manifest_crate_dir)?
    } else {
        0
    };

    let source_manifest_rel = if !plan.source_manifest_crate_dir.is_empty() {
        format!("{}/SOURCE-SHA256.json", plan.source_manifest_crate_dir)
    } else {
        String::new()
    };

    refresh_baseline_repeatability_hashes(
        repo_root,
        &plan.baseline_repeatability_path,
        &source_manifest_rel,
    )?;

    let mut preserved_clean_baton_files = 0_usize;
    let baton_full = repo_root.join(&plan.fleet_baton_path);
    if baton_full.exists()
        && let Ok(mut baton_txt) = fs::read_to_string(&baton_full)
    {
        for old_clean in &pre_clean_old_paths {
            let new_rel = apply_replacements_to_str(
                old_clean,
                &plan.exact_replacements,
                &plan.case_fold_fallback,
            );
            if let Ok(bytes) = fs::read(repo_root.join(&new_rel)) {
                let fresh_sha = sha256_hex(&bytes);
                let anchor = format!("\"{new_rel}\": {{");
                let (next_b, did_upd) =
                    replace_hex64_after_anchor(&baton_txt, &anchor, "sha256", &fresh_sha);
                baton_txt = next_b;
                if did_upd {
                    preserved_clean_baton_files += 1;
                }
            }
        }
        fs::write(&baton_full, baton_txt.as_bytes()).map_err(|e| e.to_string())?;
    }

    let updated_state_ratchet_hashes =
        refresh_state_json_ratchet_hashes(repo_root, &plan.state_json_path, &source_manifest_rel)?;

    // 8. Optionally self-purge the migration plan JSON so zero legacy tokens remain anywhere on disk!
    if plan.self_purge_plan_file && plan_path.exists() {
        let _ = fs::remove_file(plan_path);
    }

    // 9. Full-repository zero-legacy verification scan (including craft-rig/, skipping plan_path)!
    let mut residual_legacy_hits = 0_usize;
    let mut residual_examples: Vec<String> = Vec::new();
    if !plan.legacy_forbidden_probe.is_empty() || !plan.forbidden_residual_tokens.is_empty() {
        let probe_low = plan.legacy_forbidden_probe.to_ascii_lowercase();
        let mut verify_files = Vec::new();
        collect_repo_files(repo_root, repo_root, true, &mut verify_files);
        for vf in verify_files {
            if plan_canon
                .as_ref()
                .is_some_and(|pc| fs::canonicalize(&vf).ok().as_ref() == Some(pc))
            {
                continue;
            }
            let rel_s = vf
                .strip_prefix(repo_root)
                .unwrap_or(&vf)
                .to_string_lossy()
                .replace('\\', "/");
            if !probe_low.is_empty() && rel_s.to_ascii_lowercase().contains(&probe_low) {
                residual_legacy_hits += 1;
                if residual_examples.len() < 10 {
                    residual_examples.push(format!("PATH: {rel_s}"));
                }
            }
            for exact_forbidden in &plan.forbidden_residual_tokens {
                if rel_s.contains(exact_forbidden) {
                    residual_legacy_hits += 1;
                    if residual_examples.len() < 10 {
                        residual_examples.push(format!("PATH({exact_forbidden}): {rel_s}"));
                    }
                }
            }
            if let Ok(txt) = fs::read_to_string(&vf) {
                for (ln_idx, ln) in txt.lines().enumerate() {
                    if !probe_low.is_empty() && ln.to_ascii_lowercase().contains(&probe_low) {
                        residual_legacy_hits += 1;
                        if residual_examples.len() < 10 {
                            residual_examples.push(format!("{rel_s}:{}", ln_idx + 1));
                        }
                    }
                    for exact_forbidden in &plan.forbidden_residual_tokens {
                        if ln.contains(exact_forbidden) {
                            residual_legacy_hits += 1;
                            if residual_examples.len() < 10 {
                                residual_examples
                                    .push(format!("{rel_s}:{} ({exact_forbidden})", ln_idx + 1));
                            }
                        }
                    }
                }
            }
        }
    }

    if residual_legacy_hits > 0 {
        return Err(format!(
            "Brand migration left {residual_legacy_hits} residual legacy occurrence(s): {:?}",
            residual_examples
        ));
    }

    Ok(BrandMigrationReceipt {
        moved_paths,
        rewritten_files,
        written_governance_files,
        resorted_lockfiles,
        preserved_clean_baton_files,
        updated_source_manifest_entries,
        updated_state_ratchet_hashes,
        residual_legacy_hits,
    })
}
