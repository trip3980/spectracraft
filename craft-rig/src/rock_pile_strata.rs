// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 15B — 4-Tier Topological Rock-Pile Dependency Stratum Classifier
//! (`L0`, `L1`, `L2`, `Top`, `<= 24 KiB`).
//!
//! Computes deterministic inbound production fan-in and transitive foundation weight across
//! workspace `.rs` modules so Station 1–4 scheduling and outside-in monolith excavation operate on
//! measured avalanche radius rather than raw line counts alone:
//! - `TopZeroAvalancheOuterRim` (`0` inbound production importers or dedicated test file):
//!   safe outer rim ($b^* \le 7$, eligible for read-only scouts, caged docstrings, and outer-rim tests).
//! - `L2AdapterBridge` (`1..=2` inbound production importers): low-blast-radius leaf/adapter ($b^* \le 2$).
//! - `L1SubsystemSpine` (`3..=6` inbound production importers): mid-tier subsystem spine ($b^* = 1$).
//! - `L0LoadBearingCore` (`>= 7` inbound production importers): deep foundation stone ($b^* = 1$,
//!   mandatory `verify-challenge` signature protection before downstream compilation).

use crate::autopilot_gearbox::escape_json;
use crate::code_token_lock::strip_rust_comments_preserving_code_tokens;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const ROCK_PILE_STRATA_REL: &str = "craft-rig/ROCK_PILE_STRATA.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RockPileStratum {
    L0LoadBearingCore,
    L1SubsystemSpine,
    L2AdapterBridge,
    TopZeroAvalancheOuterRim,
}

