# VectraCraft — Carbon Workbench Map & Drift Watchdog

Unsealed fast-lookup index maintained by Gemini Hydrogen & Gemini Helium.
**Do not treat this file as ground truth over live `.rs` files, `STATE.json`, or `docs/FLEET_BATON.json`.**

---

## 0. Post-Volume-IV Four-Rung Clean-Sweep & `4 GB` Anti-Drop Quick-Reference (`v4.1`)

- **Referee, Baton & Host-VFS Checkpoints**: [`scripts/fleet-relay.mjs`](../scripts/fleet-relay.mjs) (`v4.1`) · [`docs/FLEET_BATON.json`](./FLEET_BATON.json) (`schema_version: 4`, epoch `POST_V4_LAWS_1_TO_49_CLEAN_SWEEP_V42_RESCAN_20261226`, `537/537` 400-line blocks across `156` `.rs` files) · `docs/patrol_checkpoints/ticket_NNNN.json` & `docs/patrol_checkpoints/fix_<CARD_ID>.json`.
- **White Paper Volumes**: [`WHITEPAPER.md`](../WHITEPAPER.md) & byte-identical [`docs/WHITEPAPER.md`](./WHITEPAPER.md) (`Laws 1–49`, `Section 10.6`, `Twenty-Three` falsifications, `Studies 1–21`, `References 1–60`) · [`docs/POLYPHONIC_FULL_SONG_AND_HYBRID_DUAL_CODEC_WHITEPAPER.md`](./POLYPHONIC_FULL_SONG_AND_HYBRID_DUAL_CODEC_WHITEPAPER.md) · [`docs/FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md`](./FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md).
- **Nine-Member Workspace (`Laws 1–49`)**:
  1. `crates/vx-codec` (`SPDX-License-Identifier: MIT OR Apache-2.0`, `0` `VCSAL-1.0` dependencies): `VCS1`/`.vxpack` codec, `containers.rs`, `sampler_bridge.rs`, `stream_decoder.rs`, `appearance_flatten.rs`, `tick_spline.rs`, `wave_image_mount.rs` (`RFC 1951` DEFLATE zero-copy archive mount), `wave_image_frame.rs`, `dual_real_arena.rs`, `full_song_band_splicer.rs`, `sampler_4band_layers.rs`, `multi_signal_codec.rs`, and `auto_label_ucs.rs` (`Laws 35–40`, `Laws 45–47`, full-song 4-band streaming & `VCS1MSB1` pocket).
  2. `crates/vx-core` (`LicenseRef-VectraCraft-Source-Available-1.0`): Core error contracts, `8 kHz..=384 kHz` rate checks, and attack guards.
  3. `crates/vx-qa` (`LicenseRef-VectraCraft-Source-Available-1.0`): Extracted `research_diagnostics.rs`, `metrics.rs`, `baseline_repeatability.rs`, `vector_audit.rs`, `source_qualification.rs`, and `qa.rs`.
  4. `crates/vx-instruments` (`LicenseRef-VectraCraft-Source-Available-1.0`): `CATALOG_204` `book_priors`, `rosetta_v2_contract.rs`, `hdr_solid_pipeline.rs` (`Laws 25–30`), and 972-microphone `studio_catalog.rs` / `studio_pipeline.rs`.
  5. `crates/vx-reperform` (`LicenseRef-VectraCraft-Source-Available-1.0`): `scvec_v2_engine.rs`, `rosetta_v2_contract.rs`, `real_recording_acoustic_guard_and_healer.rs`, `rosetta_swatches.rs` (`RSB1`/`RSB2`), `four_layer_triangulation.rs`, `ingest_router.rs`, `ingest_intent_body_lift.rs`, `soft_track_rerecorder.rs` (`Law 48`), and `equal_depth_canvas.rs` (`Law 49`).
  6. `vectracraft-mono` (`LicenseRef-VectraCraft-Source-Available-1.0`): Session spine, Undo/Redo, `.scproj` persistence, DAW C99 FFI plugin host, and `vectracraft-cli` / `vectracraft-qa` (`61`-entry `SOURCE-SHA256.json`).
  7. `apps/vectracraft-gpui` (`LicenseRef-VectraCraft-Source-Available-1.0`, `[workspace] exclude`): Native Zed GPUI 3-pane desktop (`workstation_panels.rs`, `audio_canvas.rs`, `inspector.rs`, `transport.rs`, `help_about.rs`, `app.rs`).
  8. `src-tauri` (`LicenseRef-VectraCraft-Source-Available-1.0`, `[workspace] exclude`): Tauri IPC bridge.
  9. `research/vectracraft-causal-lab` (`LicenseRef-VectraCraft-Source-Available-1.0`, `[workspace] exclude`): Zero-dependency Track-B proving ground for `Laws 8–49` and the 5-Stage `EVOLVE-BLOCK` Cascade Evaluator.
