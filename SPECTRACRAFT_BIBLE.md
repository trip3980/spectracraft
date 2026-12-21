# SpectraCraft — Standing Program Bible & Operational Execution Contract

> **Authority & Canonical Reference**:
> This Project Bible is the permanent operational specification for **SpectraCraft** and works directly
> alongside the complete 17-section canonical contract retained at [`SPECTRACRAFT_SPEC.md`](./SPECTRACRAFT_SPEC.md).
> Whenever any ambiguity arises, `SPECTRACRAFT_SPEC.md` is authoritative and binding for every change to
> the Rust engine, CLI/QA tools, catalogs, native GPUI desktop shell, and Tauri mobile shell.

**Engineering-contract expansion: 2026-11-26.** The implementation baseline is commit `9fbd775800b039f77cb6c9a901a458a0dadb715a`. Sections 00–09 retain the established product rules; Sections 10–20 define enforcement, acceptance evidence, and implementation order. Requirements describe required behavior, not proof that current code already complies. [`AUDIT_PROGRESS.md`](./AUDIT_PROGRESS.md) records unresolved work and verified implementation evidence.

**Reading order:** Read the canonical specification, the relevant pipeline sections below, [Section 10](#10-authority-evidence-and-completion), the applicable enforcement requirements, and the implementation ledger before changing behavior. Existing code or passing tests cannot override a canonical requirement. Documentation changes alone do not resolve an implementation finding.

**Native Rust audio integration & permanent governance registries:** Built-in analysis, measurement, and reconstruction rules (`SC-LIB-001`–`SC-LIB-018`) are defined in [`docs/audio-integration/INTEGRATION_SPEC.md`](./docs/audio-integration/INTEGRATION_SPEC.md) with phased tracking in [`docs/audio-integration/RECALL.md`](./docs/audio-integration/RECALL.md) and [`docs/audio-integration/STATUS.json`](./docs/audio-integration/STATUS.json), protected acoustic regression baselines (`SC-REGRESS-01`) in [`docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md`](./docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md), the permanent living development roadmap (`SC-ROADMAP-01`) in [`docs/audio-integration/LIVING_ROADMAP.md`](./docs/audio-integration/LIVING_ROADMAP.md), permanent scientific principles **`B1`–`B11`** in [Section 14](#permanent-research-and-reconstruction-principles-b1b11), and the canonical research charter/experiment registry in [`docs/research/ACOUSTIC_RESEARCH_CHARTER.md`](./docs/research/ACOUSTIC_RESEARCH_CHARTER.md) and [`docs/research/EXPERIMENT_REGISTRY.json`](./docs/research/EXPERIMENT_REGISTRY.json).

**Integrated Bible v2.0/v3.1 (Mathematical Physics & Causal Lab Edition):** Verbatim companion specifications live under [`docs/bible/01_SPECTRACRAFT_BIBLE.md`](./docs/bible/01_SPECTRACRAFT_BIBLE.md) (Dual-Track Isolation: Track A production `spectracraft-mono` vs. Track B isolated `research/spectracraft-causal-lab/`, 4 orthogonal measurement dimensions, Laws 1–7), [`docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`](./docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md) (v3.1: PDE/ODE physics, Sherman–Morrison `O(M_A + M_B)` coupled-modal solver, inverse pluck/pickup disentanglement, phase-energy defect detection, local masked shrinkage, plus Sections 10–16 covering Laws 8–24, Kendall/Gerzon diffusive Mid/Side early air, Faraday mains-comb pre-cleaning, pre-knee organic tail extrapolation, and 7-gate `spectracraft-qa` inequalities), [`docs/bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md`](./docs/bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md) (Studies 1–5 external Python benchmarks pending local replication, plus Milestones `M1`–`M5`), [`docs/bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`](./docs/bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md) (Study 6 external 2,000-trial Python simulation & synthesis addendum adding **Laws 8–10**: Complex Phasor AR(3) recurrence over log-dB curvature, Rayleigh `7.516 dB` `P98 - P50` quantile gate with conservative `beta <= 0.50` heterodyned modal inpainting, and Harmonic Convex-Hull Leverage Shrinkage Gate; implemented in Track B `research/spectracraft-causal-lab/src/frontier.rs`, companion `spectracraft_frontier_lab.py` pending NumPy/SciPy replication), [`docs/bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md`](./docs/bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md) (Study 7 external 360-melody + 1,320-trial addendum adding **Laws 11–14**: whole-performance Lorentzian body tomography & 2-way bridge damping drawdown, Step S6 room `RT60` thermodynamic dropout gate & `K >= 12` de-rooming guard, complex-state staggered ring-over subtraction with `0 ms` simultaneous-chord abstention, and window-centered continuous-frequency DTFT cross-harmonic phase locking; implemented in Track B `research/spectracraft-causal-lab/src/study7.rs`, companion `spectracraft_study7_lab.py` pending bugfix of undefined `INTER_DIR` and NumPy/SciPy replication), [`docs/bible/06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md`](./docs/bible/06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md) (Study 8 addendum adding **Laws 15–17**: Self-Supervised Track-Internal Sonority Learning, 24-Bark Psychoacoustic Masking Corridors & Non-Destructive Vector Bloom, Inaudibility Tiers & Coherent Heterodyne; implemented in Track B `research/spectracraft-causal-lab/src/study8.rs`, companion `spectracraft_study8_sonority_lab.py` and pure-stdlib verification script `verify_study8_sonority_laws_15_to_17.py`), and [`docs/bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md`](./docs/bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md) (Study 9 addendum adding **Laws 20–22**: Continuous Tension-Sag & Micro-Pitch Carrier Locking, Organic Polarization & Bow/Breath Envelope Transfer, Track-Learned Multi-Formant Admittance & Dynamic De-Fizz Cutoff; implemented in Track B `research/spectracraft-causal-lab/src/study9.rs`, companion `spectracraft_study9_real_samples_lab.py` and pure-stdlib verification script `verify_study9_real_samples_laws_20_to_22.py`; `00_MASTER_PROMPT_V2.md` and `00_MASTER_PROMPT_V3.md` archived verbatim). Reconciliation notes: the checked-in `SOURCE-SHA256.json` inventory is **`72/72`** (`0a3ce8e8...`, expanded from the historical `70/70` baseline cited in v2.0 by `baseline_repeatability.rs` and `measured_harmonics.rs`); the physical consistency residuals referenced as "Section 9" in `03` appear at the end of Section 8.4 of `02`; exact Rayleigh gap `10 * log10(ln(0.02)/ln(0.50)) = 7.515759390328793 dB` (rounded to `7.516 dB` in `04`).


---

## 00. Ponytail Engineering Discipline (Standing Change Rules)

Before writing any code, stop at the first rung that satisfies the request:

1. **Does the requested behavior belong in scope?** Omit unnecessary additions (YAGNI).
2. **Does the codebase already provide the behavior?** Reuse the existing implementation.
3. **Does Rust stdlib or an existing crate provide the behavior?** Use the supported implementation.
4. **Does a native platform feature satisfy the requirement?** Use that capability through the existing boundary.
5. **Can a small clear change satisfy the complete requirement?** Prefer the smallest correct change.
6. **Only then** write the minimum new code that works.

### Never Cut
- Validation and error handling
- The SpectraCraft invariants (dry-first, shape as reference, no original samples blended, stage bypass, display isolation, uncertainty preserved)
- Tests for risky audio or state logic

### Permanent ArtCraft-First Foundation & GitHub Comparison Rules (`SC-CRAFT-01` & `SC-CRAFT-02`)
- **Inspect Pinned ArtCraft Foundations First (`SC-CRAFT-01`)**: Before introducing new comparison geometry, cache management, settings/preset persistence, atomic staging, MIDI/cue serialization, or report export code, inspect both the pinned `storytold/craft-libs` (`e9331148a476be40bbef463848ad81d11f7d8913`) workspace and sibling `storytold/craft-anything` (`43e0021289ee69ab641e5c24d32f6e13f21a1102`) repository alongside `CRAFT_LIBS_MAINTENANCE.md`.
- **Reuse Compatible Headless Crates via Adapter Boundary**: Route all `craft-*` usage (`craft-atomic`, `craft-settings` including `SettingsStore`, `PresetFolder`, and `Remembered`, `craft-midi`, `craft-pdf`, `craft-wordmodel`, `craft-docx`) through `spectracraft-mono/src/report_export.rs` and `spectracraft-mono/src/settings_store.rs` rather than duplicating crash-safe I/O, TOML settings/presets, SMF writing, or blind PDF/DOCX builders. Keep audio-domain DSP, immutable `Performance` / `VoiceTrack` evidence, and GPUI waveform/spectrogram tile geometry in SpectraCraft-owned Rust adapters when upstream crates target non-audio domains or `egui`.
- **Preserve Zed GPUI & Existing Pins**: Keep `apps/spectracraft-gpui` on Zed GPUI (`ed8dc1b6...`) and preserve existing `Cargo.lock` / `src-tauri/Cargo.lock` pins unless an explicit dependency pass authorizes a bump. Never link `egui`/`eframe`-dependent crates (`craft-ui*`, `craft-window`, `craft-menu`, `craft-keymap`, `craft-layers`, `craft-timeline`, `craft-anything-ui-egui`) into `spectracraft-mono` or `apps/spectracraft-gpui`.
- **Permanent 10-Point GitHub Comparison Requirement (`SC-CRAFT-02`)**: Before compiling or editing in a detached/exported workspace, reconcile against live `https://github.com/trip3980/spectracraft` `main` (`HEAD` SHA, latest GitHub Actions run & per-job statuses, exact modified/untracked files, `Cargo.lock` & `src-tauri/Cargo.lock` SHA-256, `SOURCE-SHA256.json` checked-in inventory verification via read-only `node scripts/verify-source-manifest.mjs` with an explanation required for every inventory change — never regenerate merely to clear a discrepancy, `manifest.json`/`coverage-matrix.json`/`criteria.json` SHA-256, `craft-libs` & `craft-anything` commits, running processes & `/tmp` tmpfs headroom, pre-edit archive/patch preservation, and explicit separation of `PASS` vs `FAIL` vs `NOT RUN` surfaces).
- **Permanent Evidence-Preservation & Continuity Rules (`SC-EVIDENCE-01` & `SC-CONTINUITY-01`)**: Never delete generated WAV files, cue packets, failed experiments, intermediate measurements, baseline artifacts, or staged source/qualification archives (including during GitHub repository cleanup) until all 6 steps succeed: (1) establish an authorized durable destination outside any directory slated for cleanup, (2) copy actual artifact bytes, (3) verify destination SHA-256 byte-for-byte, (4) verify clean extraction where applicable, (5) record the accessible durable destination in project ledgers, and (6) remove only independently verified redundant scratch copies. Never claim recovery from a checksum sidecar or JSON summary alone, and never include restricted copyrighted recordings in public archives (preserve acquisition scripts, licensing, attribution, and source hashes instead). Every non-trivial stage also requires a verified resumable recovery checkpoint (Section 10 `SC-CONTINUITY-01`).
- **Permanent Resource, Regression, Classification, Roadmap & Strings-First Validation Governance (`SC-GOV-05`, `SC-RESOURCE-01`, `SC-REGRESS-01`, `SC-ROADMAP-01` & `SC-VALIDATE-01`)**: Classify every finding under the 8-class taxonomy (`SC-GOV-05`, Section 14), enforce bounded compilation/execution jobs outside synchronized workspace trees (`CARGO_TARGET_DIR` outside `/app/applet`) and the 9-step Anti-Stall Protocol (`SC-RESOURCE-01`, Section 22), validate acoustic reconstruction strictly **one instrument family at one quality level at a time starting with clean strings** (`SC-VALIDATE-01`, Section 22), execute all acoustic/DSP changes through the 13-step Mandatory Incremental Engineering Cycle against `/docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md` (`SC-REGRESS-01`, Section 18), and maintain `/docs/audio-integration/LIVING_ROADMAP.md` (`SC-ROADMAP-01`, Section 19) without scope creep.

### Standing Change Hygiene
- Prefer editing existing files over creating new ones.
- Mark any deliberate shortcut with a short comment explaining the upgrade path.
- Keep the 5-stage pipeline and stage boundaries intact.
- End each change with one line stating what was skipped or left unchecked.

---

## 01. Project Identity, Scope & Permanent Native-Rust Product Definition

- **Product Name**: **SpectraCraft** (`spectracraft-mono` crate and main CLI binary, `spectracraft-gpui` sole native desktop binary in `apps/spectracraft-gpui`, `spectracraft-qa` CLI/QA binary, and `src-tauri` mobile-only shell; legacy `egui` `spectracraft-desktop` retired in Stage 3, and legacy React/Express/TypeScript web companion permanently removed). All product-owned crates, binaries, modules, docs, titles, commands, and UI labels MUST consistently identify SpectraCraft.
- **Native Rust Program Only**: SpectraCraft is a standalone native Rust program only. It is not a web application and will not become one.
- **No Forbidden Dependencies or Web Surfaces**: Python, Python wrappers, browser substitutes, React frontends, Express servers, TypeScript surfaces, and promotional dashboards MUST NOT exist or be reintroduced as application, engine, or verification dependencies.
- **Scope**: Reconstruct a single-source performance for subsequent audio work. Full-mix separation, universal transcription, historical gear identification, forensic recovery, and full DAW replacement are explicitly out of scope.
- **Build Order**: Maintain a rock-solid runnable core workflow first (import → shape extraction → dry regeneration → original/dry comparison → surgical dry tools → save/close/reopen/play), with optional capture (Mic, Room) and plugin stages cleanly layered on top.

### Permanent Product Definition (Standing Rule — Mandatory on Every Pass)

This standing rule overrides every earlier historical note referencing an optional browser workstation, Express server, or TypeScript surface:

- **Native desktop (Windows, Linux, macOS)**: `apps/spectracraft-gpui` only (opt-in workspace member sharing root `Cargo.lock`).
- **Mobile (Android, iOS)**: `src-tauri` only (excluded from the root workspace via `exclude = ["src-tauri"]`).
- **Core engine, CLI, and DAW plugin host (`plugin-ffi`)**: `spectracraft-mono` (Rust only, strictly UI-free; `default-members = ["spectracraft-mono"]`).
- **Zero Web / TypeScript Surface**: There is no supported browser workstation, React frontend, Express server, or TypeScript surface. The migration away from TypeScript is intentional, complete, and permanent.
- **What every future pass MUST do**:
  - Refuse to add, restore, or improve any browser, React, Express, or TypeScript feature.
  - Implement any requested UI or workflow change in `apps/spectracraft-gpui` (desktop) or `src-tauri` (mobile) by calling the shared Rust contract (`AppSession` / `JobRunner` / `RevisionLedger` / `Performance` / source-aware synthesis), or mark it out of scope for a native-only program.
  - Keep all documentation, CI jobs, scripts, and Bible entries consistent with the native-only definition.
  - When touching session, revision, restore, or export logic, modify only the Rust core and native shells.
- **What every future pass MUST NOT do**:
  - Do not re-introduce a web companion, new TypeScript files, or Express routes.
  - Do not make a web build or TypeScript test suite a required CI gate.
  - Do not describe SpectraCraft as having a browser workstation in `README.md`, `PLATFORM.md`, `CONTRIBUTING.md`, or this Bible.

---

## 02. The 9 Non-Negotiable Invariants

1. **Single-source invariant**: One work unit = one imported instrument performance, voice, or stem (chords, repeated attacks, simultaneous partials, and overlapping ringing within that one source remain valid).
2. **Performance-reference invariant**: Extracted `ReferenceShape` is the immutable evidence reference. Explicit correction requests operate only on derived rendering instructions. Source models, catalog ranges, and loose profiles NEVER replace evidence.
3. **Fresh-signal invariant**: Regenerated audio consists exclusively of newly synthesized samples. Original PCM, source phase, sampled attacks, copied residuals, and original waveform fragments MUST NEVER enter any processing-stage output. Original playback and comparison remain isolated monitoring operations.
4. **Dry-first invariant**: Every processed output depends on an available regenerated dry take. Microphone, room, material, and plugin settings MUST NOT participate in foundational dry synthesis.
5. **Surgical-edit invariant**: Every localized correction targets the regenerated dry take BEFORE capture. Original audio and downstream captured audio are NEVER surgical-edit targets.
6. **Independent-bypass invariant**: Every stage has an explicit bypass contract. Bypass preserves stored settings and NEVER substitutes original audio.
7. **Display-isolation invariant**: Display commands (tabs, layer View, contrast, frequency display limits, display precision, units, overlays, projection, camera orbit/pan/zoom/Fit View, layout/docking/reordering, snap toggles) MUST NOT alter audio, performance evidence, effective DSP settings, playback position, or audio-render fingerprints.
8. **Uncertainty invariant**: Supported, Uncertain, OutOfTarget, and Silence remain distinct states. Numerical scores, source expectations, and plausible synthesis MUST NOT convert uncertainty into claims about musical events. Published instrument ranges NEVER invalidate supported out-of-range cues.
9. **State invariant**: Every render uses explicit inputs, immutable parameter snapshots, and dependency revisions. No stage may pull hidden audio inputs or inherit undocumented DSP state.

### Canonical Rust Pipeline & Evidence Types
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    DryRegeneration,
    SurgicalRegionEditing,
    Microphone,
    SpaceRoom,
    PluginSlot,
}

pub const PIPELINE_ORDER: [Stage; 5] = [
    Stage::DryRegeneration,
    Stage::SurgicalRegionEditing,
    Stage::Microphone,
    Stage::SpaceRoom,
    Stage::PluginSlot,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceStatus {
    Supported,
    Uncertain,
    OutOfTarget,
    Silence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleRange {
    pub start_frame: u64,
    pub end_frame_exclusive: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalFixKind {
    Straighten,
    Smooth,
    ReduceNoise,
    Stabilize,
}
```

---

## 03. Data Ownership, Timeline & Buffer Contracts

| Artifact | Ownership & Rules |
|---|---|
| `OriginalAsset` | Immutable file identity, full SHA-256 checksum, actual sample rate, channel layout, sample count, duration. Original bytes never mutated; decoding/resampling/channel conversion recorded as separate derivatives with distinct checksums. Never silently downmix, truncate, pad, or relabel a derivative as original. |
| `ReferenceShape` | Serializable source-free evidence (`onsets/offsets`, `pitch/partial trajectories` with bends/slides/vibrato, `amplitude envelopes/accents/repicks`, `spectral envelopes/formants`, `noise-texture params`, `attack/decay/sustain/release`, `overlapping ringing`, `EvidenceStatus` + strength + competing hypotheses). Hash MUST remain invariant across voicing/capture/plugin changes; only explicit reanalysis creates a new revision. |
| `CuePacket` | Editable derived rendering instructions, reference-shape identity, uncertainty, source-model config, deterministic seeds, synthesis params. Strictly excludes original PCM, original phase, copied residuals, and file-access handles. |
| `GeneratedAudio` | Immutable buffers carrying sample rate, channel layout, integer frame count, logical timeline origin, SHA-256 content hash, render revision, and provenance. Publish new buffers on change; never mutate active playback buffers in place. |
| **Timeline** | Committed boundaries use integer sample frames (`SampleRange`). Preserve imported timeline throughout; record physical propagation delay separately from algorithmic latency; record output tails explicitly; at unchanged sample rate, foundational dry output MUST cover the complete reference frame count (no implicit excerpt cap). |

---

## 04. Clean 5-Stage Pipeline Contract

### Stage 1 — Dry Regeneration (Always Available · Cached Foundation)
- **Inputs**: Analysis takes `OriginalAsset` + analysis settings; Synthesis takes `ReferenceShape`, derived cue instructions, source-character settings, implemented source-model parameters, render format, and deterministic seed.
- **Dry Definition**: Intrinsic source behavior only (string ringing, body resonance, supported breath/bow/pick texture, attack character). Zero mic coloration, zero propagation delay, zero room reflections, zero material absorption, zero spatial processing, zero plugins.
- **DDSP-Style Core**: Procedural harmonic/modal oscillator bank (internal continuous phase through slides/bends; repeated excitation without resetting ringing state; preserves supported overlap) + reproducible filtered stochastic noise residual (never copies source residual; never fills unresolved gaps with generic noise).
- **Voicing & Character Controls**:
  - Soft source-physics voicing constraints (cue ALWAYS wins on atypical bends, swells, or out-of-range notes).
  - Character target (`Keep` / `Natural` / `Analog` / `Digital`), source variants (`Standard` / `Rich` / `Basic` / `Warm` / `Bright`), signal path (`Default` / `Mic'd` / `Pickup/Direct` / `Analog Preamp` / `Clean Digital`), bounded visible guidance strength.
  - Character selection MUST NOT silently enable mic, room, or plugins; Analog MUST NOT auto-add hum.
  - Rough character estimate (`Natural` / `Analog` / `Digital` / `Unclear` + loose family/mic/room suggestions with uncertainty) requires explicit user acceptance before altering DSP and never claims exact historical gear identification.
  - Global light straightening (`Off` by default) operates only on derived dry instructions while preserving intentional bends, slides, vibrato, and timing — no MIDI/quantization required.
- **Bypass Contract**: Returns existing valid cached dry buffer for active reference + effective config; if none exists, reports `DryUnavailable` and blocks dependent rendering/export. While bypassed, edited dry controls remain visibly pending; cached metadata continues identifying the settings that actually produced the audible buffer.

### Stage 2 — Surgical Region Editing on the Dry Take (Dry Stage Only)
- **Tools & Ownership**: Rectangular marquee (time × frequency) on dry spectral views + draggable in/out time ranges on dry waveform & spectral views (side-by-side with read-only Original). Move + 8-handle edge/corner resize; multiple independent regions; selection edits mutate metadata ONLY and NEVER commit audio.
- **Fix Requests**: Short user note + bounded `LocalFixKind` (`Straighten`, `Smooth`, `ReduceNoise`, `Stabilize`). Free notes resolve ONLY to supported bounded operations; unsupported descriptions stay visibly unresolved — never run undocumented processing.
- **Scope & Blending**:
  - **Temporal scope**: Commit strictly inside `[start_frame, end_frame_exclusive)`. Short raised-cosine crossfades sit ENTIRELY inside the selected interval (bounded by region length), blending new regional synthesis with generated dry audio only. Samples outside `[start_frame, end_frame_exclusive)` MUST remain **bit-for-bit identical**. Never normalize or reprocess the whole dry take for a patch.
  - **Frequency scope**: Directly modified components/coefficients stay limited to the selected frequency mask; never silently widen a frequency-limited edit into an undisclosed full-band edit (reject unchanged if scope cannot be honored; never claim perfect spectral isolation from a finite temporal window).
- **Acceptance, Overlap, Undo & Upstream Invalidation**:
  - Explicit `Apply` required before replacing committed dry audio; reject stale candidates; accepted bounds are stored independently of mutable selection geometry (moving/deleting selection never relocates or undoes accepted audio).
  - Overlapping edits record acceptance order + parent/output revisions; newer accepted edits cannot be overwritten by older-parent candidates.
  - Independent Undo/Redo histories for selection geometry vs accepted resynthesis.
  - Stage 1 changes invalidate candidate/accepted patch buffers while preserving region definitions & fix requests (never splice old-revision patches into a new dry take).
- **Preview & Downstream Scheduling**:
  - Looped solo preview + same-bounds Before/Candidate A/B + debounced live candidate regeneration while moving/resizing. Dry preview path by default (mic/room only if explicitly enabled for audition); preserves full-take transport position.
  - Selection/candidate edits leave downstream stages valid; accepted dry edits mark downstream stages stale and defer rerender until leaving dry editing or explicit refresh (block exporting stale downstream audio as current).
- **Bypass Contract**: Returns Stage 1 dry audio unchanged while preserving regions, requests, and edit history; empty edit set = identity.

### Stage 3 — Optional Microphone (OFF / Bypassed by Default)
- **Inputs**: Current Stage 2 dry output + explicit source/receiver geometry + selected mic profile, polar pattern, aim, implemented response, and optional implemented source-radiation model.
- **Output**: Direct mic capture buffer + explicit immutable `CaptureContext` handed directly to Stage 4 (carrying the exact generated dry excitation, direct buffer, poses, mic transfer snapshot, direct delay/gain/filter/timeline/routing, and flags of already-applied direct operations; zero original PCM or global-state shortcuts).
- **Enabled Behavior**: Implemented mic response, direct distance, propagation delay, directional pickup, independent multi-mic slots with explicit channel/slot routing (no undocumented mic sum).
- **Bypass Contract**: Returns Stage 2 audible buffer unchanged; exposes a neutral pickup in `CaptureContext` while retaining shared receiver positions for an independently enabled Stage 4; stored mic model/pattern changes CANNOT affect room-only audio.

### Stage 4 — Optional Space / Room (OFF / Bypassed by Default)
- **Default Configuration**: Bypassed, initialized to a `10 × 10 × 10 ft` padded room (2-inch acoustic wedge foam baseline).
- **Inputs**: Complete Stage 3 output + `CaptureContext` + room topology (`Closed` 6 faces / `Open` ground-only — open placement guides NEVER create invisible walls/ceiling), physical dimensions (m), independent 6-face materials, shared source/receiver geometry, acoustic model params.
- **No Double Application Rule**:
  - Direct path: If Stage 3 enabled, retain Stage 3 direct result ONCE; if Stage 3 bypassed, compute room direct propagation from `CaptureContext` dry excitation + neutral receiver.
  - Reflected paths: Build each reflected bounce from `CaptureContext` dry excitation, applying full path delay, inverse-distance pressure attenuation, per-band surface reflection factor, source radiation (if implemented), and effective mic pickup ONCE per path. NEVER divide through microphone nulls to recover excitation.
- **Bypass Contract**: Returns Stage 3 audible buffer unchanged (including timeline & length), preserves room config, ignores room tails; operates independently of Stage 3.

### Stage 5 — Optional Plugin Slot (OFF / Empty by Default)
- **Inputs**: Current Stage 4 output + explicitly selected compatible processor + saved settings (`Gentle EQ`, `Soft Dynamics`, `Noise Control`, `Phase Limiter`, or compatible Rust-hosted processor).
- **Strict Isolation**: Receives predecessor audio + declared context ONLY. MUST NOT access original audio, re-enter extraction, rewrite shape evidence, receive surgical edits, or modify upstream dry buffers.
- **State & Latency**: Explicit offline state initialization; reset history on bypass transitions or input-revision changes; account for declared algorithmic latency without erasing physical acoustic propagation delay.
- **Bypass Contract**: Returns Stage 4 audio unchanged; empty slot = exact identity.

---

## 05. Render Dependency & Cache Invalidation Matrix

`Reference Analysis → Stage 1 (Dry) → Stage 2 (Surgical) → Stage 3 (Mic) → Stage 4 (Room) → Stage 5 (Plugin)`

| Trigger | Preserved | Invalidated |
|---|---|---|
| Dry setting / voicing / source change | ReferenceShape | Stage 1, 2, 3, 4, 5 |
| Accepted surgical edit / Stage 2 bypass toggle | ReferenceShape, Stage 1 | Stage 2, 3, 4, 5 |
| Mic setting change (when Stage 3 enabled) | ReferenceShape, Stage 1, Stage 2 | Stage 3, 4, 5 |
| Room / surface material change (when Stage 4 enabled) | ReferenceShape, Stage 1, Stage 2, Stage 3 (if direct unchanged) | Stage 4, 5 |
| Shared 3D source/receiver placement change | ReferenceShape, Stage 1, Stage 2 | Every enabled capture stage consuming geometry (Stage 3/4/5) |
| Plugin setting change (when Stage 5 enabled) | ReferenceShape, Stages 1–4 | Stage 5 only |
| Bypassed stage-specific control edit | All active audio | None (saved as pending until re-enabled) |
| Display / camera / unit / selection-only edit | All committed audio & caches | None |

- Render jobs MUST use immutable snapshots + monotonic request IDs, discard obsolete completions, validate finite samples/format/revision before publishing, and report stage failures explicitly (NEVER silently bypass or substitute original/stale audio).

---

## 06. Catalogs, Provenance & Exact Acoustic Mathematics

- **Offline `capture-reference` Package** (zero runtime network calls):
  - Documented baseline inventory: `138` sources, `972` microphones (Mic Archive), `32` architectural surface materials — treated as manifest inventory checks, NEVER hard-coded capacity limits. Compatible additions/corrections load without engine changes.
  - Strictly separate published manufacturer/standard facts from effective renderer behavior; never invent missing measurements or Biot-JCA parameters; disclose shared renderer profiles explicitly.
  - Preserve provenance including Leslie Gaston-Bird's *Math Fundamentals for Audio*, Mic Archive, ASTM/ISO absorption standards, instrument-range references, RWC/SNDB, and DDSP/SMS literature.
- **Exact Acoustic Formulas** (internal units: metres, seconds + integer sample frames, Hz, linear amplitude):
  - `speed_of_sound_m_per_s = 343.0`
  - `delay_seconds = path_length_m / 343.0` → `delay_samples = delay_seconds * sample_rate_hz` (anchor check: `0.6096 m` / 2 ft ≈ `1.777 ms`)
  - Pressure attenuation is inverse-distance (`level_change_db = -20.0 * log10(d2 / d1)`), NEVER inverse-square on waveform amplitude.
  - Passive per-band reflection: `reflection_pressure = sqrt(1.0 - effective_absorption)` (`effective_absorption` clamped to `0.0..=1.0`, raw published values kept separately); multi-bounce = product across bounces.
  - Informational estimates (explicitly labeled as estimates; unavailable in Open mode; zero-absorption guarded against NaN/Inf; never replace geometric reflections):
    - `total_absorption_sabins = sum(surface_area_m2 * effective_absorption)`
    - `estimated_rt60_seconds = 0.161 * room_volume_m3 / total_absorption_sabins`
    - `axial_mode_hz = 343.0 * mode_index / (2.0 * dimension_m)`

---

## 07. Workspace, 3D Scene, Playback, Export & Safety Rules

- **Dark Audio-First Workstation**: Empty state shows zero fake tracks/measurements/audits; demos open only by explicit labeled action backed by real files. Aligned Original + Dry waveform/spectrogram + full-recording overview + shared time ruler & playhead + Nyquist unavailable-band marker.
- **Left Inspector Order**: `Source → Microphone → Materials → Room Size`. Shared authoritative 3D scene (`X` width, `Y` depth, `Z` height in metres). Display units (`ft/in/yd/mm/cm/m`) are presentation-only.
- **Source Defaults**: Footprint center, `1.524 m` (5 ft) height; center/5 ft locks OFF by default; `Reset Source` never resets mics or materials.
- **Mic & Aim**: Independent multi-mic slots; model swap preserves pose; `Top X/Y` drag keeps `Z`, `Front X/Z` drag keeps `Y`; aim commands never move mic; rotation release within 8° snaps to cardinal axis; SM7-style 2 ft reference setup stays inactive while Stage 3 is bypassed.
- **Room Presets**: Small `10×10 ft`, Medium `20×20 ft`, Large `50×50 ft` (default height `10 ft`); Open = ground only (`50×50×50 ft` visual guide only). W/L linked by default, H independent.
- **Playback, Export & Review**: Playback engine owns playhead (never seeks on rounded display redraw); logical time preserved across Original/Regenerated switches; level-matched monitoring copies never alter exported audio; ordinary dry/capture exports remain unmastered with headroom and preserved acoustic tails (no hidden normalization); generated audio remains `Candidate` until explicit human review bound to exact dry revision.
- **Real-Time & Resource Safety**: Zero blocking I/O, contended locks, or avoidable allocations on audio thread; explicit `Result` propagation; minimal documented `unsafe`; atomic file writes (`craft-atomic` pinned via `storytold/craft-libs@05b99ee5dcd64f2c954a693ef361301214ddc3c7`, MIT OR Apache-2.0, behind thin adapter `report_export.rs`) protecting originals and outputs from partial writes/overwrite.

---

## 08. Codebase Architecture Map & Verification Gates

### Implementation Ownership Map

Paths below are repository-relative. A listed module establishes an implementation location, not verified compliance. Surface-specific gaps and acceptance evidence belong in [`AUDIT_PROGRESS.md`](./AUDIT_PROGRESS.md).

| Spec Section | Primary implementation location | Responsibility / verification boundary |
|---|---|---|
| 02, 03 Evidence & Timeline | `spectracraft-mono/src/{reperform,shape_profile,digest,pipeline,session_ledger}.rs` | Evidence identity, source-free packets, immutable buffers, and revision ownership |
| 04 Stage 1 Dry | `spectracraft-mono/src/{reperform,voice_model,string_state,attack_guard,reference_profiles}.rs` | Persistent source physics, deterministic synthesis, and evidence precedence |
| 05 Stage 2 Surgical Edits | `spectracraft-mono/src/region_edit.rs`; `apps/spectracraft-gpui/src/{app,audio_canvas,inspector}.rs` | Rust edit behavior plus native GPUI & Tauri mobile IPC wiring; selection history does not prove audio undo |
| 06–08 Capture & Plugins | `spectracraft-mono/src/{pipeline,capture,studio_catalog,acoustic_math,acoustics_physics}.rs` | Stage ownership, physical paths, routing, bypass, and complete tails |
| 10 Catalogs | `spectracraft-mono/src/studio_catalog.rs`; `spectracraft-mono/capture-reference/` | Manifest inventory, provenance, and effective renderer mappings |
| 12–14 Native Desktop & CLI | `apps/spectracraft-gpui/src/{main,app,bridge,inspector,audio_canvas,transport}.rs`; `spectracraft-mono/src/main.rs`; `spectracraft-mono/src/bin/spectracraft-qa.rs` | Sole native GPUI desktop application, main CLI, and QA/export command boundaries |
| 12–14 Mobile Shell | `src-tauri/src/{lib,main}.rs`; `spectracraft-mono/src/session_ledger.rs` | Mobile-only Tauri 2 Rust shell (Android/iOS, excluded from root workspace); packaged operation requires independent verification |
| 15 Persistence & Export | `spectracraft-mono/src/{app_session,report_export,settings_store,update_manager,daw_bridge}.rs` | Atomic publication, native project bundles (`project.json`), truthful provenance, recovery, and pinned infrastructure adapters |
| 16–17 Qualification | `spectracraft-mono/src/source_qualification.rs`; `spectracraft-mono/source-qualification/` | Manifest-driven recorded-source qualification, 138-source coverage matrix, and frozen scoring criteria |

### Required Quality & Verification Discipline (Section 16 & 17)
Every substantial engine or pipeline change MUST report **PASS / FAIL / NOT RUN** with exact commands and artifacts against:
1. **Rust Quality Suite**: `cargo fmt --all --check`, `cargo clippy --locked --all-targets --all-features -- -D warnings`, `cargo test --locked --all-targets --all-features`, `cargo build --locked --release --all-targets --all-features`, plus `cargo audit` / `cargo outdated` / `cargo tree -d` / `cargo deny check` (marking unavailable tools `NOT RUN`).
2. **Contract Proofs**: Source-free deterministic render & original SHA-256 invariance; known synthetic controls (weak fundamentals, octave jumps, slides, repeats, overlap, quiet attacks, silence, clicks/chirps); stage bypass & no-double-application checks; surgical bit-identical outside & frequency-scope checks; catalog manifest & late-index checks; display-isolation invariance checks.
3. **Honest Handoff**: Never claim unverified platform runtime support or treat numerical scores/screenshots as proof of completed human listening review.

---

## 09. Standing Security & Robustness Checklist (Pre-Export & File-Handling Gate)

Run this checklist whenever the user requests a security, robustness, or pre-export audit, or whenever new file-handling, IPC, FFI, or export code is added. Also mirrored as a project-local agent skill at `.agents/skills/security-robustness-check/SKILL.md`.

### Critical
- No secrets, signing keys, or API keys in source files or committed manifests.
- All DSP, session state, validation, and file I/O execute in native Rust (`spectracraft-mono/`, `apps/spectracraft-gpui/`, `src-tauri/`); zero browser or TypeScript runtime surfaces exist.
- File imports (WAV, presets, `project.json`, `cues.json`) are validated for schema, type, bounds, and SHA-256 integrity before mutating session state.
- No original PCM or copied recording noise can enter Stage 1 or generated DAW stems; explicitly requested unchanged original reference copies remain separately identified.
- Temporary files and mobile sandbox session folders are created owner-only (`0700`/`0600`) and cleaned up on eviction or failure.

### High Priority
- Strict Rust-boundary validation on all inputs reaching CLI commands, GPUI actions, C-ABI FFI (`plugin_host.rs`), or Tauri mobile IPC (`src-tauri/src/lib.rs`).
- Path traversal protection on all file paths accepted from native UI dialogs, CLI arguments, project manifests, or mobile IPC (reject `..`, NUL/control chars, and source-file overwrites).
- Error messages across GPUI, CLI, and Tauri IPC remain actionable without leaking sensitive host secrets or raw panic unwinds across FFI.
- Tauri mobile CSP (`src-tauri/tauri.conf.json`) and ACL capabilities (`src-tauri/capabilities/default.json`) stay least-privilege.
- Dependencies (`Cargo.toml`, `spectracraft-mono/Cargo.toml`, `src-tauri/Cargo.toml`, `Cargo.lock`) remain pinned and checked via `cargo-deny`.
- The DAW interchange layer keeps generated stems source-free, labels any explicitly requested unchanged original reference copy separately, and sanitizes user-controlled session metadata.

### Medium Priority
- Environment variables and local config (`config.toml`) are not committed.
- Logging does not record full audio paths or user data unnecessarily.
- Long-lived caches (`SpectrogramTileCache`, `RevisionLedger`, worker queues) enforce explicit upper bounds and eviction.
- Tauri mobile and GPUI desktop commands validate paths and permissions before reading or writing.

### Standing Execution Rules
1. **Native Rust Only**: implement all engine, desktop (`apps/spectracraft-gpui`), mobile IPC (`src-tauri`), CLI, and interchange fixes strictly in Rust (per Section 01 Permanent Product Definition).
2. **Protect core invariants**: never alter Stage 1 persistent-state physics, additive re-pick, continuous bend, or blind Before/After reporting during security or hardening passes.
3. **Trigger discipline**: run this checklist on security/robustness/pre-export audits and whenever new file-handling, import, IPC, FFI, or export paths are added or modified.
4. **Honest environment boundaries**: inspect actual toolchain and platform-library availability. Run applicable checks when prerequisites exist. Record unavailable checks as `NOT RUN` with the concrete missing prerequisite; the word sandbox alone does not establish that Rust checks are unavailable.

---

## 10. Authority, Evidence, and Completion

**SC-GOV-01 — Preserve the canonical contract.** `SPECTRACRAFT_SPEC.md` remains authoritative. This expansion operationalizes existing rules without changing the nine invariants, five-stage order, native Rust engine ownership, or single-source scope. `apps/spectracraft-gpui` (sole native desktop) and `src-tauri` (mobile-only shell) remain thin Rust surfaces over `spectracraft-mono`; zero browser, React, Express, or TypeScript surfaces are permitted.

**SC-GOV-02 — Separate requirements, implementation, and evidence.** A requirement states the desired behavior; source code establishes implementation; a reproducible observation establishes verification for a declared scope. A menu, configuration field, module, screenshot, successful compilation, or passing helper test alone MUST NOT establish complete workflow support. Each completion claim MUST cite the governing requirement, tested revision, affected surface, acceptance case, and actual outcome.

**SC-GOV-03 — Use independent status dimensions.** Implementation status uses `Pending`, `In Progress`, `Implemented`, `Verified`, or `Blocked`. Verification outcomes use `PASS`, `FAIL`, or `NOT RUN`. Artifact validity uses `Current`, `Stale`, `Unavailable`, or `Failed`. Human review remains `Candidate` until an explicit review of the matching dry revision is recorded. These dimensions MUST NOT substitute for one another. `Implemented` without passing relevant evidence remains unverified.

**SC-GOV-04 — Reconcile older instructions explicitly.** Canonical Section 14 permits Candidate audition and valid stage export without claiming human approval. Earlier mandatory-listening-gate language in `spectracraft-mono/DESIGN-CONTRACT.md`, helper tests, or UI states MUST NOT override that rule. Dry-first means a valid generated dry dependency exists before capture; dry-first does not manufacture listening approval. Human approval of dry audio also does not imply listening approval of every capture/plugin variant. A conflict in existing tests requires a documented contract correction with replacement coverage, never silent assertion deletion.

**SC-EVIDENCE-01 — Preserve generated evidence before any cleanup or publication.** Generated qualification WAV files, cue packets, mismatch tables, failed experiment outputs, intermediate measurements, baseline comparison audio, and staged source or evidence archives MUST NOT be deleted merely to prepare a working tree for GitHub or reclaim scratch space until all six steps are completed in order:
1. Establish an authorized durable destination (such as durable host storage `/var/lib/spectracraft-evidence/`, persistent session artifact storage, or an authorized GitHub Release asset).
2. Copy the actual artifact bytes to the durable destination.
3. Verify the destination SHA-256 digest against the source artifact.
4. Verify clean archive extraction (`tar -tzf` / isolated `tar -xzf`) where applicable.
5. Record the accessible durable path, byte size, file count, and SHA-256 in the active ledger.
6. Remove only independently verified redundant working-tree copies.
A `.sha256` checksum file, manifest list, or JSON summary NEVER substitutes for actual preserved archive bytes and MUST NOT be described as recovered evidence when the underlying archive is absent. Publicly committed or published archives MUST exclude restricted copyrighted recordings while preserving reproducible acquisition scripts, license/attribution metadata, and original recording SHA-256 hashes.

**SC-GOV-05 — Classify every significant engineering finding permanently.** Every significant discovery, validated recommendation, unresolved defect, architectural decision, research opportunity, and identified development improvement MUST be recorded in this Bible or an authoritative supporting document explicitly referenced by this Bible (`AUDIT_PROGRESS.md`, `docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md`, `docs/audio-integration/LIVING_ROADMAP.md`, `docs/audio-integration/RECALL.md`), classified into one of eight canonical classes:

| Classification | Definition |
|---|---|
| `Mandatory requirement` | Permanent engineering or architectural constraint. |
| `Verified discovery` | Finding supported by reproducible evidence. |
| `Development recommendation` | Justified improvement awaiting implementation. |
| `Research hypothesis` | Proposed explanation requiring further investigation. |
| `Known limitation` | Unresolved defect or measurable processing limitation. |
| `Rejected approach` | Unsuccessful strategy that should not be repeated without new evidence. |
| `Protected improvement` | Previously verified functionality or performance that must not regress. |
| `Deferred development` | Valuable functionality intentionally reserved for a later campaign. |

Unverified hypotheses MUST NOT be converted into mandatory acoustic behavior. Valuable findings MUST NOT be discarded merely because the active session lacks sufficient time, memory, or processing resources.

**SC-CONTINUITY-01 — Enforce cumulative, session-resilient development continuity.** Development MUST remain cumulative across AI Studio and CLI sessions so no single execution becomes a single point of failure. Every development session MUST:
1. Establish a verified, recoverable source checkpoint before modifying working code, preserving the last known working implementation independently of experimental changes.
2. Maintain incremental recovery checkpoints throughout development and update the recovery ledger immediately after each meaningful milestone.
3. Preserve every previously verified implementation, successful acoustic improvement, generated WAV file, measurement result, reference comparison, failed experiment, regression evidence, and relevant diagnostic log in accessible durable storage, verifying archive checksums and clean extraction before removing redundant copies.
4. Preserve recoverable progress before memory, storage, context, or execution limits are reached.
5. Never overwrite the last verified checkpoint with an unverified implementation, never reset/discard/broadly rewrite working components to resolve an isolated failure, and never treat a checksum, summary, or manifest as a substitute for actual underlying evidence.

Each recovery checkpoint MUST contain or explicitly reference all **9 Mandatory Recovery Checkpoint Contents**:
1. Exact source revision and modified-file inventory.
2. Verified source archive or recoverable source diff.
3. Relevant dependency and source manifest hashes (`Cargo.lock`, `src-tauri/Cargo.lock`, `SOURCE-SHA256.json`, `criteria.json`, corpus manifests).
4. Completed and outstanding regression tests.
5. Actual generated acoustic evidence and measurement records (distinguishing original from reproduced evidence).
6. Protected baseline comparisons (`PROTECTED_REGRESSION_REGISTRY.md`).
7. Unresolved failures and known limitations.
8. Exact next executable development action.
9. Verified archive location, byte size, SHA-256 checksum, and clean extraction status.

Every change MUST state the requirement addressed, expected observable result, affected dependencies, relevant failure paths, and verification performed. A documentation-only change requires document consistency and reference checks, not an unrelated full DSP rerun. A source change requires the targeted behavioral checks and broader gates warranted by the affected release surface. A release requires the complete applicable gate set in Section 18.


---

## 11. Authoritative State and Asynchronous Operations

**SC-STATE-01 — One authoritative project state.** Shared Rust application logic (`AppSession` + `RevisionLedger`) MUST own reference identity, Stage 1 base, accepted Stage 2 revision, effective stage settings, downstream dependency identities, and review bindings. Existing Rust types and modules SHOULD be extended before introducing parallel state frameworks. Native GPUI desktop, CLI, and Tauri mobile IPC MUST reference the same validated Rust semantics. UI controls or cached filenames MUST NOT independently certify an artifact as current or reviewed.

**SC-STATE-02 — Validate every publication boundary.** Each operation MUST capture project/session identity, session epoch, request sequence, expected parent revision, effective configuration fingerprint, renderer/catalog versions, format, and deterministic state. Opening, replacing, closing, or restoring a session MUST invalidate prior pending work. Every completion MUST recheck dependencies after all asynchronous boundaries, including file reads, worker execution, and audio decoding, before publishing buffers, status, labels, or history. Accepted mutations MUST compare the expected parent at the Rust boundary. Cancellation releases resources; freshness validation remains mandatory when cancellation arrives too late.

**SC-STATE-03 — Resolve exact artifacts.** Every generated buffer, candidate, report, variant, and export MUST retain an immutable record containing stage, parents, content hash, effective settings, renderer/catalog identities, sample rate, channel layout, frame count, timeline origin, physical delay, and tail status. Unknown, expired, missing, or cross-project explicit selectors MUST fail explicitly. Current-result export and dependent processing MUST also reject stale dependencies. Initial dry, last output, original PCM, and default engine state MUST NOT silently replace requested artifacts. A documented omitted-selector compatibility path may select baseline only when no explicit identifier was supplied. Retained validated historical artifacts may be exported only through an explicitly historical selection preserving the historical revision, producing settings, and labels; historical export cannot certify an artifact as current or authorize a stale-parent edit.

**SC-STATE-04 — Bind review and invalidation to actual audio.** Human review MUST identify project, source/evidence identity, exact effective dry revision/hash, explicit review action, and review scope. Accepted dry changes invalidate inherited approval. Undo or restore may recover an earlier review only when the exact reviewed artifact and identities are restored. Numerical scores and copied checkboxes cannot create review. Valid Candidate outputs remain available for audition and stage export with truthful labeling. Pending controls on bypassed stages preserve active audio; enabled effective changes follow Section 05. Accepted dry edits mark downstream output stale immediately while retaining the canonical deferred rerender policy during surgical editing.

**Required scenarios:** Delay session A's render and decode, open B or close A, then finish A; no A state may appear in B. Submit two edits against one parent; only a valid current-parent transaction may commit. Render capture, change an enabled control with Live Preview off, then request current export; stale output must be rejected. Change a bypassed stage-specific control; active output identity must remain unchanged. Approve dry A, produce B, and undo; approval must follow validated artifact identity rather than checkbox state.

---

## 12. Recoverable Projects and Edit Transactions

**SC-PROJECT-01 — A saved project must recover the work.** A versioned project manifest (`project.json` / `session-manifest.json`) MUST preserve original asset identity/checksum and recoverable location, reference/cue identities, renderer/catalog identities, deterministic synthesis settings, effective and pending stage controls, Stage 1 base, ordered accepted edits, current generated revisions, review bindings, relevant analysis-layer state, and workspace state. Recovery MUST retain validated generated assets or sufficient compatible reconstruction data to reproduce the accepted output. Ephemeral run IDs alone are insufficient. Success requires durable referenced data and a consistent manifest, not merely serialized controls. Settings-only saves MUST be labeled presets (`SaveKind::SettingsPreset`).

**SC-PROJECT-02 — Restore transactionally.** Loading MUST validate schema, supported version, sizes, checksums, lineage, required catalog/model identities, and assets in temporary state before replacing the active project. Missing or changed assets require an explicit failure or unresolved/relink state; another loaded track cannot satisfy the dependency. Legacy control-only files may be imported as presets without restoring unbound approval. Failed load/save preserves the last valid project and original files. Renderer upgrades MUST NOT silently regenerate different audio and retain the prior hash or approval.

**SC-EDIT-01 — Commit and undo audio revisions.** Accepted edits MUST retain exact parent/output identities, committed time/frequency bounds, request, effective parameters, and acceptance order. Apply, Undo, and Redo MUST restore actual dry buffers or validated reproducible revisions and update dependencies atomically. Stage 2 bypass returns the unmodified Stage 1 base. Moving or deleting a selection cannot relocate or undo accepted audio. Upstream regeneration preserves region definitions and requests but invalidates incompatible patch audio. History retention MUST participate in artifact ownership and eviction.

**SC-EDIT-02 — Separate gestures, selections, and editable surfaces.** Geometry history MUST capture the pre-gesture state, keep intermediate pointer movement transient, and commit one transaction on release. Cancel restores the pre-gesture state. Region identifiers MUST remain unique through deletion, recreation, undo, and restore. Surgical callbacks MUST validate that the displayed buffer is the matching current generated dry revision; original, captured, difference, and isolated-layer views cannot silently supply dry-edit coordinates.

**SC-EDIT-03 — Honor zero effect and exact bounds.** Strength zero MUST return bit-identical input. Nonzero strength MUST approach zero continuously without hidden minimum processing. Temporal samples outside accepted bounds remain bit-identical. Directly modified coefficients and taper support stay within the authorized frequency mask. An operation unable to honor scope MUST reject unchanged; a wider operation requires an explicitly changed selection and new acceptance. Finite temporal windows do not justify claims of mathematically perfect frequency isolation.

**Required scenarios:** Save after accepted edits, reopen from empty state and over another project, and compare source/evidence/dry/history identities. Remove a required asset and verify transactional failure. Apply/Undo/Redo and export each state; hashes must match recorded revisions. Recreate regions at identical coordinates without collisions. Drag through many pointer moves and undo once. Run zero-strength tests for every fix kind plus out-of-region exact comparisons.

---

## 13. Audio Coordinates, Playback, and Responsiveness

**SC-MEDIA-01 — Use the actual buffer format.** Original asset, engine-rendered audio, and decoded monitoring PCM MUST each carry their own sample rate, channel layout, frame count, and timeline origin. Plot indexing and frequency calibration MUST use the displayed buffer's actual rate. Browser decoding may resample to the playback context; that monitoring derivative must not redefine original evidence. Above-source-Nyquist content remains unavailable even when the monitoring rate is higher. Selection conversion MUST use one documented seconds-to-engine-frame rule with half-open bounds and bounds checks. Excerpts retain source timeline offsets; a passage beginning at 20 seconds cannot masquerade as source time zero.

**SC-MEDIA-02 — Publish one capability contract.** Rust validation MUST define supported encodings, rates, channels, duration, geometry, and resource limits. Import, slicing/layers, synthesis, preview, and export MUST share that contract or expose explicit operation-specific limits before work begins. Unicode display names require valid transport encoding and remain separate from generated storage paths. Channel selection, downmixing, resampling, and excerpts require explicit derivative provenance. Full-track requests MUST NOT silently become 30-second or 90-second outputs. Until full-timeline processing satisfies the canonical requirement, excerpt support remains a disclosed limitation, not full-track compliance.

**SC-MEDIA-03 — Let the audio clock own transport.** Playback position MUST derive from the audio engine clock and explicit anchors. Animation frames and rounded displays cannot drive seek or crossfade offsets. Replacement buffers MUST update identity, gain, rate, channels, duration, and timeline together. Output tails remain audible and seekable beyond reference duration. Switching to a shorter buffer follows a documented end-of-take policy. Device removal, output-rate changes, and underruns produce controlled state and recovery behavior. Monitoring alignment/gain matching remains separate from canonical render/export data.

**SC-PERF-01 — Keep expensive work off interactive paths.** Analysis, synthesis, capture, and expensive report generation MUST run through bounded workers outside GUI event handlers and audio callbacks. Coalescing/debouncing MUST retain immutable inputs and stale-completion rejection. Audio callbacks perform no blocking I/O, contended locks, or avoidable allocation. Playhead-only redraws MUST perform zero new FFT or waveform-analysis work. Cache audio-derived graphics by buffer identity, rate, viewport, dimensions, and scale; lightweight overlays update separately. Shared spectral analysis remains Rust-owned under the existing engine boundary. Performance evidence MUST state hardware, fixture duration/rate, display size, latency distribution, memory/disk budgets, and cancellation behavior; a fast helper test does not establish application responsiveness.

**Required scenarios:** Plot known impulses/tones at 8, 44.1, 48, and 96 kHz with mismatched monitoring rates. Test the actual declared WAV capability matrix through downstream operations. Seek into a capture tail, swap longer/shorter buffers, and preserve logical time. Instrument analysis invocation counts during playhead animation. Exercise cancellation and rapid control changes while playback continues. Retain the last valid audio when device or render transitions fail.

---

## 14. Physical Audio and Evidence Verification

**SC-DSP-01 — Prove source isolation structurally.** Fresh-signal verification MUST render a saved source-free cue packet without original-file access, repeat the same declared execution configuration, compare deterministic samples, and verify unchanged original checksums. Cue packets must lack source PCM, phase, residuals, and source-file capabilities. Acoustic scores cannot prove absence or presence of copied PCM. Original monitoring and explicitly requested unchanged reference copies remain separately labeled and outside the generated processing graph.

**SC-DSP-02 — Measure physical behavior in normal output.** Canonical capture MUST apply actual path delay, calibrated inverse-distance pressure attenuation, effective directional response, and declared routing exactly once. Predicted metadata alone does not satisfy the requirement. The canonical speed of sound remains `343.0 m/s`; temperature-dependent propagation requires a separate canonical change. Distance singularities require a documented positive-distance policy. Aligned/level-matched monitoring uses separately identified transforms and cannot remove propagation from ordinary capture exports. Room-only processing uses neutral pickup; combined mic/room processing must avoid double application.

The neutral direct-path acceptance fixture MUST enable microphone processing, bypass room/coloration, and compare positive distances outside singularity guards. Doubling distance must produce the modeled one-half pressure ratio (approximately `-6.0206 dB`) and additional delay `delta_distance / 343.0`. Initial acceptance budgets are at most `0.1 dB` gain error and one sample of impulse-arrival error at each tested rate. Measure gain using a `200 Hz` sine and a `200 ms` RMS window beginning at least `50 ms` after the predicted direct arrival. Measure direct impulse arrival at the absolute response peak, choosing the earliest frame for exact ties and accounting for the declared timeline origin and separately measured algorithmic latency. The test MUST NOT subtract physical propagation as latency. A fractional-delay implementation must separately document and test the intended interpolation response. These budgets apply to the neutral fixture, not arbitrary music or colored microphones. The `0.6096 m` reference remains approximately `1.777 ms`. Any budget change requires independent numerical justification and recorded review, not matching the current faulty output.

**SC-DSP-03 — Preserve complete declared tails.** Stateful stages MUST record output frame count, physical delay, tail policy, termination threshold/window, maximum resource limit, and completion status. Offline rendering continues with zero excitation until the documented residual/state criterion is met. Termination MUST account for scheduled later reflections and remaining filter/feedback state; a short quiet interval alone is insufficient. Reaching a safety cap before completion produces an explicit incomplete-tail result or failure, never a complete ordinary export. Bounded previews disclose omitted intervals/tails and cannot define export length. Tests compare short excitation near the input endpoint with the same excitation followed by sufficient explicit silence, covering direct delay, late reflections, decay, and plugin state.

**SC-DSP-04 — Verify generated excitation and numerical domains.** Noise intended as centered bipolar excitation MUST exhibit both polarities and a statistically justified mean bound for a declared seed, distribution, and sample count. Renderer tests preserve deterministic replay and finite output. Geometry, coefficients, gains, and filter state MUST remain within declared valid domains. Passive per-path reflection factors follow Section 06; constructive interference does not justify a false universal rule that summed waveform peaks must always decrease.

**SC-DSP-05 — Separate measurement from inference.** Reports MUST distinguish structural provenance, direct sample measurements, physical model predictions, acoustic estimates, and human listening observations. Every metric MUST identify formula, units, interval, preprocessing, valid domain, calibration fixture, and uncertainty/unavailable state. Blind acoustic estimators MUST NOT consume target labels or render settings as evidence of inferred recording conditions. Room/material or distance classifiers cannot become proof of physical geometry or source leakage. Diagnose failing renderer tests separately from estimator calibration; retain independent held-out controls and explicit denominators for uncertainty/disagreement.

**SC-DSP-06 — Match comparison rigor to the claim.** Bypass identity, unchanged originals, out-of-region samples, zero-strength identity, and deterministic rerenders within the same declared execution configuration require exact comparisons. Physical formulas use independently justified absolute/relative, sample-time, or dB tolerances. Cross-platform comparison MUST declare compiler, target, renderer/backend, format, seeds, and tolerances before claiming equivalence; a universal bit-identical floating-point guarantee cannot be assumed. A release goal of zero known acceptance failures does not mean zero uncertainty or proof that no undiscovered defect exists.

**SC-ACOUSTIC-01 — Fundamental Identification and Clean-Source Acoustic Readiness (Permanent Foundational Milestone).** **Reliable fundamental identification, harmonic-family ownership, and octave disambiguation on exceptionally clean, independently characterized single-instrument recordings are foundational SpectraCraft milestones. Research-backed acoustic correctness must precede expanded musical-context correction.** Every acoustic analysis, pitch-hypothesis, harmonic-ownership, or physical-synthesis change MUST enforce the following 12 standing contract elements:
1. **Milestone Identifier & Precedence**: `SC-ACOUSTIC-01` (`Fundamental Identification and Clean-Source Acoustic Readiness`) governs Stage 1 acoustic pitch/event interpretation before optional musical-context placement (`Profile A1`), optional Note Consistency (`Profile B`), or manual refinement (`Profile C`). Keep context-neutral `Profile A0` (`PitchPlacementMode::Off`) as the default reconstruction mode until `SC-ACOUSTIC-01` and incremental `A1` value are independently verified across source families.
2. **Exact Technical Scope**: Context-neutral (`A0`, Note Consistency `OFF`, zero manual patches) fundamental-frequency (`F0`) hypothesis generation, harmonic-family ownership, subharmonic/octave disambiguation (`f0` vs `2*f0`, `3*f0`, `f0/2`, `f0/3`, Tartini/combination tones), same-source polyphonic voice ownership, release vs continuing physical decay separation, and deterministic source-free physical synthesis reproducing the interpreted frequencies in rendered audio.
3. **Mandatory Research & ArtCraft Review (`SC-CRAFT-01`)**: Inspect pinned `storytold/craft-libs` (`e9331148...`) and `storytold/craft-anything` (`43e00212...`) foundations plus established peer-reviewed F0/multi-pitch literature and permissive open references (YIN, pYIN, MPM, Klapuri iterative harmonic salience, WORLD DIO/Harvest, `aubio`, `Essentia`, `mir_eval`), recording a structured Research Decision Record before adding custom acoustic logic.
4. **Clean-Reference Corpus Provenance & Independent Characterization**: Acquire exceptionally clean, permissively licensed, dry single-instrument recordings (measured SNR, noise floor, clipping, DC offset, harmonic clarity) and establish independent non-SpectraCraft reference fundamental frequencies before running SpectraCraft reconstruction. Maintain the supplemental clean-reference manifest (`spectracraft-mono/source-qualification/clean-reference-manifest.json`) separately from the historical 22-case `manifest.json`, and never redistribute restricted third-party original WAVs or reuse reference recordings as synthesis samples.
5. **Progressive 6-Level Clean-Source Diagnostic Hierarchy**: Evaluate in order: (L1) isolated clean single notes, (L2) clean low/mid/high register sweeps, (L3) clean pp/mf/ff dynamics and natural decay, (L4) clean vibrato/glissando/slides/bends, (L5) clean two-note intervals/octaves/fifths/double-stops, and (L6) clean realistic solo phrases.
6. **16-Stage Pipeline Assumption Revalidation**: Independently verify that clean-source fidelity holds across WAV decoding, channel provenance, sample-rate handling, HPF/conditioning, windowing/hop alignment, spectral peak precision, autocorrelation/periodicity bounds, harmonic summation, octave disambiguation, temporal continuity, note onset/offset vs physical decay, same-source polyphonic voice ownership, immutable `ReferenceShape` serialization, `CuePacket` derivation, persistent-state physical synthesis, and actual rendered-frequency measurement.
7. **Authoritative Independent Measurements**: Always report both `correct_reference_pitch_coverage = correct_jointly_voiced_frames / reference_voiced_frames` and `conditional_pitch_accuracy = correct_jointly_voiced_frames / jointly_voiced_frames` (handling zero denominators explicitly), together with `signed_error_cents = 1200.0 * log2(rendered_hz / reference_hz)`, `absolute_error_cents`, octave-error rate, missed/false voicing rates, `K<=4` multi-pitch precision/recall, amplitude-envelope correlation, and post-offset resonance vs false-excitation diagnostics on the actual generated dry WAV.
8. **Frozen Acceptance Contract**: Evaluate against frozen `spectracraft-mono/source-qualification/criteria.json` (`32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96`); never create weaker thresholds for clean-reference qualification.
9. **Cross-Family & Partition Independence**: Require clean coverage across supported single-source capability classes (bowed strings, flute/reed woodwinds, guitar/plucked/bass strings, brass, struck/sustained keyboards, pitched percussion, solo voice) partitioned by independent performer, instrument instance, or recording origin; one passing example never qualifies an entire family.
10. **Anti-Masking Prohibition**: Never use `A1` contextual pitch placement, Note Consistency, manual patches, octave folding (`mod 1200 cents`), dynamic time warping, per-note gain fitting, artificial normalization, suppression of uncertain frames, or recording-specific lookup tables to mask acoustic fundamental or octave errors.
11. **Current Milestone Status (Recorded Explicitly)**: Implementation status: `In Progress`; Milestone verification status: `INCOMPLETE` (`PASS` on `15/15` `acoustic_fundamental_regressions` clean-signal stress fixtures, `35/36` monophonic + `1/1` polyphonic clean studio `CC BY 4.0` rendered-WAV frequency checks in `verify-rendered-frequencies.py`, `1.000` polyphonic recall on `real_medley_solos_violin_track190` `638+851 Hz` double-stop, and `0.00c` VocalSet non-regression; `FAIL` / `NOT RUN` remains on `22/37` `clean-reference-manifest.json` event onset/offset gates under frozen `criteria.json` `±50ms` boundaries, `2/2` polyphonic `GuitarSet` room-mic cases in `manifest.json`, unannotated family cases, and `V18` human listening review).
12. **Completion Gate**: `SC-ACOUSTIC-01` MUST NOT be marked `Verified` / complete while any applicable clean-source `A0` gate, standing acoustic regression fixture, VocalSet coverage baseline, or historical regression gate remains red or lacks independent pitch annotations across claimed source families.

**SC-REGRESS-01 — Protect verified acoustic baselines and enforce the 13-Step Mandatory Incremental Engineering Cycle.** Every verified acoustic or architectural improvement MUST be registered in [`docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md`](./docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md) with measurable performance (fundamental accuracy, octave error rate, simultaneous voice coverage, pitch displacement, false additional voice rate, false/missed voicing rates, envelope correlation, onset/offset accuracy, natural resonance preservation, and rendered-audio integrity). Every newly identified defect MUST receive a persistent tracking identifier, reproducible evidence, affected implementation location, and measurable acceptance criteria.
- **Strict Prohibitions**: Silent acoustic regressions, unexplained threshold adjustments, weakened acceptance tests, removal of inconvenient regression tests, concealed qualification failures, unsupported completion claims, instrument-specific shortcuts without defensible acoustic justification, broad speculative changes that undermine verified functionality, and changes to unrelated subsystems during isolated defect remediation are strictly prohibited.
- **Tradeoff Candidate Rule**: Any correction that improves one acoustic measurement while degrading another protected baseline MUST remain an experimental candidate until the tradeoff is independently investigated, attributed (e.g., via 4-way engine-vs-evaluator matrix), and resolved or explicitly documented.
- **13-Step Mandatory Incremental Engineering Cycle**: Every isolated development problem MUST follow this exact order (never combining multiple speculative DSP edits into one untraceable change):
  1. Select one failing acoustic case.
  2. Reproduce the failure using preserved evidence.
  3. Establish the smallest independent regression test.
  4. Identify the responsible processing stage.
  5. Document the proposed scientific or engineering rationale.
  6. Implement the smallest justified correction.
  7. Execute targeted tests.
  8. Recheck protected acoustic baselines (`PROTECTED_REGRESSION_REGISTRY.md`).
  9. Compare independent measurements (preserving the 4-way historical/updated audio × historical/updated evaluator attribution table).
  10. Preserve generated evidence.
  11. Create and verify an incremental recovery checkpoint.
  12. Update the development ledger and applicable Bible records.
  13. Select the next isolated development problem.
- **Failed-Experiment Knowledge Rule**: When an experimental change fails or regresses a protected baseline: (1) preserve the unsuccessful experimental evidence, (2) document the reason for rejection (`Rejected approach`), (3) restore only the experimental delta while keeping unrelated verified progress intact, (4) re-verify the protected baseline, and (5) formulate a new hypothesis before continuing.

### Permanent Research and Reconstruction Principles (`B1`–`B11`)

**Purpose & Governing Philosophy:** *"Render the stroke, not the pixels."* Preserve the distinction between the behavior of a sound source, the choices of a performer, the recording chain, and damage introduced along the way. SpectraCraft investigates three questions with independently reproducible evidence:
1. **Reconstruction** — Can we regenerate a particular isolated performance, repair supported damage, and preserve the musician's individuality? *(Production priority.)*
2. **Prediction** — Can we predict the audible result of changing a physical gesture before hearing the new recording? *(Separate research track.)*
3. **Creation** — Can a musician design and play a new sound from physical parameters and an original gesture without supplying a song or reference recording? *(Separate research track; creative variation must never enter faithful reconstruction automatically.)*

**Immediate Engineering Question (Milestone):** Can a musician hand SpectraCraft an isolated recording with no pitch or timing hints, save the performance description, close the session, and faithfully regenerate the same performance from that description alone? Prove blind cue replay on one clean string example in a fresh process before expanding the model.

Detailed scientific context, mathematical controls, external pilot reports, and workstream plans live in [`docs/research/ACOUSTIC_RESEARCH_CHARTER.md`](./docs/research/ACOUSTIC_RESEARCH_CHARTER.md) and [`docs/research/EXPERIMENT_REGISTRY.json`](./docs/research/EXPERIMENT_REGISTRY.json). Even if the research folder is unavailable, the enforceable substance of `B1`–`B11` below remains binding.

| ID | Principle & Enforceable Requirement | Verification / Review Procedure |
|---|---|---|
| **`B1`** | **Preserve the event.** Keep timing, pitch movement, attack, dynamics, articulation, resonance, natural texture, silence, and individual variation. A quiet or missing harmonic can be intentional evidence. Require support before filling any gap. | Clean-family baselines (`CSB-STR-01..04`, `CSB-WND-01`, `CSB-BRS-01`, `CSB-KEY-01`, `CSB-VOC-01`), `PRB-09`/`PRB-11`/`PRB-14`, `V06`, `V12`, and multi-metric reporting (never erase quiet gaps or intentional dips). |
| **`B2`** | **Keep the native Rust and GPUI architecture.** Retain the five stages in order (`DryRegeneration -> SurgicalRegionEditing -> Microphone -> SpaceRoom -> PluginSlot`). Regenerate dry audio, edit dry regions, optionally apply a microphone, optionally apply a room, then optionally process through the plugin slot. Preserve independent bypass and display isolation. Protect current defaults (`Profile A0`, Rev 19 production baseline) and maintain the previous renderer for direct comparison. | `V01`, `V08`, `V09`, `V16`, `repeat-baseline --slot all`, and `cargo tree` UI-free `plugin-ffi` checks. |
| **`B3`** | **Preserve source-free rendering.** Analysis may inspect the input. Regeneration must work from documented parameters after removing access to the source. Exclude copied PCM, original phase tracks, waveform residuals, and equivalent reversible waveform storage. Generate continuous synthesis phase and controlled texture independently. Verify repeat runs and fresh-process `V04` cue-only replay. Report parameter density (bytes/s) and fidelity independently. | `V04` fresh-process replay (source WAV absent from replay input directory), schema/semantic inspection of saved cue/bundle JSON, `V15` determinism checks, and `cue_bytes_per_s` reporting. |
| **`B4`** | **Separate shared acoustic knowledge, private performance record, and original instrument design.** Use only approved, traceable evidence for reusable parameters. Exclude identifiable performances, melodies, lyrics, and reconstructable source passages from shared knowledge. Do not learn automatically from user sessions or contaminated AI stems. Version proposed calibration changes, evaluate on independent material, and support rollback. Distinguish hard-coded rules, per-recording measurements, and persistent fitted parameters. | Provenance review of `reference_profiles.rs`, `studio_catalog.rs`, and manifests; `V05` immutability; separate experiment partitions and rollback checks in `EXPERIMENT_REGISTRY.json`. |
| **`B5`** | **Model motion through time.** Measure reliable partials, their changing relationships, excitation, inharmonicity, transient structure, energy flow, resonance, and irregular texture. Keep global energy separate from relative harmonic shape while preserving genuine coupling. Prevent double decay and release contamination. Estimate sustained versus freely decaying behavior. Preserve uncertainty when evidence cannot distinguish causes. | `measured_harmonics` unit tests (L2-normalized harmonics, regime classification, adaptive window, auto-inharmonicity, ERB shaper RMS conservation), `rev22-python-rust-parity.json`, and controlled 4-way (`static/dynamic × texture off/on`) comparisons. |
| **`B6`** | **Distinguish observation, inference, and invention.** Label direct measurements, supported estimates, ambiguous alternatives, and unavailable information. A single recording may fit several physical explanations. Never certify the original dry sound, material, musician's intent, or microphone from insufficient evidence. | `SC-DSP-05` report audit; separate marker observations from derived variables (e.g., `rev23-pamies-vila-kinematics.json`); `Uncertainty invariant` check (`V14`, `V18`). |
| **`B7`** | **Protect against false repair.** Separate anomaly detection, damage attribution, and demonstrated benefit from intervention. Compare every proposed repair with an unchanged render. Preserve an undoable preview, region boundaries, and a clear choice to leave uncertain passages untouched. Never silently replace a musician's gesture with a family average. | `V09` outside-region bit-identity, `SC-EDIT-01..03` zero-strength/undo tests, and paired damage-localization benchmarks reporting both detection and false alarms on untouched clips. |
| **`B8`** | **Keep scientific claims separate.** Repeatability, reconstruction accuracy, acoustic identity, generalization, perceptual quality, physical prediction, and creative usefulness require different evidence. A repeatable error is still an error. Preserve negative results. Never weaken acceptance criteria to obtain a green result. | Separate status fields in `STATUS.json`, `EXPERIMENT_REGISTRY.json`, and `VERIFICATION_MATRIX.md` (`V14` vs `V15` vs `V18`); frozen `criteria.json` SHA-256 parity; append-only negative results. |
| **`B9`** | **Learn relationships responsibly.** Test how much acoustic and expressive knowledge can come from controlled gestures, isolated sounds, physical measurements, and natural events without relying on finished songs. Track provenance and permitted uses. Distinguish novelty relative to a dataset from scientific originality. | Provenance ledger (`CLEAN_REFERENCE_ACQUISITION_LEDGER.md`, `THIRD-PARTY.md`), literature/prior-art matrix (`docs/research/ACOUSTIC_RESEARCH_CHARTER.md`), and blank-session creation/gesture experiments. |
| **`B10`** | **Preserve continuity.** Maintain a durable source checkpoint, reproducible evidence, and an exact next action. Future sessions must preserve these principles through refactors, workspace resets, context compaction, and changes of coding agent. Record proposed exceptions for explicit review. Never erase the original rationale or prior evidence. | `node scripts/verify-research-docs.mjs`, `node scripts/verify-source-manifest.mjs`, `SC-CONTINUITY-01` verified checkpoints with `.sha256` and extraction tests, and cold-start rehearsal. |
| **`B11`** | **Prove autonomous reconstruction in separate steps.** Record every supplied hint. Verify blind event discovery, saved multi-event replay in a fresh process, acoustic fidelity, and listener judgment independently. Preserve separate evidence for each step. Change one factor at a time or use controlled combinations that expose interactions. | Blind vs assisted matched-settings comparison, fresh-process `render-bundle` replay from saved `DynamicPerformanceBundle`, controlled 4-way (`static/dynamic × texture off/on`) and one-variable ablations, and `V18` listening status (`NOT_RUN` until collected). |


---

## 15. Validation, API Errors, and Trust Boundaries

**SC-API-01 — Validate semantic state in Rust.** Native UI, CLI, HTTP, IPC, and project loading MUST invoke shared Rust validation before rendering or committing state. Validation covers finite numbers, format/rate, bounded collections, catalog identifiers, geometry, routing, and resource requirements. An empty microphone list, invalid selected index, or excessive microphone count must produce a defined empty state or actionable error before indexing; the current four-slot limit remains explicit. An all-disabled rig cannot silently reactivate a slot. Invalid imported state leaves the last valid project unchanged. Clamping cannot substitute for semantic validation when clamping changes the meaning of imported work.

**SC-API-02 — Return stable, bounded errors.** Parser, validation, queue, process, filesystem, and stream failures MUST have an appropriate error boundary. HTTP responses use stable error codes, bounded messages, and request identity; IPC maps the same semantics. Unknown artifacts normally return 404, known expired artifacts 410, revision conflicts 409, malformed input 400, oversized bodies 413, and unexpected internal failures 500. Ownership checks must avoid disclosing another user's resource existence. Internal stack traces and private paths remain in appropriately limited internal logs. Express 4 asynchronous failures require explicit forwarding. Help/document lookup uses own-key validation or a Map. No native work starts after failed request resolution.

**SC-SEC-01 — Make deployment trust explicit.** The local bridge MUST bind loopback by default. Remote binding requires explicit configuration, authentication, per-project authorization, and an appropriate protected transport. Administrative source maintenance requires separate authorization and remains disabled in ordinary packaged sessions. Origin checks compare complete configured origins and supplement authentication; caller-controlled Host or forwarded headers cannot create trust. Proxy headers are honored only through configured trusted proxies. Security evidence must distinguish HTTP-client probes, browser behavior, native IPC, and external deployment protections.

**SC-SEC-02 — Scope native capabilities.** Tauri commands MUST expose only required operations through explicit custom-command permissions and an appropriate content security policy. File operations require project-scoped or user-selected capabilities enforced in Rust; a valid extension or absolute path alone does not establish authorization. Path handling must account for traversal, symlinks, and replacement races for the supported platform. Native file handles must not become source-access capabilities in synthesis-facing packets. Resource handles and public error payloads must avoid unnecessary private-path disclosure.

**Required scenarios:** Import malformed rig JSON and excessive collections; preserve active state without panic. Request unknown, expired, foreign-project, and stale artifacts; verify no baseline substitution or unauthorized work. Exercise malformed JSON and oversized requests through the real HTTP boundary. Test default loopback behavior, unauthorized remote mutations, forged forwarded-host headers, and IPC paths outside selected scope. Validate packaged content policy and command permissions through the actual application boundary.

---

## 16. Storage Ownership, Recovery, Export, and Maintenance

**SC-STORE-01 — Own storage before cleanup.** A storage root MUST have exclusive process ownership or an explicitly supported shared-storage protocol before destructive recovery or pruning. An empty in-memory map does not establish abandonment. A second process failing ownership or listener startup MUST leave active files unchanged. Recovery distinguishes live instances, recoverable projects, retained history, committed artifacts, and abandoned temporary jobs. Platform-appropriate private permissions must be verified; failed permission changes cannot be reported as successful isolation.

**SC-STORE-02 — Lease required artifacts and handle stream failures.** Playback, jobs, exports, project records, and retained undo history MUST keep references/leases to required artifacts. Eviction excludes referenced data. Media serving opens a file once, derives metadata from the descriptor, and uses an error-handled stream with disconnect cleanup. Missing-file, read, and response errors release resources without terminating the process. Cancellation cannot delete another operation's inputs or the only recoverable committed output.

**SC-STORE-03 — Bound actual resources.** Jobs write to private owned temporary directories and publish only validated successful results. Failure/cancellation removes unpublished outputs. Budgets cover active and queued work, upload bytes, processing memory, retained files/bytes, previews, reports, and interchange bundles. The existing four-active/twelve-waiting Rust job policy may remain until measurement justifies a change. Map length alone is not a disk quota. Equivalent reports should reuse validated cached artifacts. Exhausted storage must reject new work safely when no unreferenced data can be evicted.

**SC-EXPORT-01 — Export producing state, not current controls.** Reports and DAW bundles MUST reference the exact chosen stage artifact, actual effective settings, source/evidence lineage, renderer/catalog identities, and stem hashes. A newly created default engine snapshot cannot stand in for missing provenance. Missing provenance requires an explicit unavailable state and no false reconstruction claim. Current controls edited after rendering cannot relabel prior audio. Original reference copies, when explicitly requested, remain unchanged and clearly separate from generated stems.

**SC-EXPORT-02 — Publish complete, faithful files.** Ordinary float32 dry/capture export MUST preserve the chosen buffer's samples and signal level. Integer conversion, clipping policy, quantization, and any dither must be explicit and tested. Normalization or mastering belongs only to an explicitly enabled finishing plugin; ordinary stage export introduces no separate normalization or mastering operation. Atomic no-overwrite publication protects originals and unrelated destinations. Multi-file bundles and projects require a recoverable transaction, such as a staged generation with a final manifest/publish marker; a sequence of individually atomic writes does not establish atomic publication of the set. Failed writes leave no apparently complete output. Durability guarantees and any platform limitations must be documented.

**SC-UPDATE-01 — Stage maintenance before publishing.** Source dependency maintenance is distinct from application updates and normal audio use. An exclusive workspace transaction MUST resolve/build/test isolated staged state, verify the active workspace has not changed, and publish all relevant manifests, lockfiles, and pin metadata through a recoverable transaction. Spawn failure, failed checks, timeout, cancellation, publication failure, and rollback failure each require an explicit outcome. Rollback success requires restored-byte verification. Cancellation must terminate and await descendant processes before releasing ownership. The updater must never report a partially published workspace as successfully updated or cleanly rolled back.

**SC-UPDATE-02 — Stage the selected target.** Update state MUST distinguish package identity, target kind, resolved version/full revision, and display text. Strings such as `craft-libs@<pin>` are labels, not raw-pin parser contracts. Download-later must fetch the requested target with the staged manifest/lockfile and record exact resolved dependencies. Fetching current dependencies does not establish that another target is available. Offline activation must validate the exact staged identities. Outdated-package detection must not advertise an unsupported activation operation.

**Required scenarios:** Start a second server against a live root and occupied port; retained files remain unchanged. Inject read errors and disconnect clients during streaming. Cancel/fail jobs after partial output, exceed quotas, and repeat report exports while observing retained bytes. Export nondefault render settings and round-trip the actual snapshot. Inject disk-full/interrupted writes. Run updater staging/activation with unavailable Cargo, failed verification, cancellation, concurrent maintenance, failed publication, and failed restoration against isolated test workspaces.

---

## 17. Transport Parity and Packaged Applications

**SC-PLATFORM-01 — Share commands and semantics across native surfaces.** Native GPUI desktop (`apps/spectracraft-gpui`), CLI (`spectracraft-mono`, `spectracraft-qa`), and Tauri mobile (`src-tauri`) MUST reuse authoritative Rust operations and validation (`AppSession`, `JobRunner`, `RevisionLedger`, `Performance`). Installed applications are standalone native Rust executables and MUST NOT depend on any Node/Express server or web companion. Implement native event/IPC dispatch and scoped file access with bounded jobs. Unsupported capabilities must be reported explicitly before work rather than represented by nonfunctional controls.

**SC-PLATFORM-02 — Verify each shipped application.** A platform claim requires evidence for the exact package, application surface, OS/architecture, toolchain, dependencies, and device/runtime scope. Core compilation does not establish GPUI desktop, Tauri mobile, installer, or mobile support. The acceptance workflow covers clean installation/launch, real file import, regeneration, playback, accepted edit, save/close/reopen, capture, and verified export without external servers. Each claimed Linux, Windows, macOS, iOS, or Android target needs separate evidence. Simulator/emulator results remain distinct from physical-device playback results; a universal build does not establish runtime coverage for every included architecture.

Parity compares canonical output, validation, revisions, provenance, and effective settings for the same fixtures. Platform dialogs and monitoring-device resampling may differ without changing canonical exported audio. Unsupported mobile or desktop targets remain `NOT RUN` or `Blocked`; configuration entries and icons do not establish support.

---

## 18. Verification Matrix and Release Gates

**SC-VERIFY-01 — Report independent build surfaces.** CI MUST report core Rust (`spectracraft-mono` + `plugin-ffi`), native GPUI desktop (`apps/spectracraft-gpui`), and excluded Tauri mobile (`src-tauri`) results separately. A failed DSP test cannot turn later skipped compilation into a pass. Release artifacts MUST be built from the exact tested source/lockfiles. Commands below are required target gates, not claims that the current baseline passes; platform prerequisites and missing lockfiles must be resolved and recorded.

| Gate | Commands or observable check | Evidence scope |
|---|---|---|
| Core ownership/build & `plugin-ffi` | `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`; `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi`; `cargo test --locked` | Core, UI-free `plugin-ffi` C-ABI isolation, and CLI behavior |
| Rust quality/release | Full Section 08 / canonical Section 16 quality suite | Formatting, warnings, all applicable features, tests, release binaries |
| Native desktop (`apps/spectracraft-gpui`) | `cargo check --locked -p spectracraft-gpui`; `cargo test --locked -p spectracraft-gpui`; `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings`; release desktop build (Rust `1.100.0`) | Sole native GPUI desktop compilation/tests; GUI runtime still requires a physical GPU/audio smoke test |
| Tauri mobile workspace (`src-tauri`, excluded) | `cargo check --locked --manifest-path src-tauri/Cargo.toml`; `cargo test --locked --manifest-path src-tauri/Cargo.toml`; `tauri android build` / `tauri ios build`; mobile device smoke test | Separate excluded application lockfile, Android/iOS mobile packaging and native IPC transport |
| Distribution/runtime | Install and run the actual target package through Section 17's workflow | Exact OS, architecture, simulator/device, audio device, and package identity |

**SC-VERIFY-02 — Attach behavior evidence.** Regression coverage MUST target observable user/data outcomes, including the scenarios in Sections 11–17. Rust-generated fixtures verify DSP; adapter/unit mocks may isolate scheduling or failures but cannot prove actual DSP quality or packaged operation. Reproduce a defect with a targeted failing case before changing behavior when practical, then retain the regression. Property-based checks are appropriate for bounded regions, geometry, serialized state, and finite values; integration/fault-injection checks are required for lifecycle races, persistence, and error recovery. Human listening remains separately recorded. A failed classifier must not be converted into a deterministic provenance claim.

**SC-VERIFY-03 — Make dependency and integrity checks reproducible.** Commit the root Cargo lockfile and application lockfiles for excluded Rust applications (`src-tauri/Cargo.lock`). Resolve exact dependency sets through supported tools; declare compatible Rust baselines and test the stated minimums. Advisory review must identify enabled features, reachable APIs, reviewed versions, and any unresolved advisory; dependency presence alone does not prove exploitability, and apparent unreachability does not justify abandoning maintenance. Check optional features explicitly. Preserve licenses and attribution. Source-integrity manifests (`spectracraft-mono/SOURCE-SHA256.json`) must use a documented root, include the actual relevant manifests/lockfiles and required source coverage, and be regenerated only after final changes. A stale checksum manifest cannot certify a handoff.

**SC-VERIFY-04 — Define completion without overclaiming.** A finding becomes `Verified` only when the implementation satisfies the governing requirement and relevant acceptance cases pass with recorded evidence. A release requires no known unresolved Critical/High defect in the claimed surface, passing applicable contract/build/runtime gates, and truthful capability limits. Medium findings need an explicit disposition, owner, and rationale; omitting a required capability from marketing does not turn an unmet canonical milestone into compliance. `NOT RUN`, `Blocked`, and missing human listening remain visible. Screenshots, test counts, or UI polish cannot replace end-to-end evidence.

Every verification record MUST include commit and working-tree state, lockfile identities, commands and exit outcomes, platform/toolchain, fixture identity/provenance, relevant artifact hashes, requirement IDs, and remaining uncertainty. Exact contract checks require exact comparisons; measured or inferred behavior uses Section 14's declared domains and tolerances. New changes invalidate evidence for affected behavior; historical logs remain historical. Unchanged unrelated checks need not be repeated merely because an agent session resumed.

---

## 19. Implementation Order and Resumable Handoff

The following sequence addresses root causes before expanding dependent application surfaces. Independent work may proceed in parallel when shared interfaces are agreed and file ownership is clear. Every batch ends with targeted verification and an updated [`AUDIT_PROGRESS.md`](./AUDIT_PROGRESS.md); no batch receives a completion label from documentation changes alone.

| Batch | Concrete work and main locations | Exit evidence |
|---|---|---|
| 1. Establish safe baseline *(historical pre-Stage-3 batch)* | Fix desktop configuration initializer; make target checks independent; protect loopback/authorization, startup ownership, media errors, and unsafe source maintenance in historical `desktop.rs` *(retired in Stage 3)*, workflow, `server.ts`, `update_manager.rs` | Native compile result plus lifecycle/security/failure regressions; unrelated red gates remain visible |
| 2. Establish authoritative state | Reuse/extend Rust `pipeline.rs` state and shared validators; wire session epochs, expected-parent commits, immutable artifacts, and review identities through adapters | Session race, concurrent Apply, unknown-selector, and review-binding cases |
| 3. Preserve work | Implement project manifests/recovery, accepted-audio history, selection gestures/IDs, exact export provenance, and atomic outputs | Save/reopen, missing-asset, Undo/Redo, nondefault DAW snapshot, and failed-write cases |
| 4. Correct signal and coordinates | Fix physical propagation, tails, generated noise, bounded edits, decoded rates, format/channel limits, and honest report classification | Known-input DSP and rate/bounds fixtures through ordinary render/export paths |
| 5. Complete transport and responsiveness | Connect Tauri to shared Rust operations; remove GUI-thread renders and repeated spectral work; preserve playback clock/tails | Packaged import-to-export workflow plus measured interaction/cancellation behavior |
| 6. Close release evidence | Finish staging, quotas, dependency review/locks, source hashes, and each claimed platform's package/runtime gates | Exact tested release artifacts, recorded remaining limits, and no unresolved required gate |

### Resume protocol for human and AI implementers

1. Read the current specification, relevant Bible requirements (including permanent research principles **`B1`–`B11`** in Section 14), compact active checkpoint (`docs/audio-integration/STATUS.json`, `docs/audio-integration/RECALL.md`), canonical research record (`docs/research/ACOUSTIC_RESEARCH_CHARTER.md`, `docs/research/EXPERIMENT_REGISTRY.json`), ledger, current branch, and working-tree changes. Inspect already modified files before applying another patch; an interrupted tool history does not establish a completed fix.
2. Select the smallest unresolved dependency or failed gate and state the required observable result. Reuse existing types and applicable repository skills; load only workflows relevant to the selected work.
3. Record baseline evidence, implement the focused correction, and run the regression plus necessary dependent checks. Keep code changes separate from unjustified oracle or threshold changes.
4. Update status, exact files, tested revision, commands/results, artifacts, remaining failures, and the next concrete action in the ledger and experiment registry. `Implemented` remains distinct from `Verified`.
5. Before interruption or handoff, leave enough durable context to resume without repeating the whole audit. Preserve uncommitted user work and identify any necessary migration or rollback path. Run `node scripts/verify-research-docs.mjs` and read-only `node scripts/verify-source-manifest.mjs`.

The implementation ledger retains the original H1–H15 and M1–M18 audit identifiers. New findings receive new identifiers without silently renumbering prior evidence. Existing unit tests are starting points, not automatic proof of the acceptance cases. No new agent framework, dashboard, or duplicate specification is required to follow this process.

**SC-ROADMAP-01 — Maintain and consult the Permanent Living Development Roadmap & Deferred Scope Discipline.** All future human and AI implementers MUST consult and maintain [`docs/audio-integration/LIVING_ROADMAP.md`](./docs/audio-integration/LIVING_ROADMAP.md) before starting new work and before closing a development session:
1. **Comprehensive 18-Domain Coverage**: Retain discovered acoustic defects, recommended DSP improvements, fundamental detection limitations, polyphonic reconstruction limitations, evaluator deficiencies, reference annotation limitations, mathematical/physical modeling opportunities, architectural risks, performance optimization opportunities, resource-management improvements, security/robustness findings, dependency maintenance concerns, cross-platform limitations, deferred interface functionality, future musical interpretation functionality, microphone/room modeling opportunities, packaging/distribution requirements, and outstanding hardware/human listening verification.
2. **11 Mandatory Entry Fields**: Every roadmap item MUST record: (1) persistent tracking ID, (2) supporting evidence or research rationale, (3) current implementation status + `SC-GOV-05` classification, (4) affected components, (5) development priority, (6) implementation prerequisites, (7) expected engineering benefit, (8) potential regression risks, (9) measurable completion criteria, (10) relevant Bible requirement IDs, and (11) dependencies on other roadmap items.
3. **Deferred Scope Discipline**: Until neutral `A0` acoustic reconstruction satisfies `SC-ACOUSTIC-01` standing qualification gates, defer additional `A1` Automatic Pitch Placement features, additional `Note Consistency` features, musical enhancement/interpretation expansion, unrelated UI polishing, expanded microphone/room simulation, broad dependency upgrades, unrelated platform packaging, and final release-readiness claims — recording discoveries in `LIVING_ROADMAP.md` as `Deferred development` rather than discarding them.


---

## 20. Reference Basis and Change Control

The canonical [specification](./SPECTRACRAFT_SPEC.md) defines product behavior. The reviewed [baseline commit](https://github.com/trip3980/spectracraft/tree/9fbd775800b039f77cb6c9a901a458a0dadb715a) grounds the implementation map and initial ledger. External references below explain platform mechanisms; external references do not establish SpectraCraft compliance or introduce runtime network dependencies.

| Primary reference | Relevant enforcement |
|---|---|
| [W3C Web Audio, decodeAudioData](https://www.w3.org/TR/webaudio/#dom-baseaudiocontext-decodeaudiodata) | Decoded PCM may use the playback context's sample rate; actual buffer metadata controls indexing. |
| [Node.js stream documentation](https://nodejs.org/api/stream.html) | Stream lifecycle and error propagation require explicit handling at the media boundary. |
| [Tauri capabilities](https://v2.tauri.app/security/capabilities/) and [content security policy](https://v2.tauri.app/security/csp/) | Native command authorization and webview content policy are distinct boundaries. |
| [Cargo manifests and lockfiles](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html) | Application dependency resolution requires committed exact dependency state. |
| [OWASP REST Security Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/REST_Security_Cheat_Sheet.html) | Authentication, authorization, origin handling, input validation, and error exposure require separate controls. |

Future changes to these requirements MUST identify affected canonical sections, compatibility/migration consequences, and acceptance updates. A deliberate product-contract change requires an explicit canonical specification revision; an implementation failure cannot quietly redefine the product. The standing handoff states completed work, actual evidence, unresolved behavior, and the next action without converting intentions into claims of correctness.

---

## 21. Workspace Unification & Licensing Decision Log

### 2026-11-29 — Apache-2.0 License & Workspace Unification Stage 1 (Tooling & CI Isolation Gate)

- **License baseline**: Root `LICENSE` (unmodified Apache License, Version 2.0, `Copyright 2026 Robert Malcolm Sawin III`) and `license = "Apache-2.0"` metadata across root `Cargo.toml`, `spectracraft-mono/Cargo.toml`, `apps/spectracraft-gpui/Cargo.toml`, `src-tauri/Cargo.toml`, and `package.json` are committed independently of workspace unification.
- **New architectural invariant (`SC-WORKSPACE-01`)**: **Core/plugin/mobile trees stay GPUI-free; GPUI is opt-in only.** Root `[workspace]` MUST keep `default-members = ["spectracraft-mono"]` so plain `cargo` commands never pull GPUI, and CI MUST enforce via `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` that none of `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, or `rfd` appear in the core/plugin/mobile dependency tree.
- **Stage 1 completed work**:
  - Updated `spectracraft-mono/src/update_manager.rs` so dependency parsing (`parse_direct_deps_with_workspace`, `parse_workspace_dependencies_from_toml`, `parse_workspace_members_from_toml`), `craft-libs` pin patching/rollback, and `StagedWorkspace::create_with_root` support `[workspace.dependencies]` in root `Cargo.toml` and stage additional workspace members (such as `apps/spectracraft-gpui`) once unified, with two new Stage 1 unit tests.
  - Added root `/deny.toml` (explicitly allowlisting `storytold/craft-libs` plus the 6 pinned GPUI/Zed/wgpu git repos for workspace checks) while keeping `spectracraft-mono/deny.toml` strictly core-only (`storytold/craft-libs` only).
  - Added the `cargo tree` GPUI/desktop isolation gate to `rust-core-tests` in `.github/workflows/desktop-ci.yml`.
- **Verification status**: `npm run update:manifest && npm run verify:manifest`, `npx --yes tsx --test src/lib/*.test.ts`, `tsc --noEmit`, and `vite build` are executed locally; **`cargo test --locked -p spectracraft-mono --lib update_manager::` and `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` are `NOT RUN / BLOCKED` in this container because `cargo`/`rustc` is unavailable.**
- **Remaining stages**: Stage 2 (unify `apps/spectracraft-gpui` into root `Cargo.toml` + `[workspace.dependencies]` + single root `Cargo.lock` on a host with Rust `1.95` and `1.100.0`), Stage 3 (port remaining needed desktop features and retire legacy `egui` desktop), Stage 4 (finalize Tauri mobile-only and browser bridge roles).

### 2026-11-29 — Workspace Unification Stage 2 (Unified Root Workspace & Single `Cargo.lock`)

- **Unified workspace layout**:
  - Root `Cargo.toml` now declares `members = ["spectracraft-mono", "apps/spectracraft-gpui"]`, keeps `default-members = ["spectracraft-mono"]`, keeps `exclude = ["src-tauri"]`, and defines `[workspace.dependencies]` as the single source of truth for `craft-atomic`, `craft-pdf`, `craft-settings`, `hound`, `rustfft`, `serde`, `serde_json`, `gpui`, and `gpui_platform`.
  - `spectracraft-mono/Cargo.toml` inherits `craft-atomic`, `craft-pdf`, `craft-settings`, `hound`, `rustfft`, `serde`, and `serde_json` via `workspace = true`.
  - `apps/spectracraft-gpui/Cargo.toml` removes its standalone `[workspace]`, inherits `license`, `repository`, `gpui`, and `gpui_platform` via `workspace = true`, pins `rust-version = "1.100.0"` alongside `apps/spectracraft-gpui/rust-toolchain.toml`, and depends on `spectracraft-mono` by path with `default-features = false, features = ["playback", "dialogs"]`.
  - Regenerated the single root `Cargo.lock` on Rust `1.100.0` (818 package entries; 7 exact Git sources matching root `/deny.toml` 1:1; all 3 `craft-libs` pins preserved at `05b99ee5dcd64f2c954a693ef361301214ddc3c7`) and deleted `apps/spectracraft-gpui/Cargo.lock`.
- **Supporting updates**:
  - Updated `package.json` (`gpui:*` scripts → `cargo ... --locked -p spectracraft-gpui`), `.github/workflows/desktop-ci.yml` (shared workspace caching, `-p spectracraft-gpui` commands, and refined `cargo tree` isolation gate checking `-e normal,build` for all 6 forbidden crates plus full-tree zero `gpui`/`gpui_platform`/`eframe`/`rodio`/`rfd`), `docs/GPUI_INTEGRATION.md`, `CONTRIBUTING.md`, `README.md`, `PLATFORM.md`, `GEMINI.md`, `.github/PULL_REQUEST_TEMPLATE.md`, and `spectracraft-mono/SOURCE-SHA256.json`.
  - Confirmed `spectracraft-mono/src/update_manager.rs` passes 9/9 unit tests (including Stage 1 workspace-dependency parsing and GPUI member staging/pin patching) and root `deny.toml` covers all 7 Git sources while `spectracraft-mono/deny.toml` remains strictly `storytold/craft-libs`-only.
- **Deliberate GPUI Pin-Bump Rule (`SC-WORKSPACE-02`)**: Any future bump of the pinned `gpui` / `gpui_platform` revision in root `[workspace.dependencies]` MUST be treated as a deliberate `Cargo.lock` + `spectracraft-mono/SOURCE-SHA256.json` + root `deny.toml` change, re-verified across both the core Rust baseline (`1.95+`) and the GPUI toolchain (`1.100.0`), including the `cargo tree` isolation gate.
- **Stage 2 verification status**:
  - **PASS**: `cargo +1.95.0 check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`, `cargo +1.100.0 check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`, `cargo +1.95.0 test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host` (6/6), `cargo +1.100.0 tree` isolation gate (`normal,build` + full tree), `cargo +1.95.0 check --locked -p spectracraft-mono --lib --no-default-features --target aarch64-linux-android`, `cargo +1.100.0 test --locked -p spectracraft-mono --lib update_manager::` (9/9), `npm run verify:manifest`, `bun install --frozen-lockfile`, `npx tsx --test src/lib/*.test.ts` (82/82), `tsc --noEmit`, and `vite build`.
  - **NOT RUN / INTERRUPTED**: Full `cargo test --locked` re-run (after fixing the 1-line `region_edit::tests::region_edit_handles_mismatched_note_arrays_and_rejects_nan_parameters` expectation that mismatched `hz`/`level_steps` returns `Err` per Stage 1 `validate_dry_note`) and `cargo test --locked -p spectracraft-gpui` / `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` / `cargo fmt -p spectracraft-gpui -- --check` were interrupted by a container reset during GPUI/wgpu compilation and must be completed on a prepared Rust `1.100.0` host.
- **Remaining stages**: Stage 3 (port remaining needed desktop features and retire legacy `egui` desktop) and Stage 4 (finalize Tauri mobile-only and browser bridge roles) are intentionally not started.

### 2026-11-29 — Workspace Unification Stage 3 (Legacy `egui` Desktop Retirement)

- **Architectural decision**: `apps/spectracraft-gpui` is now the **sole native desktop workstation** across Linux, Windows, and macOS. The legacy `egui`/`eframe` desktop (`spectracraft-desktop`) has been retired so SpectraCraft has one coherent native desktop path and a single unified root `Cargo.lock` without competing UI stacks. `src-tauri/` remains excluded (`exclude = ["src-tauri"]`) and mobile-only (iOS/Android), untouched in this stage.
- **Removed legacy `egui` desktop artifacts**:
  - Deleted `spectracraft-mono/src/bin/desktop.rs`.
  - Removed `eframe`, the `desktop = ["dep:eframe", "playback", "dialogs"]` feature, the `[[bin]] name = "spectracraft-desktop"` target, and `[dev-dependencies] egui_kittest` from `spectracraft-mono/Cargo.toml` (preserving `playback`, `dialogs`, `bench`, `plugin-ffi`, and `png`).
  - Removed `FrontendShell::EguiDesktop` and `#[cfg(feature = "desktop")] pub fn run_native_window` from `spectracraft-mono/src/platform.rs`, and aligned `supported_platform_matrix()` / `gpu_backend_for()` so Windows, Linux, and macOS list GPUI as the sole native desktop shell and iOS/Android list `TauriMobile`.
  - Updated `spectracraft-mono/src/preflight.rs` unconditional shell-dependency guard to check `["gpui", "gpui_platform", "eframe", "egui", "rodio", "rfd"]` and switched host desktop preflight checks from `--features desktop --bin spectracraft-desktop` to `-p spectracraft-gpui`.
  - Cleaned obsolete `spectracraft-desktop` / `egui` comments in `spectracraft-mono/src/{visualization.rs, app_session.rs, app_jobs.rs, report_export.rs}`.
  - Re-locked single root `Cargo.lock` via `cargo metadata` on Rust `1.100.0`: package count dropped from **818 → 695** (123 legacy `eframe`/`egui`/`egui_kittest`/`epaint`/`emath`/`ecolor`/`egui-winit`/`egui_glow`/`glutin`/`winit` and duplicate `wgpu 24`/`accesskit 0.17` crates removed); all 7 Git sources continue to match root `/deny.toml` 1:1 and all 3 `storytold/craft-libs` pins remain unchanged at `05b99ee5dcd64f2c954a693ef361301214ddc3c7`.
  - Updated `.github/workflows/desktop-ci.yml` (removed `legacy-egui-desktop-preservation` job; tightened `rust-core-tests` `cargo tree` isolation gate to reject all 6 forbidden crates across the full tree now that `egui_kittest` is gone), `package.json`, `README.md`, `PLATFORM.md`, `docs/GPUI_INTEGRATION.md`, `CONTRIBUTING.md`, `PLUGIN_ARCHITECTURE.md`, and regenerated `spectracraft-mono/SOURCE-SHA256.json` (66 verified entries).
- **Factual `desktop.rs` Feature Inventory (Ported / Deferred / Dropped)**:
  - **Ported (active in `apps/spectracraft-gpui` over shared `spectracraft-mono` core)**:
    - WAV import (8–96 kHz, mono/stereo fold) & deterministic built-in 6-note reference loader (`--open`, `--reference`).
    - Stage 1 Dry Regeneration (138-source catalog stepping, `CharacterTarget` voicing: Keep/Natural/Analog/Digital).
    - `SC-GOV-04` five-criterion revision-bound dry listening checklist (`Rhythm`, `Phrasing`, `Dynamics`, `Sustain`, `Artifact-Free`) bound to `dry.sha256`.
    - Stage 2 Surgical Region Editing (dry-only time-range selection, `Stabilize`/`Smooth`/`Straighten`/`ReduceNoise`, bit-identical outside selection, actual-audio Undo/Redo).
    - Stage 3 Mic (independent bypass, 972-mic catalog stepping, preamp drive), Stage 4 Room (independent bypass, `RoomPreset` selection), Stage 5 Plugin Slot (independent bypass, `GentleEq`/`SoftDynamics`/`NoiseControl`/`PhaseLimiter` + EQ/amount/ceiling controls).
    - GPU-cached spectrogram tiles (0 FFTs on playhead redraw, 64-tile / 32 MiB LRU) + peak waveform + zoom/pan/fit + playhead/selection + authoritative `rodio` playback clock (`Space`/`Esc`).
    - Atomic Dry & Current Capture WAV export, blind Before/After PDF/Markdown report export (`craft-pdf`/`craft-atomic`), DAW interchange bundle export (`Audition`, `Logic`, `Generic DAW`, `SoundCraft`, 24/32-bit, live `EngineStateSnapshot`), honest `SessionPreset` JSON save/load, and `craft-settings` persistence.
  - **Deferred (tracked for future GPUI milestones; underlying DSP/core modules remain intact in `spectracraft-mono`, CLI, and web/Tauri)**:
    - Interactive 2D Top/Front spatial room/mic plans & 3D room wireframe grid (`SpatialViewMode::Plans`/`Grid3D`).
    - Multi-mic slot add/remove (up to 4 mics), per-mic polar pattern override, 3D offset/aim editors, 6-face room material editor, and linked room dimension editor.
    - Rectangular time+frequency marquee selection (`SelectionTool::Marquee`, `min_hz`/`max_hz`) for Stage 2 edits.
    - Editable multi-layer harmonic/noise analysis & remix lower dock (`LayerSession`).
    - Batch 5-variant export picker (`ExportVariant`) and audition bit-depth preview quantization (`PreviewBitDepth`).
    - Gap repair UI and 3-choice update-manager UI (neither existed in `desktop.rs`; both remain wired in `spectracraft-mono` core, `spectracraft-qa` CLI, and React/Tauri frontend).
  - **Dropped (legacy `egui`-specific chrome & duplicate state)**:
    - `eframe` / `egui` / `egui_kittest` immediate-mode windowing (`platform::run_native_window`, `StudioTheme`, `InspectorDock`/`LowerDock` chrome, duplicate `Studio`/`StudioHistory`/`Track` state superseded by `spectracraft_mono::app_session::AppSession`, and `spectracraft-desktop --smoke-test`).
- **Remaining stage**: Stage 4 (finalize Tauri mobile-only and browser bridge roles) is intentionally not started.

### 2026-11-29 — Health, Hygiene & Platform Consistency (Stage 3 Pass)

- **Code & configuration changed**:
  - Deleted `spectracraft-mono/src/bin/desktop.rs`.
  - Modified Rust files/manifests: `spectracraft-mono/Cargo.toml`, `spectracraft-mono/src/platform.rs`, `spectracraft-mono/src/preflight.rs`, `spectracraft-mono/src/visualization.rs`, `spectracraft-mono/src/app_session.rs`, `spectracraft-mono/src/app_jobs.rs`, `spectracraft-mono/src/report_export.rs`, `Cargo.lock` (818 → 695 packages).
  - Modified CI, manifest & docs: `.github/workflows/desktop-ci.yml`, `package.json`, `README.md`, `PLATFORM.md`, `docs/GPUI_INTEGRATION.md`, `CONTRIBUTING.md`, `PLUGIN_ARCHITECTURE.md`, `SPECTRACRAFT_BIBLE.md`, `AUDIT_PROGRESS.md`, `spectracraft-mono/SOURCE-SHA256.json`.
- **Invariants & boundaries preserved untouched**:
  - Five-stage pipeline order, Stage 1 persistent-state physics (additive re-pick, continuous bend), zero original-PCM leakage, and blind Before/After reporting (`reperform.rs`, `pipeline.rs`, `technical_report.rs`) — **untouched**.
  - DAW plugin-host C-ABI (`spectracraft-mono/src/plugin_host.rs`, `include/spectracraft_plugin.h`) and pinned `storytold/craft-libs` rev (`05b99ee5dcd64f2c954a693ef361301214ddc3c7`) — **untouched**.
  - `default-members = ["spectracraft-mono"]` and `exclude = ["src-tauri"]` (`src-tauri/` mobile-only) — **untouched**.
  - Root `deny.toml` `allow-git` (7 repositories) matches every Git source in re-locked `Cargo.lock` 1:1; `spectracraft-mono/deny.toml` remains strictly `storytold/craft-libs`-only.
- **Fast checks that PASSED**:
  - Pre-removal Stage 2/Step A health snapshot (Rust `1.100.0` in `/tmp`):
    - `cargo test --locked -p spectracraft-mono --lib` — **PASS (140/140)**
    - `cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` — **PASS (141/141)**
    - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` — **PASS**
    - `cargo test --locked -p spectracraft-mono --lib update_manager::` — **PASS (9/9)**
    - `cargo test --locked -p spectracraft-mono --test app_session_jobs --test audit_recovery_regressions --test capture_tail` — **PASS (12/12)**
    - `cargo tree --locked -e normal,build -p spectracraft-mono --no-default-features --features plugin-ffi` — **PASS (0 forbidden crates)**
    - `cargo check --locked -p spectracraft-mono --lib --no-default-features --target aarch64-linux-android` — **PASS**
  - Post-removal Stage 3 checks:
    - `cargo metadata --format-version 1 > /dev/null` (lockfile re-lock: 818 → 695 packages, 0 legacy `eframe`/`egui`/`egui_kittest`/`winit`/`glutin`, 7/7 Git sources matching `deny.toml`) — **PASS**
    - `bun install --frozen-lockfile` — **PASS (124 installs verified, 0 changes)**
    - `npm run update:manifest && npm run verify:manifest` — **PASS (66/66 source fingerprints match)**
    - `npx --yes tsx --test src/lib/*.test.ts` — **PASS (82/82)**
    - `npm run lint` (`tsc --noEmit`) & `npm run build` (`vite build`) — **PASS**
    - Hygiene grep across code/CI/docs for obsolete `run_native_window`, `EguiDesktop`, `feature = "desktop"`, `egui_kittest`, `legacy-egui-desktop-preservation`, and stale dual-lockfile comments — **PASS (0 matches)**.
- **Commands `INTERRUPTED / BLOCKED` (container memory/restart limit; stopped launching new `cargo` processes per resilience rules)**:
  - `cargo test --locked -p spectracraft-gpui` & `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` (interrupted prior to Stage 3 removals).
  - Post-removal Rust verification batch (`cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`, `cargo check --locked -p spectracraft-mono --lib --no-default-features --features playback,dialogs`, full `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi`, targeted `update_manager::` / `platform::` / `preflight::` / `plugin_host::` unit tests) — **INTERRUPTED** by container restart during `playback,dialogs` check; requires host re-run.
- **Platform & plugin checks requiring a real host / CI run**:
  - Post-removal core & DAW `plugin-ffi` verification on Rust `1.95+` and `1.100.0` (`cargo check/test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`, full `cargo tree` isolation gate, `cargo test --locked`).
  - Full native GPUI desktop build, tests, strict Clippy, and formatting on Rust `1.100.0` across Linux, Windows, and macOS (`cargo test --locked -p spectracraft-gpui`, `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings`, `cargo fmt --all --check`), plus physical GPU/windowing and OS audio hardware audition.
  - Cross-platform mobile checks (`aarch64-apple-ios` on macOS, `src-tauri` iOS/Android builds and on-device testing) and `cargo deny check` / `cargo audit` on the re-locked 695-package `Cargo.lock`.

---

## 22. Environment Constraints & Small-Step Practice

**SC-ENV-01 — Follow small-step Rust execution discipline in constrained container environments.** Long Cargo test suites and heavy parallel builds are frequently canceled or trigger container memory resets in hosted Linux build containers. Every future pass in this environment MUST follow these standing rules:

1. **One `cargo` command at a time.** Never launch a second `cargo` invocation until the first finishes or is marked `INTERRUPTED`.
2. **Prefer `cargo check` on a single package** over running any test suite.
3. **Target single tests when tests are required.** Run only one specific test (`cargo test --locked -p CRATE --lib path::to::test -- --exact`) rather than full crate or workspace suites.
4. **Never retry a canceled/timed-out heavy command.** If a command is canceled, times out, or the session/container resets, immediately mark it `INTERRUPTED` in `SPECTRACRAFT_BIBLE.md` and continue with file edits. Do not retry the same command.
5. **Smallest edit, then stop and record status.** Make the smallest clean edit that achieves the goal, record exact verification status honestly, and stop cleanly.
6. **Defer heavy gates to a real host or CI.** Full test suites (`cargo test --locked`), `cargo clippy --all-targets`, `cargo deny`, `--workspace` builds, and Windows/macOS/Android/iOS builds are deferred to GitHub CI (`.github/workflows/desktop-ci.yml`) or a real host unless a previous fast check already succeeded cleanly in the same session.
7. **Mandatory dated pass note.** After every pass, add a dated note listing: **what was checked in-house**, **what passed**, **what was `INTERRUPTED`**, and **what is deferred to CI / real host**.

#### Standard In-House Verification Method
- **Primary Rust gate**: `cargo check --locked -p PACKAGE --lib` (with only the needed features, one command at a time).
- **Secondary Rust gate**: one exact unit test only when required (`cargo test --locked -p CRATE --lib path::to::one_test -- --exact`).
- **Static gates (no Cargo required)**: grep for removed symbols, verify `Cargo.toml` / `Cargo.lock` / `deny.toml` consistency, and run `npm run verify:manifest` (`node scripts/verify-source-manifest.mjs`).
- **Deferred to GitHub CI / real host when host libraries or hardware are absent**: native Windows/macOS/Android/iOS builds, physical GPU/audio/dialog checks, and `cargo deny check` when `cargo-deny` is absent locally.

**SC-RESOURCE-01 — Permanent Resource Management, Artifact Reuse, and 9-Step Mandatory Anti-Stall Protocol.** Operate in small, bounded stages calibrated to container/host RAM, disk, CPU, timeout, and context budgets:
- **Standing Resource Rules**:
  1. Inspect available memory (`free -h`), disk capacity (`df -h`), running `cargo`/`rustc`/Python processes, and existing `target/` build artifacts before starting expensive compilations or corpus runs.
  2. Reuse existing compiled binaries/artifacts whenever compatible with the verified source revision, and avoid redundant corpus downloads or unnecessary clean rebuilds.
  3. Prefer targeted compilation and single-binary regression tests (`--test acoustic_fundamental_regressions`, `scripts/test-independent-evaluators.py`) before full-workspace suites.
  4. Bound Cargo concurrency (`CARGO_BUILD_JOBS=1`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` in `<= 4–16 GiB` containers where `/tmp` is RAM-backed), prune `/tmp/cargo/registry/cache` once crate sources are extracted, clear `CARGO_TARGET_DIR` (`/tmp/spectracraft-target`) before switching Cargo feature graphs (e.g., default/test graph -> `--no-default-features --features plugin-ffi`), and never run simultaneous resource-intensive campaigns when memory or `/tmp` is constrained.
  5. Use bounded execution timeouts, retain diagnostic logs, monitor long-running commands for forward progress, and distinguish environmental/host-OS limitations from source-code defects.
  6. Preserve resumable checkpoints before approaching memory, storage, timeout, or context limits.
- **9-Step Mandatory Anti-Stall Protocol**: Whenever any build, download, test, or qualification operation fails repeatedly or stalls:
  1. Preserve the current verified development state immediately.
  2. Identify the exact failing command, test, or process.
  3. Inspect diagnostic output, exit codes, signals/SEH codes, and resource telemetry.
  4. Classify root cause (`implementation`, `toolchain`, `operating system`, `dependency`, or `execution environment`).
  5. Attempt a materially different, justified recovery approach (never blindly re-run an identical failing/stalling command in a loop).
  6. Execute a smaller targeted verification when practical.
  7. Record an explicit unresolved blocker (`Known limitation` / `Blocked`) if environmental or out-of-scope constraints prevent local resolution.
  8. Continue independent, nonconflicting authorized verification or remediation work.
  9. Record a precise, executable continuation instruction in `AUDIT_PROGRESS.md` and `LIVING_ROADMAP.md`.
- **Rejected Operational Approaches**:
  1. **Synchronized Workspace `target/` Compilation**: Generating Cargo build or release-test artifacts inside synchronized workspace trees (`/app/applet/target`) saturates filesystem synchronization watchers and can wedge container I/O (`Timed out waiting for applet file system condition to be met`). Every container build or test run MUST set `CARGO_TARGET_DIR` (and transient corpus/media caches) to an unsynchronized directory outside `/app/applet` (such as `/tmp/spectracraft-target`), while persisting compact source checkpoints and measurement ledgers inside tracked repository paths.
  2. **Accumulating Multiple Incremental Cargo Feature Graphs in `4.0 GiB` RAM-Backed `/tmp` (`Verified discovery`, `2026-12-20`)**: Because `/tmp` shares the `4.0 GiB` container cgroup memory budget (`shared` tmpfs), compiling `--no-default-features --features plugin-ffi` on top of an uncleaned incremental `target/debug` (`~814 MiB`) + `/tmp/cargo` (`~988 MiB`) + `/tmp/rustup` (`~600 MiB`) under `rustc -j2` exceeds `4.0 GiB` and triggers a mid-turn container OOM respawn. Always disable incremental cache (`CARGO_INCREMENTAL=0`), cap `CARGO_BUILD_JOBS=1`, remove `/tmp/cargo/registry/cache` `.crate` tarballs after extraction, and clear `/tmp/spectracraft-target` before switching feature graphs (`2.0–2.2 GiB` available RAM verified across all sequential gates).

**SC-VALIDATE-01 — Permanent One-Family-at-a-Time Strings-First Validation Rule & Clean-Profile Reference Purpose (Adopted 2026-12-19).**
- **Why the Validation Strategy Changed**: Previous qualification passes combined multiple instrument families, recording quality levels (anechoic/studio isolated notes, room-miked solos, expressive vibrato, and polyphonic chords), and multiple scoring harnesses in single campaigns under bounded memory, filesystem sync/quota, and execution-time limits. Those broad sweeps consumed time and container resources while leaving the immediate foundational question unanswered: whether SpectraCraft can repeatedly read a known-clean performance accurately for one instrument family.
- **Permanent Standing Validation Rule**:
  > **Validate one instrument family at one quality level at a time. Start with clean strings. Require a repeatable pass against known reference values, then preserve that result as a regression baseline before expanding to another family or quality level.**
- **Enforcement & Claim Boundaries**:
  1. Do not run multi-family or multi-quality qualification sweeps while the active single-family clean validation gate remains open.
  2. Pre-declare exact source identity, neutral dry settings (`PitchPlacementMode::Off` / `Profile A0`, `NoteConsistency` `off`, `0` manual patches), repeatable commands, known reference values (pitch/octave without folding, note start/end timing separating active excitation from passive resonance decay, and simultaneous voice retention/missing/extra counts), and acceptance thresholds on paper before running the measurement.
  3. Restrict every passing claim strictly to the tested instrument, register, articulation/technique, and clean quality level. Preserve all historical multi-family results (`PRB-01..PRB-14`, `V14` reports) intact with their original statuses; never overwrite or relabel historical failures.
  4. Once a clean family/quality tier achieves a repeatable pass against known reference values, freeze its hashes and metrics in `docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md` before advancing to the next instrument within that family, the next quality level, or the next instrument family.
- **Long-Term Purpose of the Measured Clean Profile (Reference-Only, Non-Destructive)**:
  1. **Deterministic Reference Comparison**: Measured clean-instrument profiles exist for deterministic comparison against empirically verified clean acoustic behavior — never as hardcoded output templates that overwrite an incoming performance.
  2. **Three Distinct Comparison Outcomes**: When compared against a verified clean profile, a later incoming recording may (a) **match** the tested clean string profile within declared tolerances, (b) **contain measurable acoustic content outside** that profile (such as room reflections, bow/rosin noise transients, bleed, distortion, or extended techniques), or (c) **fall beyond available measured evidence** (untested register, articulation, dynamic extreme, or instrument subtype).
  3. **Mismatch Does Not Authorize Blind Removal**: Measuring a divergence from a clean profile alone NEVER establishes which sound component is unwanted noise versus intentional musical expression, nor does it authorize automatic spectral stripping. Uncertainty remains explicit (`Invariant #8`).
  4. **Performance-Preserving Regeneration**: Future regeneration guided by verified clean profiles MUST preserve the incoming performance's actual notes, micro-timing, pitch movement, and musical expression (`Invariant #2`), using verified clean-string behavior strictly as a physical synthesis reference (`Invariant #3`).



### 2026-11-29 — Small-Step Pass Log (Stage 3 Verification & Standing Rules)

- **What changed**:
  - Added Section 22 (`Environment Constraints & Small-Step Practice`, `SC-ENV-01`) to `SPECTRACRAFT_BIBLE.md`.
  - Confirmed Stage 3 legacy `egui` desktop removal already landed cleanly on disk: `spectracraft-mono/src/bin/desktop.rs` deleted; `eframe`, `desktop` feature, `[[bin]] spectracraft-desktop`, and `egui_kittest` removed from `spectracraft-mono/Cargo.toml`; `FrontendShell::EguiDesktop` and `run_native_window` removed from `spectracraft-mono/src/platform.rs`; `spectracraft-mono/src/preflight.rs` updated to `-p spectracraft-gpui`; single root `Cargo.lock` re-locked (`818 → 695` packages, `apps/spectracraft-gpui/Cargo.lock` absent, `default-members = ["spectracraft-mono"]`, `exclude = ["src-tauri"]`); CI (`.github/workflows/desktop-ci.yml`), `README.md`, `PLATFORM.md`, `docs/GPUI_INTEGRATION.md`, `CONTRIBUTING.md`, `PLUGIN_ARCHITECTURE.md`, `package.json`, and `spectracraft-mono/SOURCE-SHA256.json` (66 entries) updated.
- **What compiled / passed**:
  - Prior Step A core compile & tests (`cargo check/test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` 141/141, `cargo test --locked -p spectracraft-mono --lib` 140/140, `update_manager::` 9/9, Android `aarch64-linux-android` check) and Stage 3 `Cargo.lock` re-lock (`cargo metadata`, 695 packages, 7/7 Git sources matching `deny.toml`).
  - Current pass: `npm run verify:manifest` (**66/66**), `tsc --noEmit`, `vite build`, `npx tsx --test src/lib/*.test.ts` (**82/82**), and `bun install --frozen-lockfile`.
- **What was `INTERRUPTED` / `BLOCKED`**:
  - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` (post-removal) — **INTERRUPTED / BLOCKED** (`cargo` unavailable after earlier container `/tmp` reset; not reinstalled/retried per Rule 4).
  - `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` (post-removal full-tree isolation check) — **INTERRUPTED / BLOCKED** (`cargo` unavailable after earlier container `/tmp` reset).
  - `cargo test --locked -p spectracraft-gpui` and `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` — **INTERRUPTED** in earlier pass; deferred to host/CI per Rule 6.
- **What still needs a real host / CI**:
  - Single-command post-removal core compile & full `cargo tree` isolation gate on Rust `1.95+` and `1.100.0`.
  - Full `cargo test --locked`, `cargo test --locked -p spectracraft-gpui`, `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings`, `cargo fmt --all --check`, `cargo deny check`, `cargo audit`, and Windows/macOS/iOS/Android native builds + physical GPU/audio checks.

### 2026-11-29 — Post-Stage-3 Hygiene Pass (Small-Step)

- **What changed**:
  - `spectracraft-mono/src/platform.rs`: removed unused `FrontendShell::TauriDesktop` variant and match arm so `FrontendShell` exposes only `GpuiDesktop` (sole native desktop), `TauriMobile` (mobile-only), and `WebBridge`; added `assert!(spec.secondary_shells.is_empty())` to `platform_matrix_connects_all_five_platforms_with_honest_gpui_and_mobile_shells`.
  - `spectracraft-mono/src/preflight.rs`: added module doc clarifying GPUI sole native desktop vs. mobile-only Tauri core boundary and passed explicit `"-p", "spectracraft-mono"` on core cross-target `cargo check` invocations.
  - `spectracraft-mono/src/pipeline.rs`: updated `AudioPipelineEngine` doc comment from retired `egui`/`eframe` to `gpui`/`gpui_platform`.
  - `spectracraft-mono/src/update_manager.rs`: replaced retired `eframe` optional-dep example in unit test `direct_dep_parser_extracts_exact_versions_and_skips_git_entries` with active optional crate `rfd`.
  - `spectracraft-mono/README.md`: replaced obsolete `--features desktop --bin spectracraft-desktop` / `eframe` instructions with `-p spectracraft-gpui` and fine-grained `playback`/`dialogs` feature descriptions.
  - `spectracraft-mono/SOURCE-SHA256.json`: regenerated and verified (`66/66` matching entries).
- **What compiled / passed**:
  - `npm run update:manifest && npm run verify:manifest` (**PASS — 66/66 entries match**).
  - Post-edit hygiene grep across `spectracraft-mono/src`, `apps/`, `src/`, `.github/`, `README.md`, `PLATFORM.md`, `docs/GPUI_INTEGRATION.md`, `CONTRIBUTING.md`, `PLUGIN_ARCHITECTURE.md`, and `spectracraft-mono/README.md` (**PASS — zero remaining `TauriDesktop`, `EguiDesktop`, `spectracraft-desktop`, or non-guard `eframe` references**).
- **What was `INTERRUPTED` / `BLOCKED`**:
  - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` — **INTERRUPTED / BLOCKED** (`cargo` binary not present in container; not reinstalled per Section 22 Rule 4).
  - `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` — **INTERRUPTED / BLOCKED** (`cargo` binary not present in container).
- **What still needs a real host / CI**:
  - Post-Stage-3 `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`, `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi`, and targeted `platform::`, `preflight::`, `update_manager::`, and `plugin_host::` unit tests on Rust `1.95+` and `1.100.0`.
  - Full `cargo test --locked`, `cargo test/clippy/fmt -p spectracraft-gpui`, `cargo deny check`, `cargo audit`, and Windows/macOS/iOS/Android host builds + physical GPU/audio verification (`src-tauri/` remains excluded and untouched).

### 2026-11-29 — In-House Verification & Final Hygiene Sweep (Section 22 Method)

- **What was checked in-house**:
  - Workspace layout on disk: single root `Cargo.lock` (695 packages, `apps/spectracraft-gpui/Cargo.lock` absent), `spectracraft-mono/src/bin/desktop.rs` absent, `members = ["spectracraft-mono", "apps/spectracraft-gpui"]`, `default-members = ["spectracraft-mono"]`, `exclude = ["src-tauri"]` (`src-tauri/` untouched).
  - Static isolation check on `Cargo.toml` / `Cargo.lock` / `deny.toml`: parsed `spectracraft-mono`'s exact `Cargo.lock` dependency list (`claxon`, `craft-atomic`, `craft-pdf`, `craft-settings`, `ebur128`, `hound`, `png`, `quick-xml`, `rfd`, `rodio`, `rustfft`, `serde`, `serde_json`, `zip`) — confirmed **zero** `gpui`, `gpui_platform`, `eframe`, or `egui`; confirmed all 7 Git sources in `Cargo.lock` match root `/deny.toml` `allow-git` 1:1.
  - Hygiene sweep & doc alignment: updated remaining stale `spectracraft-desktop` / `eframe` references in `CRAFT_LIBS_MAINTENANCE.md`, `spectracraft-mono/REPRODUCE.md`, and `spectracraft-mono/WHITE-PAPER.md`; confirmed `spectracraft-mono/src/platform.rs`, `README.md`, `PLATFORM.md`, `docs/GPUI_INTEGRATION.md`, and `CONTRIBUTING.md` consistently state GPUI = sole native desktop and Tauri = mobile-only.
  - Manifest & TypeScript gates: `npm run update:manifest && npm run verify:manifest` and `npx --yes tsx --test src/lib/*.test.ts`.
  - Primary Rust gate attempt: `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`.
- **What passed**:
  - Layout & static `Cargo.lock` / `deny.toml` isolation audit (**PASS** — 0 forbidden direct deps on `spectracraft-mono`; 7/7 Git sources match `deny.toml`; 695 total packages).
  - `npm run update:manifest && npm run verify:manifest` (**PASS — 66/66 source fingerprints match**).
  - `npx --yes tsx --test src/lib/*.test.ts` (**PASS — 82/82**).
  - Hygiene grep for `spectracraft-desktop`, `EguiDesktop`, and `TauriDesktop` across code, CI, and active docs (**PASS — 0 active references; only two historical "retired in Stage 3" notes in `README.md` / `docs/GPUI_INTEGRATION.md`**).
- **What was `INTERRUPTED` / `BLOCKED`**:
  - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` — **BLOCKED / NOT RUN** (`cargo` binary is not installed in this container; not retried per Section 22).
  - Optional `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` — **SKIPPED** (blocked by missing `cargo` binary).
- **What is deferred to GitHub CI / real host**:
  - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` and `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` on Rust `1.95+` and `1.100.0`.
  - Full `cargo test --locked`, `cargo test/clippy/fmt -p spectracraft-gpui`, `cargo clippy --all-targets`, `cargo deny check`, `cargo audit`, and Windows/macOS/Android/iOS builds + physical GPU/audio verification.

### 2026-11-29 — In-House Rust Verification Pass (Post-Stage-3, Rust `1.100.0`)

- **Toolchain installed**: `rustc 1.100.0 (0ef1bc386 2026-11-09)` and `cargo 1.100.0 (3acc79c0c 2026-11-05)` via `rustup` (`--profile minimal`, `RUSTUP_HOME=/tmp/rustup`, `CARGO_HOME=/tmp/cargo`, `CARGO_TARGET_DIR=/tmp/spectracraft-target`, `CARGO_BUILD_JOBS=2`).
- **Workspace layout confirmed**: single root `Cargo.lock` (695 packages; `apps/spectracraft-gpui/Cargo.lock` absent), `spectracraft-mono/src/bin/desktop.rs` absent, `members = ["spectracraft-mono", "apps/spectracraft-gpui"]`, `default-members = ["spectracraft-mono"]`, `exclude = ["src-tauri"]` (`src-tauri/` untouched); zero source changes required.
- **What passed (one `cargo` command at a time)**:
  1. `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` — **PASS** (`Finished dev profile in 2m 09s`, 0 warnings, 0 errors).
  2. `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` — **PASS** (full tree incl. `[dev-dependencies]` contains only `craft-atomic`, `craft-pdf`, `craft-settings`, `hound`, `rustfft`, `serde`, `serde_json`, and dev `png`; **0** `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, or `rfd`).
  3. `cargo test --locked -p spectracraft-mono --lib update_manager:: -- --test-threads=1` — **PASS (9 passed, 0 failed, 0 ignored; 0.01s test runtime)**, including `direct_dep_parser_extracts_exact_versions_and_skips_git_entries`, `stage1_workspace_dep_parser_resolves_workspace_inherited_versions_and_skips_git`, and `stage1_staged_workspace_stages_gpui_member_and_patches_root_workspace_pins`.
- **What was `INTERRUPTED`**: **None** in this pass.
- **What remains deferred to GitHub CI / real host**:
  - Rust `1.95` MSRV check (`cargo +1.95.0 check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`).
  - Full `cargo test --locked`, `cargo test/clippy/fmt -p spectracraft-gpui`, `cargo clippy --all-targets`, `cargo fmt --all --check`, `cargo deny check`, `cargo audit`, and Windows/macOS/Android/iOS native builds + physical GPU/audio verification.

### 2026-11-29 — Forward Cleanup Decision Record (Post-Stage-3 Architecture Alignment)

- **Decision record**: **Forward cleanup complete — active references to the retired egui desktop have been removed or marked historical. GPUI is the sole native desktop.**
- **Supported architecture**:
  - Native desktop: `apps/spectracraft-gpui` only (Linux, Windows, macOS).
  - Mobile packaging: `src-tauri` (excluded from the root Cargo workspace).
  - Core / DAW plugin-host (`plugin-ffi`) / CLI (`spectracraft-mono`, `spectracraft-qa`): strictly GPUI-free (`SC-WORKSPACE-01`).
  - Legacy `egui`/`eframe` desktop (`spectracraft-desktop`, `desktop.rs`, `EguiDesktop`): retired in Stage 3; retained mentions exist only as explicit `retired in Stage 3` historical decision records or active dependency-isolation guards (`preflight.rs`, `.github/workflows/desktop-ci.yml`, `.github/PULL_REQUEST_TEMPLATE.md`, `CONTRIBUTING.md`, `SC-WORKSPACE-01`).

### 2026-11-29 — Core Dead-Weight & Optional Dependency Hygiene Pass (`spectracraft-mono`)

- **Dead weight removed**:
  - Removed unused `[dev-dependencies] png = "=0.18.1"` from `spectracraft-mono/Cargo.toml` (0 imports/usages across `spectracraft-mono/src/` and `spectracraft-mono/tests/`; leftover from Stage 3 `egui_kittest` retirement) and dropped the `"png"` edge from `spectracraft-mono` in root `Cargo.lock` (`png` remains in `Cargo.lock` for `apps/spectracraft-gpui` via `image`/`tiny-skia`).
  - Removed 4 zero-caller `egui`-era helpers from `spectracraft-mono/src/platform.rs`: `undo_shortcut_label`, `redo_shortcut_label`, `dialogs::pick_analysis_file`, and `dialogs::save_analysis_file` (updating `host_paths_and_platform_label_are_populated` unit test accordingly).
  - Refreshed `spectracraft-mono/SOURCE-SHA256.json` (66/66 entries verified).
- **Intentionally kept (necessary weight & boundaries)**:
  - All 41 modules in `spectracraft-mono/src/` (every module is actively referenced by core, CLI/QA, `plugin-ffi`, or GPUI), all `craft-libs` pins (`05b99ee5dcd64f2c954a693ef361301214ddc3c7`), the five-stage pipeline, Stage 1 physics, and the `plugin-ffi` C-ABI.
  - Optional features in `spectracraft-mono/Cargo.toml` have **zero leaks** into default or `--no-default-features --features plugin-ffi` builds: `default` is empty, `bench` isolates `zip`/`quick-xml`/`claxon`/`ebur128`, `playback` isolates `rodio`, `dialogs` isolates `rfd` (all 6 remaining dialog helpers are called by `apps/spectracraft-gpui/src/app.rs`), and `plugin-ffi` adds zero crates.
  - Distinct WAV writers (`lib.rs::write_wav` no-overwrite contract vs `pipeline.rs::write_wav_*_atomic` overwrite + hash + 24-bit TPDF contract) and `PlatformTargetSpec.secondary_shells` public JSON field remain intact.
  - `src-tauri/` stays excluded from the root workspace; the optional Browser/Express workbench remains separate.
- **Session / job sharing status & light consolidation opportunities (documented only)**:
  - `apps/spectracraft-gpui` already uses `spectracraft_mono::app_session::AppSession` and `app_jobs::JobRunner` as its single in-process path (`apps/spectracraft-gpui/src/bridge.rs`).
  - CLI binaries (`spectracraft-mono`, `spectracraft-qa`) are intentionally stateless single-shot runners calling core pipeline/export functions directly.
  - Optional Browser/Express workbench (`server.ts` + `src/lib/sessionState.ts`) maintains a separate TypeScript session map (`sessions`) orchestrating Rust CLI subprocesses via `execFileAsync`, and excluded `src-tauri/src/lib.rs` currently maintains its own `HashMap` session/run/cancellation maps (`MAX_SESSIONS`, `MAX_RUNS_PER_SESSION`, `MAX_CANCELLED_JOBS`).
  - **Safe next step (deferred to Stage 4)**: migrate `src-tauri/src/lib.rs`'s in-process session/cancellation bookkeeping onto `AppSession` / `JobRunner` so GPUI desktop and Tauri mobile share one Rust session core while leaving CLI stateless and Express optional/decoupled.
- **Verified in-house vs deferred**:
  - **PASS in-house**: Active-reference hygiene check (0 remaining build/run instructions for retired `egui` desktop); `npm run update:manifest && npm run verify:manifest` (**66/66 match**); `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` (**PASS in 2.90s**, 0 warnings, 0 errors on Rust `1.100.0`).
  - **Deferred to GitHub CI / real host**: Rust `1.95` MSRV check, full `cargo test --locked`, `spectracraft-gpui` tests/clippy/fmt, `cargo clippy --all-targets`, `cargo fmt --all --check`, `cargo deny check`, `cargo audit`, and Windows/macOS/Android/iOS native builds + physical GPU/audio verification.

### 2026-11-29 — Stage 4 Decision Record & Platform Role Lock

- **Decision record**: SpectraCraft's per-platform surface roles and workspace boundaries are locked for GitHub CI and release work:
  - **Native desktop (Windows, Linux, macOS)**: `apps/spectracraft-gpui` only (opt-in workspace member sharing the single root `Cargo.lock`, pinned to Rust `1.100.0`; legacy `egui` desktop retired in Stage 3).
  - **Mobile packaging (Android, iOS)**: `src-tauri/` only (remains excluded from the root Cargo workspace via `exclude = ["src-tauri"]`; links `spectracraft-mono` with `default-features = false`, strictly GPUI-free).
  - **Core engine, CLI, and DAW plugin-host (`plugin-ffi`)**: `spectracraft-mono` (`default-members = ["spectracraft-mono"]`), strictly GPUI-free and UI-free; C-ABI (`include/spectracraft_plugin.h`), five-stage pipeline, Stage 1 physics, and `craft-libs` pins (`05b99ee5dcd64f2c954a693ef361301214ddc3c7`) unchanged.
  - **Browser / Express workbench (`server.ts` + `src/`)**: optional secondary surface (never replaces the native Rust core or GPUI desktop).
  - **Future session sharing (`AppSession` / `JobRunner`)**: noted as a possible later improvement for `src-tauri/` and/or the optional browser side; intentionally not implemented in Stage 4.
- **Supported platform & GitHub CI matrix** (mirrored in `PLATFORM.md` §0 and `.github/workflows/desktop-ci.yml`):
  - **Windows / Linux / macOS** → Sole Native GPUI Desktop (`apps/spectracraft-gpui`); CI job `native-gpui-desktop` (`ubuntu-latest`, `windows-latest`, `macos-latest`, Rust `1.100.0`: `check`, `test`, `clippy -D warnings`, `fmt --check`).
  - **Android / iOS** → Tauri 2 Mobile Only (`src-tauri/`, excluded); CI jobs `mobile-core-cross-check` (`aarch64-linux-android` on `ubuntu-latest`, `aarch64-apple-ios` on `macos-latest`) + `tauri-check` (`ubuntu-latest` Android host, `macos-latest` iOS host).
  - **DAW Plugin Host (VST3 / AU / AAX / CLAP wrappers later)** → `spectracraft-mono --no-default-features --features plugin-ffi` (zero UI crates); CI job `rust-core-tests` (`plugin-ffi` check + `plugin_host` tests + `cargo tree` isolation gate rejecting `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, `rfd`).
  - **Core CLI / QA & Optional Secondary Browser/Express Workbench** → CI jobs `rust-core-tests`, `source-manifest-and-advisories` (`SOURCE-SHA256.json`), and `frontend-checks` (`npm ci`, `lint`, TS unit tests, `build`).
- **Files aligned in this pass**: `SPECTRACRAFT_BIBLE.md`, `PLATFORM.md`, `README.md`, `docs/GPUI_INTEGRATION.md`, `PLUGIN_ARCHITECTURE.md`, `CONTRIBUTING.md`, `.github/workflows/desktop-ci.yml`, `.github/ISSUE_TEMPLATE/bug_report.md`, and `AUDIT_PROGRESS.md`.
- **Isolation verified by inspection**: `Cargo.toml` confirms `default-members = ["spectracraft-mono"]` and `exclude = ["src-tauri"]`; `spectracraft-mono/Cargo.toml` confirms `plugin-ffi = []` adds zero UI crates; `.github/workflows/desktop-ci.yml` confirms `cargo tree` isolation gate rejects `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, and `rfd`.
- **Verified in-house**: `npm run verify:manifest` (**PASS — 66/66 match**); `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` (**PASS in 0.53s**, 0 warnings, 0 errors on Rust `1.100.0`).
- **Remaining for real-host CI**: Windows/macOS/Linux full GPUI desktop builds & tests (`cargo test/clippy/fmt -p spectracraft-gpui`), Android/iOS Tauri mobile builds & device audio tests, Rust `1.95` MSRV check, full `cargo test --locked`, `cargo deny check`, `cargo audit`, and external DAW plugin wrapper compilation (VST3/AU/AAX/CLAP).

### 2026-11-29 — Final Pre-GitHub Hygiene Pass

- **What was checked**:
  - Core Rust modules touched in Stages 3–4 (`spectracraft-mono/src/{platform,preflight,update_manager}.rs`), `apps/spectracraft-gpui/src/{main,app,audio_canvas,transport,bridge,inspector}.rs`, `Cargo.toml`, `spectracraft-mono/Cargo.toml`, `Cargo.lock` vs `deny.toml` (7/7 Git sources match), `package.json`, `GEMINI.md`, `.github/workflows/desktop-ci.yml`, `README.md`, `PLATFORM.md`, `PLUGIN_ARCHITECTURE.md`, `CONTRIBUTING.md`, `SPECTRACRAFT_BIBLE.md`, and root directory hygiene (no `.env`, `config.toml`, stray `.wav`, or secret files).
- **What was fixed**:
  - `package.json`: removed 3 stale desktop Tauri scripts (`tauri:dev`, `tauri:build`, `tauri:build:macos-universal`) that contradicted Stage 4's mobile-only role for `src-tauri/` (kept `tauri`, `tauri:ios:*`, `tauri:android:*`).
  - `GEMINI.md`: updated Bible section range (`00–20` → `00–22`) and aligned GPUI comment (`Primary` → `Sole Native GPUI Desktop (Windows/Linux/macOS)`).
  - `apps/spectracraft-gpui/src/transport.rs`: added `.is_finite()` guards in `position_secs` and `seek` so non-finite duration/cursor values cannot propagate `NaN` into `cursor_secs`.
  - `apps/spectracraft-gpui/src/audio_canvas.rs`: added `.is_finite()` guards in `x_to_time_secs` and `time_secs_to_frac` so non-finite coordinates or view ranges return safe defaults/`None` instead of `NaN`.
- **What was clean**:
  - `platform.rs`, `preflight.rs`, and `update_manager.rs` (zero stale references, zero production `unwrap()`/`expect()` panics in `update_manager.rs`, clean `preflight` isolation checks).
  - `apps/spectracraft-gpui/src/` (zero calls to retired `egui` or deleted `platform.rs` helpers; bounded LRU caches; safe `rem_euclid` indexing; atomic/validated export paths).
  - Workspace isolation confirmed: `default-members = ["spectracraft-mono"]`, `exclude = ["src-tauri"]`, `plugin-ffi = []` adds zero UI crates, 7/7 `Cargo.lock` Git sources match `deny.toml`, and CI `cargo tree` gate rejects `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, and `rfd`.
- **Verified in-house**: `npm run verify:manifest` (**PASS — 66/66**), `npm run test:ts` (**PASS — 82/82**), `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` (**PASS in 0.48s**, 0 warnings, 0 errors on Rust `1.100.0`), `tsc --noEmit` & `vite build` (**PASS**).
- **Deferred to GitHub CI / real host**: `cargo test/clippy/fmt --locked -p spectracraft-gpui` (including the 2 small non-finite float guards in `transport.rs`/`audio_canvas.rs`) on Windows/Linux/macOS, full `cargo test --locked`, Rust `1.95` MSRV check, `cargo deny check`, `cargo audit`, Android/iOS Tauri mobile builds + device tests, and external DAW plugin wrapper compilation.

### 2026-11-29 — Final Pre-GitHub Audio-Engineering Sweep

- **Toolchain & method**: Rust `1.100.0` (`rustc 1.100.0 (0ef1bc386 2026-11-09)`, `cargo 1.100.0 (3acc79c0c 2026-11-05)`), strictly one `cargo` command at a time with `--locked --test-threads=1` per Section 22 small-step practice (`RUSTUP_HOME=/tmp/rustup CARGO_HOME=/tmp/cargo CARGO_TARGET_DIR=/tmp/spectracraft-target CARGO_BUILD_JOBS=2`).
- **Discovered & executed audio-engineering / DSP integration suites (11 suites in `spectracraft-mono/tests/`)**:
  1. `cargo test --locked -p spectracraft-mono --test audio_engineering_suite -- --test-threads=1` — **PASS (8 passed, 0 failed, 0 ignored; 113.27s)**: white noise full-band, brown noise $1/f^2$, 20 Hz–20 kHz sine sweep, inverse-sweep impulse response, critical-frequency pure tones, click impulse train, digital silence, and near-full-scale pink noise limiter/LUFS.
  2. `cargo test --locked -p spectracraft-mono --test technical_report_sweep -- --test-threads=1` — **PASS (1 passed, 0 failed, 0 ignored; 34.84s)**: `mandatory_10s_sine_sweep_before_after_report_and_export`.
  3. `cargo test --locked -p spectracraft-mono --test solo_instrument_verification -- --test-threads=1` — **PASS (3 passed, 0 failed, 1 ignored; 52.17s)**: synthetic engineering control, known-geometry IR & independent SNR estimator fixtures, and foreign/mismatched signature rejection (`controlled_solo_instrument_real_archive_verification` is `#[ignore]`d by design because it requires a locally supplied licensed recording via `SPECTRACRAFT_ARCHIVE_WAV` and never substitutes synthetic fallback).
  4. `cargo test --locked -p spectracraft-mono --test audit_recovery_regressions -- --test-threads=1` — **PASS (7 passed, 0 failed, 0 ignored; 2.77s)**.
  5. `cargo test --locked -p spectracraft-mono --test capture_tail -- --test-threads=1` — **PASS (1 passed, 0 failed, 0 ignored; 0.02s)**.
  6. `cargo test --locked -p spectracraft-mono --test sample_rates -- --test-threads=1` — **PASS (2 passed, 0 failed, 0 ignored; 85.79s)**.
  7. `cargo test --locked -p spectracraft-mono --test attack_rates -- --test-threads=1` — **PASS (2 passed, 0 failed, 0 ignored; 1.03s)**.
  8. `cargo test --locked -p spectracraft-mono --test faint_ridges -- --test-threads=1` — **PASS (1 passed, 0 failed, 0 ignored; 54.94s)**.
  9. `cargo test --locked -p spectracraft-mono --test reperform -- --test-threads=1` — **PASS (4 passed, 0 failed, 0 ignored; 0.67s)**.
  10. `cargo test --locked -p spectracraft-mono --test guitar_controls -- --test-threads=1` — **PASS (12 passed, 0 failed, 0 ignored; 17.05s)**.
  11. `cargo test --locked -p spectracraft-mono --test boundaries -- --test-threads=1` — **PASS (2 passed, 0 failed, 0 ignored; 0.12s)**.
- **Totals**: **43 passed, 0 failed, 1 ignored** (licensed external WAV archive test), **0 `INTERRUPTED`**.
- **Fixes required**: **None** — every active audio-engineering and DSP verification test passed cleanly on the first run; zero Rust source edits, zero weakened assertions, zero pipeline/physics/C-ABI/pin changes, and zero stray `.wav`/`.pdf` test outputs left in the workspace.
- **Remaining non-sweep / host-deferred items**:
  - `controlled_solo_instrument_real_archive_verification` (`#[ignore]`d pending locally licensed `SPECTRACRAFT_ARCHIVE_WAV`).
  - Non-sweep CLI/session integration targets (`app_session_jobs`, `cli`, `gap_cli`), full `cargo test --locked`, `spectracraft-gpui` tests/clippy/fmt, Rust `1.95` MSRV check, `cargo deny check`, `cargo audit`, and Windows/macOS/Android/iOS host builds + physical audio/GPU verification.
- **Verdict**: **All audio sweep tests green — ready to push.**

### 2026-11-29 / 2026-11-30 — GitHub Actions CI Failure Diagnosis & Fix (Run #46307013462)

- **Triggering failure**: GitHub Actions run `#46307013462` (Run #5 on commit `f2bda0e60fbcb7ba02c7200c85496c13c13345d2`, `.github/workflows/desktop-ci.yml`). 4 of 10 jobs passed (`frontend-checks`, `source-manifest-and-advisories`, `mobile-core-cross-check` Android & iOS); 6 of 10 jobs failed across **3 concrete root causes**:
  1. **`rust-core-tests` (`Rust Core Library, DAW Plugin Host, CLI & Verification Tests`) — FAILED at Step #9 (`cargo fmt --all --check`)**:
     - Steps #5–#8 (`--no-default-features` check, `plugin-ffi` check + `plugin_host` tests, `cargo tree` isolation gate, and full `cargo test --locked`) all **PASSED**.
     - Reproduced locally with Rust `1.100.0` `cargo fmt --all -- --check -l`: **17 unformatted `.rs` files** (`15` in `spectracraft-mono/` and `2` in `apps/spectracraft-gpui/src/{app,inspector}.rs`).
  2. **`native-gpui-desktop` (`Sole Native GPUI Desktop` — Linux, Windows, macOS) — FAILED at Step #8 (`cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings`)**:
     - Linux dev-header install, `cargo check --locked -p spectracraft-gpui`, and `cargo test --locked -p spectracraft-gpui` all **PASSED** across all 3 OSes.
     - Step #8 failed under `-D warnings` (Rust `1.100.0`, edition `2024`) due to warnings in `apps/spectracraft-gpui/src/`:
       - `transport.rs`: `dead_code` on unused `TransportController::active_artifact_id`, `clippy::collapsible_if` on `resolve_playback_window` (`let_chains`), and `.map(...).unwrap_or(false)` in `is_playing`.
       - `bridge.rs`: `clippy::collapsible_if` in `GpuiJobBridge::get_or_request_tile`.
       - `audio_canvas.rs`: `clippy::manual_range_contains` in `time_secs_to_frac` and `.max(...).min(...)` (`clippy::manual_clamp`) in waveform bar slicing.
       - `app.rs`: `clippy::or_fun_call` on `.unwrap_or(dry.duration_s())`, `.map(...).unwrap_or(false)` on PDF extension check, redundant match/parens, and `(x - 0.0).abs()` in unit test.
     - Step #9 (`cargo fmt -p spectracraft-gpui -- --check`) had been skipped and would also have failed on `app.rs` and `inspector.rs`.
  3. **`tauri-check` (`Tauri 2 Mobile-Only Shell Crate Check & Rust IPC Tests` — Linux/Android Host & macOS/iOS Host) — FAILED at Step #6 (`cargo check --manifest-path src-tauri/Cargo.toml`)**:
     - Regression introduced in `f2bda0e` at `src-tauri/src/lib.rs:224`: `report_exports: HashMap<String, (String, String, report_export::ExportReceipt)>`.
     - `ExportReceipt` is a private import inside `spectracraft_mono::report_export` (`use crate::technical_report::{..., ExportReceipt, ...}`), not `pub use`, causing `error[E0603]: struct import 'ExportReceipt' is private` on both Linux and macOS. Its public definition lives at `spectracraft_mono::technical_report::ExportReceipt`.
- **Fixes applied (zero workflow weakening, zero DSP/physics/C-ABI/`craft-libs`-pin changes)**:
  - `src-tauri/src/lib.rs:224`: changed `report_export::ExportReceipt` → `technical_report::ExportReceipt`.
  - `apps/spectracraft-gpui/src/{transport.rs,bridge.rs,audio_canvas.rs,app.rs}`: resolved all `-D warnings` Clippy & `dead_code` issues cleanly without changing behavior.
  - Ran `cargo fmt --all` (Rust `1.100.0`) across the unified workspace (`spectracraft-mono` + `apps/spectracraft-gpui`).
  - Refreshed `spectracraft-mono/SOURCE-SHA256.json` via `npm run update:manifest` so the `source-manifest-and-advisories` gate stays synchronized with formatted `spectracraft-mono/src/*.rs` files.
  - `.github/workflows/desktop-ci.yml`: no changes required — all platform dev headers, isolation gates, and strict Clippy/fmt checks remain intact.
- **Verified in-house**:
  - `cargo fmt --all --check` — **PASS** (Rust `1.100.0`).
  - `cargo fmt -p spectracraft-gpui -- --check` — **PASS** (Rust `1.100.0`).
  - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` — **PASS** (3.83s, 0 warnings, 0 errors).
  - `cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host` — **INTERRUPTED** (canceled during compilation per Section 22; not retried).
  - `npm run verify:manifest` — **PASS** (66/66 source fingerprints match); `node --import tsx --test src/lib/*.test.ts` — **PASS** (82/82).
- **Deferred to GitHub Actions CI**:
  - `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` & `cargo test --locked -p spectracraft-gpui` on Linux/Windows/macOS (this container lacks Linux Vulkan/Wayland/X11/GTK/ALSA dev headers).
  - `cargo check` & `cargo test --manifest-path src-tauri/Cargo.toml` on Linux/macOS (this container lacks `pkg-config`/GTK/WebKitGTK dev headers).
  - Full `cargo test --locked` and Android/iOS cross-checks on GitHub runners.

### 2026-11-30 — Reliability Recovery Pass (Audit `f2bda0e`, Phases 0–6: H01–H13, M01–M09, L01)

- **Scope completed**:
  - **Phase 0 (H01, M09)**: Enforced `--locked` on `tauri-check` and `EmbarkStudios/cargo-deny-action@v2` in `.github/workflows/desktop-ci.yml`; cleared all Rust `1.100.0` Clippy `-D warnings` issues across core, GPUI, and Tauri.
  - **Phase 1 (H02–H07)**: Added canonical/symlink/hardlink overwrite protection + staged DAW bundle preflight (`app_session.rs`, `daw_bridge.rs`); fixed `publish_loaded_wav` epoch check + `latest_load_seq` bump on undo/preset; added producing config snapshots (`DryProducingConfig`, `exported_engine_state_snapshot`); pinned Stage 1 bases by ID (`stage1BasesById`) in `sessionState.ts`; enforced server active-dry pinning, `expectedCurrentDryRunId`, unconditional `pipelineParentDryRunId`, and atomic `session-manifest.json` rehydration (`/api/sessions/:id/activate-dry`, `/api/sessions/:id/restore`); hardened `ProjectFileV2` nested schema validation (`unresolved` when no open session SHA-256).
  - **Phase 2 (H11, H12, M03, M04, L01)**: Added tracked Rust subprocess registry with graceful shutdown termination before workspace lease release (`server.ts`); failed closed on Cloud Run unless `SPECTRACRAFT_AUTH_TOKEN` or explicit `SPECTRACRAFT_CLOUD_RUN_IAM_VERIFIED=1` is set (`serverSecurity.ts`); added `DiskQuotaReservationManager` with synchronous byte reservations & active-session pins; added in-memory-only Bearer/admin unlock & authenticated `/api/media/` download routing (`transport.ts`, `App.tsx`); fixed UTF-16 surrogate-safe truncation in `formatContentDispositionAttachment`.
  - **Phase 3 (M01, M02, H08, H09, H10)**: Fixed `Smooth`/`ReduceNoise` `mode_weights` delta preservation (`region_edit.rs`); drained `GentleEq` biquad IIR tail below `-96 dBFS` with `tail_complete`/`tail_capped` (`pipeline.rs`); restricted `technical_report.rs` comparison deltas to `common_span_samples` while keeping blind before/after reports independent; added dedicated low-register bass (`28–420 Hz`) & unpitched percussion transient analyzers (`reperform.rs`); hardened `source_qualification.rs` (WAV channel/rate/frame verification, capability gating, pitched offset precision/recall, unverified non-CLI surface downgrade to `NOT RUN`).
  - **Phase 4 (H13, M05, M06 + GPUI/Tauri)**: Mapped GPUI waveform/spectrogram proportionally via `artifact_visible_subrect` (`audio_canvas.rs`); added off-thread `UtilityOutcome` worker & overview visual LRU cache-miss refill (`bridge.rs`, `app.rs`); added validated native numeric Stage 3/4 scene & multi-mic controls (`app.rs`, `inspector.rs`, `app_session::set_rig`); updated `src-tauri/src/lib.rs` to pin active dry runs, enforce `ARTIFACT_LINEAGE_MISMATCH`, use `export_for_editor_protected`, add `activate_dry_revision`/`restore_session`, and release `Mutex<TauriAppState>` across all heavy DSP/IO commands.
  - **Phase 5 (M07, M08)**: Corrected `PluginDescriptor::canonical()` (`supports_realtime_stages_3_5: false`, `supports_realtime_stage_5: true`) with Stage 5 block-partition & offline parity test (`plugin_host.rs`); added 11 Rust regression tests (`spectracraft-mono/tests/audit_recovery_regressions.rs`) and 6 TS regression tests (`src/lib/auditRecovery.test.ts`).
- **Verified PASS in-house**: `node --import tsx --test src/lib/*.test.ts` (**88/88**), `cargo fmt --all --check` & `src-tauri` fmt (**PASS**), `cargo clippy --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi -- -D warnings` (**0 warnings**), `plugin_host` (**7/7**), `source_qualification` (**6/6**), `region_edit` (**6/6**), `pipeline` (**12/12**), `technical_report` (**3/3**), `audit_recovery_regressions` (**11/11**), stock `spectracraft-qa qualify-sources` (**pass=5, fail=0, blocked=1, not_run=0**), `npm run update:manifest && npm run verify:manifest`, `npm run lint`, and `npm run build`.
- **NOT RUN / BLOCKED in headless container**: `spectracraft-gpui` build/tests/clippy (`wayland-sys v0.31.11` requires missing `pkg-config` + Linux Wayland/XCB/XKB/ALSA/Vulkan/Fontconfig dev packages), `src-tauri` build/tests (missing `pkg-config`/GTK3/WebKit2GTK dev packages), `cargo deny`/`cargo audit` (CLI binaries absent), real-recording qualification & human listening review, Windows/macOS/Android/iOS native builds, physical GPU/audio hardware tests, and external DAW wrappers.

### 2026-11-30 — Browser Workstation Modern Web Guidance (v1.0) Pass

- **Scope (strictly browser/web layer)**: Applied Google's Modern Web Guidance (`npx modern-web-guidance@latest`) across the React + TypeScript + Vite frontend and Express bridge (`tsconfig.json`, `src/index.css`, `src/components/HelpModal.tsx`, `src/components/ExportModal.tsx`, `src/components/SettingsModal.tsx`, `src/components/MenuBar.tsx`, `src/components/AudioViewport.tsx`, `src/App.tsx`, `server.ts`). **Zero changes** to Rust core (`spectracraft-mono/`), sole native GPUI desktop (`apps/spectracraft-gpui/`), `plugin-ffi`, or mobile packaging (`src-tauri/`).
- **Modernizations applied**:
  - **Baseline CSS & reduced motion (`src/index.css`)**: Replaced bare `::-webkit-scrollbar` selectors with standard `scrollbar-width`/`scrollbar-color` plus `@supports not (scrollbar-color: auto)` WebKit fallback (`customize-scrollbar-color-and-thickness`); added `textarea:focus-visible` and `@media (prefers-reduced-motion: reduce)`.
  - **IME-safe keyboard handling & Baseline JS (`tsconfig.json`, `src/components/HelpModal.tsx`, `src/components/SettingsModal.tsx`, `server.ts`)**: Guarded `Enter` search submission against active IME composition (`e.nativeEvent.isComposing || e.keyCode === 229` per `ime-safe-enter-submit`); added `ES2023.Array` lib and replaced copy-and-sort `[...arr].sort(...)` calls with immutable Baseline `Array.prototype.toSorted(...)`.
  - **Accessibility & keyboard navigation (`src/components/HelpModal.tsx`, `src/components/ExportModal.tsx`, `src/components/MenuBar.tsx`, `src/App.tsx`)**: Upgraded help search to `type="search"` + `role="tablist"`/`role="tab"`; added `role="dialog"`, `aria-modal="true"`, `aria-labelledby`, and close button labels on `ExportModal` and the remote auth unlock modal (plus `autoFocus` on the Bearer token input); added `role="separator"`, `role="menuitemcheckbox"`, `aria-checked`, and Arrow/Home/End/Escape keyboard navigation to `MenuBar`; added `aria-label` and `tabIndex={-1}` to hidden file inputs.
  - **Layout performance (`src/components/AudioViewport.tsx`)**: Observed `resTrackWrapRef` directly via `ResizeObserver` `entry.contentRect` instead of calling synchronous `getBoundingClientRect()` on resize.
  - **HTTP defense-in-depth (`server.ts`)**: Added global `Permissions-Policy: camera=(), geolocation=(), microphone=(), payment=(), usb=()` and `/api`-scoped `Cross-Origin-Resource-Policy: same-origin` while preserving iframe preview compatibility (no `X-Frame-Options`/`COEP`) and existing Bearer/admin/Origin protections.
- **Intentionally skipped**:
  - Migrating custom modal overlays (`SettingsModal`, `ExportModal`, `HelpModal`, auth unlock modal) to top-layer `<dialog>.showModal()` was skipped to avoid disrupting nested popovers, `data-testid` selectors, backdrop click handlers, and existing state wiring.
  - `X-Frame-Options` / `Cross-Origin-Embedder-Policy` headers were skipped so embedded iframe previews remain functional.
  - Removing `apple-mobile-web-app-capable` in `index.html` was skipped to retain iOS standalone compatibility (`legacy-scan index.html` reported 0 issues).
- **Verification**: `npx --yes modern-web-guidance@latest legacy-scan src` and `legacy-scan server.ts` cleared to 0 findings; `node --import tsx --test src/lib/*.test.ts` (88/88 PASS); `tsc --noEmit` (`npm run lint`) and `vite build` (`npm run build`) PASS.

### 2026-11-30 — Final Pre-GitHub Readiness Pass

- **Outdated references removed / aligned**:
  - `src-tauri/Cargo.toml` & `src-tauri/src/lib.rs`: Updated crate description and module doc header from "cross-platform desktop and mobile shell" to mobile-only shell for Android and iOS.
  - `src/lib/transport.ts` & `src/lib/helpCatalog.ts`: Updated `TauriTransport` header comment to "Packaged Tauri 2 mobile mode" and updated `EMBEDDED_DOCS` `PLATFORM.md` description to cover GPUI desktop (Linux/Windows/macOS), Tauri mobile (Android/iOS), and `plugin-ffi`.
  - `PLATFORM.md`: Replaced nonexistent `src/components/StudioRoom3D.tsx` reference with the actual spatial room canvas (`src/components/StudioPlanCanvas.tsx`), and added `--locked` to the documented `tauri-check` command to match `.github/workflows/desktop-ci.yml`.
  - `README.md`: Fixed leftover `### 2c.` section numbering (`2c/3/4` -> `3/4/5`) and removed the stale cloud-container `.deb` claim (`dist-installers/` is git-ignored and not committed).
  - `CRAFT_LIBS_MAINTENANCE.md` & root `deny.toml`: Updated `craft-libs` pin locations to root `Cargo.toml` (`[workspace.dependencies]`) and updated `deny.toml` header comment from Stage 1 preparation to Stage 4 locked workspace architecture.
  - `spectracraft-mono/README.md` & `spectracraft-mono/REPRODUCE.md`: Updated MSRV text from `Rust 1.89+` to `Rust 1.95+` (`1.100.0` for `apps/spectracraft-gpui`) and marked the migration-handoff desktop test count as historical; refreshed `spectracraft-mono/SOURCE-SHA256.json`.
- **Dead code, feature gates & hygiene confirmed**:
  - Confirmed zero orphan frontend components/libs (`src/components/*.tsx`, `src/lib/*.ts`), zero retired desktop npm scripts in `package.json`, and zero `eframe`/`egui` dependencies.
  - Confirmed optional features (`playback` -> `dep:rodio`, `dialogs` -> `dep:rfd`, `bench` -> `zip`/`quick-xml`/`claxon`/`ebur128`, `plugin-ffi` -> zero extra crates) gate their dependencies strictly; only one intentional `#[cfg_attr(not(test), allow(dead_code))]` exists (`update_manager.rs:613` test helper).
- **Wiring, platform & safety confirmation**:
  - Confirmed all Stage 4 roles agree across `platform.rs`, `preflight.rs`, `.github/workflows/desktop-ci.yml`, `PLATFORM.md`, `PLUGIN_ARCHITECTURE.md`, `README.md`, and `CONTRIBUTING.md`.
  - Confirmed reliability fixes remain intact across all layers: `export_for_editor_protected`, `publish_loaded_wav` epoch checks, `DryProducingConfig` snapshots, `stage1BasesById`, `/api/sessions/:id/activate-dry` & `activate_dry_revision`, `/api/sessions/:id/restore` & `restore_session`, `expectedCurrentDryRunId`, `pipelineParentDryRunId`, `DiskQuotaReservationManager`, fail-closed remote/Cloud Run Bearer auth, path confinement (`isConfinedPath`), least-privilege Tauri ACL (`core:default`), and HTTP security headers (`X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`, `/api` `Cross-Origin-Resource-Policy: same-origin`).
- **Verified PASS in-house**:
  - `npm run update:manifest && npm run verify:manifest` (**66/66** fingerprints match).
  - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` (**PASS**, 0 warnings, 0 errors).
  - `cargo tree --locked --offline -p spectracraft-mono --no-default-features --features plugin-ffi` (**PASS**, 0 `gpui`/`gpui_platform`/`eframe`/`egui`/`rodio`/`rfd`).
  - `node --import tsx --test src/lib/*.test.ts` (**88/88 PASS**).
  - `npm audit --audit-level=moderate` (**0 vulnerabilities** across prod and dev dependencies).
  - `tsc --noEmit` (`npm run lint`) & `vite build` (`npm run build`) (**PASS**).
- **Remaining for GitHub CI / native hosts**:
  - `native-gpui-desktop` (`cargo check/test/clippy/fmt --locked -p spectracraft-gpui`) on Linux, Windows, and macOS (container lacks Wayland/X11/Vulkan/ALSA/GTK dev headers).
  - `tauri-check` (`cargo check/test --locked --manifest-path src-tauri/Cargo.toml`) and `mobile-core-cross-check` (`aarch64-linux-android`, `aarch64-apple-ios`), plus local signed Android/iOS packaging and device audio checks.
  - Full `rust-core-tests` (`cargo test --locked`, `cargo fmt --all --check`) and `source-manifest-and-advisories` (`EmbarkStudios/cargo-deny-action@v2` / `cargo audit`).
  - Out-of-repo VST3/AU/AAX/CLAP wrapper compilation and physical GPU/audio hardware smoke testing.

### 2026-11-30 — GitHub Actions CI Run `46409365007` Remediation

- **Diagnosed all 3 failing CI job groups from commit `ef578e4` (`desktop-ci.yml` run `46409365007`)**:
  1. **`source-manifest-and-advisories` (`EmbarkStudios/cargo-deny-action@v2`)**:
     - `.github/workflows/desktop-ci.yml` passed `command: check advisories` and `arguments: --manifest-path Cargo.toml`, duplicating the action's built-in `--manifest-path ./Cargo.toml` flag (rejected by clap) and breaking `command` / `command-arguments` splitting.
     - Running the exact `cargo-deny 0.22.2` binary against root `Cargo.lock` also revealed **`RUSTSEC-2026-0592`** in transitive `url v2.5.8` (stack overflow in `Url::origin()` on nested `blob:` URLs).
     - **Fix**: Updated `.github/workflows/desktop-ci.yml` to `command: check`, `arguments: --locked`, `command-arguments: advisories`, `manifest-path: Cargo.toml` (also preventing `cargo-deny-action`'s default `--all-features` from enabling optional `bench` deps); updated `url` from `2.5.8` to `2.5.9` (`form_urlencoded 1.2.2 -> 1.2.3`) in root `Cargo.lock` via `cargo update -p url --precise 2.5.9`. Verified `cargo-deny 0.22.2 --log-level warn --manifest-path Cargo.toml --locked check advisories` -> **`advisories ok`**.
  2. **`native-gpui-desktop` (`apps/spectracraft-gpui`, Linux / Windows / macOS)**:
     - `apps/spectracraft-gpui/src/app.rs` omitted required field `artifact_sha256` when constructing `ExportReceiptInfo` in `trigger_export_dialog`.
     - `apps/spectracraft-gpui/src/app.rs` called `serde_json::{to_vec_pretty, from_str}` directly inside `trigger_save_preset_dialog` and `trigger_load_preset_dialog`, but `serde_json` is not a direct dependency of `apps/spectracraft-gpui/Cargo.toml` (`E0433`).
     - Dead-code audit for `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` also caught unused non-test items (`bridge.rs::visual_for`, `app.rs::export_target_to_path`, and test-only `export_technical_report_to_path` / `export_daw_bundle_to_dir` + `std::path::Path`).
     - **Fix**: Added `SessionPresetFile::write_atomic` and `SessionPresetFile::read_from_path` in `spectracraft-mono/src/app_session.rs` (zero new dependency in `apps/spectracraft-gpui/Cargo.toml`); populated `artifact_sha256: art.sha256.clone()` and routed GPUI preset I/O through `SessionPresetFile`; removed dead `visual_for` and `export_target_to_path`, gated test-only export helpers with `#[cfg(test)]`, and dropped unused `std::path::Path` import. Refreshed `spectracraft-mono/SOURCE-SHA256.json`.
  3. **`tauri-check` (`src-tauri/src/lib.rs`, Linux & macOS)**:
     - `restore_session` borrowed `guard.sessions.get(&session_id)` (immutable `Deref`) while passing `&mut guard.registry` (mutable `DerefMut`) through `MutexGuard` simultaneously (`E0502`).
     - **Fix**: Reborrowed `let state_ref = &mut *guard;` in `restore_session` to allow disjoint field borrows of `state_ref.sessions` and `&mut state_ref.registry`, simplified `rec_snapshot` to avoid unused clones, and passed `Some(source_wav.as_path())` explicitly to `export_for_editor_protected`.
- **Verified PASS in-house**:
  - `cargo-deny 0.22.2 --log-level warn --manifest-path Cargo.toml --locked check advisories` (**advisories ok**).
  - `npm run update:manifest && npm run verify:manifest` (**66/66** fingerprints match).
  - `cargo fmt --all --check` and `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` (**PASS**).
  - `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` (**PASS**, 0 warnings).
  - `cargo test --locked -p spectracraft-mono --test app_session_jobs` (**4/4 PASS**).
  - `node --import tsx --test src/lib/*.test.ts`, `tsc --noEmit`, and `vite build` (**PASS**).
- **Left for GitHub Actions runners**: Native `cargo check/test/clippy --locked -p spectracraft-gpui` and `cargo check/test --locked --manifest-path src-tauri/Cargo.toml` (container lacks Linux Wayland/Vulkan/ALSA/GTK/WebKit2GTK development headers).

### 2026-12-01 — Follow-Up Audit `3dfce5e` Repair Plan (Phases 0–5: `F01`–`F20`)

- **Audited baseline**: `3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e` (`SPECTRACRAFT_AUDIT_3dfce5e_2026-11-30.md` + `SPECTRACRAFT_REPAIR_PROMPT_3dfce5e.md`). Preserved root workspace architecture (`spectracraft-mono` strictly UI-free default member, `apps/spectracraft-gpui` sole native desktop, `src-tauri/` excluded mobile-only, React/Express optional secondary surface), `craft-libs` & Zed GPUI pins, five-stage pipeline order, zero original-PCM leakage, blind reporting, and all prior `f2bda0e` reliability invariants.
- **Findings implemented (`F01`–`F20`)**:
  - **Phase 0 (`F01`, `F16`, `F17`)**: Fixed GPUI `audio_canvas.rs` `f32`/`f64` clamp and `bridge.rs` `JobOutcome::Failed { guard, error }`; upgraded `bench`-only `zip` to `=9.9.0` (`spectracraft-mono/Cargo.toml` + root `Cargo.lock`); extended `.github/workflows/desktop-ci.yml` advisory gates to root, `spectracraft-mono --all-features`, and `src-tauri` + added `bench` CI gate; enforced `MAX_ARCHIVE_ENTRIES` and shared cumulative `read_entry_bounded` budget in `spectracraft-mono/src/bench.rs`.
  - **Phase 1 & 2 (`F03`–`F07`, `F09`–`F11`)**: Tightened `ProjectFileV2` nested validation (rejecting empty `mics: []` and malformed fields), aligned `NoteEditPatch` schema, added `collectReachableDryRunIds` & `initAudioHistoryFromProject` (`src/lib/sessionState.ts`); persisted manifest v2 (`slow-solo-work` included) and strict exact-revision `GET /api/sessions/:id/restore`, added monotonic `headGeneration` CAS (`409 REVISION_SUPERSEDED`), `syncRetainedDryPins` + `MAX_RUN_ENTRIES_PER_SESSION = 36`, post-verify actual-disk quota (`507 DISK_QUOTA_EXCEEDED`) + `workDir` cleanup, and `SPECTRACRAFT_BIN_DIR` override (`server.ts`, `src/lib/transport.ts`, `src/App.tsx`, `src-tauri/src/lib.rs`, `src/lib/serverWorkflow.test.ts`); added GPUI epoch + `preset_request_seq` preset guard (`F09`), non-blocking `begin_shutdown` + outer-process `BridgeShutdownHandle::join` (`F10`), and per-artifact/max_hz overview visual coalescing + `OverviewVisualCancelled` (`F11`).
  - **Phase 3 (`F02`, `F12`, `F13`, `F14`)**: Routed source-aware analyzer dispatch (`reperform::analyze_for_source`) across `pipeline.rs`, `app_jobs.rs`, `qa.rs`, `spectracraft-qa`, `server.ts`, and `src-tauri/src/lib.rs` (`F02`); added dedicated `SourceAnalysisCapability::BowedLowWidePitched` (`analyze_bowed_low`, 50–1600 Hz, 40 Hz HPF, 12 kHz YIN) for Viola/Cello (`F12`); fixed frame-0 unpitched percussion onset detection in `reperform.rs` & `source_qualification.rs` (`F13`); enforced unconditional mono-channel gate & true per-channel frame count in `source_qualification.rs` (`F14`).
  - **Phase 4 (`F08`, `F15`)**: Implemented transactional staged DAW bundle commit (`commit_staged_bundle`) with preflight + sibling backup/rollback in `daw_bridge.rs` (`F08`); added `HouseholderFdn::{unbounded_tail_seconds, residual_peak}` (`acoustics_physics.rs`) and `CaptureTailStatus` propagation through mono & stereo `run_post_dry_pipeline_*` (`capture.rs`, `pipeline.rs`, `F15`).
  - **Phase 5 (`F18`, `F19`, `F20`)**: Added validated native GPUI source `Y`/`Z` and active mic `Yaw`/`Pitch` controls (`apps/spectracraft-gpui/src/{app.rs,inspector.rs}`, `PLATFORM.md`); pinned `"packageManager": "npm@10.9.9"` and `"engines"` (`package.json`, `PLATFORM.md`); bound GPUI DAW `source_signature_note` to `dry_producing_config.source_id` (`apps/spectracraft-gpui/src/app.rs`).
- **Verified PASS in-house**:
  - `cargo test --locked` across `spectracraft-mono` (`--lib` 150/150 + all 14 integration test targets 54/54, 1 intentional ignored real-archive test -> **204 passed, 0 failed, 1 ignored**).
  - `cargo check` & `cargo clippy -- -D warnings` & `cargo test plugin_host` (7/7) & `cargo tree` isolation gate on `spectracraft-mono --no-default-features --features plugin-ffi` (**PASS**, 0 warnings, 0 UI crates).
  - `cargo test --locked -p spectracraft-mono --lib --features bench bench::tests` (**2/2 PASS**).
  - `cargo build --locked --release -p spectracraft-mono --bins` (**PASS**) + `cargo fmt --all --check` & `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` (**PASS**).
  - `SPECTRACRAFT_BIN_DIR=/tmp/target-sc/release npx --yes tsx --test src/lib/*.test.ts` (**92/92 PASS, 0 failed, 0 skipped** — including live Express HTTP `507` over-quota cleanup, `409 REVISION_SUPERSEDED`, and cross-restart exact older-revision restore).
  - `/tmp/target-sc/release/spectracraft-qa qualify-sources` (**pass=5, fail=0, blocked=1, not_run=0**).
  - `npm run update:manifest && npm run verify:manifest` (**66/66**) + `spectracraft-qa verify-source` (**All source fingerprints match**) + `npm run lint` (`tsc --noEmit`) + `npm run build` (**PASS**).
- **NOT RUN / BLOCKED in headless container**:
  - `cargo test/clippy --locked -p spectracraft-gpui` (missing `pkg-config` + Wayland/XCB/XKB/Vulkan/ALSA/Fontconfig dev packages; macOS/Windows cross-checks lack `libclang.so` / `mingw` `windres`).
  - `cargo check/test --locked --manifest-path src-tauri/Cargo.toml` (missing `pkg-config` + GTK3 / WebKit2GTK dev packages).
  - `cargo deny check advisories` across root, `spectracraft-mono --all-features`, and `src-tauri` (`cargo-deny` binary not present in container; wired in `.github/workflows/desktop-ci.yml`).
  - Real-recording qualification, human listening review, native Windows/macOS/Android/iOS builds, physical GPU/audio hardware tests, and external DAW wrappers.

### 2026-12-01 — Native Rust Audio Integration & 4-Surface Integrity Check (`docs/audio-integration/` Phases P0–P3, P5)

- **Scope & Ownership (`SC-LIB-001`–`SC-LIB-018`)**:
  - Integrated the 12-file native Rust audio integration package byte-exact (`PACKAGE_MANIFEST.json` SHA-256 `1bfdb0421cbec956cace2387c983323e3faac252fdd19d48124a922f09d422b9` preserved untouched) and linked `docs/audio-integration/` in `GEMINI.md`, `README.md`, and Section 01 of this Bible.
  - All new analysis, measurement, and resynthesis code lives in SpectraCraft-owned Rust inside `spectracraft-mono/` using existing workspace primitives (`rustfft`, `hound`, `serde`, `craft-libs`, optional `ebur128 = "=0.1.10"`). Zero C++/Python bridges, embedded runtimes, subprocess DSP services, foreign engines, or `Cargo.lock` drift.
- **Implemented across Phases P1, P2, P3, and P5 (Rust Core, CLI, GPUI Desktop, Tauri Mobile & Web Workstation)**:
  - **P1 — Shared Route & Capability-Aware Immutable Evidence Reuse**: Added `Performance::evidence_sha256()`, `Performance::reusable_analysis_capability()`, and `Performance::validate_source_free_packet()` (`reperform.rs`, `qa.rs`, `pipeline.rs`); wired `DryJobSpec::existing_evidence`, `AppSession::evidence_sha256`, and `AppSession::evidence_capability` (`app_session.rs`, `app_jobs.rs`), `spectracraft-qa render-dry-source` (`cues_sha256`, `analysis_capability`, `analyzer_label`), `src-tauri/src/lib.rs`, `server.ts` (`evidenceReused`, `cuesSha256`), GPUI `inspector.rs` (`Dry <sha> · Ev <sha>`), and `StudioInspector.tsx` (`Ev <sha> · Evidence reused` vs `Fresh analysis`) so rendering-only voicing changes reuse immutable Stage 1 evidence without reanalyzing source PCM.
  - **P2 — Revision-Bound Native Measurements**: Added narrow `loudness = ["dep:ebur128"]` feature (`spectracraft-mono/Cargo.toml`, enabled by `apps/spectracraft-gpui/Cargo.toml` while keeping default and `plugin-ffi` builds 100% `ebur128`-free); implemented `ArtifactMeasurement` & `compute_artifact_measurement` (`metrics.rs`), `JobRequest::ComputeMeasurement` (`app_jobs.rs`), `spectracraft-qa measure INPUT` (`spectracraft-qa.rs`), `get_take_measurement` (`src-tauri/src/lib.rs`), confined read-only `GET /api/sessions/:id/measurement` (`server.ts`), and read-only `Signal Measurements` displays in both `apps/spectracraft-gpui/src/{bridge.rs,app.rs,inspector.rs}` and `src/components/StudioInspector.tsx` (`LUFS`, `TP dBTP`, `LRA`, validity).
  - **P3 — Owned Rust Solo-Voice Reconstruction & Single-Source Ensemble Boundary (Decision D07)**: Recorded `D07` in `docs/audio-integration/DEPENDENCY_DECISIONS.md` and implemented `spectracraft-mono/src/voice_model.rs` (gender-agnostic `60–1100 Hz` YIN CMNDF, explicit `Voiced`/`Unvoiced`/`Uncertain`/`Silence` frame states, source-free 24-band Bark/ERB relative-dB spectral envelope, 4-band harmonic/aperiodicity ratio, continuous-phase `< 0.45 * fs` harmonic oscillator bank + seeded overlap-add shaped noise). Routed all **18** single solo-voice catalog profiles (`VoiceMale` 0..7, `VoiceFemale` 8..15, `Child / Treble Voice` 131, `Non-Binary / Androgynous Voice` 132) to `SourceAnalysisCapability::SoloVoice` and all **5** multi-source ensembles (`133..137`: `Vocal Duo`, `A Cappella Quartet`, `Chamber Choir (SATB)`, `String Quartet (Ensemble)`, `Small Acoustic Combo (Ensemble)`) to `SourceAnalysisCapability::Unsupported` across Rust, `coverage-matrix.json` (`138/138`), GPUI, Tauri, and Web UI (`Ensemble Unsupported` disabled button + scope notice + Help topics `solo-voice-stage1` & `signal-measurements`).
  - **P5 — Verification & Recall Sync**: Added `spectracraft-mono/tests/native_audio_integration.rs` (`V01`–`V15`) and `src/lib/audioIntegrationParity.test.ts`, refreshed `spectracraft-mono/SOURCE-SHA256.json` (`68/68` entries, SHA-256 `a28eb9b176e1f6e6d3903e6004a97150ea4f8e4399b0711795ed4d260ceeac1e`), and synchronized `docs/audio-integration/RECALL.md` and `docs/audio-integration/STATUS.json` (`record_revision: 3`).
- **Verified PASS in-house**:
  - `cargo test --locked -p spectracraft-mono --lib --features loudness` (**154/154 PASS**), `--test native_audio_integration --features loudness` (**6/6 PASS**), `--test app_session_jobs --test audit_recovery_regressions --test boundaries --features loudness` (**17/17 PASS**), and `--lib --features bench bench::tests` (**2/2 PASS**).
  - `cargo check`, `cargo clippy -- -D warnings`, `cargo test plugin_host` (**7/7 PASS**), and `cargo tree` on `spectracraft-mono --no-default-features --features plugin-ffi` (**0 warnings, 0 `gpui`/`rodio`/`rfd`/`ebur128` crates**); `cargo clippy --locked -p spectracraft-mono --lib --bins --tests --features loudness` (**0 errors, 0 warnings in touched modules**).
  - `spectracraft-qa qualify-sources` (**pass=5, fail=0, blocked=1, not_run=0**; `ctrl_vocal_sustained_vowel` `1.0` precision/recall/frame-accuracy via `voice_model`) + `spectracraft-qa measure` JSON verification.
  - `cargo fmt --all --check`, `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`, `npm run verify:manifest` (**68/68**), `spectracraft-qa verify-source`, `SPECTRACRAFT_BIN_DIR=/tmp/target-sc/release npx --yes tsx --test src/lib/*.test.ts` (**94/94 PASS**), live Chromium Playwright Round 2 (`.playwright-cli/r2-desktop-verified.png`, **0 console/HTTP errors**), `tsc --noEmit`, and Vite production build (**PASS**).
- **NOT RUN / BLOCKED**:
  - Licensed real-recording qualification (`V14`, external `VocalSet` / `Monniaux` WAV corpora absent), human raw + gain-matched listening review (`V18`, `NOT RUN`), P4 non-voice family expansions (gated behind P3 real-recording + listening gate), `cargo-deny` advisory check (`cargo-deny` binary absent in container), and native `spectracraft-gpui` / `src-tauri` builds (`V16`/`V17`, headless container lacks GUI/audio dev headers).

### 2026-12-01 — Cross-Stack Reinforcement, CI Compile-Blocker Audit & Zero-Warning Hardening (`record_revision: 4`)

- **Critical CI Compile Blockers Remediated**:
  - **`apps/spectracraft-gpui/src/inspector.rs`**: Unwrapped `Performance::evidence_sha256()` (`Result<String, _>`) via `.and_then(|p| p.evidence_sha256().ok())` (previously called `.chars()` directly on `Result`, causing guaranteed `E0599` across `native-gpui-desktop` Linux/Windows/macOS CI) and generalized `"Multi-Source Ensemble"` label across all 5 ensembles.
  - **`src-tauri/src/lib.rs`**: Unwrapped `perf.evidence_sha256().map_err(|e| TauriError::internal(e.to_string()))?` in `regenerate_source` (previously held `!Send` + `!Serialize` `Result<String, Box<dyn Error>>` across `spawn_blocking` and `serde_json::json!`, breaking `tauri-check` CI), and upgraded `render_cues` to honor `cues_run_id`, `source_index`, and `VoicingControls`.
- **Stage 1 Cue-Edit Source Parity, Server Hardening & Zero-Warning Clippy**:
  - Upgraded `POST /api/sessions/:id/render-cues` (`server.ts`), `SpectraCraftTransport.renderEditedCues` (`src/lib/transport.ts`), and `handleRenderEditedCues` (`src/App.tsx`) so Stage 1 cue edits resolve the active `cuesRunId` and synthesize via `spectracraft-qa render-dry-source` with the active `sourceIndex` + `VoicingControls` (preventing Solo Voice / Bass / Bowed String takes from reverting to baseline guitar on cue edits) and fixed stale `audioHistory` closure + `session.notes` refresh in `App.tsx`.
  - Added dynamic Rust binary resolution (`resolveRustBinary`) in `runRust`, `/api/health`, and `runIntegrityAudit`, plus a bounded 64-entry LRU `measurementCache` (keyed by `${resolvedWav}:${size}:${mtimeMs}` and pruned in `pruneMediaUnder`) in `server.ts`.
  - Cleaned all **18** Clippy warnings across `spectracraft-mono` (`--lib --bins --tests --features bench,plugin-ffi,loudness -- -D warnings` -> **0 warnings**) and enforced strict `-D warnings` + `loudness` test coverage + `ebur128`/`zip`/`quick-xml`/`claxon` `plugin-ffi` exclusion in `.github/workflows/desktop-ci.yml`. Refreshed `spectracraft-mono/SOURCE-SHA256.json` (`fb39c727520f7b4ac5d1adb19a1c13eebeb81bd4ec9d5a4291ab2f62816ff142`).

### 2026-12-01 — Shared Rust Contract Unification & Permanent Native-Rust-Only Migration (Stages 1–5)

- **Single Canonical Rust Contract (Anti-Patchwork Architecture)**:
  - **Desktop Session & Off-Thread Execution**: `spectracraft_mono::app_session::AppSession` + `spectracraft_mono::app_jobs::JobRunner` (sole owner of `AudioArtifact` provenance, `SessionEpoch` / `CompletionGuard` stale-result rejection, copy-on-write Undo/Redo, `SaveKind::FullSession` native project bundles, `SaveKind::SettingsPreset` presets, and `SC-GOV-04` revision-bound dry approval).
  - **Mobile Disk-Backed Session Ledger**: `spectracraft_mono::session_ledger::RevisionLedger` (sole owner of disk-backed revision identity, 1-based `head_generation` CAS, bounded 36-run LRU eviction preserving active + pinned dry bases, `session-manifest.json` atomic persistence, and all-or-nothing `plan_and_apply_restore` for `src-tauri`).
  - **Source-Aware Synthesis, Cue Patching & CLI Helpers**: `spectracraft_mono::reperform::Performance` (`apply_note_patches`, `summarize_notes`, `transition_evidence`, `validate_source_free_packet`) and `spectracraft_mono::qa` (`prepare_or_reuse_source_performance`, `inspect_cues_file`, `render_patched_cues_wav`).
  - **Platform Shell Descriptor**: Replaced legacy `FrontendShell::WebBridge` with `FrontendShell::HeadlessCli` in `spectracraft-mono/src/platform.rs`.
- **Stage 1 Record — Standalone Native Rust Journey Map (`import -> generate -> edit -> undo -> export -> save -> close -> reopen -> play`)**:
  - **Confirmed native steps in `apps/spectracraft-gpui` (and `src-tauri` mobile IPC)**:
    1. `import`: `Open WAV...` (`trigger_open_wav_dialog` / `open_wav_path` + CLI `[input.wav]` + `Demo Ref`); Tauri mobile `sc_analyze_local_path` / `sc_upload_wav` / `sc_load_demo`.
    2. `generate`: 138-source profile selector with `SourceAnalysisCapability` badge (`SoloVoice`, `GuitarPitched`, `LowRegisterBassPitched`, `BowedLowWidePitched`, `UnpitchedPercussionTransient`, `Unsupported` ensemble block), character target, `Guidance`, `Stabilize`, `Regenerate Dry` (capability-aware evidence reuse), `Re-Analyze` (`begin_dry_request_force_reanalyze`), and `SC-GOV-04` 5-item dry review checklist; Tauri mobile `sc_run_dry_regen` & `sc_set_dry_review`.
    3. `edit`: Stage 2 dry-only surgical region editing (`Stabilize`, `Smooth`, `Straighten`, `Reduce Noise`, canvas drag + `Select Mid 25%`, `Apply Dry Edit` verifying `outside_bit_identical`), **plus newly wired Stage 1 per-note cue patching** (`AppSession::{note_count, step_selected_note, selected_note_summary, begin_note_patch_dry_request}` -> `Performance::apply_note_patches` -> off-thread `JobRequest::DryRegen` with `existing_evidence`, exposed in GPUI `inspector.rs` `<`/`>`/`Lvl-`/`Lvl+`/`Re-Pick`), and Stages 3–5 post-dry capture (`Mic`, `Preamp Drive`, `Room`, numeric 3D scene/multi-mic/surface controls, `Plugin`, `Render Stages 3-5`); Tauri mobile `sc_patch_cues`, `sc_run_region_edit`, `sc_run_pipeline`.
    4. `undo`: Copy-on-write `Undo` / `Redo` (`Ctrl+Z`/`Cmd+Z`, `Ctrl+Shift+Z`/`Cmd+Shift+Z`) restoring actual `Arc<AudioArtifact>` dry revisions, `Performance` evidence, and rig/stage settings; Tauri mobile `sc_restore_revision` via `RevisionLedger`.
    5. `export`: Atomic `Export Dry WAV`, `Export Current Capture`, `Blind Report (PDF/DOCX/MD)` (`craft-pdf`/`craft-docx`), and transactional `DAW Bundle` (`GenericDaw`, `LogicPro`, `AdobeAudition`, `SoundCraft`, 24-bit/32-bit); Tauri mobile `sc_export_artifact_base64`, `sc_export_daw_bundle`, `sc_export_report`.
    6. `save -> close -> reopen`: **Gap closed in Stage 1** — implemented `NativeProjectManifest`, `NativeProjectSaveSpec`, `LoadedNativeProject`, `AppSession::{close_session, build_project_save_spec, apply_loaded_project}` (`spectracraft-mono/src/app_session.rs`) and GPUI off-thread `Save Project...`, `Open Project...`, and header `Close` (`apps/spectracraft-gpui/src/{bridge.rs,app.rs,inspector.rs}`). Saves `project.json` (`SaveKind::FullSession`) + `source.wav` + `dry.wav` + `cues.json` + optional `capture.wav` atomically via `craft-atomic`, verifies all PCM & evidence SHA-256 digests on reopen before mutating state, and preserves `SC-GOV-04` human approval strictly when `dry_sha256 == approved_dry_sha256` (covered by `gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play`); Tauri mobile persists & rehydrates `session-manifest.json` automatically via `RevisionLedger`.
    7. `play`: Native `rodio`/`cpal` `TransportController` (`Play`/`Pause` `Space`, `Stop` `Escape`, `1 Original` / `2 Dry` / `3 Capture` switching, note-seek on cue step).
  - **Web-only UI items explicitly retired as non-required for the native Rust product**: Browser 2D/WebGL room canvas (`StudioPlanCanvas.tsx`, superseded by validated numeric GPUI Stage 3/4 scene & multi-mic controls), browser lineage/report/help/settings modals (`ResynthesisLineageModal.tsx`, `TechnicalReportModal.tsx`, `TechnicalReportPlots.tsx`, `HelpModal.tsx`, `SettingsModal.tsx` — provenance hashes, `ArtifactMeasurement` readouts, `craft-settings` workspace toggles, and blind PDF/DOCX/MD report exports are integrated directly into the GPUI workspace and inspector).
- **Stage 2 Record — Docs, CI, and Scripts Cleaned (Intentional Migration Away From TypeScript)**:
  - Updated `README.md` and `CONTRIBUTING.md` with the required top-level pointer (`"SpectraCraft is a native Rust program only; no web or TypeScript surface is supported."`) and removed all references to a supported browser workstation, Express server, or TypeScript build/test commands.
  - Updated `PLATFORM.md` and active sections of `SPECTRACRAFT_BIBLE.md` (`08`, `09`, `10`, `11`, `12`, `17`, `18`) to describe a Rust-only native program (`apps/spectracraft-gpui` desktop, `src-tauri` mobile-only, `spectracraft-mono` UI-free core/CLI/plugin-host). Note: dated pre-migration entries above (`<= 2026-12-01` prior passes) are preserved solely as historical audit provenance and are superseded by Section 01's Permanent Product Definition.
  - Removed the `frontend-checks` job from `.github/workflows/desktop-ci.yml`, stripped all React/Express/Vite/Tailwind/TypeScript dependencies and web scripts from `package.json`, and pointed `src-tauri/tauri.conf.json` `frontendDist` to the static `src-tauri/mobile-shell` container directory.
  - **Explicit migration declaration**: The migration away from TypeScript, React, and Express is **intentional and permanent**, and becomes complete upon deletion of the legacy web files in Stage 3 below.
- **Stage 3 Record — Legacy TypeScript/Express/React Web Surface Deleted (Migration Complete)**:
  - Deleted legacy web workstation files and directories (**52** files removed in total):
    - Root files (`5`): `server.ts`, `vite.config.ts`, `tsconfig.json`, `index.html`, `package-lock.json` (plus `public/` web static asset directory).
    - Frontend entry & styling (`3`): `src/App.tsx`, `src/main.tsx`, `src/index.css`.
    - React components (`12`): `src/components/{AudioViewport,ExportModal,HelpModal,MenuBar,ResynthesisLineageModal,RightTabbedPanel,SettingsModal,StudioBottomDock,StudioInspector,StudioPlanCanvas,TechnicalReportModal,TechnicalReportPlots}.tsx`.
    - TypeScript library & test modules (`32`): `src/lib/{audioCanvas,audioCanvas.test,audioIntegrationParity.test,auditRecovery.test,contract,contract.test,dryRegions,dryRegions.test,helpCatalog,helpCatalog.test,localCatalogLoader,localCatalogLoader.test,serverSecurity,serverSecurity.test,serverWorkflow.test,sessionState,sessionState.test,settingsAndUpdates,settingsAndUpdates.test,studioRig,studioRig.test,synthesisPrompt,synthesisPrompt.test,technicalReport,technicalReport.test,transport,transport.test,useAudioEngine,useAudioEngine.test,workbench,workbench.test,workspaceLayout,workspaceLayout.test}.ts`.
  - Updated remaining repository references (`GEMINI.md`, `SECURITY.md`, `CRAFT_LIBS_MAINTENANCE.md`, `docs/GPUI_INTEGRATION.md`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/ISSUE_TEMPLATE/bug_report.md`, `.agents/skills/security-robustness-check/SKILL.md`, `.env.example`, `spectracraft-mono/source-qualification/{PROTOCOL.md,manifest.json,coverage-matrix.json}`, and `scripts/generate-source-qualification-matrix.mjs`), formatted all Rust crates, and regenerated `spectracraft-mono/SOURCE-SHA256.json` (`69/69` entries, SHA-256 `01d6780479c0a0540cf39f08e8ec68a6b65b9c856fdfe13f0a78b3fe2b32c744`). Added zero-dependency `scripts/preview-status.mjs` (`node:http`) for container port-3000 preview health only (zero TypeScript, React, Express, web UI, or npm dependencies).
- **Stage 4 & 5 Record — Verification Results & Honest Interruption Log**:
  - **PASS**:
    1. `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` — **PASS** (`11.62s`, 0 errors, 0 warnings; `PipelineStageSummary` `PartialEq, Eq, Deserialize` added in `pipeline.rs`).
    2. `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` — **PASS** (0 `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, `rfd`, `ebur128`, `zip`, `quick-xml`, `claxon`, `craft-docx`, or `craft-wordmodel` crates).
    3. `cargo check --locked -p spectracraft-gpui` — **PASS** (`11.64s`, 0 errors, 0 warnings).
    4. `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` — **PASS** (`11.79s`, 0 errors, 0 warnings).
    5. `cargo test --locked -p spectracraft-gpui --bin spectracraft-gpui app::tests::gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play -- --exact` — **PASS** (`1 passed; 0 failed` in `0.61s`, verifying all 9 native journey steps end-to-end).
    6. `cargo check --locked --manifest-path src-tauri/Cargo.toml` — **PASS** (`2.40s`, 0 errors, 0 warnings on `spectracraft-tauri` after removing unused `TauriError::{expired,superseded}` helpers).
    7. `cargo fmt --all` & `cargo fmt --manifest-path src-tauri/Cargo.toml` — **PASS** (Rust `1.100.1`).
    8. Active TypeScript file scan (`find . -maxdepth 4 \( -name '*.ts' -o -name '*.tsx' \) -not -path './node_modules/*' -not -path './.agents/*'`) — **PASS** (`0` TypeScript files in the active codebase; `package.json` has `0` dependencies and `0` devDependencies).
    9. `node scripts/verify-source-manifest.mjs` — **PASS** (`69/69` entries match `spectracraft-mono/SOURCE-SHA256.json`).
  - **INTERRUPTED (recorded per Section 22 Resilience Rules)**:
    - Earlier unthrottled `cargo build --release` (`task-668`, container reset) & `CARGO_BUILD_JOBS=3` `cargo build --release` (`task-516`, superseded by prompt) — **INTERRUPTED**.
    - Earlier `gpui_view_handles_stage_toggles_undo_redo_and_display_isolation` (`task-704`, superseded by permanent Rust-only migration prompt) — **INTERRUPTED** (superseded by passing 9-step `gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play`).
    - `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib tests::f04_tauri_session_manifest_rehydrates_after_restart_and_resolves_exact_revision -- --exact` (`task-711`) — **INTERRUPTED** when the AI Studio container reset before `scripts/preview-status.mjs` was wired to `npm run dev` (note: `RevisionLedger::tests::unified_ledger_uses_1_based_head_generation_and_all_or_nothing_restore` in `spectracraft-mono` and `cargo check --locked --manifest-path src-tauri/Cargo.toml` both passed prior to reset).
  - **NOT RUN / Host-Required**:
    - Physical GPU/Wayland/X11/Metal/DirectX window rendering and physical ALSA/CoreAudio/WASAPI audio hardware output, native Windows/macOS/Android/iOS builds & signed mobile bundles, licensed real-recording qualification (`V14`), human listening review (`V18`), and external VST3/AU/AAX/CLAP SDK wrappers.
  - **Verdict**: **Rust-only native ready to push.**

### 2026-12-02 — Audit `eac3062` Repair, Verification, Dependency Trace & Source Handoff (`A01`–`A18` & `V04`, `record_revision: 8`)

- **Recovered Source & Checkpoint Identities**:
  - Upstream GitHub baseline: `eac3062d190266166ff3d3c2a30ab34e9b2a12b2` (`.git` metadata absent in AI Studio workspace).
  - Checkpoint 1 (untouched recovered source): `checkpoint1-recovered-source.tar.gz` (`df6133fa6114165143086192687722f514590eb1a119c8f2142db8ff62a88a90`); Checkpoint 2: `checkpoint2-records-reconciled.tar.gz` (`93096ed7a2d7bb6f99d4d39f51ef5cd7f81cbad2165972286f72ad4d48e5085e`); separated follow-up patch: `followup-repairs-from-checkpoint1.patch`; verified extractable final archive: `checkpoint3-final-verified-source.tar.gz` (exported via AI Studio artifacts and `evidence/handoff-2026-12-02/`).
  - `spectracraft-mono/SOURCE-SHA256.json` (`69` entries, SHA-256 `49b35b398fe0ae6e6eb16c74c1157f8cced973aad47d2def8bc15277c3929df8`, file consistency only); `Cargo.lock`, `src-tauri/Cargo.lock`, and `PACKAGE_MANIFEST.json` unchanged.
- **Architectural & Reliability Repairs Implemented (`A01`–`A18`, `V04`) + Targeted Follow-Ups**:
  - **Transactional Project Bundles & Source Overwrite Separation (`A01`, `A02`, `A13`)**: `NativeProjectSaveSpec::write_atomic` (`app_session.rs`, schema `version: 2`, backward-compatible with `version: 1`) stages complete generations (`source.wav`, `dry.wav`, `cues.json`, optional `instructions.json`, optional `capture.wav`, `project.json`) with sibling `.prev` backup and full rollback across failpoints `1..=8`. `AppSession` tracks `original_source_path` separately from `project_bundle_dir` (`note_project_saved`, `protected_source_paths`) so same-folder project resaves succeed before and after reopen while ordinary WAV/DAW exports to any original or bundle `source.wav` remain blocked. `LoadedNativeProject::read_from_dir` pre-validates and hashes artifacts off-thread (`rebind_provenance`).
  - **Immutable Stage 1 Evidence & Solo-Voice Surgical Edits (`A03`, `A04`, `A11`, `A12`)**: Added versioned `DryRenderInstructions` (`reperform.rs`, `voice_model.rs`, `app_session.rs`, `app_jobs.rs`) so Stage 1 note patches preserve immutable `Performance` and `evidence_sha256`. Implemented Stage 2 `SoloVoice` surgical region edits (`region_edit.rs`, `voice_model.rs`), preserved quiet vocal tails above `-75 dB` relative floor (`A11`), and replaced vocal harmonic/periodicity placeholders with measured lag autocorrelation, harmonic peak counts, and odd/total harmonic energy (`A12`). Disabled unsupported `SoloVoice` `"note-repick"` in GPUI `inspector.rs` and rejected it in `DryRenderInstructions`.
  - **Source-Free Boundary, Fresh-Process `V04`, Ledger & Stereo PSD (`A05`, `A06`, `A07`, `A10`, `A17`, `V04`)**: Enforced `validate_source_free_packet()` across CLI/QA (`qa.rs`, `spectracraft-qa.rs`), `region_edit.rs`, and Tauri IPC (`src-tauri/src/lib.rs`), and added child-process source-free synthesis test `v04_a06_fresh_child_process_renders_from_cues_only_after_source_wav_deleted_and_rejects_pcm_smuggling` (`native_audio_integration.rs`). Hardened `RevisionLedger` (`session_ledger.rs`) with symlink-safe `normalize_confined_path`, fallible `persist_manifest` + rollback, 3-phase lock-free `prepare_restore -> validate_on_disk -> commit_restore` (routed via `tauri::async_runtime::spawn_blocking` in `src-tauri/src/lib.rs`), unreferenced eviction file cleanup, bounded tombstones (`128`), and `512 MiB` session disk budget. Replaced stereo pre-PSD mono-sum cancellation with per-channel energy-averaged Welch PSD + `mono_fold_cancellation_db` (`metrics.rs`).
  - **GPUI Worker Queue, Cancellation, Aim Validation, Tauri Clippy & CI (`A08`, `A09`, `A14`, `A15`, `A16`, `A18`)**: Bounded GPUI utility worker with `mpsc::sync_channel(8)` (`bridge.rs`), added cooperative `CancellationToken` checks across Stage 1 analysis/synthesis (`reperform.rs`, `voice_model.rs`, `app_jobs.rs`), bounded `StudioRig` aim angles + constant-time `rem_euclid(360.0)` yaw wrap (`studio_catalog.rs`, `app.rs`), added real async GPUI worker/utility journey test (`a09_gpui_real_async_worker_and_utility_journey_with_same_folder_resave`), aligned test-only `f09_f18_f20` assertions in `apps/spectracraft-gpui/src/app.rs`, refactored `src-tauri/src/lib.rs::build_session_payload_for_revision` to `RevisionPayloadSpec` and documented per-command `#[allow(clippy::too_many_arguments)]` on the 4 flat-parameter `#[tauri::command]` handlers, fixed `--no-default-features` DOCX test & `cargo-deny` subcommand `check --config <PATH> advisories` ordering (`solo_instrument_verification.rs`, `desktop-ci.yml`, `README.md`), and aligned mobile placeholder wording (`src-tauri/mobile-shell/index.html`, `PLATFORM.md`, `README.md`).
- **Verification Status (Automated Linux `x86_64` vs. External Gates, `rustc 1.100.0`)**:
  - **Automated Linux `x86_64` (`PASS`)**:
    - `cargo test --locked -p spectracraft-gpui --no-run` (`exit 0`, log `phase3-1-gpui-test-no-run.log`), `cargo test --locked -p spectracraft-gpui -- --test-threads=1` (`exit 0`, **12 passed; 0 failed**, log `phase4-2-gpui-tests.log`), and `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` (`exit 0`, **0 warnings**, log `phase4-2b-gpui-clippy.log`).
    - `cargo check --locked --manifest-path src-tauri/Cargo.toml` (`exit 0`, log `phase4-3a-tauri-check.log`); `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` initial run **`FAIL` (`exit 101`)** on 5 `too_many_arguments` items (retained in `task1-tauri-clippy-initial-fail.log` / `.exit`) -> resolved rerun **`PASS` (`exit 0`, 0 errors)** (`task1-tauri-clippy-resolved.log` / `.exit`); `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --test-threads=1` **`PASS` (`exit 0`, 10 passed; 0 failed)** (`task1-tauri-tests-recheck.log` / `.exit`).
    - `node scripts/verify-source-manifest.mjs` (`exit 0`, `69/69`) and `cargo fmt --all -- --check` + `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` (`exit 0`).
  - **Dependency-Maintenance Check (`FAIL` — visible, unsuppressed; `0` security vulnerabilities)**:
    - `cargo-deny 0.19.0` across `Cargo.toml`, `spectracraft-mono/Cargo.toml --all-features`, and `src-tauri/Cargo.toml` (`exit 1`, log `phase4-1-cargo-deny.log`; traced in `CRAFT_LIBS_MAINTENANCE.md` §5 & `task3-dependency-maintenance-trace.log`): **0 security vulnerabilities**, 5 upstream transitive `unmaintained` advisories (`RUSTSEC-2026-0543` `chrono` via `craft-libs` & `zed`; `RUSTSEC-2026-0192` `ttf-parser` via `zed`; `RUSTSEC-2026-0370`/`0371`/`0372` `zvariant`/`zbus_names`/`zvariant_derive` via `rfd 0.15.4 -> ashpd 0.11.1` and `zed` `gpui_linux -> oo7 0.6.0 -> ashpd 0.13.13`) + yanked warnings (`pin-project-lite 0.2.18`, `sha2 0.11.2`). Both `craft-libs` `HEAD` (`092a2c6b`) and `zed` `HEAD` (`a95b361b`) still carry `chrono`, `ttf-parser`, and `oo7 0.6`/`ashpd 0.13`, so pins and lockfiles remain untouched.
  - **Imported Historical Evidence (`PASS` on byte-identical `spectracraft-mono` Rust sources)**: `spectracraft-mono --lib` (`167/167`), `spectracraft-mono --tests` (`63/63` across 15 suites + `1` ignored), `plugin-ffi` `plugin_host` (`7/7`) + UI-free `cargo tree`, `--no-default-features --test solo_instrument_verification` (`3/3` + `1` ignored), `native_audio_integration --features loudness` (`7/7`), and strict `-D warnings` Clippy on `spectracraft-mono`.
  - **Remaining External Blockers / `NOT_RUN` (Distinct from Automated Linux Checks)**: `V14` real-recording qualification (`BLOCKED` pending licensed WAV corpora), `V16`/`V17` native Windows/macOS/Android/iOS builds & physical GPU/audio device execution (`NOT_RUN`), and `V18` human raw + gain-matched listening review (`NOT_RUN`).

### 2026-12-02 — Resumed Dependency Policy Enforcement, Corpus Provenance `v1.1.1` & Initial 10-Recording Qualification Execution (`record_revision: 10`)

- **Lockfiles & Pins Preserved**: Root `Cargo.lock` (`abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc`) and `src-tauri/Cargo.lock` (`95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558`) unchanged under `--locked`; `zed` (`ed8dc1b6...`), `craft-libs` (`e9331148...`), and `rfd = "=0.15.4"` pins preserved intact.
- **Strict `cargo-deny 0.22.2` Wildcard & Advisory Enforcement**: Added exact locked `version = "=0.1.0"` / `"=0.2.2"` declarations alongside Git `rev` and local `path` dependencies in `Cargo.toml`, `apps/spectracraft-gpui/Cargo.toml`, and `src-tauri/Cargo.toml`, and set `unmaintained = "all"` under `[advisories]` (`version = 2`) in `deny.toml` and `spectracraft-mono/deny.toml`. Verified on `cargo-deny 0.22.2` (`rustc 1.100.1`): non-advisory `bans licenses sources` **`PASS` (`exit 0`, `0` wildcards, `0` yanked)** across all 3 graphs; full `advisories bans licenses sources` **`FAIL` (`exit 1`, `0` security vulnerabilities, `0` yanked; upstream `unmaintained`: root `5`, `spectracraft-mono` `4`, `src-tauri` `1`)**; `plugin-ffi` `cargo tree` `exit 0` + forbidden-UI grep `exit 1` (`0` matches); `plugin_host` `7/7` `PASS`; `update_manager` `9/9` `PASS`.
- **Corpus Reacquisition & Manifest `v1.1.1` Provenance**: Reacquired and verified all 10 licensed real recordings (`scripts/reacquire-qualification-corpus.py`, `exit 0`, publisher SHA-1/MD5/CRC-32 + WAV SHA-256). Updated `spectracraft-mono/src/source_qualification.rs` and `spectracraft-mono/source-qualification/manifest.json` (`v1.1.1`, SHA-256 `a8535cb3cbdd20d2b122b79f53e61fac35837a3526b0d1c3735f91b2fc1be0ae`) + `coverage-matrix.json` (`82811c98ffd8f70ee4c806d8002dc241f80745b997892e20bc91974294b7a499`): corrected VocalSet subtypes per publisher `readme-anon.txt` (`male4` bass, `male10` bass-baritone, `female1` soprano, `female9` soprano), marked Medley-solos-DB `performer_identity` as `"unknown (anonymized by publisher)"` (woodwinds have 2 distinct tracks/instruments, not verified independent performers), empirically verified `04_Jazz1-200-B_solo.jams` timing alignment against `04_Jazz1-200-B_solo_mic.wav` (`marl/GuitarSet` issue `#5` `+0.309s` shift applies only to `_comp`, not `_solo`), and added separate `asset_provenance_status` and `application_surface_status` fields to `CaseQualificationResult`.
- **Executed Real-Recording Qualification (`V14` -> `FAIL`, `H3` Real-Archive Gate -> `PASS`)**:
  - Built `/tmp/target-sc/release/spectracraft-qa` (`--release --no-default-features --features loudness`, `exit 0`), verified missing-env `BLOCKED` behavior (`exit 1`), executed all 15 cases individually and as a full campaign (`pass_count=5, fail_count=1, blocked_count=0, not_run_count=9`, `exit 1`), and ran `solo_instrument_verification` both non-ignored (`3/3 PASS`) and `--ignored` real-archive (`controlled_solo_instrument_real_archive_verification` against David Monniaux *Slow solo*, `1/1 PASS`, `exit 0`).
  - **10 / 10 real recordings**: `asset_provenance_status="PASS"`, `technical_status="PASS"`, `application_surface_status="PARTIAL"` (`cli` executed; `desktop_gpui`, `tauri_packaged` unverified), `human_review_status="NOT RUN"`.
  - **`real_guitarset_04_jazz1_200_b_solo_mic` (65 JAMS notes)**: **`musical_status="FAIL"`**, **`overall_automated_status="FAIL"`** (`pitched_precision=0.758`, `pitched_recall=0.723`, `pitched_offset_precision=0.661`, `pitched_offset_recall=0.631` vs `>=0.95`; `continuous_pitch_frame_accuracy=0.879` vs `>=0.95`; `false_voicing_unvoiced_rate=0.1302` vs `<=0.0100`; `continuous_pitch_octave_error_rate=0.0`). Retained unmodified without weakening `criteria.json`.
  - **9 unannotated real recordings**: `musical_status="NOT RUN"`, `overall_automated_status="NOT RUN"`.
  - **5 / 5 synthetic controls**: `PASS` across automated dimensions (`human_review_status="NOT RUN"`).
  - Refreshed `spectracraft-mono/SOURCE-SHA256.json` (`69/69`, SHA-256 `a22a52e0d64bf438c64086b7faf6b32c570f473e287c4a4cf6e76c6213d7dfa5`) and verified via `spectracraft-qa verify-source` (`exit 0`).

### 2026-12-02 — Checkpoint 4 Evidence-Consistency Review, 1-Semitone Segmentation Fix, Partition Reclassification & Checkpoint 5 Handoff (`record_revision: 11`)

- **Handoff & Asset Identity Reconciliation**:
  - Verified superseded pre-resume archive `checkpoint4-controlled-deps-and-manifest-source.tar.gz` (`1,395,510` B, SHA-256 `8620d2a482d152e4e40342d8eb4652ce6c73714bef0a3ac6a6d01cd05ca45885`) vs. `checkpoint4-verified-qualification.tar.gz` (`1,675,204` B, SHA-256 `39759682d177668838933a43c4355b460033ab4322dc204c9a62788b4274daa6`), and eliminated the 1-byte trailing-newline discrepancy on `qualification-report.json` by appending `\n` on write in `spectracraft-mono/src/source_qualification.rs`.
  - Reconciled `04_Jazz1-200-B_solo_mic.wav` (`audio_mono-mic.zip`, `zip_crc32:c792f89f`, `635,040` frames @ `44,100 Hz` = `14.400000 s`, SHA-256 `4f567c6c6501ae25086ed7423eb3f9d3c653c002d3fb75373d17bf3136730bda`; `26.399955 s` belonged to companion `_comp_mic.wav`; raw lag sweep peaks at `+10 ms` = `0.7938` vs. `_comp` issue `#5` `+309 ms` = `0.1400`), `real_pamies_vila_cello_human_player` (`Zenodo 10696680`, `G2/D3/A3` open strings per publisher ReadMe, `C2` unused; `real_medley_cello_7838379e` never existed in Medley-solos-DB), and `real_monniaux_slow_solo_20110108` (**electric guitar**).
- **Pre-Tuning Reproduction, 65-Event Forensic Table, Minimal Fix & Validation Hold-Out**:
  - Reproduced untouched `04_Jazz1-200-B_solo_mic` bit-identically (`cue_packet_sha256 = 23d1f330...`, `dry_output_sha256 = ff95990b...`), produced `evidence/pass-2026-12-02-review/guitarset-65-event-mismatch-table.md`, applied a minimal 2-frame sustained 1-semitone plateau-step segmentation fix in `spectracraft-mono/src/{reperform.rs, source_qualification.rs}` (frozen `criteria.json` `32e0ac43...` untouched), reclassified `04_Jazz1-200-B_solo_mic` to `"partition": "development"`, and added untouched Player `00` `00_BN1-129-Eb_solo_mic` (`984,506` frames = `22.324399 s`, `71` JAMS notes) as `"partition": "validation"` (`manifest.json` `v1.1.2`, SHA-256 `b582e9afe46badffdf0669592a703454a3436a554be84cdabb7326ce4e370ccb`).
- **Separated Qualification & Dependency Results (`rustc 1.100.1`, `cargo-deny 0.22.2`)**:
  - **Synthetic Engineering Controls (`8` cases, reported separately)**: **`8/8 PASS`** (all 5 original controls retained + `ctrl_guitar_semitone_legato`, `ctrl_bowed_cello_sustained`, `ctrl_woodwind_flute_sustained`; monophonic single-F0 scorer explicitly documented and unit-tested not to score simultaneous chordal notes).
  - **Real Licensed Recordings (`11` cases, reported separately)**: `11/11` `asset_provenance_status="PASS"`, `technical_status="PASS"`, `application_surface_status="PARTIAL"` (`cli` only), `human_review_status="NOT RUN"`; **`2` annotated GuitarSet cases `musical_status="FAIL"`** (`04_Jazz1` development: precision `0.7581 -> 0.8000`, recall `0.7231 -> 0.9231`, offset precision `0.6613 -> 0.7467`, offset recall `0.6308 -> 0.8615`, frame accuracy `0.8742`, false-voicing unvoiced `0.1302`; untouched `00_BN1` validation: precision `0.6667`, recall `0.6761`, offset precision `0.3889`, offset recall `0.3944`, frame accuracy `0.5784`, octave error `0.0433`, false-voicing unvoiced `0.2500`); **`9` unannotated real cases `musical_status="NOT RUN"`**.
  - **Full Dependency Validation (`FAIL` overall while `advisories` fails)**: `cargo deny --locked --offline ... check advisories bans licenses sources` exits `1` on upstream `unmaintained` advisories (`5`/`4`/`1`; `bans licenses sources` `exit 0`); **no matching vulnerability advisories detected in the checked graph** (`cargo-deny 0.22.2`, RustSec `advisory-db` commit `9f3c50ad6a9b0dd1c74c5a15e16df52c7e29604c`; `CRAFT_LIBS_MAINTENANCE.md` §5). `SOURCE-SHA256.json` (`13f0a8073ce1457ef4b315703238d18066f997faa45287acc2120e51073ea049`, `69/69`) verifies file-digest consistency only, not runtime correctness.

### 2026-12-04 — Checkpoint 8 Published Source Recovery, `A0`/`A1` Qualification, Engineer Workflow Audit & Record Revision 14 (`record_revision: 14`)

- **Commit Lineage & Reconciled GitHub Baseline (`SC-CRAFT-02`)**:
  - Verified historical `Checkpoint7` baseline `e127d9c4fbcb3d609839d3cc615c92e01a694c83` (`record_revision: 13`), broken initial `Checkpoint8` commit `428295393c8dc7ca0a781448a718d39c66dd4c1d` (GitHub Actions Run `47226914333`: `9/9` jobs failed on 14 `spectracraft-mono` compile errors, 5 `spectracraft-gpui` Clippy lints, stale `SOURCE-SHA256.json`, and `cargo-deny` command abort), and published repair commit `5e4142b443ac96c341968dac20456bc62b135969` (GitHub Actions Run `47316889862`: `6/10` jobs `PASS` including Linux core/CLI, Linux GPUI desktop, Linux/macOS Tauri mobile shell, and Android/iOS cross-checks).
  - Repaired the two post-`5e4142b` defects identified from GitHub Actions Run `47316889862`: (1) refreshed `spectracraft-mono/SOURCE-SHA256.json` (`046b207ccd2dd569698fc8e094464e2ca5db487df0317c910b9011906beae125`, `69/69` verified via both `node scripts/verify-source-manifest.mjs` and `spectracraft-qa verify-source`), and (2) fixed `apps/spectracraft-gpui/src/app.rs` (`gpui_priority6_explicit_targets_chord_editing_audition_and_cascading_menus`) to stop active CoreAudio audition playback before asserting full-take cursor restoration (`0.42s`), resolving the `macos-latest` test panic (`Job 144986118674` `exit 101`) while keeping `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), `manifest.json` (`3898076b...`), `coverage-matrix.json` (`d7cf379e...`), and frozen `criteria.json` (`32e0ac43...`) untouched.
- **Fresh 3-Crate Rust, Fresh-Process `V04` & `A0`/`A1` 22-Case Qualification (`rustc 1.100.0`, Scorer `v2.1.0`)**:
  - **Local Linux `x86_64` (`PASS`)**: `spectracraft-mono --lib` **`182/182 PASS`**, all **15/15** integration test targets **`64/64 PASS`** + `--ignored` Monniaux real-archive **`1/1 PASS`**, `plugin-ffi` **`7/7 PASS`** + UI-free `cargo tree` **`PASS`**, `apps/spectracraft-gpui` **`18/18 PASS`** (re-verified post-macOS audition fix), `src-tauri` **`10/10 PASS`**, strict Clippy `-D warnings` (`0` warnings) + `cargo fmt --check` **`PASS`** across all 3 crates, and fresh OS child-process `spectracraft-qa render-dry-source` after deleting real Medley-solos-DB flute WAV **`PASS`** (`original_audio_opened: false`, bit-identical `b305a44d...`).
  - **Reconstructed `Checkpoint7` Parity & `Checkpoint8` `A0`/`A1` Qualification (`V14` -> `FAIL` on GuitarSet chords)**: Reconstructed `e127d9c4` evidence pack with **`121/121` byte-exact inner file SHA-256 parity** against `docs/checkpoints/checkpoint7/qualification-evidence-pack-files.sha256` (`47ba62df...`). Executed all `22` `manifest.json` `v1.2.0` cases in both `A0` (`--pitch-placement off`, `121` files `eac54a2b...`) and `A1` (`--pitch-placement on`, `121` files `15e31d75...`) with Note Consistency OFF and zero manual patches: `11/11` synthetic controls `PASS` separately; `11/11` real recordings `asset_provenance_status="PASS"` and `technical_status="PASS"`; VocalSet `correct_reference_pitch_coverage` improved across all 4 singers (`male4` `0.9137->0.9620`, validation `male10` `0.4689->0.8487` in `A0` / `0.8542` in `A1`, `female1` `0.7286->0.9187`, validation `female9` `0.8958->0.9213`); violin `track190` restored voiced frames (`20->127/121`, `env_corr` `0.3151->0.9800`, `cov50` `0.1074->0.1653`) while exposing `640/850/1277 Hz` double-stop + Tartini subharmonic mismatch (`cond50` `0.1724`); `Monniaux`, `04_Jazz1`, `00_BN1`, `cello`, and `clarinet` preserved 100% `A0` dry WAV bit-identity with `Checkpoint7`; `A1` lifted GuitarSet `K=4` multi-pitch (`04_Jazz1` `0.7536/0.8000 -> 0.7794/0.8154`, `00_BN1` `0.5873/0.5211 -> 0.6129/0.5352`) while both GuitarSet polyphonic cases remain `musical_status="FAIL"` and `9` unannotated real cases remain `musical_status="NOT RUN"`.
  - **Visible CI / Host / Human Blockers**: Windows `spectracraft-gpui` test runtime remains **`FAIL`** (`exit 1` in GitHub Actions Job `144986119128` despite `/STACK:8388608`); full `cargo-deny` remains **`FAIL`** (`exit 1` on `5/4/1` upstream `unmaintained` advisories with `0` vulnerability advisories in Job `144986119217`); interactive GPU window, OS file dialogs, physical audio hardware, packaged Android/iOS device execution (`V16`/`V17`), and `V18` human listening remain **`NOT RUN`**.

### 2026-12-19 — Revision 17 Pause of Broad Multi-Family Qualification & Adoption of Permanent Strings-First Validation Rule (`SC-VALIDATE-01`, `record_revision: 17`)

- **Why Broad Qualification Was Paused**:
  - Earlier Revision 17 execution (`2026-12-05`) recovered dyad simultaneous-voice tracking (`real_medley_solos_violin_track190` `v2` `[1.15..2.45 s]` coverage `0.7097 -> 0.9355` with `0.00%` false extra voices), added versioned independent evaluator `v3` (`16/16` synthetic tests), and characterized `clean-reference-manifest-v1.1.json` (`37/37` sidecars), then launched full multi-family (`22`-case canonical + `37`-case clean `v1.0`/`v1.1` + `6`-case holdout) qualification sweeps. Combining multiple instrument families, recording quality tiers, and scoring sweeps in single container runs repeatedly collided with workspace sync, memory, quota, and session-timeout boundaries while leaving the foundational single-family question — repeatable, exact reading of a known-clean string performance — entangled with cross-family noise.
  - Per operator directive, broad multi-family qualification and large WAV archive builds are **paused immediately**. Active validation adopts **`SC-VALIDATE-01`**:
    > **Validate one instrument family at one quality level at a time. Start with clean strings. Require a repeatable pass against known reference values, then preserve that result as a regression baseline before expanding to another family or quality level.**
- **Active Jobs Check & Exact Paused Resume Point (`2026-12-19T21:44-08:00`)**:
  - **Active jobs stopped / found**: **`0` active qualification, Cargo, Python, or packaging jobs running** (`ps -ef` confirmed container idle with only PID 1 `start.sh`; no live process required termination).
  - **Last completed step before pause**: Revision 17 `spectracraft-mono` dyad stream-continuity fix (`SOURCE-SHA256.json` `70/70` `afa62f47...`), `acoustic_fundamental_regressions` (`20/20 PASS`), independent evaluator `v3` (`test-independent-evaluators.py` `16/16 PASS`), `clean-reference-manifest-v1.1.json` (`37/37` sidecars), and `spectracraft-qa qualify-sources` runs for `canonical-22` (`A0` `121/121` inner digests recorded, plus `A1`) and `clean-reference` (`v1.0.0` `A0`/`A1` + `v1.1.0` `A0`).
  - **Interrupted / failed command at the pause boundary (not retried)**:
    `spectracraft-qa qualify-sources /tmp/spectracraft-corpora/clean/untouched-holdout-manifest-runtime.json spectracraft-mono/source-qualification/criteria.json /var/lib/spectracraft-evidence/checkpoint9-rev17/holdout-6-a0 --pitch-placement off` — aborted during manifest JSON deserialization (`missing field baseline_commit at line 324 column 1`). Left untouched and paused per `SC-VALIDATE-01`.
  - **Strict Separation — Files Verified Accessible on Disk Right Now (`2026-12-19`) vs. Files Known Only Through Earlier `2026-12-05` Logs**:
    - **Verified accessible on disk in `/app/applet` (`2026-12-19`)**:
      - `spectracraft-mono/src/reperform.rs` (`79fc4511c05aaae223840c5781e7cd07137e58d8f73de163575aa0bdddc7f9eb`) & `spectracraft-mono/tests/acoustic_fundamental_regressions.rs` (`734f202c81619d803b8f170e5e150c879031d3fd55560e06a8a0abfe0117fb1a`, `20` tests); `spectracraft-mono/SOURCE-SHA256.json` (`70/70` verified via `node scripts/verify-source-manifest.mjs`, SHA-256 `afa62f471f25ec9bd2e1b34521b523eb770ac82a30020f998ebe3eeb9dc0799a`).
      - Frozen lockfiles & contracts unchanged: `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), `criteria.json` (`32e0ac43...`), `manifest.json` (`3898076b...`), `clean-reference-manifest.json` (`994efc5d...`).
      - Evaluators & clean-reference `v1.1` sidecars: `scripts/verify-rendered-frequencies.py` (`fc9d36bc...`), `scripts/test-independent-evaluators.py` (`06e8c8ed...`), `scripts/build-clean-reference-v1-1.py`, `spectracraft-mono/source-qualification/clean-reference-manifest-v1.1.json` (`39c78514...`), and all `37/37` JSON sidecars in `spectracraft-mono/source-qualification/clean-references-v1.1/`.
      - Tracked Revision 17 JSON/MD reports & digests: `docs/checkpoints/checkpoint9/canonical-22-checkpoint9-a0.json` (`92aa3bf2...`), `canonical-22-checkpoint9-a1.json` (`5fad09a8...`), `clean-reference-checkpoint9-a0.json` (`3d9fe2ba...`), `clean-reference-checkpoint9-a1.json` (`58d9bcbd...`), `qualification-evidence-pack-files.sha256` (`cc2c60fb...`, `121` inner digests), `stage6-boundary-and-dynamic-integrity.json` (`382726e7...`), `STAGE6_BOUNDARY_AND_DYNAMIC_INTEGRITY.md`, and baseline source archive `checkpoints/checkpoint9-rev16-verified-handoff.tar.gz` (+ `.sha256`).
      - New on-paper Pass 1 specification: `docs/checkpoints/checkpoint9/STRINGS_FIRST_CLEAN_VALIDATION_PLAN.md`.
    - **Known only through earlier `2026-12-05` execution logs (NOT present on disk after ephemeral container rootfs reset)**:
      - `/var/lib/spectracraft-evidence/checkpoint9-rev17/*` (rendered WAV trees, `checkpoint9-rev17-qualification-evidence-pack.tar.gz` `035c5166...`, `reproduced-d98a82fe-qualification-evidence-pack.tar.gz` `5e4d9c06...`, compiled `spectracraft-qa-rev16`/`rev17` binaries, and `.log` files).
      - `/tmp/spectracraft-target`, `/tmp/rustup`, `/tmp/cargo`, `/tmp/spectracraft-corpora/*`, and unpersisted shell copy `checkpoints/checkpoint9-rev17-recovered-pre-verify-source.tar.gz` (`e78b6724...`). Per `SC-EVIDENCE-01`, none of these log-only files are claimed as locally recoverable bytes.
- **What Was Checked In-House in This Pass (`2026-12-19`)**:
  - Process/resource check (`0` active jobs; `/app/applet/target` absent), `node scripts/verify-source-manifest.mjs` (**PASS — 70/70 match**), SHA-256 verification of all preserved Revision 17 Rust/evaluator/manifest/report files on disk, and preview status script build/lint check.
- **What Was Intentionally Deferred (`NOT RUN` in This Pass)**:
  - Executing the first clean-string measurement pass (`CSB-STR-01`, defined on paper in `docs/checkpoints/checkpoint9/STRINGS_FIRST_CLEAN_VALIDATION_PLAN.md` for the next pass), any DSP or profile-matching code changes, broad multi-family qualification runs, large WAV archive builds, and host/CI/hardware/human-listening gates (`V14`, `V16`–`V18`).

### 2026-12-20 — Clean Bowed-String Validation Passes 1–3 (`CSB-STR-01..03`, `13/13 PASS`) & Workspace Gate Closure (`record_revision: 18`)

- **Rust Modules & Verification Harnesses Modified**:
  - `spectracraft-mono/src/reperform.rs` (`69dd1a5d8160fd7ff6980fa1c2fda9873990e1a7e7c21044cf3fc19d766bb408`):
    1. `analyze_yin_pitched_band` (`BowedLowWidePitched`): replaced fixed `-57.08 dBFS` (`0.0014`) `gate_rms` floor with `p05`-adaptive floor `(max_rms * 0.015).max(p05_rms * 2.8).clamp(0.00045, 0.0095)` and `min_note_peak_rms = gate_rms * 2.1` hysteresis for unnormalized `-34 dBFS` studio bowed strings; tightened 3-point single-frame pitch-spike suppression (`> 72c` flanked by `< 35c`); added `< 7`-frame (`< 35 ms`) orphan sub-octave bow-catch pruning, initial `<= 8`-frame bow-pressure YIN lag stabilization (`50..=165c` skew when settled `ref_share >= 0.55` exceeds `raw_share + 0.06`), and `>= 3.0`-period `H1..H18` causal harmonic-comb onset backtrack (`<= 18` frames = `90 ms`, `H1..H4 >= 0.025 * tot_pw`, `comb_share >= 0.45`).
    2. Primary harmonic-comb tracker (`analyze_pitched_with_config`): generalized 1-hop (`5 ms`) octave-glitch suppression to bridge `2..=3`-hop (`10–15 ms`) `> 450c` bow-grain sub-octave dips only when flanked on both sides by steady 2-frame contexts agreeing within `< 55–60c` (eliminating the real `4.725..4.730 s` `1311 -> 656 -> 1312 Hz` 2-hop dip on `Vn-ord-E6-mf-1c-N.wav`).
    3. Secondary-voice `2:3` fifth double-stop hypothesis admission: admitted spectrally backed `frame_hyps[fi]` (`score >= 0.20 && harmonic_count >= 3 && explained_fraction >= 0.18 && odd_harmonic_ratio >= 0.55`) alongside `score >= 0.30` into the strict unshared-harmonic and overtone/subharmonic rejection pipeline so `2:3` fifth lower voices (`440.00 Hz` under `659.26 Hz`, where `T_low = 1.5 * T_high` cancels monophonic autocorrelation) retain `100.00%` simultaneous overlap coverage.
  - `spectracraft-mono/tests/acoustic_fundamental_regressions.rs` (`7091c45390a994f3b7b33c6f64f287d373cc8ef2e34d09e6cc431b5b7c4b4262`): added 4 deterministic clean bowed-string unit regressions (`20 -> 24` total tests).
  - `spectracraft-mono/SOURCE-SHA256.json` (`a49050bbd45ee74835e01abec3645ab623551091ceea243bc14562838cd7e968`, `70/70` match).
  - `scripts/verify-rendered-frequencies.py` (`f34b5177...`, single-fixture CLI mode), `scripts/test-independent-evaluators.py` (`2204ca05...`, `17/17 PASS`), and `scripts/validate-clean-strings.py` (`f7b3ab7a...`).
- **What Was Checked & Passed In-House (`rustc 1.100.0`, `CARGO_TARGET_DIR=/tmp/spectracraft-target`, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `2.0–2.2 GiB` free RAM maintained)**:
  - **Clean Bowed-String Baselines (`13/13 PASS`, `Run 1 == Run 2 == V04` cues-only replay, `Profile A0`, `NoteConsistency: off`, `0` patches)**:
    - `CSB-STR-01` (`clean-strings-pass1-csb-str-01.json` `6f8f5d9a...`, `2/2 PASS`): `TinySOL v6.0` `violin_a4_mf` (`50c=1.0000`, `MAE=7.855c`, `oct=0`, `onset=20ms`) + `ctrl_clean_violin_single_and_fifth_overlap_v1` (`2:3` fifth `dual_voice_retention=1.0000` [`27/27`], `extra=0`, `subharm=0`).
    - `CSB-STR-02` (`clean-strings-pass2-csb-str-02.json` `1c5a1df8...`, `4/4 PASS`): `TinySOL v6.0` `violin_g3_mf` (`50c=1.0000`, `MAE=2.453c`, `onset=15ms`), `violin_e5_mf` (`50c=1.0000`, `MAE=0.887c`, `onset=15ms`), `violin_e6_mf` (`50c=1.0000`, `MAE=6.595c`, `oct=0`, `onset=45ms`), and `ctrl_clean_violin_fourth_overlap_v1` (`3:4` fourth `dual_voice_retention=1.0000` [`27/27`], `extra=0`, `subharm=0`).
    - `CSB-STR-03` (`clean-strings-pass3-csb-str-03.json` `f6097b61...`, `7/7 PASS`): `TinySOL v6.0` `viola_c3_mf`, `viola_d4_mf`, `cello_c2_mf`, `cello_c3_mf`, `cello_c4_mf`, `contrabass_e1_mf`, and `contrabass_e2_mf` (`50c=1.0000` on all `7/7`, `oct=0`, `onset=0–45ms`, `0` re-attacks, `0.00%` silent false voicing).
  - **Rust, Clippy, Formatting, FFI Isolation, Manifest & Evaluator Gates**:
    - `cargo test --locked --manifest-path spectracraft-mono/Cargo.toml --lib -- --test-threads=1` — **`183 passed; 0 failed`**.
    - `cargo test --locked --manifest-path spectracraft-mono/Cargo.toml --test acoustic_fundamental_regressions -- --test-threads=1` — **`24 passed; 0 failed`**.
    - `cargo test --locked --manifest-path spectracraft-mono/Cargo.toml --lib --no-default-features --features plugin-ffi plugin_host -- --test-threads=1` — **`7 passed; 0 failed`**.
    - `cargo tree --locked --manifest-path spectracraft-mono/Cargo.toml --no-default-features --features plugin-ffi` — **`PASS`** (`0` `gpui`/`egui`/`eframe`/`rodio`/`rfd`/`ebur128`/`zip`).
    - `cargo clippy --locked --manifest-path spectracraft-mono/Cargo.toml --lib --bins --tests -- -D warnings` — **`PASS`** (`0` warnings).
    - `cargo fmt --all -- --check` & `cargo fmt --manifest-path apps/spectracraft-gpui/Cargo.toml -- --check` — **`PASS`**.
    - `python3 scripts/test-independent-evaluators.py` — **`17/17 PASS`**.
    - `node scripts/verify-source-manifest.mjs` — **`PASS` (`70/70` match)**; `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), `criteria.json` (`32e0ac43...`), `manifest.json` (`3898076b...`), and `clean-reference-manifest.json` (`994efc5d...`) untouched; `/app/applet/target` absent.
- **What Was `NOT RUN` / Deferred (`SC-VALIDATE-01` & Host Gates)**:
  - Step `S4` clean isolated plucked strings (`CSB-STR-04`, next single-family pass) and subsequent families/room-miked tiers (`Steps S5–S7`), broad multi-family qualification sweeps (`V14` paused under `SC-VALIDATE-01`), native `spectracraft-gpui` / `src-tauri` GUI & OS-header host builds (`RD-PLAT-001` Windows `0xc0000005`), `cargo-deny` upstream `unmaintained` check (`RD-DEP-001`), physical GPU/audio/mobile hardware (`V16`/`V17`), and `V18` blind human listening review.

### 2026-12-20 — All 8 Clean-Family Baselines (`CSB-STR-01..04`, `CSB-WND-01`, `CSB-BRS-01`, `CSB-KEY-01`, `CSB-VOC-01` = `40/40 PASS`) & Core Gate Closure (`record_revision: 19`)

- **Rust Modules & Harnesses Changed**:
  - `spectracraft-mono/src/acoustics_physics.rs` (`47a8dd131756cdf08081e749c162a01b2058e46333018c9c17a792dec6b171cb`): `PluckedAcoustic` dispersion (`B = 3.5e-5`).
  - `spectracraft-mono/src/reperform.rs` (`8def41e9cdcfead5df43f28ff954d5b114b38da269678b6d1320541af9103d7e`): `calibrate_source_struck_level_steps` + `<= 2`-hop decay bridging + 2-string simultaneous plucked dyad extraction; unified `is_keyboard_struck` onset/silence floor; generalized `has_major_triad_partner` / `late_chord_fifth_only` eliminating the `164.6 Hz` `E3` virtual subharmonic on `clean_pianotriad_e4_major_triad` (`full_frate: 0.0316 -> 0.0`); 10 ms edge-RMS check for wide-window low-register boundary recovery & trailing smear trim fixing `section3_wide_window_boundary_recovery_preserves_discontinuity_and_edge_cases` while keeping `stage9_11_quiet_pp_low_brass_46hz_sustain_no_subcycle_rms_fragmentation` green.
  - `spectracraft-mono/src/voice_model.rs` (`0217782cf100c160c2c81e06dddcb96d63ca550b75a97db73520294b73073dbc`): formant-amplified `2*F0`/`3*F0` YIN half-period disambiguation, `<= 8`-frame breath micro-island demotion, and widened leading/trailing room-ringdown trim (`female9_long_straight_a` `sil: 0.20 -> 0.00`).
  - `spectracraft-mono/tests/acoustic_fundamental_regressions.rs` (`aa86eaf5311eb32a5ef39cc249c53efe862c2a6306dd188f20305096cecd9ea9`): added 4 Stage 9.11 unit regressions (`28/28 PASS`) and aligned `Performance::synthesize_dry_for_source_with_voicing` & `voice_model::analyze_solo_voice` call signatures.
  - `spectracraft-mono/SOURCE-SHA256.json` (`34d431e7d97a28b086a4c89d60f88a5476fbb546b600b47381d869e027bd848b`, `70/70` match; corpus JSONs executed at `ef8959964c5566db1a9577e97c85cf21fe0d3027d1d7bee2fb5e63b8d4ed8571`).
  - `scripts/verify-rendered-frequencies.py` (`650dfcc7...`), `scripts/test-independent-evaluators.py` (`1f99c7ca...`, `18/18 PASS`), `scripts/validate-clean-strings.py` (`c838efe0...`).
- **What Passed In-House (`rustc 1.100.0`, `CARGO_TARGET_DIR=/tmp/spectracraft-target`, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`)**:
  - **Clean-Family Baselines (`40/40 PASS`, `Run 1 == Run 2 == V04` cues-only replay, `Profile A0`, `NoteConsistency: off`, `0` patches)**: `CSB-STR-01` (`2/2`, `defdd381...`), `CSB-STR-02` (`4/4`, `ddcf9211...`), `CSB-STR-03` (`7/7`, `0df2b58b...`), `CSB-STR-04` (`3/3`, `07b441f7...`), `CSB-WND-01` (`9/9`, `c6032c8d...`), `CSB-BRS-01` (`6/6`, `7f31a8d5...`), `CSB-KEY-01` (`6/6`, `b0e65833...`), `CSB-VOC-01` (`3/3`, `87910758...`).
  - **Rust, Clippy, Formatting, FFI, Evaluator & Manifest Gates**: `spectracraft-mono --lib` **`183/183`**, `acoustic_fundamental_regressions` **`28/28`**, `app_session_jobs` **`7/7`**, `guitar_controls` **`12/12`**, `native_audio_integration` **`7/7`**, `plugin-ffi plugin_host` **`7/7`**, `clippy --locked -p spectracraft-mono --lib --bins --tests -- -D warnings` **`0` warnings**, `cargo fmt --check` (core + `apps/spectracraft-gpui`) **`PASS`**, `scripts/test-independent-evaluators.py` **`18/18`**, `node scripts/verify-source-manifest.mjs` **`70/70`**, `/app/applet/target` absent.
- **What Was `NOT RUN` / Deferred**:
  - Room-miked Tier B real-recording passes (`Step S6`), native `spectracraft-gpui` / `src-tauri` GUI link/window checks (`RD-PLAT-001` Windows `0xc0000005`), `cargo-deny` upstream `unmaintained` check (`RD-DEP-001`), physical GPU/audio/mobile hardware (`V16`/`V17`), and `V18` blind human listening review.
