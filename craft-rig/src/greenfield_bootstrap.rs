// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 19: Greenfield `craft-rig/state/` Bootstrap, Self-Teaching GitHub Chat
//! R&D Handshake (`RND_REPO_SNAPSHOT.json`), Pre-Flight `verify-cassette` Triad Gate, and
//! Five-Workflow Team Quickstart.

use crate::autopilot_gearbox::escape_json;
use crate::config_and_json::CraftRigRepoConfig;
use crate::sha256::sha256_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const STATE_DIR_REL: &str = "craft-rig/state";
pub const RND_REPO_SNAPSHOT_REL: &str = "craft-rig/state/RND_REPO_SNAPSHOT.json";
pub const CASSETTE_RND_PROTOCOL_REL: &str = "craft-rig/CASSETTE_RND_PROTOCOL.md";
pub const MAX_RND_SNAPSHOT_BYTES: usize = 24_576;
pub const NEAR_CARTRIDGE_WARN_BYTES: usize = 18_432;

/// Resolves a per-project ledger path under `craft-rig/state/<filename>`, falling back cleanly
/// to legacy `craft-rig/<filename>` when an existing workspace stores ledgers at top level.
pub fn resolve_state_file_path(repo_root: &Path, filename: &str) -> PathBuf {
    let isolated = repo_root.join(STATE_DIR_REL).join(filename);
    if isolated.exists() {
        return isolated;
    }
    let legacy = repo_root.join("craft-rig").join(filename);
    if legacy.exists() {
        return legacy;
    }
    isolated
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GreenfieldInitReport {
    pub project_slug: String,
    pub profile_id: String,
    pub created_files: Vec<String>,
    pub state_dir_rel: String,
    pub snapshot_rel: String,
}

fn sanitize_project_slug(raw: &str) -> Result<String, String> {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch == ' ') && !slug.is_empty() && !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        return Err("project name must contain at least one ASCII letter or digit".to_string());
    }
    Ok(slug)
}

fn write_if_absent(
    repo_root: &Path,
    rel: &str,
    content: &str,
    created: &mut Vec<String>,
) -> Result<(), String> {
    let full = repo_root.join(rel);
    if full.exists() {
        return Ok(());
    }
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(&full, content.as_bytes()).map_err(|e| format!("write {}: {e}", full.display()))?;
    created.push(rel.to_string());
    Ok(())
}