- **Escalation Routing Order**:
  - **Rung 1 (`GEMINI HYDROGEN`)**: Read-only `100%` all-lines patrol (`< 80 MB` RAM, zero `/tmp/rustup` or Cargo runs, zero `.rs` edits), persisting every 4-block ticket directly via `write_to_file` to `docs/patrol_checkpoints/ticket_NNNN.json` and logging only defects with a concrete `>= 12`-char `breaking_input`.
  - **Rung 2 (`GEMINI HELIUM`)**: Persists every `TIER_1_PEON` `.rs` fix via `replace_file_content` / `write_to_file` BEFORE compiling, runs single-crate `< 45s` checks (`CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/sc-target` + same-call `rm -rf /tmp/sc-target`), and writes `docs/patrol_checkpoints/fix_<CARD_ID>.json`.
  - **Rung 3 (`GEMINI NEON`)**: Clears `TIER_2_STRUCTURAL` cards (GPUI seams, lockfiles, `deny.toml`, Track-A/Track-B twin sync, and `STATE.json` ratchet hashes), enforcing the `MemTotal >= 12000` MiB OOM guard around `apps/vectracraft-gpui`.
  - **Rungs 4–6 (`GEMINI CARBON`)**: Solves `TIER_3_KINGPIN` `Laws 1–49` physics cards, verifies post-fix blocks and all `verify-*.mjs` gates, and seals `CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT`.

---

## 1. Twin-File & Dependency-Pin Drift Report

| Pair / Manifest | Status | Line / Hash Summary |
| :--- | :--- | :--- |
| `WHITEPAPER.md` vs `docs/WHITEPAPER.md` | **MATCH** | Byte-identical Volumes I–IV + Section `10.6` (`Laws 1–49`, Studies `1–21`, References `1–60`, preserving Volume I `"Laws 1–30"` heading & DOI `10.5281/zenodo.25549024`) |
| `docs/POLYPHONIC_FULL_SONG_AND_HYBRID_DUAL_CODEC_WHITEPAPER.md` | **SYNCED** | Complete standalone monograph linked in `docs/index.md` and `WHITEPAPER.md` §10.6 |
| `crates/vx-reperform/src/rosetta_v2_contract.rs` vs `research/vectracraft-causal-lab/src/rosetta_v2_contract.rs` | **MATCH** | Byte-identical shared runtime contract |
| `crates/vx-reperform/src/rosetta_swatches.rs` vs `research/vectracraft-causal-lab/src/rosetta_swatches.rs` | **MATCH** | Byte-identical `RSB1`/`RSB2` 204-instrument swatch bank (post-fix synced) |
| `crates/vx-reperform/src/four_layer_triangulation.rs` vs `research/vectracraft-causal-lab/src/four_layer_triangulation.rs` | **MATCH** | Byte-identical sub-Haas `23.2 ms` four-layer triangulation engine |
| `crates/vx-reperform/src/equal_depth_canvas.rs` vs `research/vectracraft-causal-lab/src/equal_depth_canvas.rs` | **MATCH** | Byte-identical `Law 49` equal-depth canvas engine |
| `crates/vx-reperform/src/soft_track_rerecorder.rs` vs `research/vectracraft-causal-lab/src/soft_track_rerecorder.rs` | **MATCH** | Byte-identical `Law 48` soft-track re-recorder (`Take 1 = Raw / Take 2 = Re-Recorded`) |
| `crates/vx-reperform/src/ingest_router.rs` vs `research/vectracraft-causal-lab/src/ingest_router.rs` | **MATCH** | Byte-identical ingest router |
| `crates/vx-reperform/src/ingest_intent_body_lift.rs` vs `research/vectracraft-causal-lab/src/ingest_intent_body_lift.rs` | **MATCH** | Byte-identical ingest intent & noise-decoupled body-lift engine |
| `crates/vx-reperform/src/scvec_v2_engine.rs` vs `research/vectracraft-causal-lab/src/scvec_v2_engine.rs` | **MATCH** | Aligned `.scvec v2` engine |
| `crates/vx-reperform/src/real_recording_acoustic_guard_and_healer.rs` vs `research/vectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` | **EXPECTED LAB SUPERSET** | Track B adds `evolve_gate` Stage-4 wrapper (`AcousticGuardedEvolveVerdict`) |
| `llms.txt` vs `docs/llms.txt` | **SYNCED (PATH-SCOPED)** | Identical `Laws 1–49` content; relative link prefixes scoped for `docs/` |
| `llms-full.txt` vs `docs/llms-full.txt` | **SYNCED (PATH-SCOPED)** | Identical `Laws 1–49` content; relative link prefixes scoped for `docs/` |

