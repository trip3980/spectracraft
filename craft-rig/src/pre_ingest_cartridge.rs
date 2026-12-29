// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.1.0` Pre-Ingest Cartridge & Attention-Page Governor (`pre_ingest_cartridge.rs`).
//!
//! Enforces vintage 1980s memory-banked overlay discipline adapted for AI model attention ceilings:
//! 1. **Attention-Page Byte & Token Ceilings**: Measures production byte mass (`prod_bytes` above
//!    `#[cfg(test)]`) and estimated token load (`~prod_bytes / 4`) alongside line count, catching
//!    dense "stealth monoliths" (for example, `600`-line wide macro tables weighing `100+ KiB`).
//! 2. **Single-Role File Purity (`CartridgeRole`)**: Categorizes every module as `PureDataBank`,
//!    `ThinRoutingSpine`, `StatelessOrScopedKernel`, or `MixedRoleViolation` (forbidding bulk
//!    embedded data or multi-kilobyte `const` tables from sharing a file with mutable/algorithmic
//!    execution functions).
//! 3. **Pre-Ingest Prompt & Feature Slot Planner (`ARCHITECTURE_SLOTS.json`)**: Decomposes long
//!    R&D prompts before code generation into Phase A (`<= 80`-line frozen socket spine) and
//!    Phase B (`<= 24 KiB` isolated plug-in leaf cartridges with sibling writes locked).
//! 4. **Declarative Asset & JSON Bank Sharder (`shard_configured_asset_banks`)**: Splits multi-hundred-KiB
//!    or multi-MiB JSON object arrays into `<= 24 KiB` deterministic bank cartridges with a
//!    SHA-256-verified `INDEX.json` manifest preserving canonical `0..N` entry indices.

use crate::config_and_json::{
    CraftRigRepoConfig, extract_json_bool, extract_json_string, extract_json_usize,
};
use crate::sha256::sha256_hex;
use crate::structural_shoring::split_production_and_test_lines;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const DEFAULT_MAX_CARTRIDGE_BYTES: usize = 24_576;
pub const DEFAULT_MAX_SPINE_BYTES: usize = 16_384;
pub const ARCHITECTURE_SLOTS_REL: &str = "craft-rig/ARCHITECTURE_SLOTS.json";
pub const CARTRIDGE_AUDIT_REL: &str = "craft-rig/CARTRIDGE_AUDIT.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CartridgeRole {
    /// Append-only static/const data tables and record structs (`0` `&mut` receivers, minimal helpers).
    PureDataBank,
    /// Module federation (`pub mod` / `pub use`), trait socket contracts, or `const fn` ROM stitchers.
    ThinRoutingSpine,
    /// Focused algorithmic, math, codec, UI, or domain kernel free of bulk embedded data tables.
    StatelessOrScopedKernel,
    /// Mixes bulk embedded assets (`include_str!` / `include_bytes!`) or heavy `const` array payloads
    /// (`>= 6 KiB`) directly with executable algorithmic or mutable functions inside one file.
    MixedRoleViolation,
}

