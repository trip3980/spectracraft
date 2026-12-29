// SPDX-License-Identifier: MIT OR Apache-2.0
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]
//! `CraftRig v1.2.0` Unit Tests:
//! 1. Verifies `<= 24,576` B Attention-Page ceiling, `0` brand strings, and Single-Role File Purity
//!    across all `v1.2.0` `craft-rig/src` modules (`rnd_intake_cartridge.rs`, `upstream_qol_scout.rs`,
//!    `cli_v12_intake_and_qol.rs`).
//! 2. Verifies Staged Anti-Panic R&D Intake Cartridges: automatic `SUPERSEDES_SYMBOL` vs. `NEW_SYMBOL`
//!    detection against existing destination files, single-bite prompts that hide `ABSORBED` bites and
//!    inject `ANTI-PANIC REWRITE DIRECTIVE` on rewrites, midstream `EXHAUSTED_VERIFIED_FOR_SWEEP`
//!    sealing (`0` midstream deletions), and phased `D4` `sweep_exhausted_cartridges_on_tidy_pass`
//!    deleting spent staging cartridges only after verifying live destination symbols and logging
//!    `RETIRED_CARTRIDGES_LEDGER.json`.
//! 3. Verifies Read-Only Upstream Reference Scouting (`scout_whitelisted_upstream_and_local_shell`)
//!    and Doorway-Locked Station 2 QoL Leaf Editing (`verify_station2_qol_leaf_edit`), allowing static
//!    menu/help label, section-group, tooltip, and shortcut-caption refinements while rejecting missing
//!    reference digests or any mutation to `ShellCommandId` enum variants or signatures.

use crate::config_and_json::CraftRigRepoConfig;
use crate::pre_ingest_cartridge::{
    CartridgeRole, DEFAULT_MAX_CARTRIDGE_BYTES, DEFAULT_MAX_SPINE_BYTES,
    classify_and_measure_cartridge,
};
use crate::rnd_intake_cartridge::{
    INTAKE_CARTRIDGES_DIR_REL, IntakeBiteDisposition, IntakeLifecycleState,
    RETIRED_CARTRIDGES_LEDGER_REL, build_next_pending_bite_prompt,
    mark_bite_absorbed_and_seal_when_exhausted, stage_rnd_source_into_intake_cartridge,
    sweep_exhausted_cartridges_on_tidy_pass,
};
use crate::upstream_qol_scout::{
    UPSTREAM_REFERENCE_DIGEST_REL, extract_qol_leaf_command_spine_sha256,
    scout_whitelisted_upstream_and_local_shell, verify_station2_qol_leaf_edit,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

#[test]
fn v12_craftrig_modules_obey_24kib_attention_page_and_zero_brand_leakage() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest_dir.join("src");
    let brand_a = format!("{}{}", "vectra", "craft");
    let brand_b = format!("{}{}", "spectra", "craft");

    for fname in [
        "rnd_intake_cartridge.rs",
        "upstream_qol_scout.rs",
        "cli_v12_intake_and_qol.rs",
    ] {
        let body = fs::read_to_string(src_dir.join(fname)).unwrap();
        let lower = body.to_ascii_lowercase();
        assert!(!lower.contains(&brand_a), "`{fname}` leaked brand string");
        assert!(!lower.contains(&brand_b), "`{fname}` leaked brand string");
        let m = classify_and_measure_cartridge(
            fname,
            &body,
            DEFAULT_MAX_CARTRIDGE_BYTES,
            DEFAULT_MAX_SPINE_BYTES,
            1200,
        );
        assert!(
            m.prod_bytes <= DEFAULT_MAX_CARTRIDGE_BYTES,
            "`{fname}` exceeded 24,576 B ({} B)",
            m.prod_bytes
        );
        assert_ne!(m.role, CartridgeRole::MixedRoleViolation);
    }
}

#[test]
fn v12_staged_rnd_intake_eliminates_rewrite_panic_and_sweeps_only_on_phased_d4_pass() {
    let tmp = env::temp_dir().join("craftrig_v12_rnd_intake_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/engine/src")).unwrap();

    let dest_rel = "crates/engine/src/solver.rs";
    let initial_dest = "pub fn solve_step(x: f64) -> f64 {\n    x * 0.5\n}\n";
    fs::write(tmp.join(dest_rel), initial_dest.as_bytes()).unwrap();

    // Incoming R&D drop contains BOTH a rewritten same-name function (`solve_step`) AND a new helper (`compute_energy`)
    let rnd_drop = r#"/// Upgraded R&D step solver.
pub fn solve_step(x: f64) -> f64 {
    (x * 0.75).clamp(-1.0, 1.0)
}

