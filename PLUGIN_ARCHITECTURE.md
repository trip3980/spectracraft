# SpectraCraft Plugin Architecture & Host Entry Points

This document defines the UI-free Rust audio processing and DAW plugin host boundary in `spectracraft-mono` so the exact five-stage pipeline (`docs/MATH_SPEC.md`) can be hosted in **VST3**, **AU / AUv3**, **AAX**, **CLAP**, or **JUCE** bridges without duplicating DSP code or coupling to GPUI, Tauri, or desktop/mobile OS adapters.

> **Status**:
> - **Implemented in Rust Core (zero UI dependencies)**: `AudioPipelineEngine` & `EngineStateSnapshot` (`spectracraft-mono/src/pipeline.rs`), `DawPluginHost`, `PluginDescriptor`, 22-parameter `PLUGIN_PARAMS` automation table, zero-allocation `RealtimeStage5Processor` & Law-29 real-time vector stem mixer, and opt-in C-ABI FFI (`--features plugin-ffi`) in `spectracraft-mono/src/plugin_host.rs` + matching C99/C++11 header [`include/spectracraft_plugin.h`](./include/spectracraft_plugin.h).
> - **External Host Wrapper Binaries**: Compiled `.vst3`, `.component` (AU), `.aaxplugin`, and `.clap` host wrapper bundles require their respective external host SDKs (Steinberg VST3 SDK, Apple AudioToolbox/AUv3, Avid AAX SDK, or CLAP/nih-plug) and are intentionally external targets rather than bundled binaries in this repo.

---

## 1. Crate & Dependency Isolation

The library crate `spectracraft-mono` compiles **without** GPUI, `rfd`, or `rodio` (and stays free of any retired `egui`/`eframe` crates) whenever `default-features = false` is used. External plugin wrapper crates (Rust via `nih-plug` / `clap-sys`, or C/C++ via JUCE / VST3 SDK / AUv3 / AAX) depend strictly on `spectracraft-mono` with zero UI deps:

```toml
[dependencies]
# Rust wrapper crate
spectracraft-mono = { path = "../spectracraft-mono", default-features = false }

# Or enable the C-ABI FFI bridge for C/C++ / JUCE / VST3 / AU / AAX wrappers (zero new crates):
spectracraft-mono = { path = "../spectracraft-mono", default-features = false, features = ["plugin-ffi"] }
```

This guarantees:
- Zero GUI, windowing, file-dialog, or OS audio-device dependencies inside the DSP engine.
- Identical bit-for-bit DSP math across the CLI (`spectracraft-mono`), native GPUI desktop workstation (`apps/spectracraft-gpui`), QA suite (`spectracraft-qa`), and DAW plugin hosts.

---

## 2. Authoritative Five-Stage Pipeline Boundary

All wrappers MUST preserve the exact `docs/MATH_SPEC.md` processing order and invariants:

```text
Reference Audio (read-only shape cue source; NEVER blended or stored)
   │
   ▼
[Stage 1] Dry Regeneration
   AudioPipelineEngine::regenerate_dry_from_reference(&mut self, reference_mono: &[f32]) -> Result<&[f32]>
   AudioPipelineEngine::resynthesize_dry_from_cues(&mut self) -> Result<&[f32]>
   │  (produces cached dry buffer; zero original PCM blended)
   ▼
[Stage 2] Surgical Region Editing (dry take only)
   AudioPipelineEngine::apply_dry_region_edit(&mut self, edit: &DryRegionEdit) -> Result<RegionEditOutput>
   │  (samples outside [start_sample, end_sample] remain bit-identical)
   ▼
[Stage 3] Optional Microphone  (post_dry.mic_enabled, OFF by default)
[Stage 4] Optional Space/Room  (post_dry.room_enabled, OFF by default)
[Stage 5] Optional Plugin Slot (post_dry.plugin_slot, OFF by default)
   AudioPipelineEngine::process_post_dry_buffer(&self, dry_in: &[f32], out_buf: &mut [f32]) -> Result<PipelineStageSummary>
   AudioPipelineEngine::process_cached_dry_into(&self, out_buf: &mut [f32]) -> Result<PipelineStageSummary>
   │
   ▼
Final Output Buffer (out_buf: &mut [f32])
```

