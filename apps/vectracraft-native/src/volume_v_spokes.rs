// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dedicated Volume V GPUI Spoke Module (`Bite 5A`: Non-Destructive Batch Shadow-Mirror,
//! Consolidated `.vcpack` Vault, Hybrid Pocket Strip, and `24`-Family Codec & Sample-Library
//! Header-Only Auto-Discovery Browser).
//!
//! Routes strictly through the central `crate::app` hub shell (`Law 10` Anti-Web Hub-and-Spoke
//! Topology: zero sideways spoke-to-spoke imports and `< 900` lines).

#![forbid(unsafe_code)]

use crate::app::{VectraCraftGpuiApp, WorkstationHubState};
use std::path::Path;
use vectracraft_mono::codec_and_library_autodiscovery::{
    AutoDiscoveryScanConfig, DiscoveryPassSummary, LibraryOptInDecision, LibraryOptInState,
    approve_all_pending_libraries, default_platform_host_codec_roots,
    default_platform_sample_library_roots, ingest_opted_in_libraries_into_catalog,
    save_discovery_state_ledger_atomic, scan_codecs_and_sample_libraries_fast,
    set_library_opt_in_decision,
};
use vectracraft_mono::non_destructive_batch_mirror::{
    BatchMirrorConfig, BatchMirrorRunReport, BatchOutputMode, StandaloneVectorExtension,
    lookup_mirrored_vector_for_source_file, lookup_vector_in_consolidated_vcpack_vault,
    run_non_destructive_batch_mirror, strip_hybrid_pockets_from_tree,
};
use vectracraft_mono::report_export::atomic_write_bytes;
use vectracraft_mono::vc_codec::{
    DecodedVcs1Pocket, PassthroughObservationalFoundation, VX_ACCEPT_EULA_ENV_VAR,
    VX_LICENSE_ENV_VAR, VxAiTrainingClearanceTag, VxExecutionSurface, VxLayerAttributionFoundation,
    active_vx_provenance_banner, build_minimal_riff_wav_16bit, evaluate_clickwrap_eula_gate,
    probe_and_decode_any_dual_codec_container,
};

impl WorkstationHubState {
    /// Returns the live offline `VectraCraft` / `VectraCraft VX` provenance banner paired with
    /// the Always-Green `VXD1` export badge and pure-physics `PassthroughObservationalFoundation` lane count.
    pub fn vx_provenance_and_attribution_summary(&self) -> String {
        let banner = active_vx_provenance_banner(VxExecutionSurface::InteractiveCreatorWorkstation);
        let badge = VxAiTrainingClearanceTag::vectracraft_first_party_export_badge();
        let badge_wire = badge.to_export_wire_bytes();
        let foundation = PassthroughObservationalFoundation;
        let topology = foundation.topology();
        format!(
            "{banner} · VXD1 Codec Philosophy: ALWAYS GREEN (Shared Physical Learning — Intentional Peace Charter, 0x{:02X}) · Attribution Socket: {:?} ({} master lane, 0 neural weights)",
            badge_wire[3],
            topology,
            topology.lane_count()
        )
    }

    /// Selects one of the three non-destructive batch output modes (`MirroredVectorFolder`,
    /// `ConsolidatedVcpackVault`, or `AtomicHybridContainerAttach`).
    pub fn select_shadow_mirror_mode(&mut self, mode_index: usize) {
        self.shadow_mirror_mode = match mode_index {
            0 => BatchOutputMode::MirroredVectorFolder {
                mirror_root: self.shadow_mirror_output_path.clone(),
                extension: self.shadow_mirror_ext,
            },
            1 => {
                let vault_file = if self
                    .shadow_mirror_output_path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    == Some("vcpack")
                {
                    self.shadow_mirror_output_path.clone()
                } else {
                    self.shadow_mirror_output_path
                        .join("Consolidated_Catalog.vcpack")
                };
                BatchOutputMode::ConsolidatedVcpackVault {
                    vault_path: vault_file,
                }
            }
            _ => BatchOutputMode::AtomicHybridContainerAttach {
                copy_output_root: Some(self.shadow_mirror_output_path.clone()),
            },
        };
    }

