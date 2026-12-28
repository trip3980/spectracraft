// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dedicated Volume V GPUI Spoke Module (`Bite 5A`: Non-Destructive Batch Shadow-Mirror,
//! Consolidated `.vcpack` Vault, Hybrid Pocket Strip, and `24`-Family Codec & Sample-Library
//! Header-Only Auto-Discovery Browser).
//!
//! Routes strictly through the central `crate::app` hub shell (`Law 10` Anti-Web Hub-and-Spoke
//! Topology: zero sideways spoke-to-spoke imports and `< 900` lines).

#![forbid(unsafe_code)]

use crate::app::{VectraCraftGpuiApp, WorkstationHubState};
use crate::theme;
use gpui::{Context, div, prelude::*, px};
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
use vectracraft_mono::platform;
use vectracraft_mono::report_export::atomic_write_bytes;
use vectracraft_mono::vc_codec::{
    DecodedVcs1Pocket, EMBEDDED_VCSAL_LICENSE_TEXT, PassthroughObservationalFoundation,
    VCSAL_CONSPICUOUS_CLICKWRAP_NOTICE, VECTRACRAFT_CODEC_DIGNITY_CHARTER, VX_ACCEPT_EULA_ENV_VAR,
    VX_LICENSE_ENV_VAR, VxAiTrainingClearanceTag, VxExecutionSurface, VxLayerAttributionFoundation,
    active_vx_provenance_banner, build_minimal_riff_wav_16bit, embedded_vcsal_license_sha256_hex,
    evaluate_clickwrap_eula_gate, probe_and_decode_any_dual_codec_container,
};