impl RockPileStratum {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::L0LoadBearingCore => "L0_LOAD_BEARING_CORE",
            Self::L1SubsystemSpine => "L1_SUBSYSTEM_SPINE",
            Self::L2AdapterBridge => "L2_ADAPTER_BRIDGE",
            Self::TopZeroAvalancheOuterRim => "TOP_ZERO_AVALANCHE_OUTER_RIM",
        }
    }

    pub const fn recommended_max_batch_cards(self) -> usize {
        match self {
            Self::L0LoadBearingCore | Self::L1SubsystemSpine => 1,
            Self::L2AdapterBridge => 2,
            Self::TopZeroAvalancheOuterRim => 7,
        }
    }

    pub const fn safe_for_outer_rim_pebble_tasks(self) -> bool {
        matches!(self, Self::TopZeroAvalancheOuterRim)
    }

    pub fn from_inbound_prod_fan_in(is_test_only: bool, inbound_prod_importers: usize) -> Self {
        if is_test_only || inbound_prod_importers == 0 {
            Self::TopZeroAvalancheOuterRim
        } else if inbound_prod_importers <= 2 {
            Self::L2AdapterBridge
        } else if inbound_prod_importers <= 6 {
            Self::L1SubsystemSpine
        } else {
            Self::L0LoadBearingCore
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleStratumEntry {
    pub rel_path: String,
    pub crate_group: String,
    pub is_test_only: bool,
    pub inbound_prod_importers: usize,
    pub outbound_module_refs: usize,
    pub stratum: RockPileStratum,
    pub recommended_batch_cap: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkspaceRockPileReport {
    pub total_modules: usize,
    pub l0_core_count: usize,
    pub l1_spine_count: usize,
    pub l2_bridge_count: usize,
    pub top_outer_rim_count: usize,
    pub entries: Vec<ModuleStratumEntry>,
}

fn is_dedicated_test_path(rel_path: &str) -> bool {
    rel_path.contains("/tests/")
        || rel_path.contains("/examples/")
        || rel_path.ends_with("_tests.rs")
        || rel_path.ends_with("_test.rs")
        || rel_path.contains("/tests_v")
}

fn crate_group_prefix(rel_path: &str) -> String {
    let parts: Vec<&str> = rel_path.split('/').collect();
    if parts.len() >= 2 && matches!(parts[0], "crates" | "apps" | "research") {
        format!("{}/{}", parts[0], parts[1])
    } else if !parts.is_empty() {
        parts[0].to_owned()
    } else {
        "workspace".to_owned()
    }
}

fn module_stem_of(rel_path: &str) -> String {
    let fname = rel_path.rsplit('/').next().unwrap_or(rel_path);
    let stem = fname.strip_suffix(".rs").unwrap_or(fname);
    if stem == "mod" {
        let parts: Vec<&str> = rel_path.split('/').collect();
        if parts.len() >= 2 {
            return parts[parts.len() - 2].to_owned();
        }
    }
    stem.to_owned()
}

fn extract_referenced_module_stems(prod_code_stripped: &str) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    for marker in ["crate::", "super::", "self::", "mod "] {
        let mut cursor = prod_code_stripped;
        while let Some(pos) = cursor.find(marker) {
            let after = &cursor[pos + marker.len()..];
            let ident: String = after
                .chars()
                .skip_while(|c| *c == ' ')
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !ident.is_empty() && ident != "tests" && ident != "std" {
                refs.insert(ident);
            }
            cursor = after;
        }
    }
    refs
}

pub fn classify_workspace_rock_pile_strata(
    raw_sources: &BTreeMap<String, String>,
) -> WorkspaceRockPileReport {
    let mut stem_index: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut prod_refs_by_file: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for (rel, raw_src) in raw_sources {
        let group = crate_group_prefix(rel);
        let stem = module_stem_of(rel);
        if stem != "lib" && stem != "main" {
            stem_index
                .entry((group.clone(), stem))
                .or_default()
                .push(rel.clone());
        }
        if is_dedicated_test_path(rel) {
            prod_refs_by_file.insert(rel.clone(), BTreeSet::new());
        } else {
            let prod_slice = raw_src.split("#[cfg(test)]").next().unwrap_or(raw_src);
            let stripped = strip_rust_comments_preserving_code_tokens(prod_slice);
            prod_refs_by_file.insert(rel.clone(), extract_referenced_module_stems(&stripped));
        }
    }

    let mut inbound_importers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for rel in raw_sources.keys() {
        inbound_importers.insert(rel.clone(), BTreeSet::new());
    }

    for (src_rel, stems) in &prod_refs_by_file {
        if is_dedicated_test_path(src_rel) {
            continue;
        }
        let group = crate_group_prefix(src_rel);
        for stem in stems {
            if let Some(targets) = stem_index.get(&(group.clone(), stem.clone())) {
                for tgt in targets {
                    if tgt != src_rel
                        && let Some(set) = inbound_importers.get_mut(tgt)
                    {
                        set.insert(src_rel.clone());
                    }
                }
            }
        }
    }

    let mut entries = Vec::with_capacity(raw_sources.len());
    let (mut l0, mut l1, mut l2, mut top) = (0_usize, 0_usize, 0_usize, 0_usize);

    for rel in raw_sources.keys() {
        let test_only = is_dedicated_test_path(rel);
        let inbound = inbound_importers.get(rel).map_or(0, BTreeSet::len);
        let outbound = prod_refs_by_file.get(rel).map_or(0, BTreeSet::len);
        let stratum = RockPileStratum::from_inbound_prod_fan_in(test_only, inbound);
        match stratum {
            RockPileStratum::L0LoadBearingCore => l0 += 1,
            RockPileStratum::L1SubsystemSpine => l1 += 1,
            RockPileStratum::L2AdapterBridge => l2 += 1,
            RockPileStratum::TopZeroAvalancheOuterRim => top += 1,
        }
        entries.push(ModuleStratumEntry {
            rel_path: rel.clone(),
            crate_group: crate_group_prefix(rel),
            is_test_only: test_only,
            inbound_prod_importers: inbound,
            outbound_module_refs: outbound,
            stratum,
            recommended_batch_cap: stratum.recommended_max_batch_cards(),
        });
    }

    entries.sort_by(|a, b| {
        a.stratum
            .cmp(&b.stratum)
            .then_with(|| b.inbound_prod_importers.cmp(&a.inbound_prod_importers))
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });

    WorkspaceRockPileReport {
        total_modules: entries.len(),
        l0_core_count: l0,
        l1_spine_count: l1,
        l2_bridge_count: l2,
        top_outer_rim_count: top,
        entries,
    }
}

pub fn write_rock_pile_strata_report(
    repo_root: &Path,
    report: &WorkspaceRockPileReport,
) -> Result<(), String> {
    let dst = repo_root.join(ROCK_PILE_STRATA_REL);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let mut out = String::with_capacity(report.entries.len() * 220 + 384);
    out.push_str("{\n");
    out.push_str("  \"schema_version\": 1,\n");
    out.push_str(&format!("  \"total_modules\": {},\n", report.total_modules));
    out.push_str(&format!("  \"l0_core_count\": {},\n", report.l0_core_count));
    out.push_str(&format!(
        "  \"l1_spine_count\": {},\n",
        report.l1_spine_count
    ));
    out.push_str(&format!(
        "  \"l2_bridge_count\": {},\n",
        report.l2_bridge_count
    ));
    out.push_str(&format!(
        "  \"top_outer_rim_count\": {},\n",
        report.top_outer_rim_count
    ));
    out.push_str("  \"entries\": [\n");
    let total = report.entries.len();
    for (idx, e) in report.entries.iter().enumerate() {
        out.push_str("    {\n");
        out.push_str(&format!(
            "      \"rel_path\": \"{}\",\n",
            escape_json(&e.rel_path)
        ));
        out.push_str(&format!(
            "      \"crate_group\": \"{}\",\n",
            escape_json(&e.crate_group)
        ));
        out.push_str(&format!("      \"stratum\": \"{}\",\n", e.stratum.as_str()));
        out.push_str(&format!("      \"is_test_only\": {},\n", e.is_test_only));
        out.push_str(&format!(
            "      \"inbound_prod_importers\": {},\n",
            e.inbound_prod_importers
        ));
        out.push_str(&format!(
            "      \"outbound_module_refs\": {},\n",
            e.outbound_module_refs
        ));
        out.push_str(&format!(
            "      \"recommended_batch_cap\": {}\n",
            e.recommended_batch_cap
        ));
        out.push_str(if idx + 1 < total {
            "    },\n"
        } else {
            "    }\n"
        });
    }
    out.push_str("  ]\n}\n");
    fs::write(&dst, out).map_err(|e| format!("write `{ROCK_PILE_STRATA_REL}` failed: {e}"))
}