### `storytold/craft-libs` & `zed` Git Rev Pins

| Manifest | Pinned Revision(s) |
| :--- | :--- |
| `Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`) |
| `apps/vectracraft-gpui/Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`), `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` (`zed`) |
| `src-tauri/Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`) |
| *Doc drift note* | `docs/GPUI_INTEGRATION.md:90` still cites older `craft-libs` rev `05b99ee5dcd64f2c954a693ef361301214ddc3c7` |

---

## 2. Exact Section Line Maps (`> 3,000`-Line Monoliths)

### `vectracraft-mono/src/reperform.rs` (`10,041L`)
- `14..28`: `valid_stage1_rate`, `flush_subnormal_f32`
- `29..149`: `pub struct Performance`, `InstructionTarget`, `PerformanceCuesView`, `DryRegionContext`
- `150..575`: `source_analysis_capability`, `describe_source_capability`
- `576..679`: `build_string_mode_params`, `validate_dry_note`, `collect_note_repicks`, `StringKey`, `PreparedDryNote`
- `680..2763`: `impl Performance`
- `2764..3293`: `analyze_guitar_wav`, `calibrate_*_level_steps`, `analyze_for_source`, `analyze_for_source_cancellable`
- `3294..7247`: `analyze_low_register_bass` & instrument-specific analysis/voicing routines
- `7248..7824`: `analyze_guitar_legacy`, `write_dry_samples`, `build_source_note_modes`, `apply_source_body_contour`
- `7825..10041`: `#[cfg(test)] mod source_regen_tests`

### `vectracraft-mono/src/app_session.rs` (`7,213L`)
- `50..162`: `sha256_f32_slice`, `config_digest`, `AudioOrigin`, `AudioArtifact`
- `163..408`: `ImportInspectionSummary`, `compute_import_inspection`, `load_validated_wav_artifact*`
- `409..506`: `DryReviewChecklist`, `DryReviewRecord`, `ExportTarget`, `SaveKind`
- `507..5838`: `snap_hz_to_nearest_equal_temperament`, `midi_note_label`, `SessionPresetFile`, `AppSession` state/Undo/Redo/`.scproj` transactions
- `5839..5895`: `normalize_for_overwrite_check`, `same_file_inode_unix`, `paths_refer_to_same_file`
- `5896..7213`: `#[cfg(test)] mod project_transaction_tests`

### `apps/vectracraft-gpui/src/app.rs` (`6,713L`)
- `79..130`: `register_keybindings`, `WorkspaceMenu`
- `131..168`: `VectraCraftGpuiApp`, `Focusable`
- `169..4394`: `impl VectraCraftGpuiApp` (init, worker polling, playback, menu actions, canvas pointer handlers, dialogs)
- `4395..4401`: `impl Drop for VectraCraftGpuiApp`
- `4402..5227`: `impl Render for VectraCraftGpuiApp`
- `5228..6713`: `#[cfg(test)] mod tests`

### `vectracraft-mono/src/source_qualification.rs` (`5,228L`)
- `27..412`: `QualificationManifest`, `FixtureCase`, criteria structs, `ScorerVersion`, `MultiPitchEvaluationReport`, `CaseQualificationResult`
- `413..3866`: `QualificationRunReport`, `DetectedAudioNote`, multi-pitch scoring & evaluation kernels
- `3867..4123`: `package_qualification_evidence_with_placement`, `build_coverage_matrix`, `generate_coverage_matrix_file`
- `4124..5228`: `#[cfg(test)] mod tests`

