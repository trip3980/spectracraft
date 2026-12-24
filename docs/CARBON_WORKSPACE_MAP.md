# SpectraCraft — Carbon Workbench Map & Drift Watchdog

Unsealed fast-lookup index maintained by Gemini Helium (`WORKSPACE_TIDY_AND_CARBON_PREP`).
**Do not treat this file as ground truth over live `.rs` files or `STATE.json`.**

- **Live Baseline**: `Laws 1–34`, `CATALOG_204` Rosetta v2, `.scvec v2` 16-sample chirp-rotor, `MirrorReceiptV2`
- **Root Cleanup Status**: Stray 0-byte `./{` deleted; `.gitattributes` (`* text=auto eol=lf`) added; `.github/workflows/desktop-ci.yml:120` aligned with line 46 (`-A clippy::needless_range_loop -A clippy::too_many_arguments -A clippy::type_complexity -A clippy::if_same_then_else`).
- **Pending Ratchet Hash Sync (Needs Carbon Mutation-Verified Pass)**: `apps/spectracraft-gpui/src/transport.rs` line 401 (`TransportController::toggle` gated behind `#[cfg(test)]` to eliminate the sole binary-target `-D warnings` `dead_code` error; live SHA-256 `b4fcde17462d...` vs `STATE.json` `seam_09` `499a56936385...`).

---

## 1. Twin-File & Dependency-Pin Drift Report

| Pair / Manifest | Status | Line / Hash Summary |
| :--- | :--- | :--- |
| `WHITEPAPER.md` vs `docs/WHITEPAPER.md` | **MATCH** | `276L` vs `276L` (`0d228c22`) — byte-identical |
| `crates/sc-reperform/src/rosetta_v2_contract.rs` vs `research/spectracraft-causal-lab/src/rosetta_v2_contract.rs` | **MATCH** | `321L` vs `321L` (`63ca035c`) — byte-identical |
| `crates/sc-reperform/src/rosetta_v2_contract.rs` vs `crates/sc-instruments/src/book_priors/rosetta_v2_contract.rs` | **EXPECTED SPLIT** | `321L` (`63ca035c`) runtime contract vs `492L` (`9cfacc98`) catalog derivation |
| `crates/sc-reperform/src/scvec_v2_engine.rs` vs `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` | **DRIFT** | `2217L` (`0fec7fd8`) vs `2286L` (`6ffa3e1b`) — Track B lab superset |
| `crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs` vs `research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` | **DRIFT** | `2128L` (`6d9179f7`) vs `2331L` (`92615615`) — Track B lab superset |
| `llms.txt` vs `docs/llms.txt` | **SYNCED (PATH-SCOPED)** | Same `Laws 1–34` content; relative link prefixes adjusted for `docs/` (`verify-gpui-and-mirror-hygiene.mjs` flags expected link-path delta) |
| `llms-full.txt` vs `docs/llms-full.txt` | **DRIFT** | `147L` (`f26e3781`) vs `147L` (`dceeae12`) — scheduled for next doc sync |

### `storytold/craft-libs` & `zed` Git Rev Pins

| Manifest | Pinned Revision(s) |
| :--- | :--- |
| `Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`) |
| `apps/spectracraft-gpui/Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`), `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` (`zed`) |
| `src-tauri/Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`) |

---

## 2. Exact Section Line Maps (`> 3,000`-Line Monoliths)

### `spectracraft-mono/src/reperform.rs` (`10,041L`)
- `14..28`: `valid_stage1_rate`, `flush_subnormal_f32`
- `29..149`: `pub struct Performance`, `InstructionTarget`, `PerformanceCuesView`, `DryRegionContext`
- `150..575`: `source_analysis_capability`, `describe_source_capability`
- `576..679`: `build_string_mode_params`, `validate_dry_note`, `collect_note_repicks`, `StringKey`, `PreparedDryNote`
- `680..2763`: `impl Performance`
- `2764..3293`: `analyze_guitar_wav`, `calibrate_*_level_steps`, `analyze_for_source`, `analyze_for_source_cancellable`
- `3294..7247`: `analyze_low_register_bass` & instrument-specific analysis/voicing routines
- `7248..7824`: `analyze_guitar_legacy`, `write_dry_samples`, `build_source_note_modes`, `apply_source_body_contour`
- `7825..10041`: `#[cfg(test)] mod source_regen_tests`