fn spoke_btn(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    active: bool,
    disabled: bool,
    cx: &mut Context<VectraCraftGpuiApp>,
    on_click: impl Fn(&mut VectraCraftGpuiApp, &mut Context<VectraCraftGpuiApp>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let (bg, fg) = if disabled {
        (theme::bg(), theme::faint())
    } else if active {
        (theme::accent(), theme::ink_strong())
    } else {
        (theme::controls(), theme::ink())
    };
    let mut element = div()
        .id(id)
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_PX))
        .bg(bg)
        .border_1()
        .border_color(theme::line())
        .text_size(px(11.0))
        .text_color(fg)
        .child(label.into());
    if !disabled {
        element = element
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _win, cx| on_click(this, cx)));
    }
    element
}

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

    /// Ingests all user-approved sample libraries into `opted_in_catalog` and merges Zero-Handle zones.
    pub fn ingest_approved_libraries(&mut self) -> Result<usize, String> {
        let catalog = ingest_opted_in_libraries_into_catalog(&mut self.discovery_ledger)?;
        let entry_count = catalog.entries.len();
        for mut zone in catalog.zero_handle_mount.zones.clone() {
            zone.zone_id = self.virtual_mount.zones.len();
            self.virtual_mount.zones.push(zone);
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
    pub fn accept_first_launch_vcsal_eula(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    /// Renders the ArtCraft brutalist First-Launch `VCSAL-1.0` License & Dispute-Resolution
    /// Agreement card inside the Center Canvas before audio import or export unlocks.
    pub fn render_first_launch_clickwrap_eula_card(&self, cx: &mut Context<Self>) -> gpui::Div {
        let license_sha = embedded_vcsal_license_sha256_hex();
        let provenance_line = self.hub.vx_provenance_and_attribution_summary();
        div().flex_1().size_full().flex().flex_col().child(
            div()
                .id("first-launch-vcsal-clickwrap-card")
                .flex_1()
                .size_full()
                .p(px(16.0))
                .bg(theme::panel())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb(px(8.0))
                        .border_b_1()
                        .border_color(theme::line())
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme::ink_strong())
                                .child(
                                    "FIRST-LAUNCH VCSAL-1.0 LICENSE & DISPUTE-RESOLUTION AGREEMENT",
                                ),
                        )
                        .child(
                            div()
                                .font_family("Geist Mono")
                                .text_size(px(10.5))
                                .text_color(theme::accent_ink())
                                .child(format!(
                                    "LICENSE SHA-256: {}",
                                    crate::app::short_sha_prefix(&license_sha, 16)
                                )),
                        ),
                )
                .child(
                    div()
                        .p(px(10.0))
                        .bg(theme::bg())
                        .border_1()
                        .border_color(theme::accent())
                        .font_family("Geist Mono")
                        .text_size(px(10.5))
                        .line_height(px(15.5))
                        .text_color(theme::ink_strong())
                        .child(VCSAL_CONSPICUOUS_CLICKWRAP_NOTICE),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .bg(theme::bg())
                        .border_1()
                        .border_color(theme::line())
                        .font_family("Geist Mono")
                        .text_size(px(10.0))
                        .text_color(theme::accent_ink())
                        .child(format!(
                            "VXD1 Codec Philosophy: ALWAYS GREEN (Shared Physical Learning — Intentional Peace Charter) — {}",
                            VxAiTrainingClearanceTag::vectracraft_first_party_export_badge()
                                .codec_container_philosophy_stamp()
                        )),
                )
                .child(
                    div()
                        .id("first-launch-vcsal-license-scroll")
                        .flex_1()
                        .p(px(12.0))
                        .bg(theme::sunken())
                        .border_1()
                        .border_color(theme::line())
                        .overflow_y_scroll()
                        .font_family("Geist Mono")
                        .text_size(px(10.5))
                        .line_height(px(15.5))
                        .text_color(theme::ink())
                        .child(EMBEDDED_VCSAL_LICENSE_TEXT),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(6.0))
                        .border_t_1()
                        .border_color(theme::line())
                        .child(
                            div()
                                .font_family("Geist Mono")
                                .text_size(px(10.0))
                                .text_color(theme::muted())
                                .child(provenance_line),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("eula-quit-btn")
                                        .h(px(28.0))
                                        .px(px(12.0))
                                        .flex()
                                        .items_center()
                                        .rounded(px(theme::RADIUS_PX))
                                        .bg(theme::controls())
                                        .border_1()
                                        .border_color(theme::line())
                                        .text_size(px(11.5))
                                        .text_color(theme::ink())
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _ev, _win, cx| {
                                            this.schedule_shutdown();
                                            cx.quit();
                                        }))
                                        .child("Quit"),
                                )
                                .child(
                                    div()
                                        .id("eula-agree-primary-cta")
                                        .h(px(28.0))
                                        .px(px(14.0))
                                        .flex()
                                        .items_center()
                                        .rounded(px(theme::RADIUS_PX))
                                        .bg(theme::accent())
                                        .border_1()
                                        .border_color(theme::accent())
                                        .text_size(px(11.5))
                                        .text_color(theme::ink_strong())
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _ev, _win, cx| {
                                            this.accept_first_launch_vcsal_eula(cx);
                                        }))
                                        .child("I Agree to VCSAL-1.0 Terms"),
                                ),
                        ),
                ),
        )
    }

    // --- Subsystem 9: Non-Destructive Batch Shadow-Mirror, .vcpack Vault & Hybrid Strip ---

    pub fn set_batch_shadow_mirror_mode(&mut self, mode_index: usize, cx: &mut Context<Self>) {
        self.hub.select_shadow_mirror_mode(mode_index);
        cx.notify();
    }

    pub fn toggle_shadow_mirror_vector_extension(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn pick_shadow_mirror_source_folder(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            self.hub.shadow_mirror_source_root = dir;
            cx.notify();
        }
    }

    pub fn pick_shadow_mirror_output_folder(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            self.hub.shadow_mirror_output_path = dir;
            let idx = match self.hub.shadow_mirror_mode {
                BatchOutputMode::MirroredVectorFolder { .. } => 0,
                BatchOutputMode::ConsolidatedVcpackVault { .. } => 1,
                BatchOutputMode::AtomicHybridContainerAttach { .. } => 2,
            };
            self.hub.select_shadow_mirror_mode(idx);
            cx.notify();
        }
    }

    pub fn run_batch_shadow_mirror_job(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn verify_first_shadow_mirror_entry(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn strip_hybrid_pockets_in_output_folder(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    // --- Subsystem 10: 24-Family Codec Auto-Discovery & PendingUserOptIn Sample-Library Browser ---

    pub fn pick_custom_sample_library_scan_root(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            if !self.hub.custom_library_scan_roots.contains(&dir) {
                self.hub.custom_library_scan_roots.push(dir);
            }
            self.scan_sample_libraries_header_only(cx);
        }
    }

    pub fn scan_sample_libraries_header_only(&mut self, cx: &mut Context<Self>) {
        let summary = self.hub.run_fast_library_discovery_scan();
        self.status_line = format!(
            "Codec & Library Scan: {} native codecs ready · {} libraries tracked ({} pending opt-in, {} B headers read).",
            summary.total_native_codecs_ready,
            summary.total_libraries_tracked,
            summary.pending_user_opt_in_count,
            summary.header_bytes_read
        );
        self.error_banner = None;
        cx.notify();
    }

    pub fn decide_discovered_library_opt_in(
        &mut self,
        library_id: &str,
        decision: LibraryOptInDecision,
        cx: &mut Context<Self>,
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
        cx.notify();
    }

    pub fn approve_all_pending_sample_libraries(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn ingest_approved_sample_libraries(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    /// Renders the Left-Navigator `PendingUserOptIn` sample-library header scan, per-library
    /// Opt-In/Skip buttons, and Approve-All/Ingest controls (`Subsystem 10`).
    pub fn render_left_autodiscovery_library_browser_section(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let pending_libs = self
            .hub
            .discovery_ledger
            .libraries
            .values()
            .filter(|rec| {
                matches!(
                    rec.opt_in_state,
                    LibraryOptInState::PendingUserOptIn
                        | LibraryOptInState::UpdatedOnDiskPendingOptIn
                )
            })
            .count();
        let approved_libs = self
            .hub
            .discovery_ledger
            .libraries
            .values()
            .filter(|rec| rec.opt_in_state == LibraryOptInState::ApprovedAndIngested)
            .count();

        const OPT_IDS: [&str; 3] = ["nav-lib-optin-0", "nav-lib-optin-1", "nav-lib-optin-2"];
        const SKIP_IDS: [&str; 3] = ["nav-lib-skip-0", "nav-lib-skip-1", "nav-lib-skip-2"];
        let mut pending_rows = div().flex().flex_col().gap(px(3.0));
        for (idx, rec) in self
            .hub
            .discovery_ledger
            .libraries
            .values()
            .take(3)
            .enumerate()
        {
            let id_ok = rec.library_id.clone();
            let id_no = rec.library_id.clone();
            let label = format!("{} ({:?})", rec.display_name, rec.opt_in_state);
            let is_ok = rec.opt_in_state == LibraryOptInState::ApprovedAndIngested;
            let is_drm = rec.opt_in_state == LibraryOptInState::DrmProtectedUnsupported;
            let is_skip = rec.opt_in_state == LibraryOptInState::DeclinedByUser;
            let opt_btn = spoke_btn(OPT_IDS[idx], "Opt In", is_ok, is_drm, cx, move |t, cx| {
                t.decide_discovered_library_opt_in(
                    &id_ok,
                    LibraryOptInDecision::ApproveAndIngest,
                    cx,
                );
            });
            let skip_btn = spoke_btn(SKIP_IDS[idx], "Skip", is_skip, false, cx, move |t, cx| {
                t.decide_discovered_library_opt_in(&id_no, LibraryOptInDecision::Decline, cx);
            });
            pending_rows = pending_rows.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme::ink())
                            .child(label),
                    )
                    .child(div().flex().gap(px(2.0)).child(opt_btn).child(skip_btn)),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(spoke_btn(
                "nav-scan-sample-libs",
                "Scan Sample Libraries (<=4KB Header)",
                self.hub.last_discovery_summary.is_some(),
                false,
                cx,
                |this, cx| this.scan_sample_libraries_header_only(cx),
            ))
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .child(spoke_btn(
                        "nav-approve-all-libs",
                        format!("Approve All ({pending_libs})"),
                        false,
                        pending_libs == 0,
                        cx,
                        |this, cx| this.approve_all_pending_sample_libraries(cx),
                    ))
                    .child(spoke_btn(
                        "nav-ingest-opted-libs",
                        format!("Ingest ({approved_libs})"),
                        !self.hub.opted_in_catalog.entries.is_empty(),
                        approved_libs == 0,
                        cx,
                        |this, cx| this.ingest_approved_sample_libraries(cx),
                    )),
            )
            .child(pending_rows)
    }

    /// Renders Preferences Section 4 (`24`-Codec Auto-Discovery, Sample-Library Opt-In & Import
    /// Intent) inside the Preferences modal (`Subsystem 10`).
    pub fn render_autodiscovery_preferences_card(&self, cx: &mut Context<Self>) -> gpui::Div {
        let inv = &self.hub.codec_inventory;
        let rev_short: String = inv.craft_libs_rev.chars().take(8).collect();
        let summary = format!(
            "Clean-Room Codecs: {} native ({rev_short}) · Decode exts: {} · Tracked Libraries: {} · Ledger: {}",
            inv.native_codecs.len(),
            inv.decode_extensions.len(),
            self.hub.discovery_ledger.libraries.len(),
            self.hub.discovery_ledger_path.display()
        );
        let libs_empty = self.hub.discovery_ledger.libraries.is_empty();
        spoke_card_box(
            "4. 24-CODEC AUTO-DISCOVERY, SAMPLE-LIBRARY OPT-IN & IMPORT INTENT",
            summary,
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(spoke_btn(
                    "pref-add-lib-root",
                    "Add Library Scan Folder...",
                    !self.hub.custom_library_scan_roots.is_empty(),
                    false,
                    cx,
                    |this, cx| this.pick_custom_sample_library_scan_root(cx),
                ))
                .child(spoke_btn(
                    "pref-scan-libs-fast",
                    "Scan Sample Libraries (<=4KB Header)",
                    self.hub.last_discovery_summary.is_some(),
                    false,
                    cx,
                    |this, cx| this.scan_sample_libraries_header_only(cx),
                ))
                .child(spoke_btn(
                    "pref-approve-pending-libs",
                    "Approve All Pending",
                    false,
                    libs_empty,
                    cx,
                    |this, cx| this.approve_all_pending_sample_libraries(cx),
                ))
                .child(spoke_btn(
                    "pref-ingest-opted-libs",
                    "Ingest Opted-In Libraries",
                    !self.hub.opted_in_catalog.entries.is_empty(),
                    libs_empty,
                    cx,
                    |this, cx| this.ingest_approved_sample_libraries(cx),
                ))
                .child(spoke_btn(
                    "pref-cycle-import-intent",
                    self.hub.import_intent.badge_label(),
                    false,
                    false,
                    cx,
                    |this, cx| this.cycle_engineer_import_intent(cx),
                )),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.0))
                .text_color(theme::muted())
                .child(format!(
                    "{} · Accepted EULA SHA-256: {}",
                    self.hub.vx_provenance_and_attribution_summary(),
                    if self.settings.eula.accepted_license_sha256.is_empty() {
                        "pending"
                    } else {
                        &self.settings.eula.accepted_license_sha256
                    }
                )),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(9.5))
                .text_color(theme::muted())
                .child(VECTRACRAFT_CODEC_DIGNITY_CHARTER),
        )
    }

    /// Renders the Non-Destructive Batch Shadow-Mirror, Consolidated `.vcpack` Vault, and
    /// 6-Container Hybrid Attach/Strip card inside the Batch Queue modal (`Subsystem 9`).
    pub fn render_shadow_mirror_batch_card(&self, cx: &mut Context<Self>) -> gpui::Div {
        let (is_mirror_folder, is_vcpack_vault, is_hybrid_attach) =
            match self.hub.shadow_mirror_mode {
                BatchOutputMode::MirroredVectorFolder { .. } => (true, false, false),
                BatchOutputMode::ConsolidatedVcpackVault { .. } => (false, true, false),
                BatchOutputMode::AtomicHybridContainerAttach { .. } => (false, false, true),
            };
        let paths_line = format!(
            "Source (Read-Only): {} -> Output: {}",
            self.hub.shadow_mirror_source_root.display(),
            self.hub.shadow_mirror_output_path.display()
        );
        let ext = self.hub.shadow_mirror_ext.as_str();
        let has_rep = self.hub.last_batch_mirror_report.is_some();

        spoke_card_box(
            "NON-DESTRUCTIVE BATCH SHADOW-MIRROR, .VCPACK VAULT & 6-CONTAINER HYBRID",
            paths_line,
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(spoke_btn(
                    "batch-mode-mirror-folder",
                    format!("1. Mirrored Folder (.{ext})"),
                    is_mirror_folder,
                    false,
                    cx,
                    |this, cx| this.set_batch_shadow_mirror_mode(0, cx),
                ))
                .child(spoke_btn(
                    "batch-mode-vcpack-vault",
                    "2. Consolidated .vcpack Vault",
                    is_vcpack_vault,
                    false,
                    cx,
                    |this, cx| this.set_batch_shadow_mirror_mode(1, cx),
                ))
                .child(spoke_btn(
                    "batch-mode-hybrid-attach",
                    "3. 6-Container Hybrid Attach",
                    is_hybrid_attach,
                    false,
                    cx,
                    |this, cx| this.set_batch_shadow_mirror_mode(2, cx),
                ))
                .child(spoke_btn(
                    "batch-toggle-vec-ext",
                    format!("Ext: .{ext}"),
                    false,
                    !is_mirror_folder,
                    cx,
                    |this, cx| this.toggle_shadow_mirror_vector_extension(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(spoke_btn(
                    "batch-pick-src-root",
                    "Pick Source Folder...",
                    false,
                    false,
                    cx,
                    |this, cx| this.pick_shadow_mirror_source_folder(cx),
                ))
                .child(spoke_btn(
                    "batch-pick-out-root",
                    "Pick Output Folder...",
                    false,
                    false,
                    cx,
                    |this, cx| this.pick_shadow_mirror_output_folder(cx),
                ))
                .child(spoke_btn(
                    "batch-run-shadow-mirror",
                    "Run Shadow Mirror / Vault / Hybrid Batch",
                    has_rep,
                    false,
                    cx,
                    |this, cx| this.run_batch_shadow_mirror_job(cx),
                ))
                .child(spoke_btn(
                    "batch-verify-mirror-entry",
                    "Verify Mirrored Sidecar / Vault Entry",
                    false,
                    !has_rep,
                    cx,
                    |this, cx| this.verify_first_shadow_mirror_entry(cx),
                ))
                .child(spoke_btn(
                    "batch-strip-hybrid-tree",
                    "Strip Hybrid Pockets (Restore Originals)",
                    false,
                    false,
                    cx,
                    |this, cx| this.strip_hybrid_pockets_in_output_folder(cx),
                )),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::muted())
                .child(self.hub.shadow_mirror_status.clone()),
        )
    }
}

fn spoke_card_box(heading: &'static str, mono_summary: String) -> gpui::Div {
    div()
        .p(px(10.0))
        .bg(theme::bg())
        .border_1()
        .border_color(theme::line())
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_xs()
                .text_color(theme::accent_ink())
                .child(heading),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::ink())
                .child(mono_summary),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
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
        assert!(hub.discovery_ledger_path.exists());

        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[gpui::test]
    async fn gpui_spoke_renders_and_mutates_shadow_mirror_and_library_opt_in_state(
        cx: &mut TestAppContext,
    ) {
        let view = cx.new(VectraCraftGpuiApp::new);
        view.update(cx, |app, cx| {
            app.load_builtin_reference(cx);
            app.toggle_shadow_mirror_vector_extension(cx);
            assert_eq!(app.hub.shadow_mirror_ext, StandaloneVectorExtension::Scvec);
            app.set_batch_shadow_mirror_mode(0, cx);
            app.run_batch_shadow_mirror_job(cx);
            assert!(app.hub.last_batch_mirror_report.is_some());
            app.verify_first_shadow_mirror_entry(cx);
            assert!(app.error_banner.is_none());

            app.scan_sample_libraries_header_only(cx);
            assert!(app.hub.last_discovery_summary.is_some());

            let _left_section = app.render_left_autodiscovery_library_browser_section(cx);
            let _prefs_section = app.render_autodiscovery_preferences_card(cx);
            let _batch_section = app.render_shadow_mirror_batch_card(cx);

            let _ = std::fs::remove_dir_all(&app.hub.shadow_mirror_source_root);
            let _ = std::fs::remove_dir_all(&app.hub.shadow_mirror_output_path);
        });
    }

    #[gpui::test]
    async fn first_launch_clickwrap_gate_requires_assent_and_persists_sha256_receipt(
        cx: &mut TestAppContext,
    ) {
        let dir = std::env::temp_dir().join(format!(
            "vc_gpui_eula_first_launch_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir_for_init = dir.clone();
        let view = cx.new(|cx| VectraCraftGpuiApp::new_with_settings_dir(Some(dir_for_init), cx));
        view.update(cx, |app, cx| {
            if std::env::var(VX_ACCEPT_EULA_ENV_VAR).is_err()
                && std::env::var(VX_LICENSE_ENV_VAR).is_err()
            {
                assert!(!app.is_clickwrap_eula_accepted());
                app.load_builtin_reference(cx);
                assert!(app.session.source.is_none());
                assert!(app.error_banner.is_some());
            }
            let _card = app.render_first_launch_clickwrap_eula_card(cx);
            app.accept_first_launch_vcsal_eula(cx);
            assert!(app.is_clickwrap_eula_accepted());
            assert_eq!(
                app.settings.eula.accepted_license_sha256,
                embedded_vcsal_license_sha256_hex()
            );
            app.load_builtin_reference(cx);
            assert!(app.session.source.is_some());
        });
        let reloaded = vectracraft_mono::settings_store::load_settings(Some(&dir));
        assert!(reloaded.settings.clickwrap_eula_status().is_accepted());
        assert_eq!(
            reloaded.settings.eula.accepted_license_sha256,
            embedded_vcsal_license_sha256_hex()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