    /// Builds a `BatchMirrorConfig` anchored on `BatchMirrorConfig::mirrored_folder_archival`
    /// and executes `run_non_destructive_batch_mirror`.
    pub fn execute_shadow_mirror_batch(&mut self) -> Result<BatchMirrorRunReport, String> {
        let mut cfg = BatchMirrorConfig::mirrored_folder_archival(
            self.shadow_mirror_source_root.clone(),
            self.shadow_mirror_output_path.clone(),
        );
        cfg.output_mode = self.shadow_mirror_mode.clone();
        cfg.import_intent = self.import_intent;
        cfg.upward_body_lift_amount = self.import_body_lift_amount;
        cfg.peel_passive_room_hiss = self.import_body_lift_amount > 0.0;
        cfg.auto_heal_faults = self.import_body_lift_amount > 0.0;

        let report = run_non_destructive_batch_mirror(&cfg, Some(&self.rosetta_204_bank))?;
        self.shadow_mirror_status = format!(
            "Processed {}/{} audio files (resumed {}, collisions {}) · {} B vectors",
            report.newly_processed_files,
            report.discovered_audio_files,
            report.incremental_skipped_files,
            report.collision_disambiguated_files,
            report.total_vector_or_pocket_bytes
        );
        self.last_batch_mirror_report = Some(report.clone());
        Ok(report)
    }

    /// Verifies a mirrored standalone vector sidecar (`MirroredVectorFolder`), consolidated
    /// `.vcpack` vault entry (`ConsolidatedVcpackVault`), or hybrid Dual-Codec carrier against
    /// `source_file`.
    pub fn verify_shadow_mirror_or_vault_entry(
        &mut self,
        source_file: &Path,
        rel_hint: Option<&str>,
    ) -> Result<String, String> {
        match &self.shadow_mirror_mode {
            BatchOutputMode::MirroredVectorFolder { mirror_root, .. } => {
                let (rec, pocket) =
                    lookup_mirrored_vector_for_source_file(mirror_root, source_file)?;
                let kind_tag = match pocket {
                    DecodedVcs1Pocket::MultiSignalBundle(_) => "VCS1MSB1",
                    DecodedVcs1Pocket::SamplerFiveLayerReceipt(_) => "VCS14BL1",
                    DecodedVcs1Pocket::FullSongTransducerReceipt(_) => "VCS1TB4R",
                    DecodedVcs1Pocket::VectorSceneV1(_) => "VCS1",
                };
                let msg = format!(
                    "Verified mirrored sidecar {} -> {} ({kind_tag}, Rosetta {})",
                    rec.source_rel_path, rec.vector_rel_path, rec.matched_rosetta_id
                );
                self.shadow_mirror_status = msg.clone();
                Ok(msg)
            }
            BatchOutputMode::ConsolidatedVcpackVault { vault_path } => {
                let derived_rel = source_file
                    .strip_prefix(&self.shadow_mirror_source_root)
                    .ok()
                    .map(|rel| rel.to_string_lossy().replace('\\', "/"));
                let rel_lookup = rel_hint.or(derived_rel.as_deref());
                let (rec, _pocket) =
                    lookup_vector_in_consolidated_vcpack_vault(vault_path, rel_lookup, None)?;
                let msg = format!(
                    "Verified .vcpack vault entry {} (CRC-32 0x{:08X}, Rosetta {})",
                    rec.vector_rel_path, rec.vector_crc32, rec.matched_rosetta_id
                );
                self.shadow_mirror_status = msg.clone();
                Ok(msg)
            }
            BatchOutputMode::AtomicHybridContainerAttach { copy_output_root } => {
                let probe_target = match (
                    copy_output_root,
                    source_file.strip_prefix(&self.shadow_mirror_source_root),
                ) {
                    (Some(copy_root), Ok(rel)) => copy_root.join(rel),
                    _ => source_file.to_path_buf(),
                };
                let bytes = std::fs::read(&probe_target).map_err(|err| {
                    format!("read hybrid carrier {}: {err}", probe_target.display())
                })?;
                match probe_and_decode_any_dual_codec_container(&bytes) {
                    Ok(Some((kind, _))) => {
                        let msg = format!(
                            "Verified hybrid Dual-Codec pocket ({kind:?}) in {}",
                            probe_target.display()
                        );
                        self.shadow_mirror_status = msg.clone();
                        Ok(msg)
                    }
                    Ok(None) => Err(format!(
                        "No Dual-Codec pocket present in {}",
                        probe_target.display()
                    )),
                    Err(err) => Err(format!("Dual-Codec decode failed: {err:?}")),
                }
            }
        }
    }

