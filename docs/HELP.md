# SpectraCraft User Guide & Studio Reference

## 1. What SpectraCraft Is: The Adobe Illustrator Moment for Sound

When graphic artists first encountered Adobe Illustrator after years of working in bitmap paint programs, a common first reaction was confusion: *"Is this another photo editor, or a painting tool?"* Zooming in 1,600% answered that question forever. Bitmap editors store pictures as grids of tiny colored squares—if you erase dust or rub a healing tool across a blemish repeatedly, adjacent squares blur together into a visible smudge. Vector illustration changed visual history by tracing shapes into clean mathematical Bezier curves that can be reshaped, scaled, and styled infinitely without ever blurring a single edge.

**SpectraCraft brings that exact mathematical transformation to recorded audio.**

- **Why SpectraCraft is NOT a traditional spectrogram or noise-reduction editor**: Conventional audio cleanup tools slice sound into a grid of Short-Time Fourier Transform (STFT) pixels. Drawing a box and hitting "attenuate" or "spectral heal" blurs or carves holes in that pixel grid—leaving watery musical-noise artifacts or a visible dull patch on the spectrum even when casual listeners struggle to put words to what changed.
- **Why SpectraCraft is NOT generative AI**: Neural audio enhancers and stem generators invent plausible-sounding waveforms from statistical training data, subtly altering the musician's phrasing, timing, or articulation. SpectraCraft contains **zero generative neural weights** and never hallucinates notes.
- **What SpectraCraft actually does**: SpectraCraft peels every real physical string vibration, breath harmonic, millisecond pluck transient, and wooden resonance out of a mono recording into exact mathematical cosine-wave atoms and cubic Bezier curves (**0.0% raw noisy audio passthrough**). Unpitched microphone hiss, preamp static, and quantization dust simply fail physical harmonic persistence and drop cleanly into an auditable **Removed Air** bin.

## 2. How the Four-Stage Pure-Mono Engine Works

1. **Stage 1 — Post-Capture Multi-Exposure Residual HDR Peeling (`Law 25`)**: Like combining fast highlight shutter exposures with deep shadow exposures in computational photography, SpectraCraft analyzes fast `4 ms` transient windows alongside deep `32 ms` harmonic windows. Foreground harmonics are subtracted coherently in the time domain before measuring quieter inner voices, preventing loud bass strings from blinding delicate high overtones.
2. **Stage 2 — Tandem Monotone Cubic Bezier Note Strokes (`Law 26`)**: Extracted harmonics lock together into unified note strokes (`craft-geom`, `craft-pathops`, `craft-ease`) with a smooth pitch spine, separated vibrato oscillation, and click-free amplitude curves whose audio math matches GPUI screen geometry to better than one part in a billion.
3. **Stage 3 — Rosetta-Stone Fourth-Order Biharmonic Healing & Solidification (`Law 27`)**: Healthy intact regions remain untouched. Dead dropouts, digital clicks, or chopped frequency ceilings are bridged using fourth-order screened biharmonic differential equations guided by stiff-string dispersion, pluck-position comb physics, and viscoelastic damping across `204` peer-reviewed acoustic instrument priors.
4. **Stage 4 — Blackmagic DaVinci Intermediate Zone Grading, Concert Wood & Palm-Mute Damper (`Laws 28 & 29`)**: Dynamic envelopes map into Blackmagic DaVinci Intermediate logarithmic latitude space with Farbman edge-preserving separation so sustained inner chord voices bloom without blunting sharp nail or hammer attacks. Pure-mono strings couple into broad rosewood/cedar soundboard chambers, a six-open-string passive Sherman-Morrison bridge network (`>= 3.5`-semitone spacing so fretted chords never beat artificially), and three-allpass wooden recital-stage reflections that silence within `~85 ms` the instant a guitarist lays a palm across the strings.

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

## 4. Fixing Local Mistakes Without Smudging: Vector Touch-Ups

Even in a great take, a single moment can have a cord bump, a `40 ms` wireless dropout, or a note ending whose vibrato or sympathetic ring lingers half a beat too long. Instead of describing timestamps in text or blurring spectrogram pixels:

1. **Select the Exact Spot**:
   - **Full-Chord Time Range (`Drag`)**: Click and drag horizontally across the waveform canvas to bracket the exact start and end time.
   - **Single-String / Narrow Harmonic Thread (`Shift + Drag`)**: Hold `Shift` while dragging horizontally and vertically to draw a **2-D Harmonic Thread Box** (`[min_hz .. max_hz]`) around one or two specific overtone threads—leaving simultaneous bass strings and higher harmonics completely untouched.
2. **Pick One of the Four Deterministic Vector Actions**:
   - **Heal Glitch**: Solves a Rosetta-Stone fourth-order screened biharmonic Bezier curve matching both level and decay slope (`C^1`) across clicks, pops, or dropouts.
   - **Tighten Tail**: Applies a smooth `craft-ease` monotone cubic Bezier palm-mute damping curve across a note ending when vibrato or open-string ring hangs slightly too long.
   - **Quiet Hiss**: Raises the local harmonic persistence Garrote step inside an exposed pause without dulling adjacent notes.
   - **Balance Body**: Applies a feathered logarithmic warmth curve to lift a thin passage or calm an overly heavy thumb stroke.