impl CartridgeRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PureDataBank => "PURE_DATA_BANK",
            Self::ThinRoutingSpine => "THIN_ROUTING_SPINE",
            Self::StatelessOrScopedKernel => "STATELESS_OR_SCOPED_KERNEL",
            Self::MixedRoleViolation => "MIXED_ROLE_VIOLATION",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CartridgePageMetrics {
    pub rel_path: String,
    pub total_bytes: usize,
    pub prod_bytes: usize,
    pub estimated_prod_tokens: usize,
    pub total_lines: usize,
    pub prod_lines: usize,
    pub const_table_bytes: usize,
    pub has_embedded_asset_macro: bool,
    pub pub_fn_count: usize,
    pub mut_ref_count: usize,
    pub role: CartridgeRole,
    pub exceeds_page_budget: bool,
    pub is_stealth_byte_monolith: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceCartridgeAudit {
    pub total_scanned_files: usize,
    pub max_cartridge_bytes: usize,
    pub max_spine_bytes: usize,
    pub compliant_cartridges: usize,
    pub stealth_byte_monoliths: Vec<CartridgePageMetrics>,
    pub oversized_cartridges: Vec<CartridgePageMetrics>,
    pub mixed_role_violations: Vec<CartridgePageMetrics>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedCartridgeSlot {
    pub slot_id: String,
    pub target_rel_path: String,
    pub assigned_role: CartridgeRole,
    pub max_bytes: usize,
    pub sibling_mutation_forbidden: bool,
    pub responsibility_summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreIngestSlotBlueprint {
    pub domain_dir: String,
    pub prompt_sha256: String,
    pub phase_a_spine_path: String,
    pub phase_a_max_lines: usize,
    pub phase_a_max_bytes: usize,
    pub phase_b_leaf_slots: Vec<PlannedCartridgeSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetBankShardSpec {
    pub source_json_rel: String,
    pub array_key: String,
    pub group_by_field: String,
    pub output_dir_rel: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShardedAssetBankReceipt {
    pub source_json_rel: String,
    pub output_dir_rel: String,
    pub total_entries: usize,
    pub shard_files_written: usize,
    pub max_shard_bytes_observed: usize,
    pub canonical_entries_sha256: String,
}

pub(crate) fn json_escape_clean(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn slice_production_prefix(raw_source: &str) -> &str {
    let mut offset = 0_usize;
    for line in raw_source.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with("#[cfg(test)]") {
            return &raw_source[..offset];
        }
        offset += line.len();
    }
    raw_source
}

fn strip_quoted_string_literals(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_str = false;
    let mut esc = false;
    for ch in line.chars() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else {
            out.push(ch);
        }
    }
    out
}

fn estimate_const_table_bytes(prod_src: &str) -> usize {
    let mut total = 0_usize;
    let mut in_table = false;
    let mut bracket_depth = 0_i32;
    for line in prod_src.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        let unquoted = strip_quoted_string_literals(trimmed);
        if !in_table
            && (unquoted.starts_with("pub const ")
                || unquoted.starts_with("const ")
                || unquoted.starts_with("pub static ")
                || unquoted.starts_with("static "))
            && unquoted.contains('=')
            && (unquoted.contains("&[") || unquoted.ends_with('['))
        {
            in_table = true;
        }
        if in_table {
            total += line.len() + 1;
            for b in trimmed.bytes() {
                if b == b'[' {
                    bracket_depth += 1;
                } else if b == b']' {
                    bracket_depth -= 1;
                }
            }
            if bracket_depth <= 0 && trimmed.ends_with(';') {
                in_table = false;
                bracket_depth = 0;
            }
        } else if trimmed.starts_with("prior!(") {
            total += line.len() + 1;
        }
    }
    total
}

pub fn classify_and_measure_cartridge(
    rel_path: &str,
    raw_source: &str,
    max_cartridge_bytes: usize,
    max_spine_bytes: usize,
    soft_warn_lines: usize,
) -> CartridgePageMetrics {
    let effective_max = max_cartridge_bytes.max(4_096);
    let effective_spine_max = max_spine_bytes.max(2_048).min(effective_max);
    let prod_lines = split_production_and_test_lines(rel_path, raw_source).prod_lines;
    let total_lines = raw_source.lines().count();
    let total_bytes = raw_source.len();
    let prod_prefix = slice_production_prefix(raw_source);
    let prod_bytes = prod_prefix.len();
    let estimated_prod_tokens = prod_bytes.div_ceil(4);

    let mut pub_fn_count = 0_usize;
    let mut fn_count = 0_usize;
    let mut mut_ref_count = 0_usize;
    let mut mod_or_use_lines = 0_usize;
    let mut has_embedded_asset_macro = false;

    for line in prod_prefix.lines() {
        let t = line.trim();
        if t.starts_with("//") {
            continue;
        }
        let unquoted_line = strip_quoted_string_literals(t);
        if unquoted_line.contains("include_str!(") || unquoted_line.contains("include_bytes!(") {
            has_embedded_asset_macro = true;
        }
        if t.starts_with("pub fn ") || t.starts_with("pub const fn ") {
            pub_fn_count += 1;
            fn_count += 1;
        } else if t.starts_with("fn ") || t.starts_with("const fn ") {
            fn_count += 1;
        }
        if t.contains("&mut ") {
            mut_ref_count += t.matches("&mut ").count();
        }
        if t.starts_with("pub mod ")
            || t.starts_with("mod ")
            || t.starts_with("pub use ")
            || t.starts_with("pub trait ")
        {
            mod_or_use_lines += 1;
        }
    }

    let const_table_bytes = estimate_const_table_bytes(prod_prefix);
    let is_test_path = rel_path.contains("/tests/") || rel_path.ends_with("_tests.rs");

    let role = if is_test_path {
        CartridgeRole::StatelessOrScopedKernel
    } else if (has_embedded_asset_macro
        && (pub_fn_count >= 6 || mut_ref_count >= 2 || prod_bytes > effective_max))
        || (const_table_bytes >= 6_144 && (fn_count >= 5 || mut_ref_count >= 2))
    {
        CartridgeRole::MixedRoleViolation
    } else if const_table_bytes * 2 >= prod_bytes.max(1) && mut_ref_count == 0 && fn_count <= 2 {
        CartridgeRole::PureDataBank
    } else if mod_or_use_lines >= 2
        && prod_bytes <= effective_spine_max
        && mut_ref_count <= 2
        && fn_count <= 8
    {
        CartridgeRole::ThinRoutingSpine
    } else {
        CartridgeRole::StatelessOrScopedKernel
    };

    let exceeds_page_budget = !is_test_path && prod_bytes > effective_max;
    let is_stealth_byte_monolith = exceeds_page_budget && total_lines <= soft_warn_lines;

    CartridgePageMetrics {
        rel_path: rel_path.to_string(),
        total_bytes,
        prod_bytes,
        estimated_prod_tokens,
        total_lines,
        prod_lines,
        const_table_bytes,
        has_embedded_asset_macro,
        pub_fn_count,
        mut_ref_count,
        role,
        exceeds_page_budget,
        is_stealth_byte_monolith,
    }
}

pub fn audit_workspace_cartridges(
    workspace_sources: &BTreeMap<String, String>,
    cfg: &CraftRigRepoConfig,
) -> WorkspaceCartridgeAudit {
    let mut compliant_cartridges = 0_usize;
    let mut stealth_byte_monoliths = Vec::new();
    let mut oversized_cartridges = Vec::new();
    let mut mixed_role_violations = Vec::new();

    for (rel_path, raw) in workspace_sources {
        if cfg
            .superseded_orphan_assets
            .iter()
            .any(|sup| sup == rel_path)
        {
            continue;
        }
        let metrics = classify_and_measure_cartridge(
            rel_path,
            raw,
            cfg.max_cartridge_bytes,
            cfg.max_spine_bytes,
            cfg.soft_warn_lines,
        );
        if metrics.is_stealth_byte_monolith {
            stealth_byte_monoliths.push(metrics.clone());
        }
        if metrics.exceeds_page_budget {
            oversized_cartridges.push(metrics.clone());
        }
        if metrics.role == CartridgeRole::MixedRoleViolation {
            mixed_role_violations.push(metrics.clone());
        }
        if !metrics.exceeds_page_budget && metrics.role != CartridgeRole::MixedRoleViolation {
            compliant_cartridges += 1;
        }
    }

    stealth_byte_monoliths.sort_by_key(|a| std::cmp::Reverse(a.prod_bytes));
    oversized_cartridges.sort_by_key(|a| std::cmp::Reverse(a.prod_bytes));
    mixed_role_violations.sort_by_key(|a| std::cmp::Reverse(a.prod_bytes));

    WorkspaceCartridgeAudit {
        total_scanned_files: workspace_sources.len(),
        max_cartridge_bytes: cfg.max_cartridge_bytes,
        max_spine_bytes: cfg.max_spine_bytes,
        compliant_cartridges,
        stealth_byte_monoliths,
        oversized_cartridges,
        mixed_role_violations,
    }
}

pub(crate) fn slugify_token(raw: &str) -> String {
    let mut s = String::new();
    let mut prev_under = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch.to_ascii_lowercase());
            prev_under = false;
        } else if !prev_under && !s.is_empty() {
            s.push('_');
            prev_under = true;
        }
    }
    while s.ends_with('_') {
        s.pop();
    }
    if s.len() > 28 {
        s.truncate(28);
        while s.ends_with('_') {
            s.pop();
        }
    }
    s
}

