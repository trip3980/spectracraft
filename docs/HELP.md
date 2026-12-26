# SpectraCraft User Guide & Studio Reference

## 1. What SpectraCraft Is: The Adobe Illustrator Moment for Sound

When graphic artists first encountered Adobe Illustrator after years of working in bitmap paint programs, a common first reaction was confusion: *"Is this another photo editor, or a painting tool?"* Zooming in 1,600% answered that question forever. Bitmap editors store pictures as grids of tiny colored squares—if you erase dust or rub a healing tool across a blemish repeatedly, adjacent squares blur together into a visible smudge. Vector illustration changed visual history by tracing shapes into clean mathematical Bezier curves that can be reshaped, scaled, and styled infinitely without ever blurring a single edge.

**SpectraCraft brings that exact mathematical transformation to recorded audio.**

- **Why SpectraCraft is NOT a traditional spectrogram or noise-reduction editor**: Conventional audio cleanup tools slice sound into a grid of Short-Time Fourier Transform (STFT) pixels. Drawing a box and hitting "attenuate" or "spectral heal" blurs or carves holes in that pixel grid—leaving watery musical-noise artifacts or a visible dull patch on the spectrum even when casual listeners struggle to put words to what changed.
- **Why SpectraCraft is NOT generative AI**: Neural audio enhancers and stem generators invent plausible-sounding waveforms from statistical training data, subtly altering the musician's phrasing, timing, or articulation. SpectraCraft contains **zero generative neural weights** and never hallucinates notes.
- **What SpectraCraft actually does**: On single-source instrument and vocal takes, SpectraCraft peels every real physical string vibration, breath harmonic, millisecond pluck transient, and wooden resonance into exact mathematical cosine-wave atoms and cubic Bezier curves (**0.0% raw noisy audio passthrough**), dropping unpitched microphone hiss cleanly into an auditable **Removed Air** bin. On full multi-instrument songs and multi-thousand-file archives, SpectraCraft streams zero-phase four-band speaker layers at `147.7x` real-time speed, lifts quiet musical body without raising room hiss, repairs dropouts, clipped peaks, and microphone plosives against `204` physical instrument priors, and mirrors or packages thousands of tracks non-destructively.

## 2. How the Four-Stage Pure-Mono Engine Works (`Laws 1–30`)

1. **Stage 1 — Post-Capture Multi-Exposure Residual HDR Peeling (`Law 25`)**: Like combining fast highlight shutter exposures with deep shadow exposures in computational photography, SpectraCraft analyzes fast `4 ms` transient windows alongside deep `32 ms` harmonic windows. Foreground harmonics are subtracted coherently in the time domain before measuring quieter inner voices, preventing loud bass strings from blinding delicate high overtones.
2. **Stage 2 — Tandem Monotone Cubic Bezier Note Strokes (`Law 26`)**: Extracted harmonics lock together into unified note strokes (`craft-geom`, `craft-pathops`, `craft-ease`) with a smooth pitch spine, separated vibrato oscillation, and click-free amplitude curves whose audio math matches GPUI screen geometry to better than one part in a billion.
3. **Stage 3 — Rosetta-Stone Fourth-Order Biharmonic Healing & Solidification (`Law 27`)**: Healthy intact regions remain untouched. Dead dropouts, digital clicks, or chopped frequency ceilings are bridged using fourth-order screened biharmonic differential equations guided by stiff-string dispersion, pluck-position comb physics, and viscoelastic damping across `204` peer-reviewed acoustic instrument priors.
4. **Stage 4 — Blackmagic DaVinci Intermediate Zone Grading, Concert Wood & Palm-Mute Damper (`Laws 28 & 29`)**: Dynamic envelopes map into Blackmagic DaVinci Intermediate logarithmic latitude space with Farbman edge-preserving separation so sustained inner chord voices bloom without blunting sharp nail or hammer attacks. Pure-mono strings couple into broad rosewood/cedar soundboard chambers, a six-open-string passive Sherman–Morrison bridge network (`>= 3.5`-semitone spacing so fretted chords never beat artificially), and three-allpass wooden recital-stage reflections that silence within `~85 ms` the instant a guitarist lays a palm across the strings.

## 3. Daily Studio Workflow: Three Real-Time Sliders & Solo Removed Air

