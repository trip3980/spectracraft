# SpectraCraft — Carbon Workbench Map & Drift Watchdog

Unsealed fast-lookup index maintained by Gemini Hydrogen & Gemini Helium.
**Do not treat this file as ground truth over live `.rs` files, `STATE.json`, or `docs/FLEET_BATON.json`.**

---

## 0. Four-Model Relay Baton Quick-Reference (`node scripts/fleet-relay.mjs status`)

- **Referee & Dispatch Board**: [`scripts/fleet-relay.mjs`](../scripts/fleet-relay.mjs) · [`docs/FLEET_BATON.json`](./FLEET_BATON.json) (`122/122` `.rs` files mapped).
- **17 Queued Helium Deep-Bug Cards (Assigned to Gemini Carbon — `6` consolidated cards in `docs/FLEET_BATON.json -> open_carbon_bug_cards`)**:
  1. `HANDOFF-11-15-NAN-BETA-PANIC` (`P0_PANIC`): `partial_shrinkage_beta` (`lib.rs`, `inpainting.rs`) & `pipeline::apply_safe_pipeline_repair` panic on `beta_max = f64::NAN` via `f64::clamp(0.0, NaN)` (`#11`, `#15`).
  2. `HANDOFF-12-13-14-17-NAN-LEAKS` (`P0_SOUNDNESS`): poisoned-head false-pass in `audit_coupled_energy_passivity` (`passivity.rs`), sparse `NaN`/`Inf` leak in `extract_auditor_features` (`auditor.rs`), asymmetric `inst_phase_rad` `NaN` leak at `frontier.rs:458`, `lorentzian_admittance(NaN)` (`study7.rs`), and `phase_locking_value` finite denominator (`study9.rs`) (`#12`, `#13`, `#14`, `#17`).
  3. `HANDOFF-16-LAW8-AR3-6FRAME-DROPOUT` (`P1_DETECTION`): `audit_complex_phasor` (`frontier.rs`) misses sharp 6-frame `-34 dB` digital dropout hole inside 128-frame decaying phasor (`#16`).
  4. `HANDOFF-01-TO-08-SCVEC-V2-LOW-F0-VALLEY-AND-NAN-DECODE` (`P1_ACOUSTIC_PARITY`): `+2.5..+6.78 dB` low-f0/sub-octave/percussion outgest RMS drift, `96 kHz` valley-PSD scaling excess, percussion mirror false-rejects, and `ScvecDocumentV2::decode_binary` `f64::NAN` acceptance across Track-A & Track-B `scvec_v2_engine.rs` (`#1–#8`).
  5. `HANDOFF-09-WASSERSTEIN-96KHZ-WINDOW-SCALING` (`P1_ACOUSTIC_PARITY`): scale Wasserstein healer analysis window / collar smoothing at `>= 88.2/96 kHz` and reconcile Track-A/Track-B `real_recording_acoustic_guard_and_healer.rs` parity (`#9`).
  6. `HANDOFF-10-VECTOR-ENGINE-LOW-F0-GATE6-HUM` (`P2_MAINS_REJECTION`): deepen Gate-6 residual mains-hum rejection below `-90 dBFS` near low-f0 string fundamentals in `research/spectracraft-causal-lab/src/vector_engine.rs` (`#10`).
- **Live Ratchet Sync (`seam_09`)**: `apps/spectracraft-gpui/src/transport.rs` live SHA-256 = `b4fcde17462de68afc75927401ef1b1674d030fee9985db8e889fc5ec09d0a9c` vs `STATE.json` `seam_09` `499a56936385700a3d825df35ff2f05cfd7eca7dd3133b36fe9480ecfe97833a` (requires Carbon mutation-kill verification & hash re-seal).
- **Neon Multi-Wave Structural Plan (`Slice 4: crates/sc-qa`)**: `WAVE-4A-SC-QA-LEAF-CRATE` -> `WAVE-4B-SC-QA-QUALIFICATION-AND-AUDIT` -> `WAVE-4C-SPECTRACRAFT-MONO-FACADE-REEXPORT` in `docs/FLEET_BATON.json -> open_neon_structural_splits`.

