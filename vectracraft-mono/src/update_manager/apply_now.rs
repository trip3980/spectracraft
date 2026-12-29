// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Transactional `"update_now"` staged verification and atomic manifest publisher,
//! peeled from `update_manager.rs`.

use super::{
    cargo_bin, patch_craft_libs_pin, patch_report_export_pin_constants, resolve_cargo_target_dir,
    restore_and_verify_file, restore_and_verify_snapshot, run_command_with_timeout, unix_now,
    StagedTarget, StagedWorkspace, UpdateActionResult, UpdateLockGuard, UPDATE_CMD_TIMEOUT,
};
use crate::report_export::CRAFT_LIBS_PINS;
use crate::settings_store::{load_settings, mutate_settings};
use crate::Result;
use std::path::Path;

/// Handle user choice `"update_now"` (Audit H12, M9):
/// Acquires exclusive lock, stages candidate manifests into an isolated temporary workspace,
/// runs `cargo update` + mandatory 20 Hz–20 kHz sweep test + Rust library unit tests with
/// explicit timeouts, and publishes manifests to the live workspace ONLY after all gates pass.
pub fn apply_update_now(
    workspace_root: &Path,
    settings_dir: Option<&Path>,
    target_rev_or_tag: Option<&str>,
) -> Result<UpdateActionResult> {
    let _lock = UpdateLockGuard::acquire(workspace_root)?;

    let root_toml_path = workspace_root.join("Cargo.toml");
    let cargo_toml_path = workspace_root.join("vectracraft-mono/Cargo.toml");
    let cargo_lock_path = workspace_root.join("Cargo.lock");
    let orig_root_toml = std::fs::read_to_string(&root_toml_path).ok();
    let orig_root_toml_bytes = orig_root_toml.as_ref().map(|s| s.as_bytes().to_vec());
    let orig_toml = std::fs::read_to_string(&cargo_toml_path)?;
    let orig_toml_bytes = orig_toml.as_bytes().to_vec();
    let orig_lock_bytes = std::fs::read(&cargo_lock_path).ok();

    let resolved_target: Option<StagedTarget> =
        match target_rev_or_tag.map(str::trim).filter(|t| !t.is_empty()) {
            Some(raw) => Some(StagedTarget::from_raw(raw)?),
            None => load_settings(settings_dir)
                .settings
                .updates
                .pending_staged_target
                .as_deref()
                .and_then(|raw| StagedTarget::from_raw(raw).ok()),
        };

    let (candidate_root_toml, root_pin_changed, candidate_toml, crate_pin_changed, bumped_note) =
        match resolved_target.as_ref() {
            Some(target) => {
                let (patched_root, r_changed) = match orig_root_toml.as_deref() {
                    Some(raw) => {
                        let (p, c) = patch_craft_libs_pin(raw, target);
                        (Some(p), c)
                    }
                    None => (None, false),
                };
                let (patched_crate, c_changed) = patch_craft_libs_pin(&orig_toml, target);
                let note = if r_changed || c_changed {
                    format!(
                        "bumped pinned craft-libs to {}",
                        target.toml_pin_assignment()
                    )
                } else {
                    format!("verified pin {}", target.display_label)
                };
                (patched_root, r_changed, patched_crate, c_changed, note)
            }
            None => (
                orig_root_toml.clone(),
                false,
                orig_toml.clone(),
                false,
                "verified current pins".to_string(),
            ),
        };
    let pin_changed = root_pin_changed || crate_pin_changed;

    let stage = StagedWorkspace::create_with_root(
        workspace_root,
        candidate_root_toml.as_deref(),
        &candidate_toml,
        orig_lock_bytes.as_deref(),
    )?;
    let target_dir = resolve_cargo_target_dir(workspace_root);
    let cargo = cargo_bin();

    if pin_changed {
        let mut upd_args: Vec<&str> = Vec::with_capacity(1 + CRAFT_LIBS_PINS.len() * 2);
        upd_args.push("update");
        for pin in CRAFT_LIBS_PINS {
            upd_args.push("-p");
            upd_args.push(pin.crate_name);
        }
        let upd = match run_command_with_timeout(
            &cargo,
            &upd_args,
            &stage.root,
            &[("CARGO_TARGET_DIR", target_dir.as_path())],
            UPDATE_CMD_TIMEOUT,
        ) {
            Ok(out) => out,
            Err(err) => {
                return Ok(UpdateActionResult {
                    action: "update_now".into(),
                    ok: false,
                    message: format!(
                        "Could not run cargo update in staging ({err}); live workspace was not modified."
                    ),
                    sweep_test_ran: false,
                    sweep_test_passed: false,
                    unit_tests_passed: false,
                    rolled_back: false,
                    rollback_verified: true,
                    staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                    staged_target_detail: resolved_target,
                    dismissed_notice_id: None,
                });
            }
        };
        if !upd.success {
            let reason = if upd.timed_out {
                "timed out and subprocess was terminated".to_string()
            } else {
                upd.stderr
            };
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: format!(
                    "Staged cargo update failed ({reason}); live workspace was not modified."
                ),
                sweep_test_ran: false,
                sweep_test_passed: false,
                unit_tests_passed: false,
                rolled_back: false,
                rollback_verified: true,
                staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                staged_target_detail: resolved_target,
                dismissed_notice_id: None,
            });
        }
    }

    // Mandatory verification gate 1: 10s 20 Hz–20 kHz sine sweep report + viewer + craft-pdf export test
    let sweep = match run_command_with_timeout(
        &cargo,
        &[
            "test",
            "--locked",
            "--release",
            "-p",
            "vectracraft-mono",
            "--test",
            "technical_report_sweep",
        ],
        &stage.root,
        &[("CARGO_TARGET_DIR", target_dir.as_path())],
        UPDATE_CMD_TIMEOUT,
    ) {
        Ok(out) => out,
        Err(err) => {
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: format!(
                    "Could not execute sweep verification ({err}); live workspace was not modified."
                ),
                sweep_test_ran: false,
                sweep_test_passed: false,
                unit_tests_passed: false,
                rolled_back: false,
                rollback_verified: true,
                staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                staged_target_detail: resolved_target,
                dismissed_notice_id: None,
            });
        }
    };
    if !sweep.success {
        let reason = if sweep.timed_out {
            "timed out and subprocess was terminated".to_string()
        } else {
            sweep.stderr
        };
        return Ok(UpdateActionResult {
            action: "update_now".into(),
            ok: false,
            message: format!(
                "Mandatory 20 Hz–20 kHz sweep verification failed in staging ({reason}); live Cargo.toml & Cargo.lock were not modified."
            ),
            sweep_test_ran: true,
            sweep_test_passed: false,
            unit_tests_passed: false,
            rolled_back: false,
            rollback_verified: true,
            staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
            staged_target_detail: resolved_target,
            dismissed_notice_id: None,
        });
    }

    // Mandatory verification gate 2: full library unit tests (including Stage 1 physics + settings_store)
    let unit = match run_command_with_timeout(
        &cargo,
        &[
            "test",
            "--locked",
            "--release",
            "-p",
            "vectracraft-mono",
            "--lib",
        ],
        &stage.root,
        &[("CARGO_TARGET_DIR", target_dir.as_path())],
        UPDATE_CMD_TIMEOUT,
    ) {
        Ok(out) => out,
        Err(err) => {
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: format!(
                    "Could not execute library unit tests ({err}); live workspace was not modified."
                ),
                sweep_test_ran: true,
                sweep_test_passed: true,
                unit_tests_passed: false,
                rolled_back: false,
                rollback_verified: true,
                staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                staged_target_detail: resolved_target,
                dismissed_notice_id: None,
            });
        }
    };
    if !unit.success {
        let reason = if unit.timed_out {
            "timed out and subprocess was terminated".to_string()
        } else {
            unit.stderr
        };
        return Ok(UpdateActionResult {
            action: "update_now".into(),
            ok: false,
            message: format!(
                "Rust library unit tests failed in staging ({reason}); live Cargo.toml & Cargo.lock were not modified."
            ),
            sweep_test_ran: true,
            sweep_test_passed: true,
            unit_tests_passed: false,
            rolled_back: false,
            rollback_verified: true,
            staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
            staged_target_detail: resolved_target,
            dismissed_notice_id: None,
        });
    }

    // All staging verification gates passed -> atomically publish staged manifests to live workspace.
    if pin_changed {
        let mono_lock_path = workspace_root.join("vectracraft-mono/Cargo.lock");
        let orig_mono_lock_bytes = std::fs::read(&mono_lock_path).ok();
        let report_export_path = workspace_root.join("vectracraft-mono/src/report_export.rs");
        let orig_report_export_bytes = std::fs::read(&report_export_path).ok();
        let patched_report_export = match (
            orig_report_export_bytes
                .as_deref()
                .and_then(|b| std::str::from_utf8(b).ok()),
            resolved_target.as_ref(),
        ) {
            (Some(src), Some(target)) => {
                let (patched, changed_rs) = patch_report_export_pin_constants(src, target);
                changed_rs.then_some(patched.into_bytes())
            }
            _ => None,
        };

        let staged_root_toml_bytes = stage
            .root_toml_path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok());
        let staged_toml_bytes = std::fs::read(&stage.cargo_toml_path)?;
        let staged_lock_bytes = std::fs::read(&stage.cargo_lock_path).ok();

        let publish_res: Result<()> = (|| {
            if root_pin_changed {
                if let Some(ref root_bytes) = staged_root_toml_bytes {
                    crate::report_export::atomic_write_bytes(&root_toml_path, root_bytes)?;
                }
            }
            if crate_pin_changed {
                crate::report_export::atomic_write_bytes(&cargo_toml_path, &staged_toml_bytes)?;
            }
            if let Some(ref lock_bytes) = staged_lock_bytes {
                crate::report_export::atomic_write_bytes(&cargo_lock_path, lock_bytes)?;
                if orig_mono_lock_bytes.is_some() {
                    crate::report_export::atomic_write_bytes(&mono_lock_path, lock_bytes)?;
                }
            }
            if let Some(ref rs_bytes) = patched_report_export {
                crate::report_export::atomic_write_bytes(&report_export_path, rs_bytes)?;
            }
            Ok(())
        })();

        if let Err(err) = publish_res {
            let root_ok = match orig_root_toml_bytes.as_deref() {
                Some(orig_root) if root_pin_changed => {
                    restore_and_verify_file(&root_toml_path, orig_root)
                }
                _ => true,
            };
            let crate_and_lock_ok = restore_and_verify_snapshot(
                &cargo_toml_path,
                &orig_toml_bytes,
                &cargo_lock_path,
                orig_lock_bytes.as_deref(),
            );
            let mono_lock_ok = match orig_mono_lock_bytes.as_deref() {
                Some(orig_mono) => restore_and_verify_file(&mono_lock_path, orig_mono),
                None => true,
            };
            let rs_ok = match (
                orig_report_export_bytes.as_deref(),
                patched_report_export.as_ref(),
            ) {
                (Some(orig_rs), Some(_)) => restore_and_verify_file(&report_export_path, orig_rs),
                _ => true,
            };
            let verified = root_ok && crate_and_lock_ok && mono_lock_ok && rs_ok;
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: if verified {
                    format!(
                        "Failed to publish verified manifests ({err}); rolled back and verified original SHA-256 bytes."
                    )
                } else {
                    format!(
                        "Failed to publish verified manifests ({err}); rollback could not verify restored bytes — inspect Cargo.toml and Cargo.lock."
                    )
                },
                sweep_test_ran: true,
                sweep_test_passed: true,
                unit_tests_passed: true,
                rolled_back: verified,
                rollback_verified: verified,
                staged_target: None,
                staged_target_detail: None,
                dismissed_notice_id: None,
            });
        }
    }

    let now_s = format!("unix:{}", unix_now());
    mutate_settings(settings_dir, |s| {
        s.updates.last_action = "updated".into();
        s.updates.pending_staged_target = None;
        s.updates.dismissed_notice_id = None;
        s.updates.last_updated_at = Some(now_s);
    })?;

    Ok(UpdateActionResult {
        action: "update_now".into(),
        ok: true,
        message: format!(
            "Update verified ({bumped_note}): mandatory 20 Hz–20 kHz sweep test and full Rust unit suite passed 100% in isolated staging before publish."
        ),
        sweep_test_ran: true,
        sweep_test_passed: true,
        unit_tests_passed: true,
        rolled_back: false,
        rollback_verified: false,
        staged_target: None,
        staged_target_detail: None,
        dismissed_notice_id: None,
    })
}
