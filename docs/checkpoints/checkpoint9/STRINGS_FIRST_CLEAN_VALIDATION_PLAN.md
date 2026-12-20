# SpectraCraft Pass 1 On-Paper Specification — Clean Bowed Violin Single-Note & Two-Note Overlap Validation (`SC-VALIDATE-01` / `CSB-STR-01`)

- **Date Specified**: `2026-12-19` (`record_revision: 17`, on-paper specification only — **execution deferred to next pass**)
- **Governing Rule (`SC-VALIDATE-01`, `SPECTRACRAFT_BIBLE.md` §22)**:
  > **Validate one instrument family at one quality level at a time. Start with clean strings. Require a repeatable pass against known reference values, then preserve that result as a regression baseline before expanding to another family or quality level.**
- **Baseline Registry Slot**: `CSB-STR-01` in `docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md` (`Status: Pending measurement`)
- **Engine Revision Under Test**: Preserved Revision 17 workspace (`spectracraft-mono/SOURCE-SHA256.json`: `afa62f471f25ec9bd2e1b34521b523eb770ac82a30020f998ebe3eeb9dc0799a`, `70/70` matched; zero DSP changes permitted before baseline measurement)

---

## 1. Fixed Neutral Dry Reconstruction Settings

All Pass 1 measurements MUST run through Stage 1 neutral dry synthesis only, with zero musical correction or post-dry coloration:

| Setting | Required Value | Rationale |
| :--- | :--- | :--- |
| `source_catalog_id` | `strings___bowed_violin__solo_` (`SourceRegenKind::BowedViolin`) | Isolated solo bowed violin target |
| `PitchPlacementMode` | `Off` (`Profile A0`, CLI `--pitch-placement off`) | Neutral acoustic evidence reading without pitch snapping (`SC-ACOUSTIC-01`) |
| `NoteConsistency` | `false` (`strength = 0.0`) | No phrase-level pitch pulling |
| Manual `NoteEditPatch` / `RegionEdit` | `0` patches, Stage 2 bypassed | No human or post-hoc repair |
| Stages 3–5 (Mic / Room / Plugin) | Bypassed (Stage 1 `dry_a` / `dry_candidate.wav` only) | Isolates Stage 1 analysis and fresh physical synthesis |
| Build & scratch directories | `CARGO_TARGET_DIR=/tmp/spectracraft-target`, outputs in `/tmp/spectracraft-clean-strings-pass1` | Prevents synchronized workspace `/app/applet/target` I/O stalls (`SC-RESOURCE-01`) |

---

## 2. Exact Source Identity & Ground-Truth Reference Values

Because `TinySOL v6.0` (`CC BY 4.0`) provides studio-grade single isolated bowed notes with verified pitch/decay characterization but contains **zero two-note bowed double-stops**, and `Medley-solos-DB` `violin_track190` lacks publisher note-boundary timestamps (`annotation_reference: null`), Pass 1 pairs **one real `CC BY 4.0` studio single-note bowed-violin recording (`Fixture 1A`)** with **one deterministic controlled bowed-violin source containing both a single-note passage and a two-note overlap with exact known start/end times and frequencies (`Fixture 1B`)**.

### Fixture 1A — Freely Licensed Clean Studio Single-Note Bowed Violin (`clean_tinysol_violin_a4_mf`)

- **Library & License**: `TinySOL v6.0` (IRCAM Studio, Zenodo `https://zenodo.org/records/3685367`, `CC BY 4.0`)
- **Archive Entry**: `Strings/Violin/ordinario/Vn-ord-A4-mf-2c-N.wav`
- **Publisher Checksums**: `archive_md5:36030a7fe389da86c3419e5ee48e3b7f`, `metadata_md5:a86c9bb115f69e61f2f25872e397fc4a`
- **Exact WAV SHA-256**: `827ee29efe97a8c89b4fb00407a05a0ff1b5fc8acda9e276c25f41580bb4471f`
- **Format & Cleanliness** (from `spectracraft-mono/source-qualification/clean-references-v1.1/clean_tinysol_violin_a4_mf.json`):
  - `44,100 Hz`, `1` channel (`PCM16`), `351,721` frames (`7.975533 s`), `0` clipped samples
  - Peak `-29.46 dBFS`, active RMS `-41.16 dBFS`, studio background floor `-96.68 dBFS` (`55.52 dB` SNR)