- **Live Baseline**: `Laws 1–34`, `CATALOG_204` Rosetta v2, `.scvec v2` 16-sample chirp-rotor, `MirrorReceiptV2`
- **Root Cleanup Status**: Stray 0-byte `./{` deleted; `.gitattributes` (`* text=auto eol=lf`) added; `.github/workflows/desktop-ci.yml:120` aligned with line 46 (`-A clippy::needless_range_loop -A clippy::too_many_arguments -A clippy::type_complexity -A clippy::if_same_then_else`).
- **Track B Verification Snapshot**: `61/61` lib tests + `11/11` integration tests + `6/6` `adversarial_scvec_rosetta_fuzz` + `2/2` `adversarial_evolve_and_dsp_fuzz` + `3/3` `adversarial_studies_and_pipeline_fuzz` (debug & `--release`) + `cargo clippy --all-targets -- -D warnings` (0 warnings) + `rustfmt --check` clean + `causal-lab-cli` (`verify`, `audit-vector-layer`, `render-four-ontology`, `community-benchmark`, plus negative-arg exit code `2` on no-args/bogus-cmd/missing `--out`) / `reproduce_six_discoveries` (6/6 discoveries & 7 gates PASS).
- **Track B Non-Finite Fuzz Findings (`research/spectracraft-causal-lab/src/lib.rs`, unpatched — flagged for Carbon review)**:
  1. `felt_hammer_force` (`:434-450`): no `is_finite()` guard on `comp`/`k_h`/`p_h` (`1.0_f64.powf(NaN) == 1.0`, while `comp=2.0, p_h=NaN`, `comp=NaN`, and `k_h=NaN` propagate `NaN`).
  2. `FourOntologySynth::strike_hammer` (`:576`): `velocity.clamp(0.0, 8.0)` leaves `NaN` unclamped.
  3. `CoupledModalResonator::step_sample` (`:383-412`): non-finite `f_ext_a` or `g_a`/`g_b` are not sanitized, so `strike_hammer(NaN)` + `step_sample(NaN, Inf, ...)` poisons `dry`/`shaped` outputs. (`FormantBiquad::new` safely sanitizes non-finite `center_hz`/`q` to defaults.)

---

## 1. Twin-File & Dependency-Pin Drift Report

| Pair / Manifest | Status | Line / Hash Summary |
| :--- | :--- | :--- |
| `WHITEPAPER.md` vs `docs/WHITEPAPER.md` | **MATCH** | `276L` vs `276L` (`0d228c22`) — byte-identical |
| `crates/sc-reperform/src/rosetta_v2_contract.rs` vs `research/spectracraft-causal-lab/src/rosetta_v2_contract.rs` | **MATCH** | `321L` vs `321L` (`63ca035c`) — byte-identical |
| `crates/sc-reperform/src/rosetta_v2_contract.rs` vs `crates/sc-instruments/src/book_priors/rosetta_v2_contract.rs` | **EXPECTED SPLIT** | `321L` (`63ca035c`) runtime contract vs `492L` (`9cfacc98`) catalog derivation |
| `crates/sc-reperform/src/scvec_v2_engine.rs` vs `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` | **DRIFT (FORMATTING/DOCS)** | `2217L` (`0fec7fd8`) vs `2286L` (`6ffa3e1b`) — only 5 wrapped assertion lines differ in non-comment code; zero DSP drift |
| `crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs` vs `research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` | **EXPECTED LAB SUPERSET** | `2128L` (`6d9179f7`) vs `2331L` (`92615615`) — Track B adds `evolve_gate` Stage-4 wrapper (`AcousticGuardedEvolveVerdict`) |
| `llms.txt` vs `docs/llms.txt` | **SYNCED (PATH-SCOPED)** | `47L` (`d3678941`) vs `47L` (`d48dfd21`) — identical `Laws 1–34` content; relative link prefixes scoped for `docs/` |
| `llms-full.txt` vs `docs/llms-full.txt` | **SYNCED (PATH-SCOPED)** | `163L` (`cdf4b5a4` normalized) — identical `Laws 1–34` content; relative link prefixes scoped for `docs/` |