/// Bootstraps a clean, zero-ghost project workspace with isolated `craft-rig/state/` ledgers,
/// `<= 4,096 B` Law-18 Ignition Boot Cards, `CASSETTE_RND_PROTOCOL.md`, and optional Rust crates.
pub fn bootstrap_greenfield_workspace(
    repo_root: &Path,
    project_name_raw: &str,
    profile_raw: &str,
    scaffold_crates: bool,
) -> Result<GreenfieldInitReport, String> {
    let slug = sanitize_project_slug(project_name_raw)?;
    let crate_ident = slug.replace('-', "_");
    let profile_id = if profile_raw.trim().is_empty() {
        "pure-rust-craft"
    } else {
        profile_raw.trim()
    };
    for dir_rel in [
        STATE_DIR_REL,
        ".aistudio",
        ".agents",
        "docs/patrol_checkpoints",
    ] {
        let p = repo_root.join(dir_rel);
        fs::create_dir_all(&p).map_err(|e| format!("mkdir {}: {e}", p.display()))?;
    }

    let mut created = Vec::new();
    let cfg_json = format!(
        "{{\n  \"project_name\": \"{}\",\n  \"discipline_profile_id\": \"{}\",\n  \"discipline_philosophy\": \"100% safe cross-platform Rust (#![forbid(unsafe_code)]), zero Python scripts, <= 24 KiB leaf cartridges, and protected human sign-off.\",\n  \"forbidden_file_suffixes\": [\".py\", \".ipynb\"],\n  \"banned_prod_patterns\": [\".unwrap(\", \".expect(\", \"todo!(\", \"unimplemented!(\", \"dbg!(\"],\n  \"forbidden_layer_imports\": [\n    \"crates/ -> egui::\",\n    \"crates/ -> gpui::\"\n  ],\n  \"scan_roots\": [\"crates\", \"apps\"],\n  \"ui_src_dir\": \"apps\",\n  \"max_cartridge_bytes\": 24576,\n  \"max_spine_bytes\": 16384,\n  \"max_lockfile_packages\": 850\n}}\n",
        escape_json(&slug),
        escape_json(profile_id)
    );
    write_if_absent(repo_root, "craft-rig.json", &cfg_json, &mut created)?;

    if scaffold_crates && !repo_root.join("Cargo.toml").exists() {
        let core_rel = format!("crates/{slug}-core");
        let qa_rel = format!("crates/{slug}-qa");
        let app_rel = format!("apps/{slug}-native");
        let ws_toml = format!(
            "[workspace]\nresolver = \"2\"\nmembers = [\n    \"{core_rel}\",\n    \"{qa_rel}\",\n    \"{app_rel}\",\n]\nexclude = [\"craft-rig\"]\n"
        );
        write_if_absent(repo_root, "Cargo.toml", &ws_toml, &mut created)?;
        write_if_absent(
            repo_root,
            &format!("{core_rel}/Cargo.toml"),
            &format!(
                "[package]\nname = \"{slug}-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\npath = \"src/lib.rs\"\n"
            ),
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            &format!("{core_rel}/src/lib.rs"),
            "#![forbid(unsafe_code)]\n//! Pure deterministic domain cartridge (`<= 24 KiB`).\n\npub fn deterministic_gain_clamp(val: f64, ceiling: f64) -> f64 {\n    if !val.is_finite() || !ceiling.is_finite() || ceiling <= 0.0 {\n        return 0.0;\n    }\n    val.clamp(-ceiling, ceiling)\n}\n\n#[cfg(test)]\nmod tests_core;\n",
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            &format!("{core_rel}/src/tests_core.rs"),
            "use super::deterministic_gain_clamp;\n\n#[test]\nfn clamps_finite_and_rejects_nan() {\n    assert_eq!(deterministic_gain_clamp(2.5, 1.0), 1.0);\n    assert_eq!(deterministic_gain_clamp(f64::NAN, 1.0), 0.0);\n}\n",
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            &format!("{qa_rel}/Cargo.toml"),
            &format!(
                "[package]\nname = \"{slug}-qa\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{slug}-core = {{ path = \"../{slug}-core\" }}\n"
            ),
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            &format!("{qa_rel}/src/lib.rs"),
            &format!(
                "#![forbid(unsafe_code)]\n//! Real-world qualification harness for `{slug}`.\n\npub fn verify_reference_fixture() -> bool {{\n    ({crate_ident}_core::deterministic_gain_clamp(0.5, 1.0) - 0.5).abs() < 1e-12\n}}\n"
            ),
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            &format!("{app_rel}/Cargo.toml"),
            &format!(
                "[package]\nname = \"{slug}-native\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{slug}-core = {{ path = \"../../crates/{slug}-core\" }}\n"
            ),
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            &format!("{app_rel}/src/main.rs"),
            &format!(
                "#![forbid(unsafe_code)]\nfn main() {{\n    let sample = {crate_ident}_core::deterministic_gain_clamp(0.25, 1.0);\n    println!(\"{slug}-native ready (sample={{sample:.2}})\");\n}}\n"
            ),
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            "docs/MATH_SPEC.md",
            &format!(
                "# `{slug}` — Canonical Mathematical & Invariant Specification\n\nRecord derived equations, units, domain bounds, and falsification invariants here during `Phase 0` of every Chat R&D Cassette.\n"
            ),
            &mut created,
        )?;
        write_if_absent(
            repo_root,
            "STATE.json",
            "{\n  \"schema_version\": \"1.0\",\n  \"baseline_verified\": true\n}\n",
            &mut created,
        )?;
    }

    let h = "##";
    let root_agents = format!(
        "# `{slug}` — CraftRig Ignition Boot Card (`AGENTS.md`, `<= 4 KiB` Law 18)\n\n{h} Sandbox Builder Rules\n1. Run `CARGO_BUILD_JOBS=1 cargo run --quiet --manifest-path craft-rig/Cargo.toml -- status` and `next-bite` at session start; save `> 24 KiB` prompts into `.aistudio/` and step `verify-cassette` + `cassette-next`.\n2. Lighter models (`Hydrogen`, `Helium`, `Neon`) run strictly zero-edit Pass-1 read-only `400`-line room scouting (`clipboard-next`); `Carbon` is the sole production `.rs` operator for Pass-2 repairs and outside-in leaf peels (`1`-strike bailout).\n3. Finish `100%` of active Pass-1 read-only walks (`[Slot 2]`) before Pass-2 fixes (`[Slot 1]`) and halt automatically on `[Slot 0] FULL_SYSTEM_SCAN_CONVERGED_GREEN_HALT_AUTOMATED_PATROL`.\n4. External GitHub Chat R&D Models (Carbon Chat / Web LLM without a shell): Read `craft-rig/CASSETTE_RND_PROTOCOL.md` and `craft-rig/state/RND_REPO_SNAPSHOT.json` before authoring any Cassette.\n"
    );
    write_if_absent(repo_root, "AGENTS.md", &root_agents, &mut created)?;
    write_if_absent(repo_root, ".agents/AGENTS.md", &root_agents, &mut created)?;
    let gemini_md = format!(
        "# `{slug}` — Gemini Ignition Pointer (`<= 12` Lines)\nFollow `AGENTS.md` and `craft-rig.json` via `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-bite` (`<= 4,096 B` Law 18).\nExternal Chat R&D: Read `craft-rig/CASSETTE_RND_PROTOCOL.md` and `craft-rig/state/RND_REPO_SNAPSHOT.json`.\nLighter models (`Hydrogen`, `Helium`, `Neon`) stay zero-edit read-only; `Carbon` executes all production `.rs` edits.\n"
    );
    write_if_absent(repo_root, "GEMINI.md", &gemini_md, &mut created)?;
    write_if_absent(
        repo_root,
        CASSETTE_RND_PROTOCOL_REL,
        &render_portable_cassette_rnd_protocol_md(),
        &mut created,
    )?;

    write_if_absent(
        repo_root,
        "craft-rig/state/MASTER_COMPLETION_LEDGER.json",
        "{\n  \"schema_version\": \"craftrig.master_ledger.v1\",\n  \"completed_units\": 0\n}\n",
        &mut created,
    )?;
    write_if_absent(
        repo_root,
        "craft-rig/state/CRATE_HARDENING_LEDGER.json",
        "{\n  \"crates\": {}\n}\n",
        &mut created,
    )?;
    write_if_absent(
        repo_root,
        "craft-rig/state/CHALLENGE_COMPARATOR_LOCK.json",
        "{\n  \"schema_version\": \"craftrig.challenge_lock.v1\",\n  \"modules\": {}\n}\n",
        &mut created,
    )?;
    write_if_absent(
        repo_root,
        "craft-rig/state/ROCK_PILE_STRATA.json",
        "{\n  \"schema_version\": \"craftrig.strata.v1\",\n  \"modules\": {}\n}\n",
        &mut created,
    )?;
    write_if_absent(
        repo_root,
        "docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json",
        "{\n  \"schema_version\": \"craftrig.compacted_patrol_ledger.v1\",\n  \"total_archived_receipts\": 0,\n  \"archived_ticket_receipts\": 0,\n  \"archived_fix_receipts\": 0,\n  \"stale_or_deleted_block_reports_pruned\": 0,\n  \"last_ticket_seq\": 0,\n  \"closed_card_ids\": [],\n  \"active_verified_block_anchors\": {}\n}\n",
        &mut created,
    )?;
    write_if_absent(
        repo_root,
        "docs/FLEET_BATON.json",
        "{\n  \"campaign_epoch\": \"GREENFIELD_INIT_V1\",\n  \"tier_1_peon_queue\": [],\n  \"tier_2_structural_queue\": [],\n  \"tier_3_kingpin_queue\": [],\n  \"files\": {}\n}\n",
        &mut created,
    )?;

    let loaded_cfg =
        CraftRigRepoConfig::load_from_path(&repo_root.join("craft-rig.json")).unwrap_or_default();
    let _ = crate::onboarding_and_workspace_diet::ensure_zero_dwarf_cargo_profiles(
        repo_root,
        &loaded_cfg.required_compile_manifests,
    )?;
    let (blob_cnt, blob_bytes) =
        crate::onboarding_and_workspace_diet::sync_agnostic_aiexclude(repo_root)?;
    let snap = emit_rnd_repo_snapshot(repo_root, &loaded_cfg)?;
    let receipt_body = format!(
        "{{\n  \"schema_version\": \"craftrig.onboarding_receipt.v1\",\n  \"project_name\": \"{}\",\n  \"core_source_files_modified\": 0,\n  \"aiexclude_rel\": \".aiexclude\",\n  \"shielded_non_code_blobs\": {},\n  \"shielded_non_code_bytes\": {},\n  \"rnd_snapshot_rel\": \"{}\",\n  \"rs_tree_merkle_sha256\": \"{}\"\n}}\n",
        escape_json(&loaded_cfg.project_name),
        blob_cnt,
        blob_bytes,
        snap.snapshot_rel,
        snap.rs_tree_merkle_sha256
    );
    write_if_absent(
        repo_root,
        crate::onboarding_and_workspace_diet::ONBOARDING_RECEIPT_REL,
        &receipt_body,
        &mut created,
    )?;
    if !created.iter().any(|p| p == &snap.snapshot_rel) {
        created.push(snap.snapshot_rel.clone());
    }

    Ok(GreenfieldInitReport {
        project_slug: slug,
        profile_id: profile_id.to_string(),
        created_files: created,
        state_dir_rel: STATE_DIR_REL.to_string(),
        snapshot_rel: snap.snapshot_rel,
    })
}