    /// Strips hybrid `VCS1` pockets across `target_root` via `strip_hybrid_pockets_from_tree`.
    pub fn strip_hybrid_tree(&mut self, target_root: &Path) -> Result<usize, String> {
        let count = strip_hybrid_pockets_from_tree(target_root)?;
        self.shadow_mirror_status = format!(
            "Stripped {count} hybrid Dual-Codec file(s) under {} back to untouched carrier bytes.",
            target_root.display()
        );
        Ok(count)
    }

    /// Runs bounded header-only (`<= 4 KB`) codec and sample-library discovery across configured roots.
    pub fn run_fast_library_discovery_scan(&mut self) -> DiscoveryPassSummary {
        let roots = if self.custom_library_scan_roots.is_empty() {
            default_platform_sample_library_roots()
        } else {
            self.custom_library_scan_roots.clone()
        };
        let cfg = AutoDiscoveryScanConfig {
            library_roots: roots,
            host_codec_roots: default_platform_host_codec_roots(),
            max_depth: 5,
            max_entries: 4_096,
            run_codec_self_tests: false,
        };
        let (inventory, summary) =
            scan_codecs_and_sample_libraries_fast(&cfg, &mut self.discovery_ledger);
        self.codec_inventory = inventory;
        self.last_discovery_summary = Some(summary.clone());
        let _ =
            save_discovery_state_ledger_atomic(&self.discovery_ledger_path, &self.discovery_ledger);
        summary
    }

    /// Applies an explicit `LibraryOptInDecision` to `library_id` and saves the atomic ledger.
    pub fn apply_library_opt_in_choice(
        &mut self,
        library_id: &str,
        decision: LibraryOptInDecision,
    ) -> Result<LibraryOptInState, String> {
        let state = set_library_opt_in_decision(&mut self.discovery_ledger, library_id, decision)?;
        save_discovery_state_ledger_atomic(&self.discovery_ledger_path, &self.discovery_ledger)?;
        Ok(state)
    }

    /// Approves all pending sample libraries and persists the discovery state ledger atomically.
    pub fn approve_all_pending_sample_libs(&mut self) -> Result<usize, String> {
        let count = approve_all_pending_libraries(&mut self.discovery_ledger);
        save_discovery_state_ledger_atomic(&self.discovery_ledger_path, &self.discovery_ledger)?;
        Ok(count)
    }

    /// Ingests all user-approved sample libraries into `opted_in_catalog` and replaces catalog zones cleanly.
    pub fn ingest_approved_libraries(&mut self) -> Result<usize, String> {
        let catalog = ingest_opted_in_libraries_into_catalog(&mut self.discovery_ledger)?;
        let entry_count = catalog.entries.len();
        let prev_zones = &self.opted_in_catalog.zero_handle_mount.zones;
        self.virtual_mount.zones.retain(|existing| {
            !prev_zones
                .iter()
                .any(|pz| pz.locator == existing.locator && pz.label == existing.label)
        });
        for mut zone in catalog.zero_handle_mount.zones.clone() {
            if !self
                .virtual_mount
                .zones
                .iter()
                .any(|existing| existing.locator == zone.locator && existing.label == zone.label)
            {
                zone.zone_id = self.virtual_mount.zones.len();
                self.virtual_mount.zones.push(zone);
            }
        }
        for (idx, zone) in self.virtual_mount.zones.iter_mut().enumerate() {
            zone.zone_id = idx;
        }
        self.opted_in_catalog = catalog;
        save_discovery_state_ledger_atomic(&self.discovery_ledger_path, &self.discovery_ledger)?;
        Ok(entry_count)
    }
}

impl VectraCraftGpuiApp {
    // --- Offline First-Launch VCSAL-1.0 Clickwrap EULA & SHA-256 Receipt Gate ---

    /// Evaluates whether the current workstation session holds an active `VCSAL-1.0` receipt
    /// matching the compile-time `LICENSE` SHA-256 digest (or explicit CI / Polar environment
    /// authorization).
    pub fn is_clickwrap_eula_accepted(&self) -> bool {
        let receipt = self.settings.to_vx_eula_receipt();
        let env_accept = std::env::var(VX_ACCEPT_EULA_ENV_VAR).ok();
        let vx_key = std::env::var(VX_LICENSE_ENV_VAR).ok();
        evaluate_clickwrap_eula_gate(
            receipt.as_ref(),
            false,
            env_accept.as_deref(),
            vx_key.as_deref(),
        )
        .is_accepted()
    }