### `storytold/craft-libs` & `zed` Git Rev Pins

| Manifest | Pinned Revision(s) |
| :--- | :--- |
| `Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`) |
| `apps/spectracraft-gpui/Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`), `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` (`zed`) |
| `src-tauri/Cargo.toml` | `96cf105d3ab38cb435426856d7dc7daa442517b5` (`craft-libs`) |
| *Doc drift note* | `docs/GPUI_INTEGRATION.md:90` still cites older `craft-libs` rev `05b99ee5dcd64f2c954a693ef361301214ddc3c7` |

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

### Exact Verified Symbol Maps (`1,500–3,000`-Line Modules — Units 15 & 16)

| File | Lines | Entry Symbols (Verified Line Markers) | `#[cfg(test)]` Start |
| :--- | ---: | :--- | ---: |
| `spectracraft-mono/src/bin/spectracraft-qa.rs` | `2,714L` | `main` (`:5`), `print_json` (`:12`), `parse_pattern` (`:17`), `pattern_key` (`:29`), `room_preset_key` (`:40`) | *(none)* |
| `spectracraft-mono/src/pipeline.rs` | `2,451L` | `PluginId` (`:32`), `PluginSlotConfig` (`:42`), `default_plugin_amount` (`:61`), `default_ceiling_dbfs` (`:64`), `PostDryPipelineConfig` (`:96`) | `:1653` |
| `crates/sc-instruments/src/book_priors/hdr_solid_pipeline.rs` | `2,427L` | `flush_subnormal_f64` (`:33`), `HdrSolidGradingControls` (`:44`), `HdrSolidTelemetry` (`:83`), `PeeledWaveAtom` (`:93`), `davinci_intermediate_encode` (`:102`) | `:1962` |
| `spectracraft-mono/src/measured_harmonics.rs` | `2,423L` | `HarmonicMeasurement` (`:33`), `MeasuredHarmonicProfile` (`:49`), `BlendConfig` (`:63`), `ExcitationRegime` (`:89`), `DynamicAnalysisConfig` (`:97`) | `:1910` |
| `spectracraft-mono/src/voice_model.rs` | `2,391L` | `VoiceFrameState` (`:63`), `VoiceFrame` (`:73`), `VoiceRegionDirective` (`:86`), `VoiceTrack` (`:97`), `VoiceHarmonicDiagnostics` (`:260`) | `:1984` |
| `research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` | `2,331L` | `flush_subnormal` (`:33`), `Complex64` (`:47`), `fft_radix2_inplace` (`:119`), `AcousticDecayVerdict` (`:174`), `RepairSeamVerdict` (`:201`), `AcousticGuardedEvolveVerdict` (`:229`), `PerceptualAcousticSanityAuditor` (`:241`), `PassiveSoundboardBodyCoupler` (`:638`), `Fsst2ChirpletExtractor` (`:818`), `RealRecordingWassersteinHealer` (`:1046`) | `:2001` |
| `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` | `2,286L` | `AnchorKind` (`:48`), `ScvecAnchor` (`:54`), `ScvecCurve` (`:63`), `ScvecTransientAtom` (`:134`), `MirrorReceiptV2` (`:145`), `RosettaMirrorVerdict` (`:159`), `ScvecDocumentV2` (`:187`), `measure_valley_median_psds_db` (`:712`), `ingest_with_rosetta_prior` (`:1036`), `outgest_with_rosetta_prior` (`:1557`), `audit_outgest_with_rosetta_receipt` (`:1896`) | `:2021` |
| `crates/sc-reperform/src/scvec_v2_engine.rs` | `2,217L` | `AnchorKind` (`:48`), `ScvecAnchor` (`:54`), `ScvecCurve` (`:63`), `ScvecTransientAtom` (`:134`), `MirrorReceiptV2` (`:145`) | `:1998` |
| `crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs` | `2,128L` | `flush_subnormal` (`:32`), `Complex64` (`:46`), `fft_radix2_inplace` (`:118`), `AcousticDecayVerdict` (`:173`), `RepairSeamVerdict` (`:200`) | `:1882` |
| `crates/sc-instruments/src/acoustics_physics.rs` | `2,115L` | `iso9613_air_absorption_db_per_m` (`:30`), `air_absorption_amplitude_6band` (`:76`), `jca_reflection_magnitude` (`:94`), `ProximityFilter` (`:183`), `interpolate_fr_db` (`:286`) | `:1686` |
| `spectracraft-mono/src/report_export.rs` | `1,900L` | `CraftLibsPinInfo` (`:41`), `ArtCraftSharedCratePoint` (`:51`), `atomic_write_bytes` (`:282`), `atomic_write_new_bytes` (`:297`), `sanitize_export_filename` (`:308`) | `:1754` |
| `spectracraft-mono/src/capture.rs` | `1,856L` | `Room` (`:9`), `Material` (`:59`), `Mic` (`:104`), `Setup` (`:150`), `Prediction` (`:171`) | `:1660` |
| `spectracraft-mono/src/qa.rs` | `1,850L` | `StereoMetrics` (`:7`), `stereo` (`:13`), `pre_onset_ratio` (`:34`), `ImpulseMetrics` (`:51`), `impulse` (`:55`), `read_audio` (`:69`), `gap_corpus` (`:186`), `engineering_checks` (`:339`), `flute_layers` (`:370`) | `:1776` |
| `research/spectracraft-causal-lab/src/evolve_gate.rs` | `1,776L` | `EvolveDisposition` (`:12`), `evaluate_dsp_challenger_cascade` (`:57`), `verify_mutant_is_killed` (`:188`), `reference_direct_trig_harmonic_sum` (`:216`), `challenger_chebyshev_harmonic_sum` (`:237`), `challenger_arena_span_householder_fdn8` (`:503`), `reference_dense_gaussian_shared_bridge_tpt_body8` (`:638`) | `:1176` |
| `spectracraft-mono/src/daw_bridge.rs` | `1,769L` | `EditorTarget` (`:35`), `ExportBitDepth` (`:90`), `MarkerKind` (`:122`), `SessionMarker` (`:142`), `StemTrack` (`:152`), `InterchangeExportRequest` (`:159`), `InterchangeReceipt` (`:181`) | `:1303` |
| `spectracraft-mono/src/update_manager.rs` | `1,745L` | `StagedTarget` (`:40`), `CraftLibsUpdateEntry` (`:95`), `DirectDepUpdateEntry` (`:107`), `UpdateCheckReport` (`:117`), `parse_stable_semver` (`:173`), `parse_workspace_dependencies_from_toml` (`:201`) | `:1434` |
| `apps/spectracraft-gpui/src/audio_canvas.rs` | `1,741L` | `sanitize_spectrogram_ceilings` (`:36`), `lane_y_frac_top_to_thread_hz` (`:52`), `AudioCanvasData` (`:74`), `CanvasLaneLayout` (`:106`), `compute_canvas_lane_rects` (`:116`), `TileTextureCache` (`:165`), `artifact_visible_subrect` (`:261`) | `:1474` |
| `spectracraft-mono/src/vector_audit.rs` | `1,701L` | `VectorLayerMixControls` (`:25`), `BarkSonorityCorridorReadout` (`:62`), `SevenGatesAuditReport` (`:71`), `VectorDiagnosticsSnapshot` (`:94`), `BaseCleanHealMask` (`:173`), `OrganicTailExtrapolator` (`:224`) | `:1660` |
| `research/spectracraft-causal-lab/src/vector_engine.rs` | `1,693L` | `NotchFilter` (`:88`), `ButterworthHp4` (`:175`), `detect_mains_grid_hz` (`:322`), `BaseCleanHealMask` (`:346`), `VectorSonorityLayer` (`:479`), `KendallGerzonEarlyAir` (`:604`) | `:1601` |
| `spectracraft-mono/tests/acoustic_fundamental_regressions.rs` | `1,648L` | `catalog_source` (`:16`), `a0_voicing` (`:23`), `note_median_hz` (`:33`), `cents_error` (`:48`), `stage9_1_*` (`:58..297`), `stage9_4_*` (`:353..415`) | *(integration test)* |
| `spectracraft-mono/src/app_jobs.rs` | `1,589L` | `JobError` (`:28`), `overview_max_hz_milli` (`:46`), `CoalesceLane` (`:65`), `JobRequest` (`:74`), `JobOutcome` (`:148`), `QueueState` (`:213`), `JobRunner` (`:225`) | `:1105` |
| `spectracraft-mono/src/metrics.rs` | `1,429L` | `welch` (`:5`), `envelope` (`:45`), `FrozenScore` (`:62`), `frozen_score` (`:66`), `peaks` (`:139`), `landmarks` (`:184`), `stft` (`:232`), `criteria` (`:259`) | `:148` |
| `spectracraft-mono/src/baseline_repeatability.rs` | `1,379L` | `FrozenContractRef` (`:40`), `BaselineFixtureEntry` (`:47`), `BaselineSlot` (`:63`), `BaselineRepeatabilityManifest` (`:99`), `validate_manifest` (`:206`) | `:1287` |
| `spectracraft-mono/src/research_diagnostics.rs` | `928L` | `MathematicalOrigin` (`:28`), `ResearchStatus` (`:48`), `RhResearchRecord` (`:56`), `EnergyConsistencyReport` (`:65`), `parseval_energy_source` (`:99`), `NoApplicableRhEvidenceMethod` (`:185`) | `:653` |