### `src-tauri/src/lib.rs` (`3,651L`)
- `110..271`: `TauriError`, `ScopedHandleRegistry`
- `272..416`: `TauriAppState`, `ManagedAppState`
- `417..3300`: `RevisionPayloadSpec`, `PlatformInfo`, `DawTargetInfo`, IPC command handlers
- `3301..3651`: `#[cfg(test)] mod tests`

### `apps/vectracraft-gpui/src/inspector.rs` (`3,396L`)
- `36..257`: `section_card`, `action_btn`, `artcraft_slider_row`, `artcraft_disclosure_section`
- `258..1602`: `render_stage1_card`, `render_reconstruct_settings_card`, `format_note_pitch_lineage`, `render_note_refinement_card`, `render_review_card`, `render_stage2_card`
- `1603..2678`: `render_hdr_solid_and_book_prior_card`, `render_stage345_card`, `render_scene_subpanel`, `render_export_card`
- `2679..3396`: `render_measurement_card`, `gate_badge_pill`, `render_vector_sonority_audit_card`, `render_tone_and_body_studio_card`, `render_vector_touchup_card`, `render_pro_vector_layers_card`, `render_inspector`

### `crates/vx-instruments/src/studio_catalog.rs` (`3,250L`)
- `49..345`: `Unit`, `Pattern`, `PolarSample`, `Directivity`, `SourceCategory`, `SourceRadiation`, `SourceSymbol`, `SpectralRegions`, `SourceRegenKind`, `SourcePhysicsConstraint`
- `346..894`: `SourceRegenKind` impls, `SourceRegenModel`, `SourceEntry`, raw JSON loaders
- `895..3250`: `Transducer`, `MicRendererProfile`, `PublishedOffaxisTable`, `MicEntry`, `StudioRig` & room/surface physics

### `vectracraft-mono/src/technical_report.rs` (`3,161L`)
- `34..352`: `EvidenceTag`, `ReportFinding`, signature structs, `BeforeReport`, `AfterReport`, `DeltaItem`, `ThirdOctavePlot`, `TechnicalReport`, `ExportReceipt`
- `353..3022`: `BlindMetrics`, cepstral/third-octave analyzers, HTML/MD/JSON/PDF report assembly
- `3023..3161`: `#[cfg(test)] mod tests`

### `vectracraft-mono/src/plugin_host.rs` (`2,836L`)
- `41..487`: `PluginDescriptor`, `PluginParamId`, `ParameterUnit`, `PluginParamSpec`
- `488..1030`: `BiquadState`, `LimiterChannelState`, `RealtimeStage5Processor`
- `1031..1712`: `DawPluginHost`
- `1713..2243`: `pub mod ffi` (C99 ABI entry points)
- `2244..2836`: `#[cfg(test)] mod tests`

### Exact Verified Symbol Maps (`1,500–3,000`-Line Modules — Units 15 & 16)