For offline / ARA / render-in-place hosts that supply a full clip and edit list in one call:

```rust
AudioPipelineEngine::process_full_pipeline_buffer(
    &mut self,
    reference_mono: &[f32],
    region_edits: &[DryRegionEdit],
    out_buf: &mut [f32],
) -> Result<PipelineStageSummary>
```

---

## 3. Clean Entry Points (`spectracraft_mono::pipeline::AudioPipelineEngine`)

| Host Lifecycle Hook | VST3 / AU / AAX Equivalent | `AudioPipelineEngine` Method |
|---|---|---|
| Construct / instantiate | `createInstance` / `AudioComponentInstanceNew` / `CreateEffect` | `AudioPipelineEngine::new(sample_rate)` or `with_catalogs(...)` |
| Prepare sample rate | `setupProcessing` / `Initialize` / `ResetFieldData` | `engine.prepare(sample_rate)` |
| Stage 1 (capture / ARA analyze) | ARA `notifyAudioSourceContentChanged` / offline capture | `engine.regenerate_dry_from_reference(ref_mono)` |
| Stage 1 (re-voice source) | Parameter change on Source / Voicing | `engine.resynthesize_dry_from_cues()` |
| Stage 2 (surgical dry edit) | Region edit commit from plugin editor | `engine.apply_dry_region_edit(&edit)` |
| Stages 3–5 (buffer in → out) | `process` / `Render` / `ProcessAudio` | `engine.process_post_dry_buffer(dry_in, out_buf)` |
| Stages 3–5 (from cached dry) | ARA / cached-take playback render | `engine.process_cached_dry_into(out_buf)` |
| Save preset / chunk | `getState` / `kAudioUnitProperty_ClassInfo` / `GetChunk` | `engine.export_state_json()` / `engine.snapshot_state()` |
| Restore preset / chunk | `setState` / `kAudioUnitProperty_ClassInfo` / `SetChunk` | `engine.import_state_json(bytes)` / `engine.apply_state(state)` |

### Input/Output Validation Contracts
- `prepare` / `new` validate `sample_rate` in `8_000..=96_000` Hz.
- `process_post_dry_buffer` and `process_full_pipeline_buffer` refuse mismatched `in.len() != out.len()` and reject any non-finite (`NaN` / `±Inf`) input samples with explicit `Err(...)`.
- Bypass guarantee: when `mic_enabled == false`, `room_enabled == false`, and `plugin_slot.enabled == false` (the default), `process_post_dry_buffer` writes a **bit-identical** copy of `dry_in` into `out_buf` (`summary.bit_identical_to_dry == true`, `summary.original_audio_opened == false`).

---

## 4. State Serialization (`EngineStateSnapshot`)

`EngineStateSnapshot` (serialized via `serde_json` with `#[serde(deny_unknown_fields)]`) captures all audio-affecting parameters and **zero UI state**:

```rust
pub struct EngineStateSnapshot {
    pub version: u32,                    // currently 1
    pub voicing: VoicingControls,        // Stage 1 voicing & straightening
    pub post_dry: PostDryPipelineConfig, // Stages 3, 4, 5 (mic, room, materials, plugin slot)
}
```

Display-only workstation settings (dock positions, window sizes, zoom, 3D camera angles, waveform/spectrogram view mode) are deliberately excluded so DAW presets remain portable across headless renders, desktop sessions, and future plugin editors.

---

## 5. DAW Plugin Host Contract (`spectracraft_mono::plugin_host`) & C-ABI FFI