### Read-Only Track-A vs Track-B Diff Summary (`Unit 16`)
- **`scvec_v2_engine.rs`** (`crates/sc-reperform/src/` `2,217L` vs `research/spectracraft-causal-lab/src/` `2,286L`): Track B expands docstrings and inline phase/Chebyshev/rotor/audit comments at `:1027`, `:1152`, `:1366`, `:1539`, `:1606`, `:1760`, `:1779`, `:1838`, `:1899`, `:1914`, `:1924`, `:1949`, `:1965`; zero algorithmic DSP drift detected.
- **`real_recording_acoustic_guard_and_healer.rs`** (`crates/sc-reperform/src/` `2,128L` vs `research/spectracraft-causal-lab/src/` `2,331L`): Expected Lab superset adding `AcousticGuardedEvolveVerdict` (`:229`) and `evaluate_challenger_with_acoustic_gate` (`:559`) plus expanded inline doc comments across 44 diff hunks (`:24..2310`).

---

## 3. Pre-Staged `Slice 4: crates/sc-qa` Extraction Blueprint

| Module | Lines | SHA-256 Prefix | Internal `crate::` Dependencies | Extraction Order |
| :--- | ---: | :--- | :--- | :--- |
| `research_diagnostics.rs` | `928` | `4cf6e40c6202` | `crate::Result` *(leaf)* | 1 |
| `metrics.rs` | `1,429` | `59f86756773c` | `crate::{dsp, valid_rate, Result}`, `crate::harmonic` | 2 |
| `baseline_repeatability.rs` | `1,379` | `96eda9f7ce4f` | `crate::voice_model` | 3 |
| `source_qualification.rs` | `5,228` | `f80a30f03eb2` | `crate::report_export`, `crate::voice_model` | 4 |
| `vector_audit.rs` | `1,701` | `3473ce2c6868` | `crate::app_session`, `crate::book_priors` | 5 (needs trait seam over `app_session`) |
| `qa.rs` | `1,850` | `34facabdcc08` | `capture`, `continuation`, `cue_passes`, `digest`, `dsp`, `edge`, `figures`, `gap`, `harmonic`, `metrics`, `pipeline`, `reperform`, `report_export`, `Result`, `studio_catalog`, `validate_wav_spec`, `workspace`, `write_wav` | 6 (heaviest coupling — extract via context trait or stay in facade) |