| File | Lines | Entry Symbols (Verified Line Markers) | `#[cfg(test)]` Start |
| :--- | ---: | :--- | ---: |
| `vectracraft-mono/src/bin/vectracraft-qa.rs` | `2,714L` | `main` (`:5`), `print_json` (`:12`), `parse_pattern` (`:17`), `pattern_key` (`:29`), `room_preset_key` (`:40`) | *(none)* |
| `vectracraft-mono/src/pipeline.rs` | `2,451L` | `PluginId` (`:32`), `PluginSlotConfig` (`:42`), `default_plugin_amount` (`:61`), `default_ceiling_dbfs` (`:64`), `PostDryPipelineConfig` (`:96`) | `:1653` |
| `crates/vx-instruments/src/book_priors/hdr_solid_pipeline.rs` | `2,427L` | `flush_subnormal_f64` (`:33`), `HdrSolidGradingControls` (`:44`), `HdrSolidTelemetry` (`:83`), `PeeledWaveAtom` (`:93`), `davinci_intermediate_encode` (`:102`) | `:1962` |
| `vectracraft-mono/src/measured_harmonics.rs` | `2,423L` | `HarmonicMeasurement` (`:33`), `MeasuredHarmonicProfile` (`:49`), `BlendConfig` (`:63`), `ExcitationRegime` (`:89`), `DynamicAnalysisConfig` (`:97`) | `:1910` |
| `vectracraft-mono/src/voice_model.rs` | `2,391L` | `VoiceFrameState` (`:63`), `VoiceFrame` (`:73`), `VoiceRegionDirective` (`:86`), `VoiceTrack` (`:97`), `VoiceHarmonicDiagnostics` (`:260`) | `:1984` |
| `research/vectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` | `2,331L` | `flush_subnormal` (`:33`), `Complex64` (`:47`), `fft_radix2_inplace` (`:119`), `AcousticDecayVerdict` (`:174`), `RepairSeamVerdict` (`:201`), `AcousticGuardedEvolveVerdict` (`:229`), `PerceptualAcousticSanityAuditor` (`:241`), `PassiveSoundboardBodyCoupler` (`:638`), `Fsst2ChirpletExtractor` (`:818`), `RealRecordingWassersteinHealer` (`:1046`) | `:2001` |
| `research/vectracraft-causal-lab/src/scvec_v2_engine.rs` | `2,286L` | `AnchorKind` (`:48`), `ScvecAnchor` (`:54`), `ScvecCurve` (`:63`), `ScvecTransientAtom` (`:134`), `MirrorReceiptV2` (`:145`), `RosettaMirrorVerdict` (`:159`), `ScvecDocumentV2` (`:187`), `measure_valley_median_psds_db` (`:712`), `ingest_with_rosetta_prior` (`:1036`), `outgest_with_rosetta_prior` (`:1557`), `audit_outgest_with_rosetta_receipt` (`:1896`) | `:2021` |
| `crates/vx-reperform/src/scvec_v2_engine.rs` | `2,217L` | `AnchorKind` (`:48`), `ScvecAnchor` (`:54`), `ScvecCurve` (`:63`), `ScvecTransientAtom` (`:134`), `MirrorReceiptV2` (`:145`) | `:1998` |
| `crates/vx-reperform/src/real_recording_acoustic_guard_and_healer.rs` | `2,128L` | `flush_subnormal` (`:32`), `Complex64` (`:46`), `fft_radix2_inplace` (`:118`), `AcousticDecayVerdict` (`:173`), `RepairSeamVerdict` (`:200`) | `:1882` |
| `crates/vx-instruments/src/acoustics_physics.rs` | `2,115L` | `iso9613_air_absorption_db_per_m` (`:30`), `air_absorption_amplitude_6band` (`:76`), `jca_reflection_magnitude` (`:94`), `ProximityFilter` (`:183`), `interpolate_fr_db` (`:286`) | `:1686` |
| `vectracraft-mono/src/report_export.rs` | `1,900L` | `CraftLibsPinInfo` (`:41`), `ArtCraftSharedCratePoint` (`:51`), `atomic_write_bytes` (`:282`), `atomic_write_new_bytes` (`:297`), `sanitize_export_filename` (`:308`) | `:1754` |
| `vectracraft-mono/src/capture.rs` | `1,856L` | `Room` (`:9`), `Material` (`:59`), `Mic` (`:104`), `Setup` (`:150`), `Prediction` (`:171`) | `:1660` |
| `vectracraft-mono/src/qa.rs` | `1,850L` | `StereoMetrics` (`:7`), `stereo` (`:13`), `pre_onset_ratio` (`:34`), `ImpulseMetrics` (`:51`), `impulse` (`:55`), `read_audio` (`:69`), `gap_corpus` (`:186`), `engineering_checks` (`:339`), `flute_layers` (`:370`) | `:1776` |
| `research/vectracraft-causal-lab/src/evolve_gate.rs` | `1,776L` | `EvolveDisposition` (`:12`), `evaluate_dsp_challenger_cascade` (`:57`), `verify_mutant_is_killed` (`:188`), `reference_direct_trig_harmonic_sum` (`:216`), `challenger_chebyshev_harmonic_sum` (`:237`), `challenger_arena_span_householder_fdn8` (`:503`), `reference_dense_gaussian_shared_bridge_tpt_body8` (`:638`) | `:1176` |
| `vectracraft-mono/src/daw_bridge.rs` | `1,769L` | `EditorTarget` (`:35`), `ExportBitDepth` (`:90`), `MarkerKind` (`:122`), `SessionMarker` (`:142`), `StemTrack` (`:152`), `InterchangeExportRequest` (`:159`), `InterchangeReceipt` (`:181`) | `:1303` |
| `vectracraft-mono/src/update_manager.rs` | `1,745L` | `StagedTarget` (`:40`), `CraftLibsUpdateEntry` (`:95`), `DirectDepUpdateEntry` (`:107`), `UpdateCheckReport` (`:117`), `parse_stable_semver` (`:173`), `parse_workspace_dependencies_from_toml` (`:201`) | `:1434` |
| `apps/vectracraft-gpui/src/audio_canvas.rs` | `1,741L` | `sanitize_spectrogram_ceilings` (`:36`), `lane_y_frac_top_to_thread_hz` (`:52`), `AudioCanvasData` (`:74`), `CanvasLaneLayout` (`:106`), `compute_canvas_lane_rects` (`:116`), `TileTextureCache` (`:165`), `artifact_visible_subrect` (`:261`) | `:1474` |
| `vectracraft-mono/src/vector_audit.rs` | `1,701L` | `VectorLayerMixControls` (`:25`), `BarkSonorityCorridorReadout` (`:62`), `SevenGatesAuditReport` (`:71`), `VectorDiagnosticsSnapshot` (`:94`), `BaseCleanHealMask` (`:173`), `OrganicTailExtrapolator` (`:224`) | `:1660` |
| `research/vectracraft-causal-lab/src/vector_engine.rs` | `1,693L` | `NotchFilter` (`:88`), `ButterworthHp4` (`:175`), `detect_mains_grid_hz` (`:322`), `BaseCleanHealMask` (`:346`), `VectorSonorityLayer` (`:479`), `KendallGerzonEarlyAir` (`:604`) | `:1601` |
| `vectracraft-mono/tests/acoustic_fundamental_regressions.rs` | `1,648L` | `catalog_source` (`:16`), `a0_voicing` (`:23`), `note_median_hz` (`:33`), `cents_error` (`:48`), `stage9_1_*` (`:58..297`), `stage9_4_*` (`:353..415`) | *(integration test)* |
| `vectracraft-mono/src/app_jobs.rs` | `1,589L` | `JobError` (`:28`), `overview_max_hz_milli` (`:46`), `CoalesceLane` (`:65`), `JobRequest` (`:74`), `JobOutcome` (`:148`), `QueueState` (`:213`), `JobRunner` (`:225`) | `:1105` |
| `vectracraft-mono/src/metrics.rs` | `1,429L` | `welch` (`:5`), `envelope` (`:45`), `FrozenScore` (`:62`), `frozen_score` (`:66`), `peaks` (`:139`), `landmarks` (`:184`), `stft` (`:232`), `criteria` (`:259`) | `:148` |
| `vectracraft-mono/src/baseline_repeatability.rs` | `1,379L` | `FrozenContractRef` (`:40`), `BaselineFixtureEntry` (`:47`), `BaselineSlot` (`:63`), `BaselineRepeatabilityManifest` (`:99`), `validate_manifest` (`:206`) | `:1287` |
| `vectracraft-mono/src/research_diagnostics.rs` | `928L` | `MathematicalOrigin` (`:28`), `ResearchStatus` (`:48`), `RhResearchRecord` (`:56`), `EnergyConsistencyReport` (`:65`), `parseval_energy_source` (`:99`), `NoApplicableRhEvidenceMethod` (`:185`) | `:653` |

