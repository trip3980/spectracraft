> **Canonical Unification Notice (`Volumes I–VIII, Laws 1–70`)**: Every theorem, falsification,
> empirical study, and engineering bridge in this companion paper is permanently unified into
> the single canonical repository white paper at `WHITEPAPER.md` (mirrored byte-identically at
> `docs/WHITEPAPER.md` and `vectracraft-mono/WHITE-PAPER.md`). This companion path remains
> preserved on disk so archival and charter links resolve without interruption.

# From Single-Source Acoustic Vectors to Agnostic Polyphonic Masters: Zero-Phase Four-Band Streaming, Reversible Noise-Decoupled Dynamic Lift, and Non-Disruptive Hybrid Dual-Codec Containers

**Research Continuation Following _"Beyond AI Slop: Coordinating Heavy Frontier Models for Large-Scale Rust Inside Google AI Studio"_**  
**Author**: Robert Malcolm Sawin III  
**Date**: December 2026 · Signal-Processing & Systems Architecture Research Monograph

## Abstract

Acoustic reconstruction methods built around isolated monophonic pitch tracking [5, 6] or corpus-trained neural waveform synthesis [7] encounter severe degradation when confronted with full-length, multi-instrument studio recordings. Free-running pitch trackers destabilize under overlapping chord voicings and drum transients, while narrowband Short-Time Fourier Transform (STFT) spectral gates introduce watery cross-bin phase modulation during expressive vocal and horn vibrato. Extending the memory-safe, deterministic Rust research methodology introduced in _"Beyond AI Slop: Coordinating Heavy Frontier Models for Large-Scale Rust Inside Google AI Studio"_ [12], this monograph demonstrates that physical wave-image signal processing scales seamlessly from isolated single-instrument takes to source-agnostic, full-length polyphonic songs without requiring blind neural stem separation or destructive format conversion.

Across a complete $201.00\text{ s}$ ($3\text{ min } 21\text{ s}$, $8{,}864{,}100$ stereo frames at $44.1\text{ kHz}$) eleven-microphone live acoustic band session, a bounded-memory ($32{,}768$-frame) $2\times$-COLA Malvar-sine streaming engine partitions stereo audio into four zero-phase electro-acoustic speaker-driver bands ($18\text{--}90\text{ Hz}$, $90\text{--}320\text{ Hz}$, $320\text{--}3{,}200\text{ Hz}$, and $3{,}200\text{ Hz}$–Nyquist) plus a cycle-safe broadband differential-envelope transient layer in $1.3605\text{ s}$ wall-clock time on a single CPU core ($147.7\times$ faster than real-time), reconstructing the unconditioned master at $-168.97\text{ dBFS}$ algebraic sum parity ($-294\text{ dBFS}$ in pure $64$-bit precision). Critical human listening trials confirm perceptual indistinguishability between the raw studio mix and the subsonic-relieved, room-floor-cleaned master ($-0.073\text{ dB}$ broadband RMS shift; $-40.84\text{ dBFS}$ targeted subsonic/floor residual), while maintaining strict epistemic caution regarding unverified visual waveform differences. Pairing this polyphonic streamer with an optional noise-floor decoupled upward body lift ($+2.47\text{ dB}$ RMS / $+2.67\text{ LU}$ musical sustain gain beneath a $-1.00\text{ dBFS}$ true-peak ceiling), a $204$-instrument physical acoustic signature bank ($17{,}960\text{ bytes}$) guiding three-stage four-band fault repair ($+8.38\text{ dB}$ cleaner than single-band wideband repair), and a $< 0.3\%$ ($0.758\text{ KiB/s}$) hybrid Dual-Codec side-pocket compatible unchanged with `WAV/BW64`, `AIFF`, `FLAC`, and `ISO-BMFF` containers establishes a non-disruptive "gasoline-to-hybrid" migration path spanning legacy studio archives, theatrical cinema, portable field recorders, adaptive multi-driver speaker systems, and compact training representations for voice and music artificial intelligence.

## 1. From Disciplined Rust Systems Engineering to Full Polyphonic Songs

In our preceding engineering study, _"Beyond AI Slop: Coordinating Heavy Frontier Models for Large-Scale Rust Inside Google AI Studio"_ [12], we examined how deterministic verification ratchets, strict zero-`unsafe` memory safety (`#![forbid(unsafe_code)]`), ephemeral mutation testing, and human listening sign-off prevent large multi-model software systems from drifting into plausible-sounding statistical approximations. Applying that discipline to musical signal processing initially established that isolated, single-source instrument and vocal recordings can be lifted off brittle sample grids onto continuous mathematical curves, repaired across dead dropouts using physical resonator priors, and re-bodied without synthetic smear.