- **Manifest Impact**: Moving any of these 6 files requires updating their entries in `spectracraft-mono/SOURCE-SHA256.json` (`62` total) and re-exporting via `pub use sc_qa::*` in `spectracraft-mono/src/lib.rs`.
- **Verified `seam_09` SHA-256 (`Unit 17`)**: `apps/spectracraft-gpui/src/transport.rs` live SHA-256 = `b4fcde17462de68afc75927401ef1b1674d030fee9985db8e889fc5ec09d0a9c` (full digest recorded; do not modify `STATE.json` in Lane 2).

### Queued Multi-Wave Structural Splits (`docs/FLEET_BATON.json -> open_neon_structural_splits`)

- **`WAVE-4A-SC-QA-LEAF-CRATE` (Neon Wave A)**: Create `crates/sc-qa/Cargo.toml` (`MITNC-1.0`, `#![forbid(unsafe_code)]`, depends only on `sc-core`, `sc-instruments`, `sc-reperform`, `serde`, `serde_json`) and port self-contained leaf modules (`research_diagnostics.rs`, `metrics.rs`, `baseline_repeatability.rs`) with unit tests passing `cargo test --locked -p sc-qa --lib`; leave `spectracraft-mono` untouched cleanly until Wave C.
- **`WAVE-4B-SC-QA-QUALIFICATION-AND-AUDIT` (Neon Wave B)**: Port `qa.rs`, `vector_audit.rs`, and `source_qualification.rs` (via clean trait seams) into `crates/sc-qa/src/` with `0` Clippy `-D warnings` and passing `sc-qa` tests.
- **`WAVE-4C-SPECTRACRAFT-MONO-FACADE-REEXPORT` (Neon Wave C)**: Switch `spectracraft-mono` QA modules to thin `sc_qa::*` re-exports, refresh `spectracraft-mono/SOURCE-SHA256.json`, verify `node scripts/verify-source-manifest.mjs`, and mark structural cards `"closed"` with `needs_hydrogen_resurvey: true`.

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