SpectraCraft separates everyday artistic feel from deep acoustic telemetry so anyone can shape a world-class sound in seconds without drowning in technical clutter. Immediately after Stage-1 peeling or project open, SpectraCraft pre-warms separated Law-29 vector stems off-thread and builds a `1,200`-column visual bloom pyramid—so dragging any slider responds live (`< 5.4 ms` lock-free audio callback mixing with zero playback dropouts, `< 1%` CPU, and drag-coalesced single-step Undo) while the blue concert-bloom contour breathes in real time on the waveform canvas:

- **Fullness & Depth (`0%` to `100%`, Studio Default `35%`)**:
  - `0%` delivers the pure, ultra-clean rebuilt dry strings.
  - `35%–60%` adds intimate studio rosewood/cedar body warmth and subtle sympathetic wood air.
  - `100%` engages full grand-concert physical authority: phase-locked sub-octave (`0.5 * f0`) air-cavity coupling, Conklin quadratic bridge-tension warmth, `+5 dB` cedar/rosewood chest resonance, `+6 dB` DaVinci logarithmic sustain bloom between plucks, and 3-D mono wooden recital-hall depth (`23.5..138.4 ms` prime-diffused reflections) that automatically ducks behind pluck attacks and tucks into pure `-240 dBFS` silence on player palm mutes—all anchored to human-ear `750..2,400 Hz` midrange parity so the instrument never sounds distant or scooped.
  - *Tip*: Click the percentage badge next to any slider to snap back to the calibrated studio default.
- **Pluck Clarity (`0%` to `100%`, Studio Default `53%`)**: Controls millisecond transient edge snap separated via Farbman gradient weighting—glide left for velvety fingerstyle warmth or right for articulate nail and pick definition without digital clipping.
- **Floor Cleanliness (`0%` to `100%`, Studio Default `50%`)**: Crossfades the borderline harmonic persistence halo so ultra-delicate room air can be retained or tightened to black-velvet studio silence in real time.
- **Solo Removed Air (The Zero-Doubt Ear Check)**: Click **Solo Removed Air** at any time to hear *only* what SpectraCraft subtracted into the trash bin. Hearing pure steady microphone hiss with zero melody or guitar notes confirms immediately that 100% of the artist's tone stayed in your master.

## 4. Fixing Local Mistakes Without Smudging: Vector Touch-Ups & Four-Layer Triangulation

1. **Select the Exact Spot**:
   - **Full-Chord Time Range (`Drag`)**: Click and drag horizontally across the waveform canvas to bracket the exact start and end time.
   - **Single-String / Narrow Harmonic Thread (`Shift + Drag`)**: Hold `Shift` while dragging horizontally and vertically to draw a **2-D Harmonic Thread Box** (`[min_hz .. max_hz]`) around one or two specific overtone threads—leaving simultaneous bass strings and higher harmonics completely untouched.
2. **Pick One of the Four Deterministic Vector Actions**:
   - **Heal Glitch**: Solves a Rosetta-Stone fourth-order screened biharmonic Bezier curve matching both level and decay slope (`C^1`) across clicks, pops, or dropouts.
   - **Tighten Tail**: Applies a smooth `craft-ease` monotone cubic Bezier palm-mute damping curve across a note ending when vibrato or open-string ring hangs slightly too long.
   - **Quiet Hiss**: Raises the local harmonic persistence Garrote step inside an exposed pause without dulling adjacent notes.
   - **Balance Body**: Applies a feathered logarithmic warmth curve to lift a thin passage or calm an overly heavy thumb stroke.
3. **Why Going Over the Same Spot 5+ Times Never Blurs or Smudges (`Law 30`)**:
   - Every pass (`Pass 1/8` through `Pass 8/8`) goes back to the **Locked Original Peeled Vector Anchors**, widens the clean boundary anchor margin by `4 ms` per step, and solves one fresh fourth-order Bezier bridge. Click any `P1..P8` pin badge on the canvas to focus that pin's span, or click **Remove Pin** to restore that region bit-identically through **64-step Non-Destructive Undo / Redo** (`Cmd/Ctrl + Z` / `Cmd/Ctrl + Shift + Z`).