Yet everyday musical life rarely arrives as an isolated anechoic solo. Commercial masters, live concert boards, archival studio tapes, film soundtracks, and field recordings combine drums, electric bass, piano, guitar, horns, room reflections, and multiple human voices inside one shared pressure wave [8]. Attempting to force single-source monophonic pitch trackers [5, 6] onto a dense eleven-microphone band mix triggers immediate tracking collisions whenever harmonies cross or percussion masks fundamental frequencies. Conversely, delegating full-song processing to black-box neural stem splitters introduces cross-stem bleed, musical-noise phasing, and irreversible loss of archival provenance—requiring teams of specialized machine-learning researchers and heavy GPU clusters while still altering the underlying human performance.

The central finding of the present research is that **full-song polyphonic mastery, studio fault healing, reversible dynamic body restoration, and archival provenance do not require solving blind multi-track instrument separation first**. By organizing mathematics as an observational steward of observable acoustic reality rather than a synthetic replacement for human performers, a completely source-agnostic, polyphonic wave-image engine can ingest either an isolated solo microphone take, a sampler zone, or a full multi-instrument song under one unified mathematical framework.

## 2. Zero-Phase Four-Band Electro-Acoustic Streaming & The Narrowband-Gargle Falsification

### 2.1 2x-COLA Malvar-Sine Partition of Unity Across Physical Transducer Regimes

To process arbitrarily long stereo recordings within constant cache-resident memory ($32{,}768$ frames $\approx 256\text{ KiB}$ per channel buffer) without block-boundary clicks or phase dispersion, we employ the $2\times$ Constant-Overlap-Add (COLA) Malvar-sine window [1] of length $W = 1{,}024$ samples and hop $H = W / 2 = 512$ samples:

$$
w[m] = \sin\!\left(\frac{\pi (m + 0.5)}{W}\right), \qquad w^2[m] + w^2[m + H] = 1 \quad \forall\, m \in \{0, \dots, H - 1\}.
$$

Because analysis and synthesis each apply $w[m]$, overlapping frames weight every time sample by $w^2[m] + w^2[m + H] \equiv 1$ identically. Rather than slicing spectra along arbitrary mathematical octaves, each real, non-negative frequency mask $M_b[k] \ge 0$ at DFT bin $k \in \{0, \dots, W/2\}$ ($f_k = k f_s / W$) aligns directly with the four physical electro-acoustic transducer regimes of real-world loudspeaker and room reproduction systems, separated by $C^1$-continuous raised-cosine transitions centered at $f_{c,1} = 90\text{ Hz}$ (half-width $\Delta_1 = 42\text{ Hz}$), $f_{c,2} = 320\text{ Hz}$ ($\Delta_2 = 60\text{ Hz}$), and $f_{c,3} = 3{,}200\text{ Hz}$ ($\Delta_3 = 480\text{ Hz}$):

$$
\Upsilon(f; f_c, \Delta) =
\begin{cases}
0, & f \le f_c - \Delta, \\
\frac{1}{2}\!\left[1 - \cos\!\left(\pi\,\frac{f - (f_c - \Delta)}{2\Delta}\right)\right], & |f - f_c| < \Delta, \\
1, & f \ge f_c + \Delta.
\end{cases}
$$

Constructing nested complements $M_0(f) = 1 - \Upsilon_1(f)$, $M_1(f) = \Upsilon_1(f)[1 - \Upsilon_2(f)]$, $M_2(f) = \Upsilon_1(f)\Upsilon_2(f)[1 - \Upsilon_3(f)]$, and $M_3(f) = \Upsilon_1(f)\Upsilon_2(f)\Upsilon_3(f)$ guarantees an exact zero-phase algebraic partition of unity across all frequencies:

$$
\sum_{b=0}^{3} M_b[k] = 1 \quad \forall\, k \in \{0, \dots, W/2\}, \qquad \Im\{M_b[k]\} = 0.
$$

Because every mask $M_b[k]$ is purely real, multiplying complex short-time spectrum $X_{c,r}[k]$ by $M_b[k]$ introduces zero group-delay distortion and zero inter-channel stereo phase rotation.

### 2.2 Empirical Falsification: Why Narrowband Spectral-Flux Gates Gargle on Expressive Vibrato

During early polyphonic trials on an eleven-microphone live acoustic studio recording (acoustic kick, snare, stereo overheads, stereo toms, electric bass, electric guitar, acoustic saxophone, stereo grand piano, lead vocalist, and two backing vocalists; zero electronic synthesizers), we initially attempted to separate percussive attacks from sustained musical body inside the STFT domain using per-bin narrowband spectral-flux gating. While objective broadband RMS metrics looked deceptively clean, critical human listening—performed through calibrated digital hearing aids—immediately exposed an unacceptable defect between $39.80\text{ s}$ and $49.30\text{ s}$: a prominent watery, gargling, wobbly texture riding directly on top of expressive vocal and saxophone vibrato.

