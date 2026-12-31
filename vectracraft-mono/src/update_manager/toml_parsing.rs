// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Cargo.toml dependency parsing and explicit pin validation helpers for `update_manager`.

/// Parse simple semantic version triples `(major, minor, patch)` ignoring prereleases.
pub fn parse_stable_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches('v').trim_start_matches('=');
    if trimmed.contains('-') || trimmed.contains('+') {
        return None;
    }
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Validate an explicit commit hash (7–40 hex chars) or release tag (`vX.Y.Z` / `X.Y.Z`).
pub fn is_valid_explicit_pin(target: &str) -> bool {
    let t = target.trim();
    if t.is_empty() || t.len() > 64 || t.starts_with('=') {
        return false;
    }
    let is_hex_rev = (7..=40).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_hexdigit());
    let is_semver_tag = parse_stable_semver(t).is_some();
    is_hex_rev || is_semver_tag
}

fn extract_quoted_toml_str(raw: &str) -> Option<&str> {
    let start = raw.find('"')?;
    let rest = &raw[start + 1..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn strip_toml_inline_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

/// Extract direct crates.io dependency versions from `[workspace.dependencies]` in root `Cargo.toml`.
/// Skips `git =` and `path =` entries.
pub fn parse_workspace_dependencies_from_toml(
    root_toml_text: &str,
) -> std::collections::BTreeMap<String, String> {
    let mut deps = std::collections::BTreeMap::new();
    let mut in_ws_deps = false;
    for raw_line in root_toml_text.lines() {
        let line = strip_toml_inline_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_ws_deps = line == "[workspace.dependencies]";
            continue;
        }
        if !in_ws_deps || line.contains("git =") || line.contains("path =") {
            continue;
        }
        let Some((name_part, rhs)) = line.split_once('=') else {
            continue;
        };
        let name = name_part.trim().to_string();
        let rhs = rhs.trim();
        let version = if rhs.starts_with('"') {
            extract_quoted_toml_str(rhs)
                .unwrap_or("")
                .trim_start_matches('=')
                .to_string()
        } else if let Some(idx) = rhs.find("version") {
            let rest = &rhs[idx + 7..];
            if let Some((_, after_eq)) = rest.split_once('=') {
                extract_quoted_toml_str(after_eq.trim())
                    .unwrap_or("")
                    .trim_start_matches('=')
                    .to_string()
            } else {
                continue;
            }
        } else {
            continue;
        };
        if !name.is_empty() && !version.is_empty() {
            deps.insert(name, version);
        }
    }
    deps
}

/// Extract member directory paths declared under `[workspace]` `members = [...]` in root `Cargo.toml`.
pub fn parse_workspace_members_from_toml(root_toml_text: &str) -> Vec<String> {
    let mut members = Vec::new();
    let mut in_workspace = false;
    let mut in_members_array = false;
    for raw_line in root_toml_text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_workspace = line == "[workspace]";
            in_members_array = false;
            continue;
        }
        if !in_workspace {
            continue;
        }
        let scan_slice = if in_members_array {
            line
        } else if let Some(rest) = line.strip_prefix("members") {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let after_eq = after_eq.trim_start();
                if let Some(after_bracket) = after_eq.strip_prefix('[') {
                    in_members_array = true;
                    after_bracket
                } else {
                    continue;
                }
            } else {
                continue;
            }
        } else {
            continue;
        };

        let mut chars = scan_slice.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == ']' {
                in_members_array = false;
                break;
            }
            if ch == '"' {
                let mut entry = String::new();
                for inner in chars.by_ref() {
                    if inner == '"' {
                        break;
                    }
                    entry.push(inner);
                }
                if !entry.is_empty() {
                    members.push(entry);
                }
            }
        }
    }
    members
}

/// Parse direct crates.io dependencies declared in `vectracraft-mono/Cargo.toml`.
pub fn parse_direct_deps_from_toml(toml_text: &str) -> Vec<(String, String, bool)> {
    parse_direct_deps_with_workspace(toml_text, None)
}

/// Parse direct crates.io dependencies from a member crate `Cargo.toml`, resolving any
/// `workspace = true` / `<crate>.workspace = true` entries against `[workspace.dependencies]`
/// in root `Cargo.toml` when provided.
pub fn parse_direct_deps_with_workspace(
    crate_toml_text: &str,
    root_toml_text: Option<&str>,
) -> Vec<(String, String, bool)> {
    let ws_deps = root_toml_text
        .map(parse_workspace_dependencies_from_toml)
        .unwrap_or_default();
    let mut deps = Vec::new();
    let mut in_deps = false;
    for raw_line in crate_toml_text.lines() {
        let line = strip_toml_inline_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
            continue;
        }
        if !in_deps || line.contains("git =") || line.contains("path =") {
            continue;
        }
        let Some((name_part, rhs)) = line.split_once('=') else {
            continue;
        };
        let raw_name = name_part.trim();
        let rhs = rhs.trim();
        let (name, is_dotted_workspace) = if let Some(base) = raw_name.strip_suffix(".workspace") {
            (base.trim().to_string(), rhs.starts_with("true"))
        } else {
            (raw_name.to_string(), false)
        };
        let optional = rhs.contains("optional = true");
        let is_workspace_inherited = is_dotted_workspace || rhs.contains("workspace = true");
        let version = if is_workspace_inherited {
            match ws_deps.get(&name) {
                Some(v) => v.clone(),
                None => continue,
            }
        } else if rhs.starts_with('"') {
            extract_quoted_toml_str(rhs)
                .unwrap_or("")
                .trim_start_matches('=')
                .to_string()
        } else if let Some(idx) = rhs.find("version") {
            let rest = &rhs[idx + 7..];
            if let Some((_, after_eq)) = rest.split_once('=') {
                extract_quoted_toml_str(after_eq.trim())
                    .unwrap_or("")
                    .trim_start_matches('=')
                    .to_string()
            } else {
                continue;
            }
        } else {
            continue;
        };
        if !name.is_empty() && !version.is_empty() {
            deps.push((name, version, optional));
        }
    }
    deps
}