## 5. Copy-Paste Daily Shift Trigger & Wave Discipline (All Four Models)

```text
Run `node scripts/fleet-relay.mjs status` first and execute your active model shift strictly inside your assigned lane in `.agents/AGENTS.md` Rule 12 and `docs/FLEET_BATON.json`.
Keep working wave by wave until `node scripts/fleet-relay.mjs status` advances `active_baton_model` away from your model (or prints `PROJECT ENDPOINT REACHED`), then stop immediately and print the exact `SHIFT COMPLETE — HAND OFF TO ...` banner.
```

### Multi-Wave Execution & Persistence Checklist (Warm Multi-Core `CARGO_BUILD_JOBS=$(nproc)`)

1. **Pre-Flight (`< 60 ms`)**: Run `node scripts/fleet-relay.mjs status && node scripts/verify-source-manifest.mjs && node scripts/verify-research-docs.mjs && node scripts/verify-gpui-and-mirror-hygiene.mjs`.
2. **Focused Anti-Compaction Reads**: Use Section 2 line spans above to inspect targeted `150–300`-line slices rather than dumping `> 3,000`-line monoliths into context, and skip `v1_audit_ratchet` seams whose SHA-256 hashes match and `passes == true`.
3. **Wave Checkpointing ("Save-on-Green")**: Retain warm incremental `target/` caches across waves during active multi-hour runs, verify with `CARGO_BUILD_JOBS=$(nproc) cargo clippy --all-targets -- -D warnings` + `cargo test` + anti-ghosting mutation-kill checks (plus Stage-4 `RosettaMirrorVerdict` / `PerceptualAcousticSanityAuditor` for any Lane-2 DSP challenger), and persist `docs/FLEET_BATON.json`, `STATE.json`, and `spectracraft-mono/SOURCE-SHA256.json` via `/fs/write` at the end of every green wave.
4. **Hard Stop & Hand-Off**: When `node scripts/fleet-relay.mjs status` advances `active_baton_model` away from your model (or outputs `PROJECT ENDPOINT REACHED`), remove temporary caches if requested and stop immediately with the exact `SHIFT COMPLETE — HAND OFF TO ...` closing banner.