Mathematical diagnosis revealed the exact mechanism behind that audible failure. When a singer or horn player modulates fundamental frequency $f_0(t)$ at $5\text{--}7\text{ Hz}$, harmonic partials $h f_0(t)$ sweep rapidly across adjacent $43.07\text{ Hz}$ DFT bins ($44{,}100 / 1{,}024$). A per-bin spectral-flux detector mistakes horizontal frequency motion for a sudden vertical amplitude onset in the destination bin while registering decay in the departure bin, multiplying neighboring bins by rapidly oscillating weights $G[r, k] \neq G[r, k+1]$. Non-uniform bin weighting violates shift-invariant synthesis and injects classic Cappé–Ephraim–Malah musical-noise phase dispersion [2, 3].

**Theorem 2.1 (Gargle-Free Broadband Differential-Envelope Orthogonality).** _Let $p[n] = \frac{1}{2}(x_L[n]^2 + x_R[n]^2)$ denote instantaneous stereo broadband power, tracked by dual asymmetric one-pole RMS integrators $E_{\mathrm{fast}}[n]$ ($0.8\text{ ms}$ attack, $6.0\text{ ms}$ release) and $E_{\mathrm{slow}}[n]$ ($24.0\text{ ms}$ attack, $120.0\text{ ms}$ release) with subnormal flushing ($|z| < 10^{-15} \implies 0$). Defining the cycle-smoothed transient crest ratio $C_{\mathrm{dB}}[n] = 10\log_{10}((E_{\mathrm{fast}}[n] + \epsilon)/(E_{\mathrm{slow}}[n] + \epsilon))$ mapped via a raised-cosine ramp across $[2.5\text{ dB}, 9.0\text{ dB}]$ to $w_{\mathrm{trans}}[n] \in [0, 1]$, the five time-domain layers_

$$
L_{c,b}[n] = \big(1 - w_{\mathrm{trans}}[n]\big)\,x_{c,b}[n] \quad (b \in \{0,1,2,3\}), \qquad
L_{c,4}[n] = w_{\mathrm{trans}}[n]\sum_{b=0}^{3} x_{c,b}[n]
$$

_satisfy exact sample-by-sample waveform reconstruction $\sum_{b=0}^{3} L_{c,b}[n] + L_{c,4}[n] \equiv x_c[n]$ with zero cross-bin STFT phase modulation during continuous pitch glides or vibrato._

Replacing per-bin spectral-flux weights with broadband differential-envelope orthogonality completely eliminated the $39.80\text{--}49.30\text{ s}$ watery wobble while preserving razor-sharp drum, piano-hammer, and guitar-pick attacks in $L_{c,4}[n]$.

| Electro-Acoustic Band / Metric | Physical Transducer Role & Acoustic Content | RMS Level | Peak Level | Crest / Result |
| :--- | :--- | ---: | ---: | ---: |
| **Band 0 ($18\text{--}90\text{ Hz}$)** | Subwoofer cone excursion: kick fundamental & low bass | $-27.06\text{ dBFS}$ | $-8.94\text{ dBFS}$ | $18.11\text{ dB}$ crest |
| **Band 1 ($90\text{--}320\text{ Hz}$)** | Low-mid woofer warmth: snare body, bass & piano wood | $-20.23\text{ dBFS}$ | $-2.92\text{ dBFS}$ | $17.31\text{ dB}$ crest |
| **Band 2 ($320\text{--}3{,}200\text{ Hz}$)** | Vocal & harmonic core: voice, guitar, sax & piano melody | $-21.03\text{ dBFS}$ | $-2.28\text{ dBFS}$ | $18.76\text{ dB}$ crest |
| **Band 3 ($3{,}200\text{ Hz}$–Nyquist)** | Treble tweeter / ribbon air: cymbal shimmer & vocal breath | $-33.55\text{ dBFS}$ | $-4.66\text{ dBFS}$ | $28.89\text{ dB}$ crest |
| **Unconditioned 4-Band Sum Null** | Algebraic reconstruction error ($271$ streamed $32{,}768$-frame chunks) | $-168.97\text{ dBFS}$ | $-168.97\text{ dBFS}$ | $>24\text{ dB}$ below $24$-bit |
| **4-Band Stream Execution Time** | Wall-clock runtime for full $201.00\text{ s}$ song (single CPU core) | — | — | **$1.3605\text{ s}$ ($147.7\times$ RT)** |
| **Full 5-Signal Codec Encode Time** | Reversible 4-band envelope + provenance CRC-32 + pocket build | — | — | **$15.0830\text{ s}$ ($13.3\times$ RT)** |

## 3. Human Perceptual Indistinguishability vs. Microscopic Waveform Divergence