/// Decomposes an arbitrary long R&D or multi-feature prompt *before* code generation into:
/// - Phase A: Frozen `< 80`-line `ThinRoutingSpine` contract (`<domain_dir>/mod.rs`), and
/// - Phase B: Isolated `<= max_cartridge_bytes` single-role leaf cartridges with sibling writes barred.
pub fn plan_pre_ingest_architecture(
    domain_dir: &str,
    raw_prompt: &str,
    max_cartridge_bytes: usize,
) -> PreIngestSlotBlueprint {
    let clean_domain = domain_dir.trim_matches('/').trim();
    let base_dir = if clean_domain.is_empty() {
        "crates/new_domain/src/cartridges"
    } else {
        clean_domain
    };
    let effective_max = max_cartridge_bytes.max(4_096);
    let prompt_sha = sha256_hex(raw_prompt.as_bytes());

    let stopwords: BTreeSet<&str> = [
        "the", "and", "for", "with", "that", "this", "from", "into", "should", "must", "build",
        "make", "code", "file", "files", "system", "model", "models", "future", "program", "data",
        "work", "when", "have", "will", "keep", "around", "before", "after",
    ]
    .into_iter()
    .collect();

    let mut extracted_topics: Vec<(String, CartridgeRole)> = Vec::new();
    let mut seen_slugs: BTreeSet<String> = BTreeSet::new();

    for clause in raw_prompt.split([',', ';', '\n', '.']) {
        let trimmed = clause.trim();
        if trimmed.len() < 6 {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        let role = if lower.contains("catalog")
            || lower.contains("bank")
            || lower.contains("table")
            || lower.contains("list")
            || lower.contains("prior")
            || lower.contains("archive")
        {
            CartridgeRole::PureDataBank
        } else {
            CartridgeRole::StatelessOrScopedKernel
        };

        let mut picked_words = Vec::new();
        for w in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
            if w.len() >= 4 && !stopwords.contains(w) {
                picked_words.push(w);
                if picked_words.len() == 3 {
                    break;
                }
            }
        }
        if picked_words.is_empty() {
            continue;
        }
        let slug = slugify_token(&picked_words.join("_"));
        if slug.len() >= 4 && seen_slugs.insert(slug.clone()) {
            extracted_topics.push((slug, role));
            if extracted_topics.len() >= 8 {
                break;
            }
        }
    }

    if extracted_topics.is_empty() {
        extracted_topics.push((
            "bank_00_primary_data".to_string(),
            CartridgeRole::PureDataBank,
        ));
        extracted_topics.push((
            "kernel_01_stateless_logic".to_string(),
            CartridgeRole::StatelessOrScopedKernel,
        ));
    }

    let phase_a_spine_path = format!("{base_dir}/mod.rs");
    let mut phase_b_leaf_slots = Vec::with_capacity(extracted_topics.len());
    for (idx, (slug, role)) in extracted_topics.into_iter().enumerate() {
        let prefix = match role {
            CartridgeRole::PureDataBank => "bank",
            _ => "kernel",
        };
        let slot_id = format!("slot_{idx:02}_{prefix}_{slug}");
        let target_rel_path = format!("{base_dir}/{prefix}_{idx:02}_{slug}.rs");
        let responsibility_summary = match role {
            CartridgeRole::PureDataBank => format!(
                "Isolated append-only static data bank (`<= {effective_max}` B, `0` `&mut` state, zero embedded solver math)."
            ),
            _ => format!(
                "Isolated stateless execution kernel (`<= {effective_max}` B, zero bulk `const` tables or `include_str!` payloads)."
            ),
        };
        phase_b_leaf_slots.push(PlannedCartridgeSlot {
            slot_id,
            target_rel_path,
            assigned_role: role,
            max_bytes: effective_max,
            sibling_mutation_forbidden: true,
            responsibility_summary,
        });
    }

    PreIngestSlotBlueprint {
        domain_dir: base_dir.to_string(),
        prompt_sha256: prompt_sha,
        phase_a_spine_path,
        phase_a_max_lines: 80,
        phase_a_max_bytes: 4_096,
        phase_b_leaf_slots,
    }
}