### `spectracraft-mono/src/app_session.rs` (`7,213L`)
- `50..162`: `sha256_f32_slice`, `config_digest`, `AudioOrigin`, `AudioArtifact`
- `163..408`: `ImportInspectionSummary`, `compute_import_inspection`, `load_validated_wav_artifact*`
- `409..506`: `DryReviewChecklist`, `DryReviewRecord`, `ExportTarget`, `SaveKind`
- `507..5838`: `snap_hz_to_nearest_equal_temperament`, `midi_note_label`, `SessionPresetFile`, `AppSession` state/Undo/Redo/`.scproj` transactions
- `5839..5895`: `normalize_for_overwrite_check`, `same_file_inode_unix`, `paths_refer_to_same_file`
- `5896..7213`: `#[cfg(test)] mod project_transaction_tests`

### `apps/spectracraft-gpui/src/app.rs` (`6,713L`)
- `79..130`: `register_keybindings`, `WorkspaceMenu`
- `131..168`: `SpectraCraftGpuiApp`, `Focusable`
- `169..4394`: `impl SpectraCraftGpuiApp` (init, worker polling, playback, menu actions, canvas pointer handlers, dialogs)
- `4395..4401`: `impl Drop for SpectraCraftGpuiApp`
- `4402..5227`: `impl Render for SpectraCraftGpuiApp`
- `5228..6713`: `#[cfg(test)] mod tests`

### `spectracraft-mono/src/source_qualification.rs` (`5,228L`)
- `27..412`: `QualificationManifest`, `FixtureCase`, criteria structs, `ScorerVersion`, `MultiPitchEvaluationReport`, `CaseQualificationResult`
- `413..3866`: `QualificationRunReport`, `DetectedAudioNote`, multi-pitch scoring & evaluation kernels
- `3867..4123`: `package_qualification_evidence_with_placement`, `build_coverage_matrix`, `generate_coverage_matrix_file`
- `4124..5228`: `#[cfg(test)] mod tests`

### `src-tauri/src/lib.rs` (`3,651L`)
- `110..271`: `TauriError`, `ScopedHandleRegistry`
- `272..416`: `TauriAppState`, `ManagedAppState`
- `417..3300`: `RevisionPayloadSpec`, `PlatformInfo`, `DawTargetInfo`, IPC command handlers
- `3301..3651`: `#[cfg(test)] mod tests`

### `apps/spectracraft-gpui/src/inspector.rs` (`3,396L`)
- `36..257`: `section_card`, `action_btn`, `artcraft_slider_row`, `artcraft_disclosure_section`
- `258..1602`: `render_stage1_card`, `render_reconstruct_settings_card`, `format_note_pitch_lineage`, `render_note_refinement_card`, `render_review_card`, `render_stage2_card`
- `1603..2678`: `render_hdr_solid_and_book_prior_card`, `render_stage345_card`, `render_scene_subpanel`, `render_export_card`
- `2679..3396`: `render_measurement_card`, `gate_badge_pill`, `render_vector_sonority_audit_card`, `render_tone_and_body_studio_card`, `render_vector_touchup_card`, `render_pro_vector_layers_card`, `render_inspector`

### `crates/sc-instruments/src/studio_catalog.rs` (`3,250L`)
- `49..345`: `Unit`, `Pattern`, `PolarSample`, `Directivity`, `SourceCategory`, `SourceRadiation`, `SourceSymbol`, `SpectralRegions`, `SourceRegenKind`, `SourcePhysicsConstraint`
- `346..894`: `SourceRegenKind` impls, `SourceRegenModel`, `SourceEntry`, raw JSON loaders
- `895..3250`: `Transducer`, `MicRendererProfile`, `PublishedOffaxisTable`, `MicEntry`, `StudioRig` & room/surface physics