A foundational principle of empirical acoustics is distinguishing what human ears can genuinely detect from what an oscilloscope trace displays on screen. On the $201.00\text{ s}$ full-band master, we compared two full-length renders side by side and in $8$-bar alternating crossfades: **Take 1** (the untouched eleven-microphone stereo mix at $-16.36\text{ dBFS}$ RMS, $-1.00\text{ dBFS}$ true peak) and **Take 2** (the four-band wave-image re-assembled master incorporating gentle subsonic excursion relief below $25\text{ Hz}$ and passive pre-onset room-hiss conditioning, measuring $-16.43\text{ dBFS}$ RMS and $-1.00\text{ dBFS}$ true peak).

Across repeated blind and open A/B listening passes—including high-sensitivity monitoring through modern digital hearing aids—the listener could not detect an audible difference between Take 1 and Take 2 with certainty. Once the $39.80\text{--}49.30\text{ s}$ narrowband gate defect had been eliminated via broadband differential-envelope weighting, the conditioned polyphonic re-assembly sounded completely natural, preserving room depth, vocal intimacy, stereo imaging, and transient snap.

Numerically, the broadband RMS difference between Take 1 and Take 2 is just $-0.073\text{ dB}$, while the sample-by-sample difference waveform $x_{\mathrm{Take\,2}}[n] - x_{\mathrm{Take\,1}}[n]$ sits at $-40.84\text{ dBFS}$—consisting almost entirely of inaudible infrasonic cone excursion ($< 25\text{ Hz}$) and unmasked dead-air preamp hiss between phrases. When conditioning is disabled ($0\%$ modification), the four-band streamer sums back to $-168.97\text{ dBFS}$ in $32$-bit streaming buffers and $-294\text{ dBFS}$ in $64$-bit floating-point arithmetic, far beneath the $-144.49\text{ dBFS}$ quantization floor of $24$-bit linear PCM.

> **Epistemic Boundary on Visual Waveform Inspection**: While removing subsonic DC/rumble offset and inter-phrase room static produces cleaner-looking zero-line rests and slightly tighter crest symmetry when zooming into a graphical waveform editor, visual differences on a monitor must never be conflated with verified auditory superiority. Whether trained mastering engineers can reliably identify conditioned versus raw waveforms visually across diverse genres—and how those visual differences correlate with downstream loudspeaker headroom—remains an open empirical question requiring controlled, blinded inspection trials prior to making any formal diagnostic claim.

## 4. Capture-Agnostic Dynamic Body, Room-Hiss Decoupling, & Physical-Prior Repair

### 4.1 Upfront Recording Intent & Optional Noise-Decoupled Upward Body Lift

Real-world audio enters an archival or production pipeline under wildly uneven tracking conditions: a whisper-quiet classical guitar or solo piano recorded conservatively at $-32\text{ dBFS}$ to avoid preamp overload, a hot band bus peaking near $0\text{ dBFS}$, or an isolated sampler note destined for a playable keyboard patch. Treating all three identically forces destructive compromises. Requiring the engineer or archivist to declare upfront recording intent—_Catalog Sample Zone_, _Solo Microphone Take_, or _Polyphonic Full Track_—while keeping every dynamic enhancement **strictly optional** ($\alpha \in [0, 1]$, where $\alpha = 0$ guarantees bit-transparent dynamic preservation) respects recording sovereignty.

When an engineer chooses to bring forward the quiet physical body of a soft recording ($\alpha > 0$), conventional peak normalization merely raises background microphone hiss alongside the music, whereas downward compression crushes loud expressive peaks. Instead, we formulate **Noise-Floor Decoupled Four-Band Upward Compression** ("Upward Body Lift"). Letting $L_b[n]$ ($\text{dBFS}$) denote the short-term RMS level in speaker band $b \in \{0,1,2,3\}$ and defining the smooth Hann step $S_{\mathrm{Hann}}(L; L_0, L_1) = \frac{1}{2}[1 - \cos(\pi\,\mathrm{clamp}((L - L_0)/(L_1 - L_0), 0, 1))]$, the instantaneous upward band gain is:

$$
G_b[n; \alpha] = \Delta_{\max,b}(\alpha)\cdot S_{\mathrm{Hann}}\!\big(L_b[n]; -54.0, -40.0\big)\cdot\Big[1 - S_{\mathrm{Hann}}\!\big(L_b[n]; -22.0, -9.5\big)\Big],
$$

with band-tailored ceilings $\Delta_{\max}(\alpha) = (3.6\alpha,\; 5.2\alpha,\; 6.2\alpha,\; 4.8\alpha)\text{ dB}$, followed by a $4\text{ ms}$ monotonic-deque lookahead limiter enforcing a strict $-1.00\text{ dBFS}$ true-peak ceiling [9]. Quiet musical sustain between $-40\text{ dBFS}$ and $-22\text{ dBFS}$ receives rich, warm body lift ($+2.47\text{ dB}$ measured RMS / $+2.67\text{ LU}$ integrated loudness increase at $\alpha = 0.85$ on our eleven-microphone studio master), loud peaks above $-9.5\text{ dBFS}$ pass untouched with zero clipping ($-1.00\text{ dBFS}$ exact true peak), and dead-air room static below $-54\text{ dBFS}$ decouples smoothly back to $0.0\text{ dB}$ lift so preamp hiss never blooms between notes.