### Read-Only Track-A vs Track-B Diff Summary (`Unit 16`)
- **`scvec_v2_engine.rs`** (`crates/vx-reperform/src/` `2,217L` vs `research/vectracraft-causal-lab/src/` `2,286L`): Track B expands docstrings and inline phase/Chebyshev/rotor/audit comments at `:1027`, `:1152`, `:1366`, `:1539`, `:1606`, `:1760`, `:1779`, `:1838`, `:1899`, `:1914`, `:1924`, `:1949`, `:1965`; zero algorithmic DSP drift detected.
- **`real_recording_acoustic_guard_and_healer.rs`** (`crates/vx-reperform/src/` `2,128L` vs `research/vectracraft-causal-lab/src/` `2,331L`): Expected Lab superset adding `AcousticGuardedEvolveVerdict` (`:229`) and `evaluate_challenger_with_acoustic_gate` (`:559`) plus expanded inline doc comments across 44 diff hunks (`:24..2310`).

---

## 3. Pre-Staged `Slice 4: crates/vx-qa` Extraction Blueprint

| Module | Lines | SHA-256 Prefix | Internal `crate::` Dependencies | Extraction Order |
| :--- | ---: | :--- | :--- | :--- |
| `research_diagnostics.rs` | `928` | `4cf6e40c6202` | `crate::Result` *(leaf)* | 1 |
| `metrics.rs` | `1,429` | `59f86756773c` | `crate::{dsp, valid_rate, Result}`, `crate::harmonic` | 2 |
| `baseline_repeatability.rs` | `1,379` | `96eda9f7ce4f` | `crate::voice_model` | 3 |
| `source_qualification.rs` | `5,228` | `f80a30f03eb2` | `crate::report_export`, `crate::voice_model` | 4 |
| `vector_audit.rs` | `1,701` | `3473ce2c6868` | `crate::app_session`, `crate::book_priors` | 5 (needs trait seam over `app_session`) |
| `qa.rs` | `1,850` | `34facabdcc08` | `capture`, `continuation`, `cue_passes`, `digest`, `dsp`, `edge`, `figures`, `gap`, `harmonic`, `metrics`, `pipeline`, `reperform`, `report_export`, `Result`, `studio_catalog`, `validate_wav_spec`, `workspace`, `write_wav` | 6 (heaviest coupling — extract via context trait or stay in facade) |