    /// Records affirmative user assent to `VCSAL-1.0` in `[eula]` of `config.toml` and unlocks
    /// the workstation canvas immediately.
    pub fn accept_first_launch_vcsal_eula(&mut self) {
        self.settings
            .record_affirmative_eula_assent("gpui_first_launch_clickwrap");
        match vectracraft_mono::settings_store::save_settings(
            self.settings_dir.as_deref(),
            self.settings.clone(),
        ) {
            Ok(snap) => {
                self.settings = snap.settings;
                self.error_banner = None;
                self.status_line = format!(
                    "Accepted VCSAL-1.0 License (SHA-256: {}) — Workstation Ready.",
                    crate::app::short_sha_prefix(&self.settings.eula.accepted_license_sha256, 16)
                );
            }
            Err(err) => {
                self.error_banner = Some(format!("Failed to persist EULA receipt: {err}"));
            }
        }
        self.request_repaint();
    }

    pub fn set_batch_shadow_mirror_mode(&mut self, mode_index: usize) {
        self.hub.select_shadow_mirror_mode(mode_index);
        self.request_repaint();
    }

    pub fn toggle_shadow_mirror_vector_extension(&mut self) {
        self.hub.shadow_mirror_ext = match self.hub.shadow_mirror_ext {
            StandaloneVectorExtension::Vcs1 => StandaloneVectorExtension::Scvec,
            StandaloneVectorExtension::Scvec => StandaloneVectorExtension::Vcs1,
        };
        if let BatchOutputMode::MirroredVectorFolder { mirror_root, .. } =
            &self.hub.shadow_mirror_mode
        {
            self.hub.shadow_mirror_mode = BatchOutputMode::MirroredVectorFolder {
                mirror_root: mirror_root.clone(),
                extension: self.hub.shadow_mirror_ext,
            };
        }
        self.request_repaint();
    }

