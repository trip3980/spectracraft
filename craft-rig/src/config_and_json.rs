#![forbid(unsafe_code)]
//! Zero-dependency declarative `craft-rig.json` loader (including pluggable `DisciplineCartridge`)
//! in pure `std` Rust with zero `serde_derive` / `syn` proc-macro compile overhead.

use crate::discipline_compiler::DisciplineCartridge;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct CraftRigRepoConfig {
    pub project_name: String,
    pub scan_roots: Vec<String>,
    pub ui_src_dir: String,
    pub sdk_public_prefixes: Vec<String>,
    pub soft_warn_lines: usize,
    pub hard_ceiling_lines: usize,
    pub grandfathered_line_budgets: BTreeMap<String, usize>,
    pub enforced_doorknobs: Vec<String>,
    pub staged_doorknobs: Vec<String>,
    pub oracle_anchor_files: Vec<String>,
    pub discipline_cartridge: DisciplineCartridge,
}

impl Default for CraftRigRepoConfig {
    fn default() -> Self {
        Self {
            project_name: "workspace".to_string(),
            scan_roots: vec!["crates".to_string(), "apps".to_string()],
            ui_src_dir: "apps".to_string(),
            sdk_public_prefixes: Vec::new(),
            soft_warn_lines: 1200,
            hard_ceiling_lines: 1800,
            grandfathered_line_budgets: BTreeMap::new(),
            enforced_doorknobs: Vec::new(),
            staged_doorknobs: Vec::new(),
            oracle_anchor_files: Vec::new(),
            discipline_cartridge: DisciplineCartridge::default(),
        }
    }
}

impl CraftRigRepoConfig {
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Ok(Self::parse_json_str(&raw))
    }

    pub fn parse_json_str(raw: &str) -> Self {
        let layer_pairs: Vec<(String, String)> =
            extract_json_string_array(raw, "forbidden_layer_imports")
                .into_iter()
                .filter_map(|item| {
                    let (lhs, rhs) = item.split_once("->")?;
                    Some((lhs.trim().to_string(), rhs.trim().to_string()))
                })
                .collect();

        let cartridge = DisciplineCartridge {
            profile_id: extract_json_string(raw, "discipline_profile_id")
                .unwrap_or_else(|| "universal-minimal".to_string()),
            philosophy_summary: extract_json_string(raw, "discipline_philosophy")
                .unwrap_or_else(|| "Agnostic baseline cartridge.".to_string()),
            forbidden_file_suffixes: extract_json_string_array(raw, "forbidden_file_suffixes"),
            banned_prod_patterns: extract_json_string_array(raw, "banned_prod_patterns"),
            forbidden_layer_imports: layer_pairs,
            human_sensory_gates: extract_json_string_array(raw, "human_sensory_gates"),
        };

        Self {
            project_name: extract_json_string(raw, "project_name")
                .unwrap_or_else(|| "workspace".to_string()),
            scan_roots: extract_json_string_array(raw, "scan_roots"),
            ui_src_dir: extract_json_string(raw, "ui_src_dir")
                .unwrap_or_else(|| "apps".to_string()),
            sdk_public_prefixes: extract_json_string_array(raw, "sdk_public_prefixes"),
            soft_warn_lines: extract_json_usize(raw, "soft_warn_lines").unwrap_or(1200),
            hard_ceiling_lines: extract_json_usize(raw, "hard_ceiling_lines").unwrap_or(1800),
            grandfathered_line_budgets: extract_json_usize_map(raw, "grandfathered_line_budgets"),
            enforced_doorknobs: extract_json_string_array(raw, "enforced_doorknobs"),
            staged_doorknobs: extract_json_string_array(raw, "staged_doorknobs"),
            oracle_anchor_files: extract_json_string_array(raw, "oracle_anchor_files"),
            discipline_cartridge: cartridge,
        }
    }
}

pub fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = raw.find(&needle)? + needle.len();
    let after_colon = raw[start..].find(':')? + start + 1;
    let first_quote = raw[after_colon..].find('"')? + after_colon + 1;
    parse_escaped_json_string(&raw[first_quote..]).map(|(s, _)| s)
}

pub fn extract_json_usize(raw: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{key}\"");
    let start = raw.find(&needle)? + needle.len();
    let after_colon = raw[start..].find(':')? + start + 1;
    let trimmed = raw[after_colon..].trim_start();
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<usize>().ok()
}

pub fn extract_json_string_array(raw: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{key}\"");
    let Some(kpos) = raw.find(&needle) else {
        return Vec::new();
    };
    let rest = &raw[kpos + needle.len()..];
    let Some(b_open) = rest.find('[') else {
        return Vec::new();
    };
    let slice = &rest[b_open + 1..];
    let mut out = Vec::new();
    let mut idx = 0_usize;
    let bytes = slice.as_bytes();
    while idx < bytes.len() {
        if bytes[idx] == b']' {
            break;
        }
        if bytes[idx] == b'"'
            && let Some((val, consumed)) = parse_escaped_json_string(&slice[idx + 1..])
        {
            out.push(val);
            idx += 1 + consumed;
            continue;
        }
        idx += 1;
    }
    out
}

pub fn extract_json_usize_map(raw: &str, key: &str) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    let needle = format!("\"{key}\"");
    let Some(kpos) = raw.find(&needle) else {
        return map;
    };
    let rest = &raw[kpos + needle.len()..];
    let Some(o_open) = rest.find('{') else {
        return map;
    };
    let slice = &rest[o_open + 1..];
    let bytes = slice.as_bytes();
    let mut idx = 0_usize;
    while idx < bytes.len() {
        if bytes[idx] == b'}' {
            break;
        }
        if bytes[idx] == b'"'
            && let Some((entry_key, consumed)) = parse_escaped_json_string(&slice[idx + 1..])
        {
            idx += 1 + consumed;
            if let Some(colon_rel) = slice[idx..].find(':') {
                idx += colon_rel + 1;
                while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                    idx += 1;
                }
                let num_start = idx;
                while idx < bytes.len() && bytes[idx].is_ascii_digit() {
                    idx += 1;
                }
                if let Ok(num) = slice[num_start..idx].parse::<usize>() {
                    map.insert(entry_key, num);
                }
                continue;
            }
        }
        idx += 1;
    }
    map
}

fn parse_escaped_json_string(s: &str) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut out = String::new();
    let mut i = 0_usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            match next {
                b'"' | b'\\' | b'/' => out.push(next as char),
                b'n' => out.push('\n'),
                b't' => out.push('\t'),
                b'r' => out.push('\r'),
                other => out.push(other as char),
            }
            i += 2;
        } else if bytes[i] == b'"' {
            return Some((out, i + 1));
        } else {
            let ch = s[i..].chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    None
}