- **Manifest Impact**: Moving any of these 6 files requires updating their entries in `vectracraft-mono/SOURCE-SHA256.json` (`62` total) and re-exporting via `pub use vx_qa::*` in `vectracraft-mono/src/lib.rs`.
- **Verified `seam_09` SHA-256 (`Unit 17`)**: `apps/vectracraft-gpui/src/transport.rs` live SHA-256 = `b4fcde17462de68afc75927401ef1b1674d030fee9985db8e889fc5ec09d0a9c` (full digest recorded; do not modify `STATE.json` in Lane 2).

### Queued Multi-Wave Structural Splits (`docs/FLEET_BATON.json -> tier2_structural_queue`)

- **`STRUCT-01-WAVE-4A-SC-QA-LEAVES` (Neon Wave A)**: Create `crates/vx-qa/Cargo.toml` (`VCSAL-1.0`, `#![forbid(unsafe_code)]`, depends only on `vx-core`, `vx-instruments`, `vx-reperform`, `serde`, `serde_json`) and port self-contained leaf modules (`research_diagnostics.rs`, `metrics.rs`, `baseline_repeatability.rs`) with unit tests passing `cargo test --locked -p vx-qa --lib`; leave `vectracraft-mono` untouched cleanly until Wave B/C.
- **`STRUCT-02-WAVE-4B-4C-SC-QA-COMPLETE-FACADE` (Neon Waves B & C)**: Port `qa.rs`, `vector_audit.rs`, and `source_qualification.rs` (via clean trait seams) into `crates/vx-qa/src/` with `0` Clippy `-D warnings`, switch `vectracraft-mono` QA modules to thin `vx_qa::*` re-exports, refresh `vectracraft-mono/SOURCE-SHA256.json`, verify `node scripts/verify-source-manifest.mjs`, and mark structural cards `"closed"` with `needs_hydrogen_resurvey: true`.
- **`STRUCT-03-SEAM09-GPUI-TRANSPORT-AND-TWIN-SYNC`**: Verify `apps/vectracraft-gpui/src/transport.rs` (`#[cfg(test)]` toggle gate) with unit test check and synchronize `seam_09` SHA-256 entry cleanly.

---

## 4. Archival Log & Evidence Inventory (`docs/checkpoints/`, `> 50 KB`)

All 17 entries below are unreferenced by `docs/research/ACOUSTIC_RESEARCH_CHARTER.md` (`0` relative links matched).