### `spectracraft-mono/src/technical_report.rs` (`3,161L`)
- `34..352`: `EvidenceTag`, `ReportFinding`, signature structs, `BeforeReport`, `AfterReport`, `DeltaItem`, `ThirdOctavePlot`, `TechnicalReport`, `ExportReceipt`
- `353..3022`: `BlindMetrics`, cepstral/third-octave analyzers, HTML/MD/JSON/PDF report assembly
- `3023..3161`: `#[cfg(test)] mod tests`

### `spectracraft-mono/src/plugin_host.rs` (`2,836L`)
- `41..487`: `PluginDescriptor`, `PluginParamId`, `ParameterUnit`, `PluginParamSpec`
- `488..1030`: `BiquadState`, `LimiterChannelState`, `RealtimeStage5Processor`
- `1031..1712`: `DawPluginHost`
- `1713..2243`: `pub mod ffi` (C99 ABI entry points)
- `2244..2836`: `#[cfg(test)] mod tests`

### Other `.rs` Files `> 1,500` Lines (Count Only)
- `spectracraft-mono/src/bin/spectracraft-qa.rs` (`2,714L`)
- `spectracraft-mono/src/pipeline.rs` (`2,451L`)
- `crates/sc-instruments/src/book_priors/hdr_solid_pipeline.rs` (`2,427L`)
- `spectracraft-mono/src/measured_harmonics.rs` (`2,423L`)
- `spectracraft-mono/src/voice_model.rs` (`2,391L`)
- `research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` (`2,331L`)
- `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`2,286L`)
- `crates/sc-reperform/src/scvec_v2_engine.rs` (`2,217L`)
- `crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs` (`2,128L`)
- `crates/sc-instruments/src/acoustics_physics.rs` (`2,115L`)
- `spectracraft-mono/src/report_export.rs` (`1,900L`)
- `spectracraft-mono/src/capture.rs` (`1,856L`)
- `spectracraft-mono/src/qa.rs` (`1,850L`)
- `research/spectracraft-causal-lab/src/evolve_gate.rs` (`1,776L`)
- `spectracraft-mono/src/daw_bridge.rs` (`1,769L`)
- `spectracraft-mono/src/update_manager.rs` (`1,745L`)
- `apps/spectracraft-gpui/src/audio_canvas.rs` (`1,741L`)
- `spectracraft-mono/src/vector_audit.rs` (`1,701L`)
- `research/spectracraft-causal-lab/src/vector_engine.rs` (`1,693L`)
- `spectracraft-mono/tests/acoustic_fundamental_regressions.rs` (`1,648L`)
- `spectracraft-mono/src/app_jobs.rs` (`1,589L`)

---

## 3. Pre-Staged `Slice 4: crates/sc-qa` Extraction Blueprint

| Module | Lines | SHA-256 Prefix | Internal `crate::` Dependencies | Extraction Order |
| :--- | ---: | :--- | :--- | :--- |
| `research_diagnostics.rs` | `928` | `4cf6e40c6202` | *(none — leaf)* | 1 |
| `metrics.rs` | `1,429` | `59f86756773c` | `harmonic` | 2 |
| `baseline_repeatability.rs` | `1,379` | `96eda9f7ce4f` | `voice_model` | 3 |
| `source_qualification.rs` | `5,228` | `f80a30f03eb2` | `report_export`, `voice_model` | 4 |
| `vector_audit.rs` | `1,701` | `3473ce2c6868` | `app_session`, `book_priors` | 5 (needs trait seam over `app_session`) |
| `qa.rs` | `1,850` | `34facabdcc08` | `capture`, `continuation`, `cue_passes`, `digest`, `dsp`, `edge`, `figures`, `gap`, `harmonic`, `metrics`, `pipeline`, `reperform`, `report_export`, `studio_catalog`, `validate_wav_spec`, `workspace`, `write_wav` | 6 (heaviest coupling — extract via context trait or stay in facade) |

- **Manifest Impact**: Moving any of these 6 files requires updating their entries in `spectracraft-mono/SOURCE-SHA256.json` (`62` total) and re-exporting via `pub use sc_qa::*` in `spectracraft-mono/src/lib.rs`.

---

## 4. Archival Log & Evidence Inventory (`docs/checkpoints/`, `> 50 KB`)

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