- **Known Pre-Characterized Reference Values**:
  - **Nominal score label**: `A4` (`MIDI 69`, nominal `A440 = 440.0000 Hz`)
  - **Measured IRCAM studio reference fundamental (`f_ref`)**: **`442.4415 Hz`** (`+9.58 cents` above `440.00 Hz` due to IRCAM `A4 ≈ 442 Hz` orchestral tuning; independent unrestricted YIN median `441.4972 Hz`). *Pitch error MUST be computed against the actual `442.4415 Hz` recording reference (and cross-checked against frame-wise original contour), never against an unverified `440.00 Hz` assumption.*
  - **Known timing regimes**:
    - Active bowed excitation interval: **`[0.0800 s, 6.3800 s]`** (`onset_s = 0.0800 s`, `active_release_s = 6.3800 s`)
    - Passive periodic string/body resonance interval: **`[6.3800 s, 6.8197 s]`** (`actual_note_termination_s = 6.8197 s`, `28.15 dB` above room floor, monotonic decay, zero re-attack)
    - Audible room-tail fade completion: `7.4400 s`
    - Post-termination room background silence: **`[7.4400 s, 7.9755 s]`**
  - **Expected simultaneous voice count**: `1` voice throughout `[0.0800 s, 6.8197 s]`; `0` voices in `[7.4400 s, 7.9755 s]`.

### Fixture 1B — Controlled Known-Values Bowed Violin Single-Note + Two-Note Overlap (`ctrl_clean_violin_single_and_fifth_overlap_v1`)

- **Source Type**: Deterministic Rust-generated clean bowed-violin signal (`48,000 Hz`, mono, `144,000` frames = `3.000000 s`, `0` room reverberation, exact mathematical ground truth, reproducible WAV SHA-256 recorded on generation before running SpectraCraft).
- **Harmonic Construction**: Bowed Helmholtz-like sawtooth/body-shaped harmonic series (`H1..H14` below `< 0.45 * fs`, amplitude roll-off `1 / k^1.15` with mild violin bridge-formant emphasis around `2.2–3.2 kHz`, `35 ms` raised-cosine bow engagement ramp, `38 ms` passive string exponential release constant `tau_release`, peak normalized to `-12.0 dBFS`, zero added noise).
- **Exact Known Timeline & Reference Values**:
  1. **Pre-roll silence**: `[0.0000 s, 0.1500 s]` -> `0` active voices (`0.0` amplitude).
  2. **Passage 1 — Single-note bowed `A4`**:
     - Active excitation: **`[0.1500 s, 0.9500 s]`** (`duration = 0.8000 s`), `1` voice at exact **`f_1 = 440.0000 Hz`** (`A4`).
     - Passive resonance decay: **`[0.9500 s, 1.0800 s]`** (exponential decay dropping below `-72 dBFS` by `1.0800 s`).
  3. **Inter-passage silence**: `[1.0800 s, 1.2500 s]` -> `0` active voices.
  4. **Passage 2 — Two-note bowed overlap (`A4 + E5` open-string fifth)**:
     - Active simultaneous overlap: **`[1.2500 s, 2.4500 s]`** (`duration = 1.2000 s`), `2` simultaneous voices:
       - Voice 1: **`f_1 = 440.0000 Hz`** (`A4`, active `[1.2500 s, 2.4500 s]`)
       - Voice 2: **`f_2 = 659.2551 Hz`** (`E5`, equal-tempered `MIDI 76`, active `[1.2500 s, 2.4500 s]`, creating realistic `1.49 Hz` near-`3:2` harmonic beating at `3 * f_1 = 1320.00 Hz` vs `2 * f_2 = 1318.51 Hz` and testing virtual `220.00 Hz` `A3` Tartini subharmonic immunity).
     - Passive resonance decay: **`[2.4500 s, 2.6000 s]`** (monotonic exponential decay below `-72 dBFS`).
  5. **Post-termination silence**: `[2.6000 s, 3.0000 s]` -> `0` active voices.

---

## 3. Exact Comparison Protocol Against Reference Values