4. **Sub-Haas Four-Layer Acoustic Triangulation & Over-Edit Guard (`Laws 41–44`)**:
   - Across `23.22 ms` sub-Haas Sine slices, the right-pane Triangulation Inspector compares four witnesses simultaneously: **`L1 Original`**, **`L2 100% Vector`**, **`L3 Rosetta Top-3`** (automatically matched from the `1.38 MB` `RSB1` Master Swatch bank across `204` real acoustic instruments), and **`L4 Working Take`**, flagging excessive treble boost, starved chest warmth, or phase hollowing before ear fatigue creeps in.

## 5. Direct Bezier Pitch Shaping, Reversible Layer Flatten, Pro Telemetry & DAW Interchange

- **Direct Cubic Bezier Pitch Knots & 2-D Tangent Handles**: Drag any anchor knot on a note's Bezier pitch spine vertically to re-intonate (`Cmd/Ctrl + Drag` snaps cleanly to 12-TET equal-temperament semitones), or drag the selected note's cyan incoming/outgoing `h_in` / `h_out` tangent handles in 2-D (`Alt + Drag` switches an anchor from smooth mirrored slope to independent corner inflection while enforcing monotonic time bounds).
- **Reversible Filter Baking & Phasor Unite (`Laws 35–36`)**: Bake biquad EQ shelves and unite unison layers into a single silk-smooth playback stroke at `153.8 dB` precision while saving a lossless `CompoundFlattenReceipt` so you can **Unflatten** back to editable individual layers at any future session.
- **Individual Vector Layer Solo Switches & 972-Microphone Picker**: Audition `Full Mix`, `Pluck`, `Strings`, `Wooden Body`, `Stage Depth`, or `Removed Air` independently, search `972` calibrated studio microphone models, or enable **Bedroom Conditioning** for untreated home rooms.
- **DAW Interchange Bundles**: Export sample-accurate stems, note cues, and `P1..P8` touch-up markers directly to **Adobe Audition** (`.sesx`), **Logic Pro**, **ArtCraft SoundCraft** (`.scraft.json`), **REAPER**, or **Standard DAW** CSV/JSON bundles.

## 6. Two-Take A/B Listening Standard & Instant Loudness-Matched Bypass (`B`)

- **Two-Take Export Standard**: **Take 1** is always the untouched original recording; **Take 2** is the finished SpectraCraft master anchored at `750..2,400 Hz` human-ear midrange parity.
- **Live `B` Key Bypass**: Press **`B`** during transport playback to toggle instant loudness-matched A/B bypass without volume-jump trickery.

## 7. WAV-Free `.scvec v2`, Rosetta v2 & Self-Auditing Receipts (`Laws 31–34`)

- **Exact `56,448,000 Hz` Vector Clock & Steffen Splines (`Law 31`)**: Divides evenly across every studio rate from `8 kHz` to `384 kHz` (`44.1`, `48`, `88.2`, `96`, `176.4`, `192`, `384 kHz`) with zero fractional phase drift.
- **Dual-Window `-92 dB` Valley Peeling (`Law 32`) & Four-Trait Rosetta v2 (`Law 33`)**: Pairs `23.2 ms` ridge tracking with `46.4 ms` notch-excised valley measurement across all `204` four-trait dispersion/excitation/transient contracts.
- **Reference-Free `MirrorReceiptV2` & FSST2-$W_2$ Healer (`Law 34`)**: Audits valley "ocean surf," release-tail squeal, dead-sine collapse, and upward "boing" sweeps without requiring a clean studio reference WAV.

## 8. Full-Song Polyphonic Four-Band Streaming, Upfront Import Intent, Optional Upward Body Lift & Three-Stage `RSB2` Fault Repair

SpectraCraft processes both isolated solo tracks and complete multi-instrument stereo songs without blind neural stem separation:

1. **Upfront Engineer Recording-Intent Gate**: On import, declare **`Catalog Sample Zone`** (5-layer `4`-band + transient sampler split), **`Solo Microphone Take`**, or **`Polyphonic Full Track`**. Every dynamic modification stays **100% optional** (`0%` preserves untouched archival dynamics).
2. **Zero-Phase Four-Band Electro-Acoustic Speaker Streaming (`147.7x` Real-Time)**: Streams arbitrarily long stereo songs inside a constant `256 KiB` (`32,768`-frame) buffer across four physical loudspeaker regimes—**Band 0 (`18–90 Hz` Subwoofer Excursion)**, **Band 1 (`90–320 Hz` Low-Mid Woofer Warmth)**, **Band 2 (`320–3,200 Hz` Vocal & Harmonic Core)**, and **Band 3 (`3,200 Hz–Nyquist` Treble Ribbon Air)**—plus a cycle-safe **Broadband Differential-Envelope (`E_fast / E_slow`) Transient Layer** that eliminates narrowband vibrato gargle (`-168.97 dBFS` 32-bit / `-294 dBFS` 64-bit unconditioned sum parity).
3. **Noise-Floor Decoupled Upward Body Lift & Continuous `0%–100%` Reversible Dial**: Brings quiet musical sustain (`-40` to `-22 dBFS`) forward with rich physical body (`+2.47 dB` RMS / `+2.67 LU`) beneath a `4 ms` `-1.00 dBFS` true-peak lookahead ceiling while decoupling smoothly back to `0.0 dB` below `-54.0 dBFS` so background preamp hiss never rises between phrases. An `8-byte/hop` centi-dB envelope inside `VCS1MSB1` lets you dial delivered masters continuously back to `0%` original untouched dynamics within `< 0.25 dB`, guarded by an **Idempotent Re-Import Check** (`24-bit` `CRC-32`) so re-imported files never undergo double compression.
4. **Rosetta 204 `RSB2` Physical Signature Bank (`17,960 B`) & Ordered Three-Stage Four-Band Repair**: Heals damaged polyphonic recordings (`+8.38 dB` cleaner than single-band wideband repair) by executing **Stage 1** pre-crossover $C^1$ Cubic Hermite dropout bridging and **Stage 2** pre-crossover 2-step smoothed declipping *before* **Stage 3** post-crossover Band-0 plosive containment bounded against the matched `88-byte` Rosetta 204 physical signature.

## 9. Zero-Copy Wave-Image Mounting, Equal-Depth `24-Bit` Studio Canvas (`Laws 45–49`) & First-Launch 24-Codec / Opt-In Library Auto-Discovery

- **Zero-Handle Microsecond Mounting & `0.381 ms` Cold First-Note Micro-Burst (`Laws 45–47`)**: Mounts loose WAV folders and `.dslibrary` PKZIP (`STORE` + pure-Rust `RFC 1951` `DEFLATE`) archives in `0.085–0.140 ms` holding **zero** open OS file descriptors at rest, speaking the first `1,024` frames in `0.381 ms` while calibrating dead-tape pre-roll, `143x` polyphonic ADC DC offset, and spaced-omni stereo phase.
- **Fixed-Preamp `24-Bit` Soft-Track Re-Recorder & Universal `-16.0 LUFS` Equal-Depth Canvas (`Laws 48–49`)**: Catches pre-normalized `16-bit` imposters (`127-LSB` quantized stair-steps), lifts starved `8.8-bit` `pianissimo` takes `+60 to +72 dB` cleaner than DAW normalizers with `0.00 dB` artificial EQ and second-order phase-acceleration birdie immunity, and aligns heterogeneous libraries to a unified `-16.0 LUFS` foreground plane.
- **First-Launch VLC-Style 24-Family Codec Auto-Discovery & `PendingUserOptIn` Library Scanner**: On first launch (and on demand), SpectraCraft self-verifies `24` pure-Rust clean-room audio/container/sampler codec families (`WAV/BWF/RF64/BW64`, `AIFF/AIFC`, `FLAC`, `ALAC`, `AAC/M4A`, `MP1/MP2/MP3`, `Opus`, `Ogg Vorbis`, `AC-3/E-AC-3`, `ADPCM`, `QOA`, `1-Bit DSD .dsf/.dff`, `G.722/G.726/GSM/SBC/SMPTE-302M`, `ISO-BMFF/MP4`, `Matroska/WebM`, `AVI/MPEG-TS`, `.dslibrary/.dspreset`, `.sfz`, `SoundFont 2 .sf2`, `EXS24 .exs`, and `VCS1/.vcpack`) and scans host codec/plugin directories strictly read-only without `dlopen` or `unsafe`. Discovered sample libraries (`<= 4,096 B` header scan, symlink-safe, explicit `.dsproduct` DRM refusal) queue as **`PendingUserOptIn`** until you approve ingestion into the Rosetta-tagged catalog.

## 10. Non-Destructive Multi-Thousand-File Batch Mirror, `.vcpack` Vaults & Six-Container (`+ MP3`) Dual-Codec Hybrid Pockets