`spectracraft-mono/src/plugin_host.rs` provides a turnkey, UI-free DAW plugin facade over `AudioPipelineEngine` with zero additional Cargo dependencies:

| Component | Purpose |
| --- | --- |
| `PLUGIN_ABI_VERSION` (`1`) & `PluginDescriptor::canonical()` | Stable plugin ID (`com.storytold.spectracraft`), vendor, version, audio bus layout (stereo in/out + sidechain/ARA reference), and capability flags. |
| `PluginParamId` & `PLUGIN_PARAMS: [PluginParamSpec; 22]` | 22 stable numeric parameter IDs (`0..=21`) covering Stages 1, 3, 4, and 5 (voicing, source/mic/room selectors, preamp drive, independent bypasses, Stage 5 EQ/amount/ceiling) plus real-time Law-29 vector stem controls (`18..=21`: fullness depth, pluck clarity, floor cleanliness, solo stem) with `[0.0, 1.0]` normalized ↔ plain conversion and **zero display-only UI fields**. |
| `RealtimeStage5Processor` | **Zero-allocation** real-time streaming processor for Stage 5 (`GentleEq`, `SoftDynamics`, `NoiseControl`, `PhaseLimiter`) with pre-allocated biquad filter state, persistent dynamics/noise envelopes, circular lookahead + 8-tap 4× sinc true-peak limiter rings, and `latency_samples()` for host PDC (Plugin Delay Compensation). |
| `DawPluginHost` | Unified lifecycle (`new`, `prepare`, `reset`, `latency_samples`), parameter automation (`get_param`, `set_param`, `get_param_normalized`, `set_param_normalized`), clip/ARA Stage 1–2 (`analyze_and_regenerate_dry`, `resynthesize_dry`, `apply_dry_region_edit`), Law-29/30 vector stem caching & non-destructive touch-up pins (`prepare_vector_stems`, `mix_realtime_vector_stems_block`, `apply_vector_touchup_pin`, `remove_vector_touchup_pin`), block processing (`process_stage5_stereo_realtime`, `process_post_dry_mono`, `process_post_dry_stereo`), and JSON state chunk serialization (`export_state_json`, `import_state_json` compatible with GPUI/DAW `spectracraft-state.json`). |
| `#[cfg(feature = "plugin-ffi")] pub mod ffi` & `include/spectracraft_plugin.h` | Opt-in C99/C++11 ABI (`spectracraft_plugin_create`, `destroy`, `prepare`, `reset`, `latency_samples`, `param_count`, `get_param_normalized`, `set_param_normalized`, `process_realtime_stage5_mono`, `process_realtime_stage5_stereo`, `prepare_vector_stems`, `mix_vector_stems_mono`, `export_state_json`, `import_state_json`, etc.) with strict null-pointer/alignment/finite checks and `std::panic::catch_unwind` FFI panic boundaries. |

### Offline / ARA vs. Real-Time Audio Callback Guidance (Audit M07)
`PluginDescriptor::canonical()` reports the exact implemented runtime boundary: `supports_realtime_stages_3_5: false` and `supports_realtime_stage_5: true` (C-ABI v1 and all 22 numeric `PluginParamId` entries `0..=21` remain backward-compatible).

1. **Stages 1 & 2 (Dry Regeneration & Surgical Region Editing) are clip-level / ARA2 operations**:
   - Cue extraction (`reperform::analyze_for_source` / `analyze_guitar`) and surgical region splicing (`region_edit::apply_dry_region_edit`) operate over an analyzed clip buffer.
   - VST3/AU/AAX/CLAP hosts should drive Stages 1–2 via **ARA2** or an explicit capture/commit worker thread and publish the resulting dry buffer atomically.
