// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `update_manager`.
use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vectracraft_upd_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn explicit_pin_validation_accepts_tags_and_commits_and_rejects_floating_branches() {
    assert!(is_valid_explicit_pin("v0.1.0"));
    assert!(is_valid_explicit_pin("0.2.4"));
    assert!(is_valid_explicit_pin(
        "05b99ee5dcd64f2c954a693ef361301214ddc3c7"
    ));
    assert!(!is_valid_explicit_pin("main"));
    assert!(!is_valid_explicit_pin("master"));
    assert!(!is_valid_explicit_pin("v1.0.0-alpha.1"));
    assert!(!is_valid_explicit_pin("=0.1.0"));
    assert!(!is_valid_explicit_pin("--help"));
    assert!(!is_valid_explicit_pin(""));
}

#[test]
fn m9_staged_target_roundtrips_raw_legacy_and_json_formats() {
    let from_tag = StagedTarget::from_raw("v0.2.1").unwrap();
    assert_eq!(from_tag.pin, "v0.2.1");
    assert_eq!(from_tag.kind, "tag");
    assert_eq!(from_tag.display_label, "craft-libs@v0.2.1");

    // Legacy display string persisted by older versions parses cleanly without failing validation
    let from_legacy = StagedTarget::from_raw("craft-libs@v0.2.1").unwrap();
    assert_eq!(from_legacy, from_tag);

    // Persisted JSON round-trips cleanly
    let json = from_tag.to_persisted_json();
    let from_json = StagedTarget::from_raw(&json).unwrap();
    assert_eq!(from_json, from_tag);

    // Commit SHA sets kind = "rev"
    let from_rev = StagedTarget::from_raw("craft-libs@abcdef123456").unwrap();
    assert_eq!(from_rev.pin, "abcdef123456");
    assert_eq!(from_rev.kind, "rev");

    // Floating branch rejected
    assert!(StagedTarget::from_raw("craft-libs@main").is_err());
}