/// Brand-new R&D energy invariant helper.
pub fn compute_energy(buf: &[f64]) -> f64 {
    buf.iter().map(|v| v * v).sum()
}
"#;

    let manifest = stage_rnd_source_into_intake_cartridge(
        &tmp,
        "healer_upgrade_drop",
        rnd_drop,
        dest_rel,
        DEFAULT_MAX_CARTRIDGE_BYTES,
    )
    .unwrap();
    assert_eq!(manifest.bites.len(), 2);
    assert_eq!(manifest.bites[0].primary_symbol, "solve_step");
    assert_eq!(
        manifest.bites[0].disposition,
        IntakeBiteDisposition::SupersedesSymbol
    );
    assert_eq!(manifest.bites[1].primary_symbol, "compute_energy");
    assert_eq!(
        manifest.bites[1].disposition,
        IntakeBiteDisposition::NewSymbol
    );

    // Bite 1 prompt shows ONLY `solve_step` (hiding `compute_energy`) and includes ANTI-PANIC REWRITE DIRECTIVE
    let (b0, p0) = build_next_pending_bite_prompt(&tmp, &manifest.cartridge_id)
        .unwrap()
        .unwrap();
    assert_eq!(b0.bite_id, "bite_00");
    assert!(p0.contains("ANTI-PANIC REWRITE DIRECTIVE"));
    assert!(p0.contains("solve_step"));
    assert!(!p0.contains("compute_energy"));

    // Midstream D4 sweep MUST NOT delete active staged cartridges!
    let mut live_map = BTreeMap::new();
    live_map.insert(dest_rel.to_string(), initial_dest.to_string());
    let swept_midstream = sweep_exhausted_cartridges_on_tidy_pass(&tmp, &live_map).unwrap();
    assert!(swept_midstream.is_empty());
    assert!(
        tmp.join(INTAKE_CARTRIDGES_DIR_REL)
            .join(&manifest.cartridge_id)
            .exists()
    );

    // Simulate absorbing Bite 0 (`solve_step`)
    let after_b0 = "pub fn solve_step(x: f64) -> f64 {\n    (x * 0.75).clamp(-1.0, 1.0)\n}\n";
    fs::write(tmp.join(dest_rel), after_b0.as_bytes()).unwrap();
    let m_after_b0 =
        mark_bite_absorbed_and_seal_when_exhausted(&tmp, &manifest.cartridge_id, "bite_00")
            .unwrap();
    assert_eq!(
        m_after_b0.lifecycle_state,
        IntakeLifecycleState::ActiveStaged
    );

    // Bite 2 prompt now hides absorbed `solve_step` and presents ONLY `compute_energy`!
    let (b1, p1) = build_next_pending_bite_prompt(&tmp, &manifest.cartridge_id)
        .unwrap()
        .unwrap();
    assert_eq!(b1.bite_id, "bite_01");
    assert!(p1.contains("SINGLE-BITE ADDITION DIRECTIVE"));
    assert!(p1.contains("compute_energy"));
    assert!(!p1.contains("solve_step"));

    // Attempting to mark Bite 1 absorbed BEFORE writing `compute_energy` to dest_rel is rejected!
    assert!(
        mark_bite_absorbed_and_seal_when_exhausted(&tmp, &manifest.cartridge_id, "bite_01")
            .is_err()
    );

    // Integrate Bite 1 (`compute_energy`) and verify automatic midstream seal (still on disk until D4 sweep!)
    let after_b1 = format!(
        "{after_b0}\npub fn compute_energy(buf: &[f64]) -> f64 {{\n    buf.iter().map(|v| v * v).sum()\n}}\n"
    );
    fs::write(tmp.join(dest_rel), after_b1.as_bytes()).unwrap();
    let m_sealed =
        mark_bite_absorbed_and_seal_when_exhausted(&tmp, &manifest.cartridge_id, "bite_01")
            .unwrap();
    assert_eq!(
        m_sealed.lifecycle_state,
        IntakeLifecycleState::ExhaustedVerifiedForSweep
    );
    assert!(
        build_next_pending_bite_prompt(&tmp, &manifest.cartridge_id)
            .unwrap()
            .is_none()
    );
    assert!(
        tmp.join(INTAKE_CARTRIDGES_DIR_REL)
            .join(&manifest.cartridge_id)
            .exists(),
        "Exhausted cartridge must remain intact midstream until the phased D4 dead-code sweep runs"
    );

    // Phased D4 Dead-Code & Bloat-Reduction Sweep verifies both symbols live and purges spent cartridge!
    live_map.insert(dest_rel.to_string(), after_b1);
    let swept = sweep_exhausted_cartridges_on_tidy_pass(&tmp, &live_map).unwrap();
    assert_eq!(swept.len(), 1);
    assert_eq!(swept[0].cartridge_id, manifest.cartridge_id);
    assert_eq!(swept[0].absorbed_bites_count, 2);
    assert!(
        !tmp.join(INTAKE_CARTRIDGES_DIR_REL)
            .join(&manifest.cartridge_id)
            .exists()
    );
    assert!(tmp.join(RETIRED_CARTRIDGES_LEDGER_REL).exists());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v12_upstream_scout_and_command_spine_lock_guard_smaller_model_qol_shell_updates() {
    let tmp = env::temp_dir().join("craftrig_v12_qol_cage_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("apps/shell/src")).unwrap();

    fs::write(
        tmp.join("Cargo.toml"),
        b"[workspace]\n# demo = { git = \"https://github.com/example/ref-ui\", rev = \"111122223333\" }\ndemo = { git = \"https://github.com/example/ref-ui\", rev = \"4557d965013a\" }\n",
    )
    .unwrap();

    let qol_rel = "apps/shell/src/menu_catalog.rs";
    let before_leaf = r#"#![forbid(unsafe_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShellCommandId {
    OpenFile,
    OpenPreferences,
    OpenHelp,
}

pub struct MenuItemSpec {
    pub group: &'static str,
    pub label: &'static str,
    pub command: ShellCommandId,
}

pub const MENU_ITEMS: &[MenuItemSpec] = &[
    MenuItemSpec { group: "File", label: "Open...", command: ShellCommandId::OpenFile },
    MenuItemSpec { group: "Edit", label: "Prefs", command: ShellCommandId::OpenPreferences },
];
"#;
    fs::write(tmp.join(qol_rel), before_leaf.as_bytes()).unwrap();

    let cfg = CraftRigRepoConfig {
        ui_src_dir: "apps/shell/src".to_string(),
        forbid_neuter_pronouns_in_comments: true,
        whitelisted_upstream_repos: vec![
            "ref-ui | https://github.com/example/ref-ui.git | main | src/shell.rs".to_string(),
        ],
        qol_leaf_files: vec![qol_rel.to_string()],
        ..CraftRigRepoConfig::default()
    };

    // 1. Editing BEFORE running `scout-upstream` is rejected (must compare against repo reference first!)
    let polished_leaf = r#"#![forbid(unsafe_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShellCommandId {
    OpenFile,
    OpenPreferences,
    OpenHelp,
}