pub fn render_portable_cassette_rnd_protocol_md() -> String {
    let h2 = "##";
    let d_file = concat!("##", "# File: `path/to/module.rs`");
    let d_edit = concat!("##", "# Edit: `path/to/existing.rs`");
    let d_del = concat!("##", "# Delete: `path/to/obsolete.rs`");
    let d_comp = concat!(
        "##",
        "# CompactPatrol: `docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json`"
    );
    format!(
        "# CraftRig External Chat R&D & Google AI Studio Cassette Protocol (Law 19)\n\nSPDX-License-Identifier: MIT OR Apache-2.0\n\n{h2} 1. Purpose: Two-Surface Handshake (GitHub Chat R&D -> Sandbox Builder)\nExternal frontier chat sessions (such as Google Carbon Chat browsing GitHub without a compiler shell) perform mathematical derivation, edge-case falsification, and architecture design first, then emit **one self-slicing Stateless Cassette Markdown document** for Google AI Studio.\n\n{h2} 2. Single-Read Repository X-Ray Before Drafting\n1. Read `craft-rig.json` for project red lines (`forbidden_file_suffixes`, `banned_prod_patterns`, `forbidden_layer_imports`, `enforced_doorknobs`, `max_cartridge_bytes`).\n2. Read `craft-rig/state/RND_REPO_SNAPSHOT.json` (`<= 24 KiB`) for the full crate inventory and `near_ceiling_modules` (`>= 18,432 B`). Whenever a target `.rs` file sits near `24,576 B` (or `46,080 B` on grandfathered hubs), peel new logic into a fresh `Phase 1` leaf module rather than appending inline.\n3. Fetch exact live target lines from GitHub `HEAD` before writing `<<<<SEARCH` blocks — never reconstruct context lines from memory.\n\n{h2} 3. Four-Phase Prompt + Math + Code + Proof Triad\n`craft-rig cassette-next` slices any Cassette automatically into four compilation-safe phases:\n- **Phase 0 (`Manifests, Math & Doorknobs`)**: Record new equations, symbols, units, and domain bounds in `docs/MATH_SPEC.md` alongside any new `enforced_doorknobs` in `craft-rig.json` so derivations never remain stranded in chat history.\n- **Phase 1 (`New <= 24,576 B Pure Leaf Modules & Sibling Tests`)**: Emit `{d_file}` followed by a 4-backtick code block (`<= 24,576 B`, `#![forbid(unsafe_code)]`, zero `.unwrap()` / `.expect()`), paired with a dedicated `tests_*.rs` proof module.\n- **Phase 2 (`Topological <= 3-File Surgical Edits`)**: Emit `{d_edit}` with exact `<<<<SEARCH` / `====` / `>>>>REPLACE` blocks. Because `cassette-next` groups `.rs` surgical edits into `<= 3`-file bites (`MAX_FILES_PER_SURGICAL_BITE = 3`), keep coupled signature + caller updates inside the same 3-file tuple or add an additive delegating bridge function first so every intermediate bite compiles cleanly.\n- **Phase 3 (`Deletions, Compaction & Final Seal`)**: Emit `{d_del}` or `{d_comp}`, then instruct the sandbox runner to execute `craft-rig verify-cassette --prompt .aistudio/<CASSETTE>.md`, step `cassette-next` to convergence, run `verify-challenge` + `verify-green`, finish any active Pass-1 read-only scan (`[Slot 2]`) before Pass-2 `Carbon` repairs (`[Slot 1]`), and halt automatically on `[Slot 0]`.\n"
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RndRepoSnapshotSummary {
    pub snapshot_rel: String,
    pub total_rs_files: usize,
    pub total_rs_lines: usize,
    pub near_ceiling_count: usize,
    pub snapshot_bytes: usize,
    pub rs_tree_merkle_sha256: String,
}

fn walk_rs_files_sorted(
    base: &Path,
    cur: &Path,
    out: &mut BTreeMap<String, (usize, usize, String)>,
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
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            walk_rs_files_sorted(base, &p, out);
        } else if name.ends_with(".rs")
            && let Ok(bytes) = fs::read(&p)
            && let Ok(rel) = p.strip_prefix(base)
        {
            let rel_s = rel.to_string_lossy().replace('\\', "/");
            let lines = bytes.iter().filter(|&&b| b == b'\n').count()
                + usize::from(!bytes.is_empty() && !bytes.ends_with(b"\n"));
            out.insert(rel_s, (bytes.len(), lines, sha256_hex(&bytes)));
        }
    }
}

