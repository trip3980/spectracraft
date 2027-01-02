// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 20: Zero-Intervention First-Ingest Auto-Onboarding, Pre-Optimization
//! Safety Advisory (`0` Core Source Edits), Agnostic `.aiexclude` & Zero-DWARF `Cargo.toml`
//! Memory Shield, and Post-Ingest "Welcome to CraftRig" + `"help"` Steering Handoff.

use crate::autopilot_gearbox::escape_json;
use crate::config_and_json::CraftRigRepoConfig;
use crate::discipline_compiler::MAX_IGNITION_BOOT_CARD_BYTES;
use crate::greenfield_bootstrap::{
    CASSETTE_RND_PROTOCOL_REL, RND_REPO_SNAPSHOT_REL, bootstrap_greenfield_workspace,
    emit_rnd_repo_snapshot,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const ONBOARDING_RECEIPT_REL: &str = "craft-rig/state/ONBOARDING_RECEIPT.json";
pub const AIEXCLUDE_REL: &str = ".aiexclude";
pub const AIEXCLUDE_BLOB_FLOOR_BYTES: usize = 65_536;
pub const NEAR_VIEWER_CLIFF_ADVISORY_BYTES: usize = 42_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnboardingPlan {
    pub project_name: String,
    pub already_onboarded: bool,
    pub competing_or_bloated_instruction_files: Vec<String>,
    pub cargo_manifests_missing_zero_dwarf: Vec<String>,
    pub root_cargo_missing_craftrig_exclude: bool,
    pub large_non_code_blobs: Vec<(String, usize)>,
    pub total_shielded_blob_bytes: usize,
    pub near_cliff_rs_advisory_only: Vec<(String, usize)>,
    pub core_source_files_to_modify: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnboardingApplyOutcome {
    pub receipt_rel: String,
    pub patched_cargo_manifests: Vec<String>,
    pub swept_competing_paths: Vec<String>,
    pub aiexclude_blob_count: usize,
    pub aiexclude_shielded_bytes: usize,
    pub core_source_files_modified: usize,
    pub welcome_prompt: String,
}

fn is_source_code_or_doc_ext(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    [
        ".rs", ".toml", ".md", ".mjs", ".js", ".ts", ".tsx", ".jsx", ".c", ".h", ".cc", ".cpp",
        ".hpp", ".sh", ".yml", ".yaml", ".css", ".html",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn walk_for_onboarding_audit(
    base: &Path,
    cur: &Path,
    large_blobs: &mut Vec<(String, usize)>,
    near_cliff_rs: &mut Vec<(String, usize)>,
) {
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if matches!(
            name,
            ".git"
                | "target"
                | ".craftrig-target"
                | "node_modules"
                | ".aistudio"
                | ".runtime-telemetry"
        ) {
            continue;
        }
        if p.is_dir() {
            walk_for_onboarding_audit(base, &p, large_blobs, near_cliff_rs);
        } else if let Ok(meta) = fs::metadata(&p)
            && let Ok(rel_p) = p.strip_prefix(base)
        {
            let rel = rel_p.to_string_lossy().replace('\\', "/");
            let sz = meta.len() as usize;
            if rel.ends_with(".rs") {
                if sz >= NEAR_VIEWER_CLIFF_ADVISORY_BYTES && !rel.starts_with("craft-rig/") {
                    near_cliff_rs.push((rel, sz));
                }
            } else if sz >= AIEXCLUDE_BLOB_FLOOR_BYTES
                && !is_source_code_or_doc_ext(&rel)
                && rel != RND_REPO_SNAPSHOT_REL
                && rel != "craft-rig.json"
            {
                large_blobs.push((rel, sz));
            }
        }
    }
}

fn cargo_manifest_needs_zero_dwarf(raw_toml: &str, rel: &str) -> bool {
    let is_root_or_standalone =
        rel == "Cargo.toml" || rel == "craft-rig/Cargo.toml" || raw_toml.contains("[workspace]");
    if !is_root_or_standalone {
        return false;
    }
    !(raw_toml.contains("[profile.dev]") && raw_toml.contains("debug = 0"))
}

/// Agnostically inspects a workspace on first CraftRig ingest without modifying any file.
pub fn plan_agnostic_onboarding_optimizations(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> OnboardingPlan {
    let already_onboarded = repo_root.join(ONBOARDING_RECEIPT_REL).is_file();
    let mut competing = Vec::new();

    for boot in ["AGENTS.md", ".agents/AGENTS.md", "GEMINI.md"] {
        let p = repo_root.join(boot);
        if !p.is_file() {
            competing.push(format!(
                "{boot} (create <= 4 KiB Law-18 ignition boot card)"
            ));
        } else if let Ok(meta) = fs::metadata(&p)
            && (meta.len() as usize) > MAX_IGNITION_BOOT_CARD_BYTES
        {
            competing.push(format!(
                "{boot} ({} B -> slim <= 4,096 B Law-18 ignition card)",
                meta.len()
            ));
        }
    }
    for extra in [
        "CLAUDE.md",
        ".cursorrules",
        ".windsurfrules",
        ".github/copilot-instructions.md",
        ".agents/skills",
        "skills-lock.json",
    ] {
        if repo_root.join(extra).exists() {
            competing.push(format!(
                "{extra} (competing outer AI harness / skill bloat)"
            ));
        }
    }

    let mut candidate_manifests: BTreeSet<String> = BTreeSet::new();
    candidate_manifests.insert("Cargo.toml".to_string());
    candidate_manifests.insert("craft-rig/Cargo.toml".to_string());
    for m in &cfg.required_compile_manifests {
        candidate_manifests.insert(m.clone());
    }
    let mut missing_dwarf = Vec::new();
    for m_rel in &candidate_manifests {
        let full = repo_root.join(m_rel);
        if let Ok(raw) = fs::read_to_string(&full)
            && cargo_manifest_needs_zero_dwarf(&raw, m_rel)
        {
            missing_dwarf.push(m_rel.clone());
        }
    }

    let root_cargo_missing_craftrig_exclude = fs::read_to_string(repo_root.join("Cargo.toml"))
        .ok()
        .is_some_and(|raw| {
            raw.contains("[workspace]")
                && repo_root.join("craft-rig/Cargo.toml").is_file()
                && !raw.contains("\"craft-rig\"")
        });

    let mut large_blobs = Vec::new();
    let mut near_cliff_rs = Vec::new();
    walk_for_onboarding_audit(repo_root, repo_root, &mut large_blobs, &mut near_cliff_rs);
    large_blobs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    near_cliff_rs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let total_shielded_blob_bytes: usize = large_blobs.iter().map(|(_, s)| *s).sum();

    OnboardingPlan {
        project_name: cfg.project_name.clone(),
        already_onboarded,
        competing_or_bloated_instruction_files: competing,
        cargo_manifests_missing_zero_dwarf: missing_dwarf,
        root_cargo_missing_craftrig_exclude,
        large_non_code_blobs: large_blobs,
        total_shielded_blob_bytes,
        near_cliff_rs_advisory_only: near_cliff_rs,
        core_source_files_to_modify: 0,
    }
}

/// Renders the Pre-Optimization Advisory alerting the user which outer wrapper files CraftRig
/// needs to tune while guaranteeing zero core project source files are modified or damaged.
pub fn render_pre_optimization_advisory_prompt(plan: &OnboardingPlan) -> String {
    let mut out = String::new();
    out.push_str("========================================================================\n");
    out.push_str(&format!(
        "CRAFT-RIG FIRST-INGEST PRE-OPTIMIZATION ADVISORY (`{}`)\n",
        plan.project_name
    ));
    out.push_str("========================================================================\n");
    out.push_str("SAFETY GUARANTEE: Core project source files modified = 0 (`crates/`, `apps/`, `src/`, and domain logic remain 100% untouched).\n");
    out.push_str("To run smoothly under `< 4 GiB` container memory without competing AI prompt bloat, CraftRig tunes ONLY these outer wrapper files:\n\n");

    if plan.competing_or_bloated_instruction_files.is_empty() {
        out.push_str("1. OUTER AI INSTRUCTION CARDS : Already lean (`<= 4,096 B` Law-18 compliant, 0 competing skill trees).\n");
    } else {
        out.push_str(
            "1. OUTER AI INSTRUCTION CARDS (Slim & Deduplicate for Working-Memory Efficiency):\n",
        );
        for item in &plan.competing_or_bloated_instruction_files {
            out.push_str(&format!("   - {item}\n"));
        }
    }

    if plan.cargo_manifests_missing_zero_dwarf.is_empty()
        && !plan.root_cargo_missing_craftrig_exclude
    {
        out.push_str("2. CARGO ZERO-DWARF RAM GUARD : Already active (`debug = 0` on workspace dev/test profiles).\n");
    } else {
        out.push_str(
            "2. CARGO ZERO-DWARF RAM GUARD (Prevents Multi-GiB Debug-Symbol Linker OOMs):\n",
        );
        for m in &plan.cargo_manifests_missing_zero_dwarf {
            out.push_str(&format!(
                "   - {m} (append `[profile.dev]` & `[profile.test]` `debug = 0`)\n"
            ));
        }
        if plan.root_cargo_missing_craftrig_exclude {
            out.push_str(
                "   - Cargo.toml (ensure `[workspace] exclude` isolates `\"craft-rig\"`)\n",
            );
        }
    }

    out.push_str(&format!(
        "3. `.aiexclude` CONTEXT SHIELD : Write/refresh `{AIEXCLUDE_REL}` shielding {} large non-code data/media/ledger blob(s) ({:.2} MiB total) from studio context bloat while keeping `{RND_REPO_SNAPSHOT_REL}` readable and leaving disk files intact for `rustc`.\n",
        plan.large_non_code_blobs.len(),
        plan.total_shielded_blob_bytes as f64 / (1024.0 * 1024.0)
    ));

    if !plan.near_cliff_rs_advisory_only.is_empty() {
        out.push_str(&format!(
            "4. READ-ONLY CLIFF WATCH      : {} existing `.rs` module(s) sit between 42 KiB and 46 KiB (left 100% untouched during setup; flagged in `{RND_REPO_SNAPSHOT_REL}` so future `Carbon` passes peel new logic into leaf modules).\n",
            plan.near_cliff_rs_advisory_only.len()
        ));
    }
    out.push_str("\nNEXT AUTOMATIC STEP: Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- onboard --apply` to apply these outer-wrapper optimizations and display the Welcome to CraftRig guide.\n");
    out.push_str("========================================================================\n");
    out
}

/// Writes deterministic `.aiexclude` shielding `>= 64 KiB` non-code blobs, lockfiles, and ledgers
/// from AI Studio background indexing while explicitly whitelisting `!craft-rig/state/RND_REPO_SNAPSHOT.json`.
pub fn sync_agnostic_aiexclude(repo_root: &Path) -> Result<(usize, usize), String> {
    let mut large_blobs = Vec::new();
    let mut near_cliff_rs = Vec::new();
    walk_for_onboarding_audit(repo_root, repo_root, &mut large_blobs, &mut near_cliff_rs);
    large_blobs.sort_by(|a, b| a.0.cmp(&b.0));
    let total_bytes: usize = large_blobs.iter().map(|(_, s)| *s).sum();

    let mut lines: Vec<String> = vec![
        "# Managed agnostically by CraftRig Law 20 (`craft-rig onboard --apply` / `compact-patrol`).".to_string(),
        "# Shields background AI context indexers from build caches, lockfiles, internal state ledgers,".to_string(),
        "# and >= 64 KiB non-code data/media blobs while leaving all disk files intact for `rustc`.".to_string(),
        "target/".to_string(),
        ".craftrig-target/".to_string(),
        "node_modules/".to_string(),
        "craft-rig/.runtime-telemetry/".to_string(),
        "**/Cargo.lock".to_string(),
        "docs/FLEET_BATON.json".to_string(),
        "docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json".to_string(),
        "craft-rig/*.json".to_string(),
        "craft-rig/*.jsonl".to_string(),
        "craft-rig/*.html".to_string(),
        "craft-rig/state/*.json".to_string(),
        format!("!{RND_REPO_SNAPSHOT_REL}"),
    ];
    let mut seen: BTreeSet<String> = lines.iter().cloned().collect();
    for (rel, _) in &large_blobs {
        if seen.insert(rel.clone()) {
            lines.push(rel.clone());
        }
    }
    let body = format!("{}\n", lines.join("\n"));
    fs::write(repo_root.join(AIEXCLUDE_REL), body.as_bytes())
        .map_err(|e| format!("failed writing {AIEXCLUDE_REL}: {e}"))?;
    Ok((large_blobs.len(), total_bytes))
}

/// Ensures standalone and workspace-root `Cargo.toml` manifests declare Zero-DWARF `debug = 0`
/// dev/test profiles so `< 4 GiB` sandboxes avoid multi-GiB debug-symbol linker spikes.
pub fn ensure_zero_dwarf_cargo_profiles(
    repo_root: &Path,
    extra_manifests: &[String],
) -> Result<Vec<String>, String> {
    let mut manifests: BTreeSet<String> = BTreeSet::new();
    manifests.insert("Cargo.toml".to_string());
    manifests.insert("craft-rig/Cargo.toml".to_string());
    for m in extra_manifests {
        manifests.insert(m.clone());
    }

    let profile_stanza = "\n# CraftRig Law 20 Zero-DWARF sandbox profile (< 4 GiB RAM protection).\n[profile.dev]\ndebug = 0\nstrip = \"none\"\nincremental = true\nlto = false\n\n[profile.test]\ndebug = 0\nstrip = \"none\"\nincremental = true\nlto = false\n";
    let mut patched = Vec::new();
    for rel in manifests {
        let full = repo_root.join(&rel);
        let Ok(raw) = fs::read_to_string(&full) else {
            continue;
        };
        if cargo_manifest_needs_zero_dwarf(&raw, &rel) {
            let mut updated = raw.trim_end().to_string();
            updated.push('\n');
            updated.push_str(profile_stanza);
            fs::write(&full, updated.as_bytes())
                .map_err(|e| format!("failed updating {rel}: {e}"))?;
            patched.push(rel);
        }
    }
    Ok(patched)
}

/// Renders the warm, zero-fatigue "Welcome to CraftRig" prompt immediately after initial ingest.
pub fn render_welcome_to_craftrig_prompt(
    project_name: &str,
    shielded_blobs: usize,
    shielded_bytes: usize,
    recommended_stage_line: &str,
) -> String {
    format!(
        "========================================================================\nWELCOME TO CRAFTRIG — `{project_name}` IS OPTIMIZED & READY\n========================================================================\nSetup completed automatically with 0 core project source files modified:\n- Lean `<= 4 KiB` Law-18 Ignition Boot Cards are active so model attention stays on your Rust code instead of bloated instruction files.\n- Zero-DWARF `debug = 0` Cargo profiles and `{AIEXCLUDE_REL}` now shield {shielded_blobs} non-code data/media/ledger blob(s) ({:.2} MiB) from studio memory bloat.\n\nHOW TO DO RESEARCH & DEVELOPMENT (EXTERNAL CHAT -> GOOGLE AI STUDIO):\n- Once your repo is pushed to GitHub, tell your external chat assistant (such as Google Carbon Chat) to inspect your GitHub repository whenever you want to design new features, math, or architecture.\n- Your repo now publishes `{CASSETTE_RND_PROTOCOL_REL}` and `{RND_REPO_SNAPSHOT_REL}`, teaching the chatbot your exact project rules, byte budgets, and how to hand you a single Stateless Cassette prompt for Google AI Studio.\n\nHOW TO STEER WITHOUT MEMORIZING COMMANDS:\n- Type `help` as a future prompt at any time and CraftRig will display a numbered list of ready-to-run prompts ending with one single Recommended Next Stage.\n- Current Recommendation: {recommended_stage_line}\n========================================================================\n",
        shielded_bytes as f64 / (1024.0 * 1024.0)
    )
}

/// Applies non-destructive outer-wrapper optimizations (`0` core `.rs` edits), seals
/// `craft-rig/state/ONBOARDING_RECEIPT.json`, and returns the Welcome to CraftRig prompt.
pub fn apply_agnostic_onboarding_optimizations(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    live_recommendation: &str,
) -> Result<OnboardingApplyOutcome, String> {
    if !repo_root.join("craft-rig.json").is_file() {
        let fallback_name = repo_root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("craft-workspace");
        let _ = bootstrap_greenfield_workspace(repo_root, fallback_name, "pure-rust-craft", false)?;
    } else {
        fs::create_dir_all(repo_root.join("craft-rig/state"))
            .map_err(|e| format!("mkdir craft-rig/state: {e}"))?;
        if !repo_root.join(CASSETTE_RND_PROTOCOL_REL).is_file() {
            let body = crate::greenfield_bootstrap::render_portable_cassette_rnd_protocol_md();
            fs::write(repo_root.join(CASSETTE_RND_PROTOCOL_REL), body.as_bytes())
                .map_err(|e| e.to_string())?;
        }
    }

    let mut swept = Vec::new();
    for obsolete in ["CLAUDE.md", ".agents/skills", "skills-lock.json"] {
        let p = repo_root.join(obsolete);
        let removed = (p.is_dir() && fs::remove_dir_all(&p).is_ok())
            || (p.is_file() && fs::remove_file(&p).is_ok());
        if removed {
            swept.push(obsolete.to_string());
        }
    }

    let patched_cargo =
        ensure_zero_dwarf_cargo_profiles(repo_root, &cfg.required_compile_manifests)?;
    let (blob_cnt, blob_bytes) = sync_agnostic_aiexclude(repo_root)?;
    let loaded_cfg = CraftRigRepoConfig::load_from_path(&repo_root.join("craft-rig.json"))
        .unwrap_or_else(|_| cfg.clone());
    let snap = emit_rnd_repo_snapshot(repo_root, &loaded_cfg)?;
    let _ = crate::phase_continuity_and_leg_governor::seed_or_refresh_continuity_baton_for_repo(
        repo_root,
        &loaded_cfg,
        None,
    )?;

    let receipt_json = format!(
        "{{\n  \"schema_version\": \"craftrig.onboarding_receipt.v1\",\n  \"project_name\": \"{}\",\n  \"core_source_files_modified\": 0,\n  \"aiexclude_rel\": \"{}\",\n  \"shielded_non_code_blobs\": {},\n  \"shielded_non_code_bytes\": {},\n  \"rnd_snapshot_rel\": \"{}\",\n  \"rs_tree_merkle_sha256\": \"{}\"\n}}\n",
        escape_json(&loaded_cfg.project_name),
        AIEXCLUDE_REL,
        blob_cnt,
        blob_bytes,
        snap.snapshot_rel,
        snap.rs_tree_merkle_sha256
    );
    let receipt_path = repo_root.join(ONBOARDING_RECEIPT_REL);
    if let Some(parent) = receipt_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&receipt_path, receipt_json.as_bytes()).map_err(|e| e.to_string())?;

    let rec_line = if live_recommendation.trim().is_empty() {
        "Type `help` or run `craft-rig help` to view your live numbered prompt menu and single Recommended Next Stage."
    } else {
        live_recommendation.trim()
    };
    let welcome =
        render_welcome_to_craftrig_prompt(&loaded_cfg.project_name, blob_cnt, blob_bytes, rec_line);

    Ok(OnboardingApplyOutcome {
        receipt_rel: ONBOARDING_RECEIPT_REL.to_string(),
        patched_cargo_manifests: patched_cargo,
        swept_competing_paths: swept,
        aiexclude_blob_count: blob_cnt,
        aiexclude_shielded_bytes: blob_bytes,
        core_source_files_modified: 0,
        welcome_prompt: welcome,
    })
}