Process tens of thousands of `WAV`, `BW64`, `FLAC`, `AIFF`, `M4A`, `MP3`, `Ogg`, or `DSD` files inside a flat `256 KiB` streaming footprint without ever importing duplicates into an open session or risking source destruction:

1. **Mode 1 — Mirrored Vector Shadow-Folder Tree (`MirroredVectorFolder`)**:
   - Opens your source archive strictly read-only (`O_RDONLY`, zero bytes or timestamps touched) and creates an independent mirror folder hierarchy preserving exact relative subfolders and identical base names (`<SourceRoot>/Strings/Cello_01.wav` $\to$ `<VectorMirrorRoot>/Strings/Cello_01.vcs1` or `.scvec`) via `craft-atomic` crash-safe writes.
   - Same-folder multi-format stem collisions (`Drums/Kick.wav` beside `Drums/Kick.mp3`) resolve deterministically across Windows, macOS, and Linux (`Drums/Kick.vcs1` and `Drums/Kick__mp3.vcs1`).
   - An atomic root **`vector_mirror_index.vcsidx.json`** ledger records 1-MiB head/tail `craft-docpath` fingerprints, `24-bit` audio `CRC-32` digests, and matched Rosetta 204 instrument IDs—enabling microsecond crash/resume skipping across 50,000-file batches and automatic moved-folder relinking (`derive_remap`) without re-encoding.
2. **Mode 2 — Single Consolidated `.vcpack` Catalog Vault (`ConsolidatedVcpackVault`)**:
   - Packs thousands of extracted standalone vector streams plus `vector_mirror_index.vcsidx.json` into **one single `.vcpack` vault file**, eliminating sidecar file clutter while supporting instant $O(1)$ track lookup by relative path or `24-bit` audio `CRC-32`.
3. **Mode 3 — Six-Container Non-Destructive Dual-Codec Hybrid Pocket Attachment & Bit-Exact Strip (`AtomicHybridContainerAttach`)**:
   - Attaches `< 0.3%` (`~0.76 KiB/s`) `VCS1MSB1` pockets into **`RIFF .wav`** (auto-promoting to `64-bit BW64` above `4 GiB`), **`BW64`**, **`RFC 9639 .flac`** (reusing existing `PADDING` metadata blocks in place with zero audio-frame byte shift when space permits), **`Apple .aiff`**, **`ISO-BMFF .m4a`** (trailing post-`mdat` `uuid` box preserving `stco`/`co64` chunk tables), and **`.mp3`** (`ID3v2.4` `PRIV` frame with 28-bit synchsafe sizes, per-frame `0xFF 0x00` unsynchronisation preventing false `0xFFE` hardware sync triggers, and intact Frame-0 `Xing`/`Info`/`LAME` gapless VBR headers).
   - Running **Strip Hybrid Pockets** removes `VCS1`/`VCRC` chunks cleanly through `craft-atomic`, restoring bare `WAV`, `M4A`, `AIFF`, and `MP3` carriers byte-for-byte.

## 11. Native GPUI Keyboard & Pointer Shortcut Reference (`RFC-0029`)

- **`Space`**: Play / Pause Transport
- **`B`**: Loudness-Matched A/B Instant Bypass
- **`?` or `Cmd/Ctrl + K`**: Keyboard Shortcut Overlay
- **`Cmd/Ctrl + ,`**: Workstation Preferences (`craft-settings`)
- **`Drag` Canvas**: Select Full-Spectrum Time Span
- **`Shift + Drag` Canvas**: Draw 2-D Harmonic Thread Box (`[min_hz .. max_hz]`)
- **`Click P1..P8` Pin**: Focus Surgical Touch-Up Region or Remove Pin
- **`Drag` Bezier Pitch Knot / Handle**: Reshape Intonation (`Cmd/Ctrl` = 12-TET Semitone Snap, `Alt` = Independent Corner Handle)
- **`Click` Slider `%` Badge**: Snap Slider to Calibrated Studio Default
- **`Cmd/Ctrl + Z` / `Cmd/Ctrl + Shift + Z`**: 64-Step Non-Destructive Undo / Redo
- **`F1`**: Open 6-Tab Studio Guide, Open-Foundation Manifesto & Embedded White Paper
- **`Esc`**: Close Active Modal Sheet