3. **Why Going Over the Same Spot 5+ Times Never Blurs or Smudges (`Law 30`)**:
   - In early Photoshop healing brushes or STFT spectral editors, brushing over the same spot five times feeds blurred output back into the next blur pass ($y^{(5)} = \mathcal{G}^5(y^{(0)})$), turning crisp audio into cloudy mush.
   - **SpectraCraft never re-filters prior brush passes.** Every pass (`Pass 1/8` through `Pass 8/8`) goes back to the **Locked Original Peeled Vector Anchors**, widens the clean boundary anchor margin by `4 ms` per step, and solves one fresh, razor-sharp fourth-order Bezier bridge.
    - Each committed touch-up renders as a crisp interactive vector spline pin (`P1..P8`) on the canvas, keeps every sample outside the crossfade **bit-identical**, and steps backward or forward effortlessly through **64-step Non-Destructive Undo / Redo** (`Cmd/Ctrl + Z` / `Cmd/Ctrl + Shift + Z`). Click any `P1..P8` badge directly on the canvas to focus its span and frequency corridor, or click **Remove Pin** to restore that region bit-identically from the locked Stage-1 anchor while keeping every other touch-up pin intact.

## 5. Direct Bezier Pitch Shaping, Pro Telemetry & DAW Vector-Stem Interchange

Click **`▸ INSPECT VECTOR LAYERS & PRO TELEMETRY`** in the right inspector or enable the Bezier Pitch Overlay on the spectrogram canvas whenever deep vector control or session handoff is needed:

- **Direct Cubic Bezier Pitch Knots & 2-D Tangent Handles**: Drag any anchor knot on a note's Bezier pitch spine vertically to re-intonate (`Cmd/Ctrl + Drag` snaps cleanly to 12-TET equal-temperament semitones), or drag the selected note's cyan incoming/outgoing `h_in` / `h_out` tangent handles in 2-D (`Alt + Drag` switches an anchor from smooth mirrored slope to independent corner inflection while enforcing strict monotonic time bounds).
- **Individual Vector Layer Solo Switches**: Audition `Full Mix`, `Pluck`, `Strings`, `Wooden Body`, `Stage Depth`, or `Removed Air` independently to hear exactly how each physical component contributes.
- **DAW Interchange Bundles with Law-29 Vector Stems & `P1..P8` Markers**: Exporting a DAW bundle (REAPER `.rpp`, Audacity, DaVinci Resolve / FCPXML, or Generic DAW) writes verified multi-track WAV stems—including pre-split `Core Strings`, `Pluck Detail`, `Wooden Body`, and `Stage Depth` vector layers (plus `Removed Air` when soloed)—alongside note cue markers, `P1..P8` surgical touch-up region markers, and `.scproj` anchor provenance.
- **Rosetta-Stone Bandwidth Completion (`Damaged Cutoff Hz`)**: Reconstructs missing upper harmonics above archival tape, telephone, or low-bitrate brickwall cutoffs using exact fundamental phase locking, stiff-string dispersion, and pluck-comb geometry.
- **204 Calibrated Book-Prior Instruments**: Choose among `204` peer-reviewed acoustic models spanning classical and steel-string guitars, concert grand pianos, bowed strings, brass, woodwinds, tuned percussion, and human vocal registers.
- **Physical & Loudness Telemetry**: Verify peeled shadow/highlight wave counts, trash-bin floor dBFS, ITU-R BS.1770-4 / EBU R128 loudness (`craft-audio-dsp`), and discrete Hamiltonian energy passivity (`0.000e+00` spurious energy creation).

## 6. Two-Take A/B Listening Verification Standard

Whenever comparing exported reference auditions in SpectraCraft, always use the **Two-Take Standard**:
- **Take 1 (First)**: The untouched original starting source recording.
- **Take 2 (Second)**: The finished SpectraCraft vector master, loudness-anchored at human-ear `750..2,400 Hz` midrange parity so fullness, depth, and noise-floor silence are judged honestly without volume-boost trickery or multi-take guessing.

## 7. WAV-Free `.scvec v2`, Rosetta v2 & Self-Auditing Receipts (`Laws 31–34`)

- **Exact `56,448,000 Hz` Vector Clock & Steffen Splines (`Law 31`)**: `.scvec v2` stores musical notes as compact monotone cubic curves on an exact integer tick grid that divides cleanly across every standard studio rate from `8 kHz` to `384 kHz`—so opening or re-rendering a master at a different sample rate never introduces timing drift or staircase distortion.
- **Dual-Window `-92 dB` Valley Peeling (`Law 32`)**: Pairing a fast `23.2 ms` ridge window with a deep `46.4 ms` Blackman–Harris notch-excised valley window keeps sharp pluck/bow attacks crisp while measuring the quiet inter-partial floor without sidelobe "ocean surf" shimmer.
- **Rosetta v2 Four-Trait Instrument Routing (`Law 33`)**: All `204` calibrated instruments carry an explicit four-trait acoustic contract (dispersion law, excitation noise coupling, transient policy, and envelope bounds), ensuring stiff piano wires, hollow woodwinds, pulsed bowed strings, and struck bars each synthesize with physically faithful overtones and release tails.
- **Reference-Free `MirrorReceiptV2` & FSST2-$W_2$ Healer (`Law 34`)**: Every `.scvec v2` master carries a compact `72`-byte self-auditing receipt that checks for valley "ocean surf" excess, release-tail squeal, dead-sine collapse, and upward "boing" pitch artifacts—without needing a clean studio reference WAV on disk—paired with an event-preserving FSST2 + 1-D Wasserstein barycenter healer for real recordings.