/// Emits deterministic `< 24 KiB` `craft-rig/state/RND_REPO_SNAPSHOT.json` for GitHub R&D models.
pub fn emit_rnd_repo_snapshot(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Result<RndRepoSnapshotSummary, String> {
    let mut files = BTreeMap::new();
    let mut roots = cfg.scan_roots.clone();
    if repo_root.join("craft-rig/src").is_dir() && !roots.iter().any(|r| r == "craft-rig") {
        roots.push("craft-rig".to_string());
    }
    roots.sort();
    roots.dedup();
    for r in &roots {
        let full = repo_root.join(r);
        if full.is_dir() {
            walk_rs_files_sorted(repo_root, &full, &mut files);
        }
    }

    let mut merkle_acc = String::new();
    let mut total_lines = 0_usize;
    let mut crate_stats: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    let mut near_ceiling: Vec<(usize, String)> = Vec::new();

    for (rel, (b_len, l_cnt, sha)) in &files {
        total_lines += *l_cnt;
        merkle_acc.push_str(rel);
        merkle_acc.push(':');
        merkle_acc.push_str(sha);
        merkle_acc.push('\n');

        let parts: Vec<&str> = rel.split('/').collect();
        let group = if parts.len() >= 2 && matches!(parts[0], "crates" | "apps" | "research") {
            format!("{}/{}", parts[0], parts[1])
        } else {
            parts[0].to_string()
        };
        let entry = crate_stats.entry(group).or_insert((0, 0, 0));
        entry.0 += 1;
        entry.1 += *l_cnt;
        if *b_len > entry.2 {
            entry.2 = *b_len;
        }
        if *b_len >= NEAR_CARTRIDGE_WARN_BYTES {
            near_ceiling.push((*b_len, rel.clone()));
        }
    }
    near_ceiling.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let tree_sha = sha256_hex(merkle_acc.as_bytes());

    let mut crates_rows = Vec::new();
    for (grp, (f_cnt, l_cnt, max_b)) in &crate_stats {
        crates_rows.push(format!(
            "    {{\"group\": \"{}\", \"rs_files\": {}, \"lines\": {}, \"max_module_bytes\": {}}}",
            escape_json(grp),
            f_cnt,
            l_cnt,
            max_b
        ));
    }

    let render_with_cap = |cap: usize| -> String {
        let mut watch_rows = Vec::new();
        for (b_len, rel) in near_ceiling.iter().take(cap) {
            let rem_24 = cfg.max_cartridge_bytes.saturating_sub(*b_len);
            let rem_46 = 46_080_usize.saturating_sub(*b_len);
            watch_rows.push(format!(
                "    {{\"path\": \"{}\", \"bytes\": {}, \"headroom_to_24kib\": {}, \"headroom_to_46kib\": {}}}",
                escape_json(rel),
                b_len,
                rem_24,
                rem_46
            ));
        }
        format!(
            "{{\n  \"schema_version\": \"craftrig.rnd_repo_snapshot.v1\",\n  \"project_name\": \"{}\",\n  \"discipline_profile_id\": \"{}\",\n  \"protocol_spec_rel\": \"{}\",\n  \"rs_tree_merkle_sha256\": \"{}\",\n  \"total_rs_files\": {},\n  \"total_rs_lines\": {},\n  \"max_cartridge_bytes\": {},\n  \"max_spine_bytes\": {},\n  \"viewer_cliff_bytes\": 46080,\n  \"max_files_per_phase2_surgical_bite\": 3,\n  \"crate_groups\": [\n{}\n  ],\n  \"near_ceiling_modules_total\": {},\n  \"near_ceiling_modules\": [\n{}\n  ]\n}}\n",
            escape_json(&cfg.project_name),
            escape_json(&cfg.discipline_cartridge.profile_id),
            CASSETTE_RND_PROTOCOL_REL,
            tree_sha,
            files.len(),
            total_lines,
            cfg.max_cartridge_bytes,
            cfg.max_spine_bytes,
            crates_rows.join(",\n"),
            near_ceiling.len(),
            watch_rows.join(",\n")
        )
    };

    let mut cap = near_ceiling.len().min(120);
    let mut json_body = render_with_cap(cap);
    while json_body.len() > MAX_RND_SNAPSHOT_BYTES && cap > 0 {
        cap /= 2;
        json_body = render_with_cap(cap);
    }

    let out_path = repo_root.join(RND_REPO_SNAPSHOT_REL);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(&out_path, json_body.as_bytes())
        .map_err(|e| format!("write {}: {e}", out_path.display()))?;

    Ok(RndRepoSnapshotSummary {
        snapshot_rel: RND_REPO_SNAPSHOT_REL.to_string(),
        total_rs_files: files.len(),
        total_rs_lines: total_lines,
        near_ceiling_count: near_ceiling.len(),
        snapshot_bytes: json_body.len(),
        rs_tree_merkle_sha256: tree_sha,
    })
}