/// Pre-ingest gate invoked *before* candidate Station 4 Rust files touch disk or trigger Cargo:
/// - Rejects any newly created `.rs` file whose production payload exceeds `cfg.max_cartridge_bytes`
///   or introduces `CartridgeRole::MixedRoleViolation`.
/// - Rejects any modification to an existing compliant cartridge (`<= max_cartridge_bytes`) that
///   pushes production byte weight above `cfg.max_cartridge_bytes` or degrades into `MixedRoleViolation`.
/// - Enforces a strict monotonic byte ratchet on legacy oversized files (`> max_cartridge_bytes`) so
///   legacy monoliths cannot accumulate new byte mass (`after.prod_bytes <= before.prod_bytes + 512`).
/// - Enforces `sibling_mutation_forbidden` inside any active `ARCHITECTURE_SLOTS.json` domain directory
///   so one edit pass cannot mutate two sibling leaf cartridges simultaneously.
pub fn verify_pre_ingest_cartridge_discipline(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    extracted_files: &[(String, String)],
) -> Result<(), String> {
    let active_locked_domain = fs::read_to_string(repo_root.join(ARCHITECTURE_SLOTS_REL))
        .ok()
        .and_then(|raw| {
            let lock_on = extract_json_bool(&raw, "sibling_mutation_forbidden").unwrap_or(false);
            if lock_on {
                extract_json_string(&raw, "domain_dir").map(|d| {
                    let max_b = extract_json_usize(&raw, "phase_a_max_bytes").unwrap_or(4_096);
                    (d, max_b)
                })
            } else {
                None
            }
        });

    let mut touched_siblings_in_locked_domain = Vec::new();

    for (rel_path, new_code) in extracted_files {
        if !rel_path.ends_with(".rs") {
            continue;
        }
        let after = classify_and_measure_cartridge(
            rel_path,
            new_code,
            cfg.max_cartridge_bytes,
            cfg.max_spine_bytes,
            cfg.soft_warn_lines,
        );
        let disk_path = repo_root.join(rel_path);
        if let Ok(existing_raw) = fs::read_to_string(&disk_path) {
            let before = classify_and_measure_cartridge(
                rel_path,
                &existing_raw,
                cfg.max_cartridge_bytes,
                cfg.max_spine_bytes,
                cfg.soft_warn_lines,
            );
            if !before.exceeds_page_budget && after.exceeds_page_budget {
                return Err(format!(
                    "PRE_INGEST_PAGE_OVERFLOW: `{rel_path}` grew from {} B to {} B (ceiling is {} B / ~{} tokens). Split new payload into a separate single-role leaf cartridge instead of inflating this module.",
                    before.prod_bytes,
                    after.prod_bytes,
                    cfg.max_cartridge_bytes,
                    cfg.max_cartridge_bytes.div_ceil(4)
                ));
            }
            if before.exceeds_page_budget
                && after.prod_bytes > before.prod_bytes.saturating_add(512)
            {
                return Err(format!(
                    "PRE_INGEST_MONOLITH_RATCHET: oversized module `{rel_path}` grew from {} B to {} B; legacy modules above {} B must shrink or delegate to new `<= {}` B leaf cartridges.",
                    before.prod_bytes,
                    after.prod_bytes,
                    cfg.max_cartridge_bytes,
                    cfg.max_cartridge_bytes
                ));
            }
            if before.role != CartridgeRole::MixedRoleViolation
                && after.role == CartridgeRole::MixedRoleViolation
            {
                return Err(format!(
                    "PRE_INGEST_ROLE_MIX_VIOLATION: `{rel_path}` mixed bulk static/embedded data tables ({} B) with executable functions (`pub_fn={}`, `&mut={}`). Separate pure data banks from execution kernels.",
                    after.const_table_bytes, after.pub_fn_count, after.mut_ref_count
                ));
            }
        } else {
            if after.exceeds_page_budget {
                return Err(format!(
                    "PRE_INGEST_NEW_FILE_TOO_HEAVY: new module `{rel_path}` weighs {} B (~{} tokens), exceeding the {} B Attention-Page ceiling. Shard data or kernels into `<= {}` B cartridges.",
                    after.prod_bytes,
                    after.estimated_prod_tokens,
                    cfg.max_cartridge_bytes,
                    cfg.max_cartridge_bytes
                ));
            }
            if after.role == CartridgeRole::MixedRoleViolation {
                return Err(format!(
                    "PRE_INGEST_NEW_FILE_MIXED_ROLE: new module `{rel_path}` violates Single-Role File Purity (`const_table_bytes={}`, `embedded_asset={}`, `pub_fn={}`). Keep PureDataBank files separate from execution kernels.",
                    after.const_table_bytes, after.has_embedded_asset_macro, after.pub_fn_count
                ));
            }
        }

        if let Some((ref domain_dir, spine_max)) = active_locked_domain {
            let spine_rel = format!("{domain_dir}/mod.rs");
            if rel_path == &spine_rel {
                if after.prod_bytes > spine_max.max(cfg.max_spine_bytes) {
                    return Err(format!(
                        "PRE_INGEST_SPINE_BLOATED: routing spine `{rel_path}` weighs {} B (must remain a thin socket contract `<= {}` B).",
                        after.prod_bytes,
                        spine_max.max(cfg.max_spine_bytes)
                    ));
                }
            } else if rel_path.starts_with(&format!("{domain_dir}/")) {
                touched_siblings_in_locked_domain.push(rel_path.clone());
            }
        }
    }

    if touched_siblings_in_locked_domain.len() > 1 {
        return Err(format!(
            "PRE_INGEST_SIBLING_BANK_COLLISION: single pass attempted to mutate {} sibling cartridges inside locked bank directory ({:?}); edit at most one leaf bank per pass.",
            touched_siblings_in_locked_domain.len(),
            touched_siblings_in_locked_domain
        ));
    }

    Ok(())
}

pub use crate::asset_bank_sharder::*;