### 4.2 204-Instrument Physical Signature Bank & Ordered Three-Stage Polyphonic Repair

To guide low-frequency plosive containment and sampler auto-classification without neural inference, we materialized deterministic physical acoustic signatures across a comprehensive **$204$-entry reference catalog** spanning orchestral strings, concert grand and upright pianos, acoustic and electric guitars, woodwinds, brass, pipe and reed organs, tuned percussion, and human vocal archetypes. Each entry synthesizes a canonical $4{,}096$-frame modal excitation honoring cylindrical bore odd-mode suppression, Fletcher stiff-string dispersion $f_h = h f_0\sqrt{1 + B h^2}$ [4], and Lorentzian body resonances, serializing a $68$-byte timbral descriptor plus $20$ bytes of four-band energy and transient shares into an **$88$-byte physical signature** ($17{,}960\text{ bytes} = 17.54\text{ KiB}$ for the entire $204$-instrument bank, locked by IEEE `CRC-32`).

Crucially, discovering how four-band decomposition interacts with real-world audio repair resolved a major question in studio restoration: _does four-band splitting make fixing damaged audio harder or cleaner?_ Our experiments proved that **operator ordering decides everything**:

1. **Stage 1 — Pre-Crossover $C^1$ Cubic Hermite Dropout Bridging**: Digital buffer zero-holes ($3\dots 32$ consecutive near-zero samples flanked by active audio) are bridged directly in the raw time domain using four-point $C^1$ Cubic Hermite tangents before any FFT window touches the discontinuity.
2. **Stage 2 — Pre-Crossover Sign-Consistent $C^1$ Cubic Hermite Declipping**: Flat-topped ADC rail plateaus ($1\dots 64$ samples) are reconstructed using two-step smoothed boundary slopes _before_ four-band splicing; filtering a clipped square plateau first would smear flat-top harmonics across bands and disguise the rail geometry.
3. **Stage 3 — Post-Crossover Band-0 Physical-Prior Plosive Containment**: Once time-domain discontinuities are healed, zero-phase four-band decomposition isolates microphone wind/plosive blasts entirely inside Band 0 ($18\text{--}90\text{ Hz}$), bounding excess sub-bass energy against the matched physical catalog ceiling $E_{0,\max} = \max(0.012, \sqrt{2 E_{\mathrm{mid}}\, e_{i,0}})$ while leaving vocal and instrument phase in Bands 1–3 ($90\text{ Hz}$–Nyquist) $100\%$ untouched.

On a real $24$-bit studio trio combining human lead vocal, electric guitar, and stereo grand piano corrupted simultaneously by a $38\text{ Hz}$ microphone plosive, $-6.0\text{ dBFS}$ hard rail clipping, and three $18$-sample dropouts ($1.55\text{ dB}$ initial SNR), conventional single-band wideband repair reached only $4.71\text{ dB}$ SNR, whereas our ordered three-stage four-band physical-prior healer achieved **$13.09\text{ dB}$ SNR**—an **$+8.38\text{ dB}$ improvement over single-band repair** ($+11.54\text{ dB}$ total restoration gain).

## 5. The "Gasoline-to-Hybrid" Migration Model: File Sizes, Archival Retrofitting, & Cinema Containers

History demonstrates that technically superior media codecs routinely fail when adoption requires discarding existing playback infrastructure. Asking broadcasters, mastering houses, mobile carriers, automotive manufacturers, cinema chains, or home listeners to convert billions of existing `WAV`, `AIFF`, `FLAC`, and `MP4/M4A` files into an incompatible format creates insurmountable friction.

Our **Dual-Codec Hybrid Container Protocol** follows the exact systems philosophy that enabled hybrid gasoline-electric automobiles to scale globally while charging networks matured: **zero infrastructure breakage today, full next-generation capability on demand**. Standard audio containers—including `RIFF/BWF .wav`, $64$-bit `BW64/RF64` [11], `Apple .aiff`, `RFC 9639 .flac` (`APPLICATION` metadata blocks) [10], and `ISO-BMFF .m4a/.mp4` (`uuid` boxes)—legally permit custom ancillary metadata chunks that legacy players skip cleanly in $O(1)$ seek steps. Inside that single IEEE `CRC-32`-protected Tag-Length-Value (`TLV`) pocket, we multiplex five compact records:

1. **Tag `0x01` — Source-Signal Impact Ledger ($72\text{ bytes}$ fixed)**: Records engineer import intent, nine-signal processing bitmask, matched $204$-catalog instrument index, quantized $24$-bit `CRC-32` digests of both the untouched original source and delivered audio, exact loudness ($\text{LUFS}$) [9], true-peak ($\text{dBFS}$), room-hiss reduction ($\text{dB}$), and exact fault-repair counts.
2. **Tag `0x02` — Embedded Physical Reference Signature ($88\text{ bytes}$ fixed)**: Carries the matched instrument's $88$-byte modal/4-band prior inside the file so downstream decoders require zero external database lookups.
3. **Tag `0x03` — Five-Layer Hop Map ($52\text{ bytes} + 1\text{ byte/hop}$)**: Stores $512$-sample hop-synchronous `Q8` broadband transient weights ($\approx 86\text{ B/s}$ at $44.1\text{ kHz}$).
4. **Tag `0x04` — Reversible Source-Body Impact Envelope ($8\text{ bytes/hop}$)**: Stores four-band centi-dB ($0.01\text{ dB}$, `i16`) effective gain deltas $\Delta g_{b,m} \in [-2{,}400, +2{,}400]$ ($\approx 689\text{ B/s}$ at $44.1\text{ kHz}$). At any future date, a continuous dial $\beta \in [0, 1]$ reconstructs intermediate or original pre-lift dynamics ($\beta = 0$ recovers original un-lifted dynamics within $< 0.25\text{ dB}$ RMS error; $\beta = 1$ plays the delivered carrier) via:

$$
\hat{y}_c[n; \beta] = \sum_{b=0}^{3} y_{c,b}[n]\cdot 10^{-(1 - \beta)\,\widetilde{\Delta G}_b(n)/20},
$$

eliminating the need to store duplicate raw and mastered files. Furthermore, an **Idempotent Re-Import Guard** compares the carrier's $24$-bit `CRC-32` against Tag `0x01`, applying only net incremental body lift $\alpha_{\mathrm{net}} = \max(0, \alpha_{\mathrm{req}} - \alpha_{\mathrm{prev}})$ so re-imported archives never suffer double-compression or double-healing.

5. **Tag `0x05` — Sparse Forensic Fault-Delta Patches (bounded `Q15` micro-spans)**: Records localized pre-heal minus post-heal residuals strictly across repaired dropouts and declipped crests so forensic archivists can audit or invert every sample repair.

| Recorder / Delivery Format | Resolution & Typical Studio / Archival Use Case | Base Audio (4 min) | Codec Pocket | Overhead |
| :--- | :--- | ---: | ---: | ---: |
| `WAV / BWF / BW64` or `AIFF` | $384\text{ kHz} / 32\text{-bit float}$ (extreme archival ceiling) | $737.28\text{ MB}$ | $1.62\text{ MB}$ | $+0.22\%$ |
| `WAV / BWF` or `Apple AIFF` | $192\text{ kHz} / 24\text{-bit}$ (mastering recorder standard) | $276.48\text{ MB}$ | $0.81\text{ MB}$ | $+0.29\%$ |
| `WAV / BWF` or `Apple AIFF` | $96\text{ kHz} / 24\text{-bit}$ (studio location / film production) | $138.24\text{ MB}$ | $0.41\text{ MB}$ | $+0.29\%$ |
| `FLAC` (`RFC 9639`) or `ALAC` | $192\text{ kHz} / 24\text{-bit}$ (bit-exact lossless compression) | $\approx 155.00\text{ MB}$ | $0.81\text{ MB}$ | $+0.52\%$ |
| `1-Bit DSD` (`.dsf` / `.dff`) | $\mathrm{DSD64}$ ($2.82\text{ MHz}$) to $\mathrm{DSD256}$ ($11.29\text{ MHz}$) SACD master | $169.3\text{--}677.4\text{ MB}$ | $0.41\text{--}0.81\text{ MB}$ | $< 0.25\%$ |
| `AAC .m4a / MP3 / Ogg Vorbis` | $48\text{ kHz}$, $320\text{--}500\text{ kbps}$ (portable / reference bounce) | $9.60\text{--}15.00\text{ MB}$ | $0.20\text{ MB}$ | $+1.3\text{--}2.1\%$ |
| _Traditional Dual-WAV Archive_ | _Separate raw $192\text{ kHz}$ WAV + lifted $192\text{ kHz}$ WAV_ | _$552.96\text{ MB}$_ | _None_ | _$+100.0\%$ dup._ |
| _Compact Vector Solo Stream_ | _Continuous spline strokes + velvet residual (solo take)_ | _$1.50\text{--}4.00\text{ MB}$_ | _Native_ | _$\approx 98\%$ smaller_ |