#[test]
fn h12_exclusive_update_lock_blocks_live_holder_and_reclaims_stale_pid() {
    let dir = temp_dir("lock");
    fn alive_1001(pid: u32) -> bool {
        pid == 1001
    }
    fn none_alive(_pid: u32) -> bool {
        false
    }

    let guard1 = UpdateLockGuard::acquire_with_liveness(&dir, 1001, alive_1001).unwrap();
    // Second caller while PID 1001 is alive must fail
    assert!(UpdateLockGuard::acquire_with_liveness(&dir, 2002, alive_1001).is_err());

    // Simulate crash (forget guard so lock remains on disk) -> dead PID allows reclamation
    std::mem::forget(guard1);
    let guard2 = UpdateLockGuard::acquire_with_liveness(&dir, 2002, none_alive).unwrap();
    drop(guard2);
    assert!(!dir.join(UPDATE_LOCK_FILE).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn h12_missing_cargo_leaves_live_workspace_untouched() {
    struct EnvRestoreGuard {
        key: &'static str,
        prev: Option<std::ffi::OsString>,
    }
    impl Drop for EnvRestoreGuard {
        fn drop(&mut self) {
            if let Some(ref val) = self.prev {
                std::env::set_var(self.key, val);
            } else {
                std::env::remove_var(self.key);
            }
        }
    }

    let _env_lock = crate::settings_store::test_env_lock()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let prev = std::env::var_os("VECTRACRAFT_CARGO_BIN");
    let _restore = EnvRestoreGuard {
        key: "VECTRACRAFT_CARGO_BIN",
        prev,
    };

    let dir = temp_dir("missing_cargo");
    let crate_dir = dir.join("vectracraft-mono");
    std::fs::create_dir_all(crate_dir.join("src")).unwrap();
    let toml_body = format!(
        "[package]\nname = \"vectracraft-mono\"\n[dependencies]\ncraft-pdf = {{ git = \"https://github.com/storytold/craft-libs\", {CRAFT_LIBS_PIN_KIND} = \"{CRAFT_LIBS_PIN}\" }}\n"
    );
    std::fs::write(
        dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"vectracraft-mono\"]\n",
    )
    .unwrap();
    std::fs::write(crate_dir.join("Cargo.toml"), &toml_body).unwrap();
    std::fs::write(dir.join("Cargo.lock"), "# original lock\n").unwrap();

    let orig_toml_sha = sha256(toml_body.as_bytes());
    let orig_lock_sha = sha256(b"# original lock\n");

    // Point VECTRACRAFT_CARGO_BIN at nonexistent executable under synchronized lock
    std::env::set_var(
        "VECTRACRAFT_CARGO_BIN",
        "/nonexistent/vectracraft-cargo-bin",
    );
    let settings_dir = temp_dir("missing_cargo_settings");
    let res = apply_update_now(&dir, Some(&settings_dir), Some("v9.9.9")).unwrap();
    drop(_restore);

    assert!(!res.ok);
    assert!(res.rollback_verified);
    assert_eq!(
        sha256(&std::fs::read(crate_dir.join("Cargo.toml")).unwrap()),
        orig_toml_sha
    );
    assert_eq!(
        sha256(&std::fs::read(dir.join("Cargo.lock")).unwrap()),
        orig_lock_sha
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&settings_dir);
}

#[test]
fn h12_verified_rollback_checks_restored_sha256_bytes() {
    let dir = temp_dir("rollback_verify");
    let toml_path = dir.join("Cargo.toml");
    let lock_path = dir.join("Cargo.lock");
    let orig_toml = b"orig-toml-bytes";
    let orig_lock = b"orig-lock-bytes";
    std::fs::write(&toml_path, b"corrupted-partial-write").unwrap();
    std::fs::write(&lock_path, b"corrupted-lock").unwrap();

    let ok = restore_and_verify_snapshot(&toml_path, orig_toml, &lock_path, Some(orig_lock));
    assert!(ok);
    assert_eq!(std::fs::read(&toml_path).unwrap(), orig_toml);
    assert_eq!(std::fs::read(&lock_path).unwrap(), orig_lock);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn direct_dep_parser_extracts_exact_versions_and_skips_git_entries() {
    let sample = r#"
[dependencies]
craft-pdf = { git = "https://github.com/storytold/craft-libs", rev = "05b99ee5" }
hound = "=3.5.1"
serde = { version = "=1.0.228", features = ["derive"] }
rfd = { version = "=0.15.4", optional = true }

[dev-dependencies]
png = "=0.18.1"
"#;
    let deps = parse_direct_deps_from_toml(sample);
    assert_eq!(
        deps,
        vec![
            ("hound".into(), "3.5.1".into(), false),
            ("serde".into(), "1.0.228".into(), false),
            ("rfd".into(), "0.15.4".into(), true),
        ]
    );
}

#[test]
fn r14_staged_workspace_copies_source_qualification_and_capture_reference() {
    let dir = temp_dir("r14_staged_assets");
    let crate_dir = dir.join("vectracraft-mono");
    std::fs::create_dir_all(crate_dir.join("src")).unwrap();
    std::fs::create_dir_all(crate_dir.join("source-qualification")).unwrap();
    std::fs::create_dir_all(crate_dir.join("capture-reference")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[workspace]\nmembers=[\"vectracraft-mono\"]\n",
    )
    .unwrap();
    std::fs::write(dir.join("Cargo.lock"), "# lock\n").unwrap();
    std::fs::write(
        crate_dir.join("Cargo.toml"),
        "[package]\nname=\"vectracraft-mono\"\n",
    )
    .unwrap();
    std::fs::write(
        crate_dir.join("source-qualification/manifest.json"),
        "{\"schema_version\":1}",
    )
    .unwrap();
    std::fs::write(
        crate_dir.join("capture-reference/source-profiles-138.json"),
        "[]",
    )
    .unwrap();

    let staged = StagedWorkspace::create(
        &dir,
        "[package]\nname=\"vectracraft-mono\"\n",
        Some(b"# lock\n"),
    )
    .unwrap();
    assert!(staged
        .root
        .join("vectracraft-mono/source-qualification/manifest.json")
        .exists());
    assert!(staged
        .root
        .join("vectracraft-mono/capture-reference/source-profiles-138.json")
        .exists());
    drop(staged);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stage1_workspace_dep_parser_resolves_workspace_inherited_versions_and_skips_git() {
    let root_toml = r#"
[workspace]
members = ["vectracraft-mono", "apps/vectracraft-gpui"]

[workspace.dependencies]
craft-pdf = { git = "https://github.com/storytold/craft-libs", rev = "05b99ee5", default-features = false }
gpui = { git = "https://github.com/zed-industries/zed", rev = "ed8dc1b6" }
hound = "=3.5.1"
serde = { version = "=1.0.228", features = ["derive"] }
rodio = { version = "=0.20.1", default-features = false }
"#;
    let crate_toml = r#"
[dependencies]
craft-pdf.workspace = true
hound.workspace = true
serde = { workspace = true, features = ["derive"] }
rodio = { workspace = true, optional = true }
rustfft = "=6.4.1"
"#;
    assert_eq!(
        parse_workspace_members_from_toml(root_toml),
        vec![
            "vectracraft-mono".to_string(),
            "apps/vectracraft-gpui".to_string()
        ]
    );
    let deps = parse_direct_deps_with_workspace(crate_toml, Some(root_toml));
    assert_eq!(
        deps,
        vec![
            ("hound".into(), "3.5.1".into(), false),
            ("serde".into(), "1.0.228".into(), false),
            ("rodio".into(), "0.20.1".into(), true),
            ("rustfft".into(), "6.4.1".into(), false),
        ]
    );
}

#[test]
fn stage1_staged_workspace_stages_gpui_member_and_patches_root_workspace_pins() {
    let dir = temp_dir("stage1_ws_gpui");
    let crate_dir = dir.join("vectracraft-mono");
    let gpui_dir = dir.join("apps/vectracraft-gpui");
    std::fs::create_dir_all(crate_dir.join("src")).unwrap();
    std::fs::create_dir_all(gpui_dir.join("src")).unwrap();

    let root_toml = format!(
        "[workspace]\nmembers = [\n    \"vectracraft-mono\",\n    \"apps/vectracraft-gpui\",\n]\ndefault-members = [\"vectracraft-mono\"]\n\n[workspace.dependencies]\ncraft-pdf = {{ git = \"https://github.com/storytold/craft-libs\", {CRAFT_LIBS_PIN_KIND} = \"{CRAFT_LIBS_PIN}\" }}\n"
    );
    let crate_toml =
        "[package]\nname = \"vectracraft-mono\"\n[dependencies]\ncraft-pdf.workspace = true\n";
    let gpui_toml = "[package]\nname = \"vectracraft-gpui\"\nversion = \"0.1.0\"\n";
    std::fs::write(dir.join("Cargo.toml"), &root_toml).unwrap();
    std::fs::write(dir.join("Cargo.lock"), "# lock\n").unwrap();
    std::fs::write(crate_dir.join("Cargo.toml"), crate_toml).unwrap();
    std::fs::write(gpui_dir.join("Cargo.toml"), gpui_toml).unwrap();
    std::fs::write(
        gpui_dir.join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"1.100.0\"\n",
    )
    .unwrap();
    std::fs::write(gpui_dir.join("src/main.rs"), "fn main() {}\n").unwrap();

    let target = StagedTarget::from_raw("v0.2.0").unwrap();
    let (patched_root, root_changed) = patch_craft_libs_pin(&root_toml, &target);
    let (_, crate_changed) = patch_craft_libs_pin(crate_toml, &target);
    assert!(root_changed);
    assert!(!crate_changed);
    assert!(patched_root.contains("tag = \"v0.2.0\""));

    let staged =
        StagedWorkspace::create_with_root(&dir, Some(&patched_root), crate_toml, Some(b"# lock\n"))
            .unwrap();
    assert!(staged
        .root
        .join("apps/vectracraft-gpui/Cargo.toml")
        .is_file());
    assert!(staged
        .root
        .join("apps/vectracraft-gpui/rust-toolchain.toml")
        .exists());
    assert!(staged
        .root
        .join("apps/vectracraft-gpui/src/main.rs")
        .exists());
    assert!(std::fs::read_to_string(staged.root.join("Cargo.toml"))
        .unwrap()
        .contains("tag = \"v0.2.0\""));

    drop(staged);
    let _ = std::fs::remove_dir_all(&dir);
}