pub struct MenuItemSpec {
    pub group: &'static str,
    pub label: &'static str,
    pub command: ShellCommandId,
}

pub const MENU_ITEMS: &[MenuItemSpec] = &[
    MenuItemSpec { group: "Import", label: "Open Audio…", command: ShellCommandId::OpenFile },
    MenuItemSpec { group: "Workstation", label: "Preferences… (Cmd+,)", command: ShellCommandId::OpenPreferences },
    MenuItemSpec { group: "Reference", label: "Studio Guide (F1)", command: ShellCommandId::OpenHelp },
];
"#;
    let err_no_digest =
        verify_station2_qol_leaf_edit(&tmp, &cfg, qol_rel, before_leaf, polished_leaf).unwrap_err();
    assert!(err_no_digest.contains("QOL_REFERENCE_CHECK_MISSING"));

    // 2. Run offline read-only upstream scout to materialize UPSTREAM_REFERENCE_DIGEST.json
    let digest = scout_whitelisted_upstream_and_local_shell(&tmp, &cfg, false).unwrap();
    assert!(tmp.join(UPSTREAM_REFERENCE_DIGEST_REL).exists());
    assert_eq!(digest.upstream_repos.len(), 1);
    assert_eq!(digest.upstream_repos[0].local_pinned_rev, "4557d965013a");
    assert_eq!(digest.qol_leaves.len(), 1);
    assert_eq!(digest.qol_leaves[0].declared_enum_variant_count, 3);

    // 3. Now safe menu label/grouping/help catalog QoL update with identical ShellCommandId spine PASSES!
    let (s1, v1) = extract_qol_leaf_command_spine_sha256(before_leaf);
    let (s2, v2) = extract_qol_leaf_command_spine_sha256(polished_leaf);
    assert_eq!((s1, v1), (s2, v2));
    verify_station2_qol_leaf_edit(&tmp, &cfg, qol_rel, before_leaf, polished_leaf).unwrap();

    // 4. Attempting to add, delete, or rename a `ShellCommandId` enum variant is REJECTED!
    let tampered_enum = polished_leaf.replace("OpenHelp,", "OpenHelp,\n    InventedDangerButton,");
    let err_spine = verify_station2_qol_leaf_edit(&tmp, &cfg, qol_rel, before_leaf, &tampered_enum)
        .unwrap_err();
    assert!(err_spine.contains("QOL_COMMAND_SPINE_LOCK_VIOLATED"));

    let _ = fs::remove_dir_all(&tmp);
}