Measured pocket size on our $201.00\text{ s}$ ($44.1\text{ kHz}$) eleven-microphone session is exactly **$156{,}075\text{ bytes}$ ($152.42\text{ KiB} = 0.758\text{ KiB/s}$)**. Because theatrical motion pictures and concert visual productions deliver audio either as separate synchronized broadcast-wave stems (`BWF` / Digital Cinema Package audio reels) [11] or as dedicated audio tracks inside `ISO-BMFF` (`MP4/MOV`), `Matroska`, or `MXF` containers, attaching this $0.76\text{--}3.4\text{ KiB/s}$ side-pocket to cinema and live-venue deliverables requires zero changes to video essence streams or theater projection servers: legacy cinema processors play the standard linear PCM track untouched, while equipped concert and theatrical sound processors read the embedded four-band excursion and room-headroom ledger directly. Equally important, millions of pre-existing archival studio recordings can be batch-retrofitted non-destructively in place without re-tracking or altering legacy playback compatibility.

## 6. Computational Headroom & Future Real-Time Recorder and Telecom Capture

A natural systems question is whether this representation must remain an offline studio import/export stage or can eventually run live inside digital field recorders, handheld meeting recorders, smartphones, and telecommunications voice infrastructure. Scientific precision requires separating what is verified today from what our compute measurements unlock tomorrow:

- **Present Verified Scope**: In our current architecture, full-song multi-signal analysis and upward body lift execute as bounded-chunk streaming operations during file import, archival batch retrofitting, and master export rather than inside bare-metal ADC interrupt firmware.
- **Measured Real-Time Margin ($13.3\times$ to $147.7\times$)**: Because the zero-phase four-band Malvar-sine splicer processes audio at **$147.7\times$ real-time** ($6.77\text{ ms}$ of single-core CPU per second of stereo audio inside a $32{,}768$-frame $\approx 256\text{ KiB}$ buffer) and full five-signal reversible envelope encoding completes at **$13.3\times$ real-time** ($75.0\text{ ms}$ of CPU per second of audio), modern desktop, mobile ARM, and embedded DSP silicon already possess more than an order of magnitude of surplus throughput to run live Dual-Codec capture during recording.

Pairing live Dual-Codec pocket generation with ubiquitous everyday capture formats—even highly compressed `MP3`, `AAC`, or `Opus` voice memos on handheld meeting recorders or carrier voicemail servers, as well as uncompressed field-recorder `WAV` takes—offers a major industrial dividend. Telecommunications carriers and enterprise collaboration platforms store petabytes of daily voice messages where low-bitrate compression normally discards speaker room nuance and dynamic contour; attaching a sub-kilobyte-per-second physical signature and four-band dynamic ledger preserves high-fidelity speaker and acoustic metadata without risking device stability or inflating storage budgets.

## 7. Downstream Research Horizons: Multi-Driver Speakers, AI Training, & Future Stem Decomposition

### 7.1 Source-Agnostic Loudspeaker, Automotive Cabin, & Audiophile Translation

Every physical playback environment—from a single-cone smart speaker or reverberant automobile cabin to a three-way studio monitor, audiophile ribbon tower, or stadium line array—faces different excursion, crossover, and thermal ceilings. Today, car stereos and active smart speakers blindly re-analyze incoming mixed audio with minimum-phase IIR crossover filters and aggressive multiband limiters that smear transient phase and pump background noise. When an audio file already carries zero-phase speaker-band energy envelopes ($18\text{--}90\text{ Hz}$, $90\text{--}320\text{ Hz}$, $320\text{--}3{,}200\text{ Hz}$, $3.2\text{ kHz}+$) alongside cycle-accurate broadband transient ratios ($L_{c,4}$) and reversible dynamic body curves, any playback system can adapt output in milliseconds to match local driver capacity: protecting compact automotive door woofers from subsonic excursion while letting high-end audiophile transducers unfold quiet room nuances and harmonic decay that previously sat buried near the recording's noise floor—without inventing synthetic information or requiring listeners to re-encode existing music collections.

### 7.2 Physics-Structured Compression for Voice & Music Artificial Intelligence

Modern generative voice and audio artificial intelligence systems—spanning expressive speech synthesis, voice preservation, and musical foundation modeling pursued by organizations such as ElevenLabs and academic speech laboratories [7]—must ingest millions of hours of raw PCM waveforms or dense STFT spectrograms. Raw waveforms carry massive redundant sample volume and inconsistent preamp noise floors, slowing training throughput and forcing neural networks to waste model capacity re-learning basic electro-acoustic phase coherence.