2. **Stage 5 (`RealtimeStage5Processor`) is zero-allocation real-time safe (`supports_realtime_stage_5: true`)**:
   - `process_realtime_stage5_mono` / `process_realtime_stage5_stereo` perform zero heap allocations per audio block, report exact lookahead latency via `latency_samples()` for DAW PDC, and are verified block-partition invariant (`max_diff < 1e-6` between `1×1024` and `16×64` blocks across all Stage 5 models) with streaming-vs-offline parity (`< 1e-4` for deterministic stateful models).
3. **Stages 3–4 (Mic + Room Convolution) are offline post-dry only (`supports_realtime_stages_3_5: false`)**:
   - `process_post_dry_mono` and `process_post_dry_stereo` expose deterministic buffer-in/buffer-out rendering (matching `AudioPipelineEngine` bit-for-bit on bypass) for offline or worker-thread post-dry rendering; they are NOT real-time audio-callback safe and are never advertised as real-time Stages 3–5.

Verify the plugin host & C-ABI FFI surface with zero desktop/UI crates (enforced in GitHub CI `rust-core-tests` alongside the `cargo tree` isolation gate; compiled VST3/AU/AAX/CLAP wrapper bundles remain external SDK targets):

```sh
cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi
cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host
cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi
```

---

## 6. Invariants Any Future Plugin Wrapper Must Preserve

1. **No original sample blending**: Never add a dry/wet mix knob that blends the host's raw input audio into the Stage 1–5 regenerated signal.
2. **No stage coupling**: Toggling Stage 3 (Mic) must never implicitly alter Stage 4 (Room) or Stage 5 (Plugin), and vice versa.
3. **Dry-first**: Stages 3–5 always consume the Stage 1/2 dry signal; bypassing Stages 3–5 returns the Stage 1/2 dry signal unchanged.
4. **Display isolation**: Editor UI actions (resizing plugin window, zooming, orbiting 3D room view, toggling polar overlay) must never dirty DAW automation parameters or alter rendered audio.

---

## 7. Standard DAW & Audio-Editor Interchange Layer (`spectracraft_mono::daw_bridge`)

Until dedicated VST3/AU/AAX host binaries are compiled, SpectraCraft provides a thin, extensible interchange bridge in `spectracraft-mono/src/daw_bridge.rs` built on standard lossless WAV stems (24-bit PCM with TPDF dither or 32-bit IEEE float), sample-accurate timeline markers, and serialized `EngineStateSnapshot` preset chunks (`spectracraft-state.json`).

### Thin Adapter Interface

```rust
pub trait EditorInterchangeAdapter {
    fn target(&self) -> EditorTarget;
    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>>;
}
```

### Built-In Editor Adapters

| Adapter | Target ID | Generated Interchange Files |
| --- | --- | --- |
| `AdobeAuditionAdapter` | `audition` | `stems/*.wav`, `audition-markers.csv` (Audition Markers Panel TSV), `<session>.sesx` (Audition 1.9 XML multitrack session), `spectracraft-state.json` |
| `LogicProAdapter` | `logic` | `stems/*.wav`, `logic-markers.csv` (timecode + sample-accurate CSV), `logic-interchange.json` (tracks + markers + embedded AU `EngineStateSnapshot`), `spectracraft-state.json` |
| `GenericDawAdapter` | `daw` | `stems/*.wav`, `markers.csv` (RFC-4180 CSV), `daw-interchange.json`, `spectracraft-state.json` |
| `SoundCraftAdapter` | `soundcraft` | `Audio Files/*.wav`, `<session>.scraft.json` (aligned with ArtCraft `craft-scraft-format`: `Source`, `FileFormat::Wav`, `TrackKind::Audio`, `MemoryLocation`), `spectracraft-state.json` |

All files are written crash-safely via `craft-atomic` (`pipeline::write_wav_*_atomic` and `report_export::atomic_write_bytes`) and recorded with SHA-256 digests in `interchange-receipt.json` (`original_audio_opened: false`). New DAWs or editors can be supported by implementing `EditorInterchangeAdapter` and passing it to `export_with_adapter` without touching Stages 1–5 DSP.