| Size | Path |
| ---: | :--- |
| `333.0 KB` | `docs/checkpoints/checkpoint9/clean-reference-rendered-frequency-comparison.json` |
| `296.3 KB` | `docs/checkpoints/checkpoint9/FOUR_WAY_EVALUATOR_AND_ENGINE_ATTRIBUTION.json` |
| `250.0 KB` | `docs/checkpoints/checkpoint8/comparison-checkpoint7-vs-checkpoint8-a0-a1.json` |
| `201.9 KB` | `docs/checkpoints/checkpoint8/recovered-repaired-vs-4282953.patch` |
| `173.0 KB` | `docs/checkpoints/checkpoint9/clean-reference-checkpoint8-baseline-a0.json` |
| `172.9 KB` | `docs/checkpoints/checkpoint9/clean-reference-checkpoint9-a0.json` |
| `169.8 KB` | `docs/checkpoints/checkpoint9/clean-reference-checkpoint9-a1.json` |
| `168.4 KB` | `docs/checkpoints/checkpoint8/comparison-checkpoint8-a0-vs-a1.json` |
| `139.7 KB` | `docs/checkpoints/checkpoint6/logs/01-resources-and-toolchain.txt` |
| `101.0 KB` | `docs/checkpoints/checkpoint9/canonical-22-checkpoint9-a0.json` |
| `100.7 KB` | `docs/checkpoints/checkpoint9/canonical-22-checkpoint9-a1.json` |
| `98.4 KB` | `docs/checkpoints/checkpoint8/qualification-report-v1.2.0-a0-v2_1scorer.json` |
| `98.4 KB` | `docs/checkpoints/checkpoint8/qualification-report-v1.2.0-a1-v2_1scorer.json` |
| `75.5 KB` | `docs/checkpoints/checkpoint7/qualification-report-v1.2.0-v2scorer.json` |
| `75.3 KB` | `docs/checkpoints/checkpoint7/priority1-checkpoint5-vs-checkpoint6-identical-scorer-attribution.json` |
| `75.2 KB` | `docs/checkpoints/checkpoint7/priority3-checkpoint5-vs-checkpoint7-identical-scorer-comparison.json` |
| `60.7 KB` | `docs/checkpoints/checkpoint9/clean-reference-boundary-uncertainty-v1.1.json` |

---

## 5. Copy-Paste Daily Shift Trigger & `4 GB` Anti-Drop Discipline (`v4.1`)

```text
Run `node scripts/fleet-relay.mjs recover-after-drop && node scripts/fleet-relay.mjs status` first and execute your active rung strictly inside `.agents/AGENTS.md` Rule 12 and `docs/FLEET_BATON.json`.
Keep working continuously until your assigned rung clears (`100%`) and `node scripts/fleet-relay.mjs status` advances the baton upward (or prints `CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT`), then output the exact `SHIFT COMPLETE — HAND OFF TO ...` banner.
```

### Low-RAM Execution & Host-VFS Persistence Checklist (`4,096 MB` Safe)

1. **Pre-Flight (`< 60 ms`, `< 50 MB` RAM)**: Run `node scripts/fleet-relay.mjs recover-after-drop && node scripts/fleet-relay.mjs status && node scripts/verify-ui-wiring.mjs && node scripts/verify-source-manifest.mjs && node scripts/verify-research-docs.mjs && node scripts/verify-gpui-and-mirror-hygiene.mjs`.
2. **Host-VFS First Persistence**: Persist every `.rs`, `.toml`, `.md`, `.mjs`, and `.json` edit directly via `write_to_file`, `replace_file_content`, or `delete_file` BEFORE launching any `cargo` command. Persist Hydrogen tickets to `docs/patrol_checkpoints/ticket_NNNN.json` and Helium/Neon/Carbon card closures to `docs/patrol_checkpoints/fix_<CARD_ID>.json` via `write_to_file`.
3. **Single-Crate Zero-Incremental Same-Call `/tmp/sc-target` Purge (Stages 2–4)**: Test one single crate per `< 45s` shell call with `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_TARGET_DIR=/tmp/sc-target RUSTFLAGS="-C debuginfo=0 -C codegen-units=1 -C link-arg=-Wl,--threads=1"` followed in the same shell call by `; STATUS=$?; rm -rf /tmp/sc-target /tmp/rustup/cargo/registry/cache/*; free -m; exit $STATUS`. Never run `cargo` on `apps/vectracraft-gpui` when container `MemTotal < 12000` MiB.
4. **Hard Stop & Hand-Off**: When `node scripts/fleet-relay.mjs status` advances `active_baton_model` away from your rung (or outputs `CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT`), persist `docs/FLEET_BATON.json` via `write_to_file` and stop with the exact `SHIFT COMPLETE — HAND OFF TO ...` banner.