Supplying machine-learning pipelines with noise-decoupled, phase-locked Dual-Codec representations—combining $88$-byte physical timbral signatures, $512$-sample four-band resonance trajectories, and separated transient-versus-sustain envelopes at $\approx 0.76\text{ KiB/s}$ (or $1.5\text{--}4.0\text{ MB}$ standalone solo vector streams, $\approx 98\%$ smaller than high-resolution `WAV`)—compresses training data footprints dramatically while exposing clean, physically grounded vocal tract and instrument resonance characteristics directly to the learner. Because the hybrid container preserves standard PCM audio alongside the structured side-pocket, voice and music AI platforms face zero forced migration: teams can train on raw audio, structured physical pockets, or both simultaneously.

### 7.3 Implications & Scientific Boundaries for Future Polyphonic Stem Separation

Finally, our polyphonic experiments clarify an important horizon for future multi-track stem separation [8]. By design, our current four-band wave-image engine is **source-agnostic and polyphonic**: the mathematics identify _where and how strongly acoustic resonances and broadband transients occur across frequency and time_ without claiming semantic instrument labels (for example, distinguishing which fraction of a $180\text{ Hz}$ resonance belongs to an electric bass guitar versus a piano left hand or low human voice). Verified semantic stem splitting inside dense mixes remains unverified in our work today and will require dedicated statistical or machine-learning disambiguation layers.

Crucially, however, conventional AI stem splitters destroy waveform fidelity precisely because they carve masks out of raw, phase-coupled STFT grids. Providing future AI classifiers with a mathematically lossless, gargle-free, noise-decoupled five-layer wave-image decomposition means an AI model only needs to read and assign clean resonance trajectories rather than hallucinating damaged phase back together—turning lossless physical splicing into a foundation rather than a competitor for next-generation source separation.

## 8. Conclusion: Stewardship of Recorded Sound Without Infrastructure Disruption

Across the history of audio engineering, genuinely transformative technologies often arrive not by abolishing physical acoustics, rather by removing long-accepted structural compromises hiding inside legacy formats. Moving from isolated single-source vector reconstruction to source-agnostic, $147.7\times$ real-time four-band polyphonic streaming proves that studio recordings no longer have to choose between untouched archival purity and rich, noise-free musical body—nor between universal playback compatibility today and deep physical intelligence tomorrow. By embedding reversible dynamic envelopes, $204$-instrument physical reference priors, surgical four-band fault repair, and speaker-aligned transient telemetry inside standard `WAV`, `AIFF`, `FLAC`, and `M4A/MP4` files at less than $0.3\%$ storage cost, the hybrid Dual-Codec architecture offers artists, archivists, audio hardware makers, and artificial-intelligence researchers an immediate, zero-breakage bridge into the next era of recorded sound.

## References

1. H. S. Malvar, _Signal Processing with Lapped Transforms_. Norwood, MA: Artech House, 1992.
2. Y. Ephraim and D. Malah, "Speech enhancement using a minimum-mean square error short-time spectral amplitude estimator," _IEEE Trans. Acoust., Speech, Signal Process._, vol. 32, no. 6, pp. 1109–1121, Dec. 1984.
3. O. Cappé, "Elimination of the musical noise phenomenon with the Ephraim and Malah noise suppressor," _IEEE Trans. Speech Audio Process._, vol. 2, no. 2, pp. 345–349, Apr. 1994.
4. H. Fletcher, "Normal vibration frequencies of a stiff piano string," _J. Acoust. Soc. Amer._, vol. 36, no. 1, pp. 203–209, Jan. 1964.
5. R. J. McAulay and T. F. Quatieri, "Speech analysis/synthesis based on a sinusoidal representation," _IEEE Trans. Acoust., Speech, Signal Process._, vol. 34, no. 4, pp. 744–754, Aug. 1986.
6. X. Serra and J. O. Smith, "Spectral modeling synthesis: A sound analysis/synthesis system based on a deterministic plus stochastic decomposition," _Comput. Music J._, vol. 14, no. 4, pp. 12–24, 1990.
7. J. Engel, L. Hantrakul, C. Gu, and A. Roberts, "DDSP: Differentiable digital signal processing," in _Proc. Int. Conf. Learn. Represent. (ICLR)_, 2020.
8. A. S. Bregman, _Auditory Scene Analysis: The Perceptual Organization of Sound_. Cambridge, MA: MIT Press, 1990.
9. International Telecommunication Union, "Algorithms to measure audio programme loudness and true-peak audio level," Recommendation ITU-R BS.1770-4, Oct. 2015.
10. M. van Beurden and A. Weaver, "Free Lossless Audio Codec (FLAC)," Internet Engineering Task Force (IETF) RFC 9639, Dec. 2024.
11. European Broadcasting Union, "Specification of the Broadcast Wave Format (BWF) and MBWF / RF64 / ITU-R BS.2088," EBU Tech 3285 / ITU-R BS.2088, 2019.
12. R. M. Sawin III, "Beyond AI Slop: Coordinating Heavy Frontier Models for Large-Scale Rust Inside Google AI Studio," Technical Systems Engineering Essay, Dec. 2026.