Regenerated Stage 1 dry audio (`dry_candidate.wav`) and immutable `cues.json` are evaluated independently via `scripts/verify-rendered-frequencies.py` (`--evaluator-version v3`, `40 ms` frame hop, anti-aliased, no `1200 Hz` ceiling) and `spectracraft-qa`:

### 3.1 Pitch and Octave (No Octave Folding)
1. **Unfolded Cents Error**: For each reference-active frame `t` and reference pitch `f_ref`, match the nearest detected rendered pitch `f_cand(t)` and compute:
   $$\Delta c(t) = 1200 \cdot \log_2\!\left(\frac{f_{\text{cand}}(t)}{f_{\text{ref}}}\right)$$
   Octave folding (`mod 1200`) is **strictly forbidden**.
2. **In-Target Frame Accuracy & Displacement**: Report `within_50c_rate` (fraction of active reference frames with $|\Delta c(t)| \le 50.0\text{ cents}$), `mean_abs_error_cents`, and `median_abs_error_cents` across in-octave matched frames.
3. **Separate Wrong-Octave & Subharmonic Count**: Separately count and report `wrong_octave_or_subharmonic_frames` (and rate), defined as any frame where $f_{\text{cand}}(t)$ misses $f_{\text{ref}}$ (`> 50 c`) and falls within `±50 cents` of $r \cdot f_{\text{ref}}$ for $r \in \{\tfrac{1}{4}, \tfrac{1}{3}, \tfrac{1}{2}, \tfrac{2}{3}, 2, 3, 4\}$ (explicitly catching `221.2 Hz` / `884.9 Hz` octave flips on Fixture 1A and `220.0 Hz` virtual Tartini subharmonic lock on Fixture 1B's `440 + 659.26 Hz` fifth).

### 3.2 Timing (Active Release Separated From Passive Resonance Decay)
1. **Note Start (`Onset`) Error**: Compare each detected note start $t_{\text{start}}$ against known $t_{\text{onset,ref}}$ (`0.0800 s` on Fixture 1A; `0.1500 s` for Segment 1 and `1.2500 s` for both overlap voices on Fixture 1B):
   $$e_{\text{onset}} = |t_{\text{start}} - t_{\text{onset,ref}}|$$
2. **Note End (`Active Release` vs. `Passive Resonance`)**: A reconstructed note termination $t_{\text{end}}$ is timing-compliant when:
   - Active sustain remains voiced through at least $t_{\text{active\_release,ref}} - 0.050\text{ s}$,
   - Termination $t_{\text{end}}$ occurs no later than $t_{\text{passive\_end,ref}} + 0.050\text{ s}$ (`[6.3300 s, 6.8697 s]` on Fixture 1A; `[0.9000 s, 1.1300 s]` and `[2.4000 s, 2.6500 s]` on Fixture 1B), and
   - Energy during $[t_{\text{active\_release,ref}}, t_{\text{end}}]$ decays monotonically (`0` false post-release re-attacks).
3. **Silent-Interval False Voicing**: Count any voiced frame emitted in true pre-onset, inter-note, or post-termination silence (`[7.4400 s, 7.9755 s]` on Fixture 1A; `[0.0000 s, 0.1000 s]`, `[1.1300 s, 1.2000 s]`, and `[2.6500 s, 3.0000 s]` on Fixture 1B).

### 3.3 Simultaneous Voices (Retention, Missing Voices & Additional Voices)
1. **Dual-Voice Overlap Retention**: Across Fixture 1B's known overlap window `[1.2500 s, 2.4500 s]` (`30` frames at `40 ms` hop; interior steady window `[1.3000 s, 2.4000 s]` reported alongside), compute the fraction of frames simultaneously containing **both** Voice 1 (`440.0000 ± 50 c`) and Voice 2 (`659.2551 ± 50 c`).
2. **Missing-Voice Count & Rate**: Count overlap frames retaining only `1` voice or `0` voices, broken down separately by `missing_voice_1_a4_frames` and `missing_voice_2_e5_frames`.
3. **Additional (False Extra) Voice Count & Rate**: Count frames emitting any pitch outside `±50 cents` of the active reference set (`> 1` voice during Fixture 1A or Fixture 1B Segment 1; `> 2` voices or an unreferenced pitch during Fixture 1B Segment 2).

---

## 4. Pre-Declared Pass 1 Acceptance Thresholds (Frozen Before Measurement)

Every criterion below MUST pass across **two consecutive independent runs** with bit-identical `cues.json` and `dry_candidate.wav` SHA-256 digests (plus `V04` fresh-process cues-only synthesis after removing source WAV access):

| Dimension | Metric | Fixture 1A (`clean_tinysol_violin_a4_mf`) | Fixture 1B (`ctrl_clean_violin_single_and_fifth_overlap_v1`) |
| :--- | :--- | :---: | :---: |
| **Repeatability & Isolation** | Run-1 vs Run-2 `cues.json` & `dry.wav` SHA-256 + `V04` cues-only SHA-256 | `100%` bit-identical (`!= orig_sha256`) | `100%` bit-identical (`!= orig_sha256`) |
| **Pitch Accuracy** | Unfolded `within_50c_rate` across active excitation | **`>= 0.9800`** (`vs 442.4415 Hz`) | **`>= 0.9900`** (Seg 1 `440.00 Hz`) |
| **Pitch Displacement** | In-octave `mean_abs_error_cents` | **`<= 10.0 cents`** | **`<= 5.0 cents`** |
| **Octave / Subharmonic Integrity** | `wrong_octave_or_subharmonic_frames` / rate | **`<= 0.0100`** (`0` frames target) | **`0` frames (`0.00%`)** (zero `220 Hz` lock) |
| **Timing — Onset** | `|t_start - t_onset_ref|` per note | **`<= 0.050 s` (`50 ms`)** *(see Section 6 watch item)* | **`<= 0.050 s` (`50 ms`)** (Seg 1 & Seg 2) |
| **Timing — Release & Decay** | `t_end` inside `[active_release - 50 ms, passive_end + 50 ms]` & `0` post-release re-attacks | **`PASS`** (`[6.3300 s, 6.8697 s]`, `0` re-attacks) | **`PASS`** (`[0.9000 s, 1.1300 s]` & `[2.4000 s, 2.6500 s]`) |
| **Timing — Silence Immunity** | Silent-region `false_voicing_rate` | **`<= 0.0100`** (`[7.4400 s, 7.9755 s]`) | **`0` frames (`0.00%`)** |
| **Simultaneous Voices — Retention** | Fraction of `[1.2500 s, 2.4500 s]` retaining both `440.00` & `659.26 Hz` | `N/A` (monophonic `1`-voice control) | **`>= 0.9000`** full (`>= 0.9500` interior `[1.30..2.40 s]`) |
| **Simultaneous Voices — Missing** | Missing-voice rate across `[1.2500 s, 2.4500 s]` | `<= 0.0200` (`1`-voice drop rate) | **`<= 0.1000`** full (`<= 0.0500` interior) |
| **Simultaneous Voices — Extra** | False additional voice count / rate | **`<= 0.0100`** (`0` target) | **`0` frames (`0.00%`)** (Seg 1 & Seg 2) |

---

## 5. Repeatable Commands for the Next Pass (Do Not Run in This Documentation Pass)

```bash
# 1. Verify clean resource state and source manifest before compiling outside /app/applet
free -h && df -h /tmp
node scripts/verify-source-manifest.mjs

# 2. Build spectracraft-qa with CARGO_TARGET_DIR strictly in /tmp (one Cargo invocation at a time)
CARGO_TARGET_DIR=/tmp/spectracraft-target CARGO_BUILD_JOBS=2 \
  cargo build --release --locked --manifest-path spectracraft-mono/Cargo.toml --bin spectracraft-qa

# 3. Acquire ONLY the single CC BY 4.0 TinySOL violin A4 WAV (or extract single entry verified against SHA-256 827ee29e...)
#    and generate deterministic Fixture 1B WAV into /tmp/spectracraft-clean-strings-pass1/inputs/

# 4. Execute Run 1 and Run 2 neutral A0 dry synthesis + V04 source-deleted cues-only verification
/tmp/spectracraft-target/release/spectracraft-qa render-dry-source \
  /tmp/spectracraft-clean-strings-pass1/inputs/Vn-ord-A4-mf-2c-N.wav \
  strings___bowed_violin__solo_ \
  /tmp/spectracraft-clean-strings-pass1/run1/violin_a4_dry.wav \
  --cues-out /tmp/spectracraft-clean-strings-pass1/run1/violin_a4_cues.json \
  --pitch-placement off

# 5. Evaluate Pitch/Octave, Timing (active vs passive decay), and Simultaneous Voices via evaluator v3
python3 scripts/verify-rendered-frequencies.py \
  --evaluator-version v3 \
  --single-fixture-report /tmp/spectracraft-clean-strings-pass1/pass1-report.json
```

*(Note: Before running Step 5 in the next pass, verify whether `scripts/verify-rendered-frequencies.py` already exposes a single-fixture CLI flag or add a minimal read-only single-fixture invocation wrapper without altering `v1`/`v2`/`v3` scoring math.)*

---

## 6. Missing External References, Watch Items & Strict Claim Scope Limits

1. **Missing External Real-Audio Double-Stop Reference**:
   - `TinySOL v6.0` `ordinario` provides isolated single notes only (`Vn-ord-A4-mf-2c-N.wav`), and `Medley-solos-DB` `violin_track190` lacks publisher note-start/end timestamps.
   - `Fixture 1B` supplies exact ground-truth two-note overlap boundaries for Pass 1. Before claiming **real-recording** bowed double-stop timing qualification, acquire a freely licensed (`CC BY 4.0` / `CC0`, e.g., URMP isolated violin stem with score-aligned `.txt` note intervals or a dedicated studio-recorded open-fifth/fourth violin double-stop with pre-characterized timestamps).
2. **Known Pre-Declared Watch Item (`RD-ACOUSTIC-002`)**:
   - Historical `clean-reference` `v1.0.0`/`v1.1.0` logs noted a `30–90 ms` onset-foot ramp offset on gradual bowed attacks (`Vn-ord-A4-mf-2c-N.wav`). Pass 1 keeps the `<= 50 ms` onset criterion unweakened so any genuine onset-backtrack gap on `Fixture 1A` is measured directly and isolated cleanly.
3. **Strict Scope Limits of a Pass 1 Baseline**:
   - Passing `CSB-STR-01` validates **only**: isolated clean solo bowed violin (`strings___bowed_violin__solo_`), `ordinario` sustain, `mf` dynamic level, middle/upper-middle register (`A4–E5`), single note plus `A4+E5` fifth two-note overlap under neutral `Profile A0`.
   - It makes **zero claim** for low `G3` (`196 Hz`), extreme high `E6` (`1318.5 Hz`), `pp`/`ff` dynamics, wide vibrato/portamento, `pizzicato`/`spiccato`/`sul ponticello`, `1:2` octave double-stops, `viola`/`cello`/`contrabass`, room-miked/degraded recordings, or any non-string instrument family.

---

## 7. Preserved Long-Term Purpose of the Clean String Profile

1. **Deterministic Reference Comparison**: Once `CSB-STR-01` and subsequent clean-string registers/subtypes pass and are frozen in `PROTECTED_REGRESSION_REGISTRY.md`, the measured clean-string profile serves as an empirical reference for deterministic comparison — never as a static template substituted over a musician's performance.
2. **Three Honest Comparison Outcomes**: Comparing a later recording against the verified clean-string profile can establish only whether that recording:
   - **Matches** the tested clean-string profile within measured tolerances,
   - **Contains measurable acoustic content outside** that profile (e.g., room reverberation, bow/rosin scratch transients, microphone bleed, clipping, or non-`ordinario` articulation), or
   - **Falls beyond available measured evidence** (untested register, dynamic tier, articulation, or instrument).
3. **Mismatch Never Authorizes Automatic Stripping**: Detecting out-of-profile energy alone cannot determine whether that energy is unwanted interference or deliberate musical expression and must never trigger blind spectral removal (`Invariant #8`).
4. **Performance-Preserving Regeneration**: Any future clean-reference-informed regeneration must preserve the incoming performance's notes, timing, pitch contour, and expression (`Invariant #2`) while using verified clean-string physical behavior strictly as a synthesis reference (`Invariant #3`). Profile-matching code, DSP edits, broad qualification campaigns, and large WAV archives remain explicitly deferred outside this specification.