    pub fn pick_shadow_mirror_source_folder(&mut self) {
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            self.hub.shadow_mirror_source_root = dir;
            self.request_repaint();
        }
    }

    pub fn pick_shadow_mirror_output_folder(&mut self) {
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            self.hub.shadow_mirror_output_path = dir;
            let idx = match self.hub.shadow_mirror_mode {
                BatchOutputMode::MirroredVectorFolder { .. } => 0,
                BatchOutputMode::ConsolidatedVcpackVault { .. } => 1,
                BatchOutputMode::AtomicHybridContainerAttach { .. } => 2,
            };
            self.hub.select_shadow_mirror_mode(idx);
            self.request_repaint();
        }
    }

    pub fn run_batch_shadow_mirror_job(&mut self) {
        if !self.hub.shadow_mirror_source_root.exists()
            && let Some((sr, left, _right)) = self.active_stereo_f32()
        {
            let _ = std::fs::create_dir_all(&self.hub.shadow_mirror_source_root);
            let safe_sr = sr.clamp(8_000, 384_000);
            let pcm16: Vec<i16> = left
                .iter()
                .take((safe_sr as usize).saturating_mul(2))
                .map(|&sample| {
                    let s = if sample.is_finite() {
                        sample.clamp(-0.999, 0.999)
                    } else {
                        0.0
                    };
                    (s * 32_767.0).round() as i16
                })
                .collect();
            let wav = build_minimal_riff_wav_16bit(&pcm16, safe_sr, 1);
            let seed_file = self.hub.shadow_mirror_source_root.join("Active_Take.wav");
            let _ = atomic_write_bytes(&seed_file, &wav);
        }
        match self.hub.execute_shadow_mirror_batch() {
            Ok(_rep) => {
                self.status_line = self.hub.shadow_mirror_status.clone();
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Shadow-mirror batch failed: {err}"));
            }
        }
        self.request_repaint();
    }

    pub fn verify_first_shadow_mirror_entry(&mut self) {
        let candidate = std::fs::read_dir(&self.hub.shadow_mirror_source_root)
            .ok()
            .and_then(|mut rd| {
                rd.find_map(|entry| {
                    let path = entry.ok()?.path();
                    if path.is_file() { Some(path) } else { None }
                })
            })
            .unwrap_or_else(|| self.hub.shadow_mirror_source_root.join("Active_Take.wav"));
        match self
            .hub
            .verify_shadow_mirror_or_vault_entry(&candidate, None)
        {
            Ok(msg) => {
                self.status_line = msg;
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Mirror/Vault verification failed: {err}"));
            }
        }
        self.request_repaint();
    }

    pub fn strip_hybrid_pockets_in_output_folder(&mut self) {
        let target = match &self.hub.shadow_mirror_mode {
            BatchOutputMode::AtomicHybridContainerAttach {
                copy_output_root: Some(root),
            } => root.clone(),
            _ => self.hub.shadow_mirror_output_path.clone(),
        };
        match self.hub.strip_hybrid_tree(&target) {
            Ok(_count) => {
                self.status_line = self.hub.shadow_mirror_status.clone();
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Hybrid pocket strip failed: {err}"));
            }
        }
        self.request_repaint();
    }

    // --- Subsystem 10: 24-Family Codec Auto-Discovery & PendingUserOptIn Sample-Library Browser ---

    pub fn pick_custom_sample_library_scan_root(&mut self) {
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            if !self.hub.custom_library_scan_roots.contains(&dir) {
                self.hub.custom_library_scan_roots.push(dir);
            }
            self.scan_sample_libraries_header_only();
        }
    }

    pub fn scan_sample_libraries_header_only(&mut self) {
        let summary = self.hub.run_fast_library_discovery_scan();
        self.status_line = format!(
            "Codec & Library Scan: {} native codecs ready · {} libraries tracked ({} pending opt-in, {} B headers read).",
            summary.total_native_codecs_ready,
            summary.total_libraries_tracked,
            summary.pending_user_opt_in_count,
            summary.header_bytes_read
        );
        self.error_banner = None;
        self.request_repaint();
    }

    pub fn decide_discovered_library_opt_in(
        &mut self,
        library_id: &str,
        decision: LibraryOptInDecision,
    ) {
        match self.hub.apply_library_opt_in_choice(library_id, decision) {
            Ok(state) => {
                self.status_line =
                    format!("Updated library {library_id} opt-in state -> {state:?}.");
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        self.request_repaint();
    }

    pub fn approve_all_pending_sample_libraries(&mut self) {
        match self.hub.approve_all_pending_sample_libs() {
            Ok(count) => {
                self.status_line =
                    format!("Approved {count} pending sample library candidate(s) for ingestion.");
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        self.request_repaint();
    }

    pub fn ingest_approved_sample_libraries(&mut self) {
        match self.hub.ingest_approved_libraries() {
            Ok(count) => {
                self.status_line = format!(
                    "Ingested {count} opted-in library catalog(s) ({} total Zero-Handle zones mounted).",
                    self.hub.virtual_mount.zones.len()
                );
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        self.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vectracraft_mono::settings_store::VectraCraftSettings;
    use vectracraft_mono::vc_codec::build_minimal_mp3_with_xing_vbr_frame0;

    #[test]
    fn shadow_mirror_and_autodiscovery_spoke_doorknobs_execute_end_to_end() {
        let base_dir = std::env::temp_dir().join(format!("sc_spoke_5a_e2e_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base_dir);
        let src_root = base_dir.join("Source_Master");
        let mirror_root = base_dir.join("Mirror_Out");
        let vault_path = base_dir.join("Vault_Out/Library.vcpack");
        let hybrid_copy_root = base_dir.join("Hybrid_Copy");
        let sample_lib_dir = base_dir.join("Libraries/Concert_Guitar");
        std::fs::create_dir_all(src_root.join("Piano")).unwrap();
        std::fs::create_dir_all(&sample_lib_dir).unwrap();

        let sr = 44_100_u32;
        let frames = 4_096_usize;
        let mut stereo_i16 = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let time_sec = (n as f64) / f64::from(sr);
            let env = if n < 512 { 0.70 } else { 0.07 };
            let sample = env
                * (0.65 * (std::f64::consts::TAU * 220.0 * time_sec).sin()
                    + 0.25 * (std::f64::consts::TAU * 660.0 * time_sec).sin());
            let quant = (sample * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16;
            stereo_i16.push(quant);
            stereo_i16.push(quant);
        }

        let wav_bytes = build_minimal_riff_wav_16bit(&stereo_i16, sr, 2);
        let mp3_bytes = build_minimal_mp3_with_xing_vbr_frame0(4);
        let wav_src = src_root.join("Piano/Note_A3.wav");
        let mp3_src = src_root.join("Piano/Take_Preview.mp3");
        std::fs::write(&wav_src, &wav_bytes).unwrap();
        std::fs::write(&mp3_src, &mp3_bytes).unwrap();
        std::fs::write(sample_lib_dir.join("A3.wav"), &wav_bytes).unwrap();
        std::fs::write(
            sample_lib_dir.join("guitar.sfz"),
            b"<region> sample=A3.wav pitch_keycenter=57\n",
        )
        .unwrap();

        let mut hub = WorkstationHubState::new(&VectraCraftSettings::default());
        assert_eq!(hub.codec_inventory.native_codecs.len(), 24);
        let vx_summary = hub.vx_provenance_and_attribution_summary();
        assert!(vx_summary.contains("VectraCraft"));
        assert!(vx_summary.contains("VXD1 Codec Philosophy: ALWAYS GREEN"));
        assert!(vx_summary.contains("PassthroughSingleMaster"));

        // 1. Three-Mode Batch Shadow-Mirror, Consolidated .vcpack Vault & Hybrid Attach/Strip
        hub.shadow_mirror_source_root = src_root.clone();
        hub.shadow_mirror_output_path = mirror_root.clone();
        hub.select_shadow_mirror_mode(0);
        let rep_mirror = hub.execute_shadow_mirror_batch().unwrap();
        assert!(rep_mirror.newly_processed_files >= 1);
        let verify_mirror = hub
            .verify_shadow_mirror_or_vault_entry(&wav_src, None)
            .unwrap();
        assert!(verify_mirror.contains("VCS1MSB1"));

        hub.shadow_mirror_output_path = vault_path.clone();
        hub.select_shadow_mirror_mode(1);
        let rep_vault = hub.execute_shadow_mirror_batch().unwrap();
        assert!(rep_vault.newly_processed_files >= 1);
        let verify_vault = hub
            .verify_shadow_mirror_or_vault_entry(&wav_src, Some("Piano/Note_A3.wav"))
            .unwrap();
        assert!(verify_vault.contains(".vcpack"));

        hub.shadow_mirror_output_path = hybrid_copy_root.clone();
        hub.select_shadow_mirror_mode(2);
        let rep_hybrid = hub.execute_shadow_mirror_batch().unwrap();
        assert!(rep_hybrid.newly_processed_files >= 1);
        let stripped = hub.strip_hybrid_tree(&hybrid_copy_root).unwrap();
        assert!(stripped >= 1);
        assert_eq!(
            std::fs::read(hybrid_copy_root.join("Piano/Note_A3.wav")).unwrap(),
            wav_bytes
        );
        if hybrid_copy_root.join("Piano/Take_Preview.mp3").exists() {
            assert_eq!(
                std::fs::read(hybrid_copy_root.join("Piano/Take_Preview.mp3")).unwrap(),
                mp3_bytes
            );
        }

        // 2. Fast Header-Only Sample-Library Scan, Opt-In Approval, Ingestion & Atomic Ledger Save
        hub.discovery_ledger_path = base_dir.join("discovery_ledger.json");
        hub.custom_library_scan_roots = Vec::from([base_dir.join("Libraries")]);
        let scan_sum = hub.run_fast_library_discovery_scan();
        assert!(scan_sum.pending_user_opt_in_count >= 1);
        let lib_id = hub
            .discovery_ledger
            .libraries
            .keys()
            .next()
            .cloned()
            .unwrap();
        let declined = hub
            .apply_library_opt_in_choice(&lib_id, LibraryOptInDecision::Decline)
            .unwrap();
        assert_eq!(declined, LibraryOptInState::DeclinedByUser);
        let _ = hub
            .apply_library_opt_in_choice(&lib_id, LibraryOptInDecision::ResetToPending)
            .unwrap();
        let approved = hub.approve_all_pending_sample_libs().unwrap();
        assert!(approved >= 1);
        let ingested = hub.ingest_approved_libraries().unwrap();
        assert!(ingested >= 1);
        let zones_after_first = hub.virtual_mount.zones.len();
        let ingested_second = hub.ingest_approved_libraries().unwrap();
        assert_eq!(ingested_second, ingested);
        assert_eq!(hub.virtual_mount.zones.len(), zones_after_first);
        assert!(hub.discovery_ledger_path.exists());

        let _ = std::fs::remove_dir_all(&base_dir);
    }
}
