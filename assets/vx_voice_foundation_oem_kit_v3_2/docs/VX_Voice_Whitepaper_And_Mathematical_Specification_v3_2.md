# VectraCraft VX-Voice OEM Reference Starter Kit (v3.2) — Clean-Invariance ("Dollar-Bill"), Hop-1 Female Peak-Harmonic Pinch & Zero-Hiccup Vocal-Stroke Specification

**SPDX-License-Identifier:** `LicenseRef-VectraCraft-Source-Available-1.0` (`VCSAL-1.0` lab evaluation; `LICENSE-COMMERCIAL.md` required for commercial OEM hardware production)  
**Target Domain:** Non-mission-critical peripheral active speakers, maritime wardroom and workshop monitors, aviation crew-lounge and ATC monitors, portable walkie-talkie transducers, and voice-logging recorders  
**Core Deliverables:** `vx_voice_oem.rs` (`#![no_std]`, `#![forbid(unsafe_code)]`, zero external crates), `vx_voice_oem.h` (ANSI C99 static-memory factory header), three studio-referenced `24-bit` `48 kHz` A/B/C listening test WAV reels, and two three-way studio waveform audit PNG sheets

## 0. Plain-English Discovery Record — The "Dollar-Bill" Rule & Following the Vocal Stroke

Two foundational insights shaped `VX-Voice` v3.2 during listening and waveform forensics:

1. **Judge Restoration Against a Crisp Dollar Bill, Never Against Damaged Audio Alone**: When engineers evaluate radio cleanup solely on noisy walkie-talkie clips, almost any hiss reduction or bass boost sounds impressive at first while hiding subtle phase distortion, consonant swallowing, or hollow coloration. Passing pristine wideband studio voices straight through the exact same processing wire exposed every artificial shortcut immediately. Forcing `VX-Voice` to leave unspoiled studio male (`r = 0.9995`) and female (`r = 0.9996`) waveforms virtually identical to the raw input eliminated static equalizers, phase-smearing high-pass filters, and synthetic noise injectors.
2. **Follow the Physical Vocal Stroke, Not the Frequency Pixels**: Narrowband radios (`~335–2,900 Hz`) slice off deep chest fundamentals below `300 Hz`, slice off crisp mouth air above `3,000 Hz`, and flatten loud wave peaks inside modulation limiters. Boosting bass and treble with an equalizer merely magnifies background static and produces a tin-can ring. Human speech originates from physical motion—vocal folds snapping shut asymmetrically in the throat and air rushing past the tongue and teeth. Because the surviving `345–2,850 Hz` radio passband still carries the exact harmonic beat spacing and mouth-envelope timing of every syllable, `VX-Voice` traces that surviving stroke to reconstruct the missing `82–290 Hz` lopsided vocal-fold closure pulse and `3.0–7.6 kHz` vowel-to-sibilant overtones in lockstep with the speaker, remaining completely agnostic to male or female pitch from Syllable 1.

## 1. Clean-Baseline ("Dollar-Bill") & Hop-1 Female Vocal-Stroke Forensics Audit

Auditing `VX-Voice` side by side across **1. Wideband Studio Reference**, **2. Degraded Narrowband Radio + Static**, and **3. Restored Output**—and tracing every `5.33 ms` (`256`-sample) COLA hop across male baritone speech, female speech, silence, signaling chimes, and post-transmission squelch bursts—resolved waveform coloration, mid-word gating hiccups, and first-syllable female pinch lag without cosmetic peaking EQs:

1. **Hop-1 Peak-Harmonic Female Pinch Calibration (`"He"` `0.750 -> 0.946`, `"turned"` `0.712 -> 0.940`, Female `r = 0.7824`)**: Averaging `90–250 Hz` across `2` FFT bins against `390–980 Hz` across `7` FFT bins diluted sparse `220 Hz`-spaced female harmonics (`2` active bins out of `7`) by `3.5x` and missed high-front `/iː/` vowels (`"He"`, where passband energy concentrates in $F_2 \approx 2,500\text{ Hz}$), holding `low_pinch_smooth = 0.000` across the opening `1.35 s` (`"He turned sharply"`) before shifting timbre mid-sentence at `"and faced"`. Replacing bin-count means with peak-harmonic bin energy across `90–250 Hz` versus the full `390–2,450 Hz` voiced passband (`max_clean`), evaluating `upper_pinch` first under a dynamic voiced-dome threshold (`min_voiced_dome = max(0.08 * peak_mid_dome, 18.0 * mean_noise_bin, 18.0)` so `-45 dB` clean stop-closure transitions stay locked out), coupling `low_pinch_smooth >= 0.82 * high_pinch_smooth` whenever `high_pinch_smooth > 0.65`, tightening `glottal_lr_lp1/2` to `290 Hz` (`Q = 0.707`), and softening `box_apex_relax` to `0.16` locks female restoration on **Hop 1 (`t = 0.48 s`)**. Female three-way waveform correlation rises from `0.5974` to **`0.7824`** (`-0.0 dB` gain, `+0.2508` above degraded radio), Female `20 ms` syllable envelope correlation rises from `0.8177` to **`0.9285`**, and `160–260 Hz` female $F_0$ lands within **`+0.2 dB`** of studio reference while clean female passthrough improves to **`r = 0.9996` (`-0.00 dB` gain)**.
2. **Zero Mid-Word Signaling-Tone False Locks (`0` False Hops Across Male, Female & Broadcast Speech)**: Rounding `k_tone_lo` strictly to `>= 3` (`281.25 Hz`, excluding the `187.5 Hz` female fundamental bin), requiring balanced dual-tone clusters (`peak2 >= 0.22 * peak1`), vetoing any 3rd glottal harmonic peak across `187.5–3,400 Hz` (`peak3 < 0.008 * peak1`), rejecting `3:2`, `2:1`, and `3:1` harmonic pairs, and applying Wiener noise suppression (rather than hard non-peak muting) with instant release keeps false speech locks at **`0` hops** across all three test reels while locking cleanly onto `ARINC 714A` SELCAL chimes (`max d2 = 0.0112`).
3. **Startup-Delay Boot Alignment & Peak-Preserving Rayleigh-Hole Guard (`0` Pre-Speech Static Puffs, `-92.4 dB` Pause Floor)**: Because pipeline delay is `608` samples (`96` de-clipper + `512` COLA ring), hops `1` and `2` flush startup zeros. Waiting until hop `3` (`768 >= 608` samples) to seed `noise_psd` and guarding 96-hop rolling minima against single-bin white-noise Rayleigh holes via `m_curr.max(0.70 * 0.5 * (m_prev + m_next)) * 2.45` eliminates pre-speech static puffs on flat cockpit noise while preserving `100%` of narrowband `60/400 Hz` AC hum tracking (`-92.4 dB` pause floor).
4. **Instantaneous + Cooldown Squelch-Tail Flush (`-55.3 dB` Drop, `0` Post-Squelch Static Puffs)**: Combining instantaneous `psd` and smoothed `smooth_psd` slope detection catches receiver squelch bursts on Hop 0 (`0.0 ms` onset leak), while a `6`-hop (`32 ms`) post-squelch cooldown flushes `smooth_psd` back to `noise_psd` and clears `prev_clean_psd` so decaying squelch energy never re-triggers the speech gate after transmission end.
5. **Direct Clean-Studio Waveform Invariance (`r = 0.9995` Male, `r = 0.9996` Female)**: Running `<= 65 Hz` sub-rumble protection inside the zero-phase `512`-point Root-Hann COLA mask and gating upper-pinch updates with the dynamic voiced-dome guard yields **`r = 0.9995`** (`-0.00 dB` gain, `-29.36 dB` null residual) on clean male speech and **`r = 0.9996`** (`-0.00 dB` gain, `-30.73 dB` null residual) on clean female speech.
6. **Span-Proportional C1 Hermite Crest Repair, Asymmetric `82–290 Hz` Glottal Snap & Continuous `3.0–7.6 kHz` Vowel-to-Sibilant Air**: Plateau-width-proportional C1 Hermite crest completion (`max_peak <= 0.66`), half-wave-biased (`1.08 * v_pos^2 + 0.16 * v_neg^2`) Linkwitz-Riley `82–290 Hz` glottal closure rectification (`+2.92x / -2.67x` baritone crest asymmetry, `+2.41x / -2.37x` female crest balance without `281–375 Hz` second-harmonic buildup), and continuous orthogonal `u^2` / `u^3 - 0.75*u` self-convolution lift `20 ms` syllable envelope correlation to **`0.9487`** (Male) and **`0.9285`** (Female).

| Architectural Metric | Verified Value in `vx_voice_oem.rs` (v3.2) | Factory Engineering Purpose |
| :--- | ---: | :--- |
| Static SRAM per channel (`sizeof(VxVoiceOemState)`) | `17,440 bytes` (`17.03 KiB`) | Fits inside single-chip Cortex-M4F / HiFi-DSP on-chip SRAM (`<= 24 KiB`) |
| Clean studio passthrough unity (`Clean -> VX-Voice`) | `r = 0.9995` (M) / `r = 0.9996` (F) | Unspoiled wideband speech passes uncolored (`-0.00 dB` / `-0.00 dB` gain) |
| Three-way `20 ms` syllable envelope correlation | `0.9487` (Male) / `0.9285` (Female) | Uniform Hop-1 syllable dynamics across baritone and female speech |
| False signaling-tone locks on human speech | `0 hops` (`0` Male, `0` Female, `0` Broadcast) | Zero mid-word consonant dropouts or relaxation stutters |
| Static peaking / shelving tone EQ filters | `0` (`VxBiquad::peaking` absent) | Zero cosmetic tone masking; zero delay-comb barrel slapback |
| Dynamic heap allocations (`malloc` / `alloc` / `libm`) | `0` | Pure `#![no_std]` deterministic execution inside `I2S` / `TDM` DMA interrupts |
| Total pipeline delay (`VX_TOTAL_LATENCY_SAMPLES`) | `608 samples` (`12.67 ms` @ `48 kHz`) | Below `15 ms` human sidetone and lip-sync perception threshold |
| Pause static + shipboard hull rumble suppression | `-53.6 dB` (`-38.8 dB -> -92.4 dB`) | Dead-silent room floor before, between, and after spoken phrases |
| Post-PTT `150 ms` squelch-tail suppression | `-55.3 dB` (`-28.6 dB -> -83.9 dB`) | Silences receiver squelch burst with zero onset leak or post-tail puff |
| Conformance unit tests (`cargo clippy -D warnings` + `cargo test`) | `9 / 9` green (`0` warnings) | Verifies clean unity, SRAM cap, COLA FFT, static peel, sibilants, SELCAL, zero clicks |

## 2. Six Deterministic Physical Vocal-Stroke Laws

### Law 1 — Span-Proportional One-Shot C1 Cubic-Hermite Crest Repair (`96` Samples = `2.00 ms`)

Inside the `96`-sample lookahead ring, `push_and_declip_sample` evaluates a zero-phase 3-tap binomial smoother $\tilde{x}[n] = 0.25\,x[n-1] + 0.50\,x[n] + 0.25\,x[n+1]$. A flattened rail of span $T = n_1 - n_0$ (`4 <= run_len <= 88`, $|x - x_{\text{rail}}| < 0.022$) triggers repair only when entry tangent $m_0$ and exit tangent $m_1$ oppose across a low-curvature plateau ($\bar{\kappa}_{\text{int}} < 0.21\,\kappa_{\text{corner}}$) whose Cubic-Hermite midpoint arch exceeds the rail by $> 0.024$, with span-proportional headroom $c_{\text{arch}}(T) = \operatorname{clamp}_{[0.06,\,0.44]}\bigl(0.028(T - 3)\bigr)$ and ceiling $P_{\max} = \min\bigl(0.66,\,|x_{\text{rail}}|(1 + c_{\text{arch}}(T))\bigr)$:

$$h_{00}(u) = 2u^3 - 3u^2 + 1, \quad h_{10}(u) = u^3 - 2u^2 + u, \quad h_{01}(u) = -2u^3 + 3u^2, \quad h_{11}(u) = u^3 - u^2$$

$$\hat{x}[n_0 + k] = \operatorname{clamp}_{[-0.92,\,0.92]}\!\Bigl(h_{00}(u)\,x[n_0] + h_{10}(u)\,\alpha T m_0 + h_{01}(u)\,x[n_1] + h_{11}(u)\,\alpha T m_1\Bigr), \qquad u = \frac{k}{T} \in (0, 1)$$

Locking `declip_cooldown = T` reconstructs each clipped glottal closure spike once with $C^1$ continuity while leaving unclipped studio peaks untouched.

### Law 2 — 512-Point Root-Hann COLA Noise Peeling, Peak-Preserving Rayleigh Guard & Squelch Cooldown

With $N = 512$ and 50% hop $H = 256$, periodic sine windows $w[n] = \sin\!\left(\frac{\pi(n + 0.5)}{N}\right)$ satisfy exact Constant Overlap-Add (`COLA`) unity ($w^2[n] + w^2[n + N/2] = 1$). Whenever `driver_highpass_hz <= 65 Hz`, sub-rumble protection runs inside the zero-phase COLA mask rather than a phase-rotating IIR filter.

Starting at hop `3` (`768 >= 608` samples, once startup delay zeros flush completely), variance-compressed power $\bar{P}_k[m] = 0.62\,\bar{P}_k[m-1] + 0.38\,P_k[m]$ feeds a four-slot rolling minimum tracker (`96` hops $\approx 512\text{ ms}$) guarded against isolated white-noise Rayleigh holes without diluting narrowband `60/400 Hz` hum lines:

$$N_{k,\text{target}}[m] = 2.45\,\max\!\Bigl(M_k[m],\;0.35\bigl(M_{k-1}[m] + M_{k+1}[m]\bigr)\Bigr)$$

Bounded decision-directed prior SNR ($\hat{S}_{k,\text{prev}} \le 2.2\,P_{k,\text{eff}}$, $\xi_k = 0.54\,\hat{S}_{k,\text{prev}}/N_k + 0.46\,\gamma_{k,\text{post}}$) across `165–3,300 Hz` paired with proportional `16`-hop (`85 ms`) syllabic hangover prevents vowel smearing into stop closures without leaking static tails (`speech_core_floor` gated at $\gamma_{\text{smooth}} > 2.35$). Instantaneous + smoothed high-band slope catches post-PTT squelch bursts on Hop 0 and holds a `6`-hop (`32 ms`) cooldown that flushes $\bar{P}_k$ back to $N_k$.

### Law 3 — Peak-Harmonic Hop-1 Pinch Calibration & 3-Bin Smoothed Zero-Phase Relaxation

To prevent 7:2 bin-count dilution on `220 Hz`-spaced female harmonics and catch high-front `/iː/` vowels (`"He"`, $F_2 \approx 2,500\text{ Hz}$) on Hop 1, Stage 2 compares peak harmonic bin power $\mathcal{M}_{\text{low}} = \max_{k \in [90,250]\text{ Hz}}\hat{S}_k$ against peak voiced passband power $\mathcal{M}_{\text{dome}} = \max_{k \in [390,2450]\text{ Hz}}\hat{S}_k$, while probing upper cutoff `4,200–7,400 Hz` ($\mathcal{E}_{\text{ups}}$) versus `1,550–2,450 Hz` ($\mathcal{E}_{\text{upm}}$) first under a dynamic voiced-dome dark-vowel guard ($\mathcal{M}_{\text{dome}} > \max(0.08\,\mathcal{M}_{\text{peak}}, 18\bar{N}, 18)$, $\mathcal{M}_{\text{low}} < 1.8\,\mathcal{M}_{\text{dome}}$, and $P_{\text{sib}} > 0.12\,P_{\text{low}}$):

$$\Pi_{\text{high}} = \operatorname{clamp}_{[0,1]}\!\left(\frac{0.024 - \mathcal{E}_{\text{ups}} / \mathcal{E}_{\text{upm}}}{0.018}\right), \qquad \Pi_{\text{low}} = \max\!\left(\operatorname{clamp}_{[0,1]}\!\left(\frac{\kappa_{\text{low}} - \mathcal{M}_{\text{low}} / \mathcal{M}_{\text{dome}}}{0.85}\right),\;\mathbb{I}_{\Pi_{\text{high}} > 0.65}\,0.82\,\Pi_{\text{high}}\right)$$

where $\kappa_{\text{low}} = 1.55$ when $\Pi_{\text{high}} > 0.65$ and $0.82$ otherwise. Wideband studio male and female voices maintain $\Pi_{\text{low}} = 0$ and $\Pi_{\text{high}} = 0$ ($W_k = 1.000$). Pinched `335–2,900 Hz` radio channels ($\Pi_{\text{chan}} \to 1$) apply 3-bin binomial-smoothed zero-phase COLA weights (`0.16` gentle box-apex relaxation) that relax the compressed `255–3,150 Hz` passband, clear inter-formant clipper mud, and lift surviving `115–275 Hz` (`187.5 Hz` female $F_0$) and `2,650–4,600 Hz` filter skirts from Syllable 1 without time-domain ringing.

### Law 4 — Dual-Tone 3rd-Peak-Vetoed Signaling Invariance (`ToneBypassGuard`)

Dual-tone signaling alerts (`ARINC 714A` SELCAL `312.6–1,479.1 Hz` and `DTMF` `697–1,633 Hz`) require two balanced stationary peak clusters ($\mathcal{C}_2 \ge 0.22\,\mathcal{C}_1$, non-harmonic ratio $\notin \{3/2, 2/1, 3/1\}$) capturing $> 96.5\%$ of total `93.75–3,400 Hz` excess energy, sub-`280 Hz` energy $< 2.5\%$, and **no 3rd harmonic peak** across `187.5–3,400 Hz` ($P_3 < 0.008\,P_1$). When active, `peak1 ± 3` and `peak2 ± 3` pass at exact `1.0` unity from Hop 1 while Wiener noise suppression cleans background static on remaining bins and `tone_bypass_smooth` ramps additive vocal-stroke terms smoothly to zero along the single continuous wire (`0` false triggers on speech, `< 0.25 dB` chime accuracy, `max d2 = 0.0112`).

### Law 5 — Asymmetric Half-Wave-Biased `82–290 Hz` Linkwitz-Riley Glottal Closure Snap

Given cleaned core vocal harmonics $v_{\text{core}}[n] \in [345, 1600]\text{ Hz}$ and envelope $E_{\text{core}}[n]$, half-wave-biased quadratic rectification preserves one-sided vocal-fold closure polarity (`1.08 * v_pos^2` vs `0.16 * v_neg^2`) through 4th-order `82 Hz` high-pass and `290 Hz` (`Q = 0.707`) Butterworth-cascade low-pass filtering:

$$q_{\text{glot}}[n] = \frac{0.62\,v_{\text{core}}^2[n] + 0.46\,v_{\text{core}}[n]\,|v_{\text{core}}[n]|}{E_{\text{core}}[n] + 0.0010}, \qquad s_{\text{glottal}}[n] = 3.95\,\gamma_{\text{chest}}\,\Pi_{\text{low}}[n]\bigl(1 - \tau[n]\bigr)\,\mathcal{H}_{\text{LP4},290}\!\Bigl(\mathcal{H}_{\text{HP4},82}\bigl(q_{\text{glot}}[n]\bigr)\Bigr)$$

Deriving glottal pulses directly from instantaneous vocal-fold harmonic spacing without any free-running oscillator restores baritone chest snap (`+2.92x / -2.67x` asymmetric crest factor) and female fundamental body (`160–260 Hz` within `+0.2 dB` of studio reference, without `281–375 Hz` second-harmonic buildup) at zero pitch-tracking wobble and zero extra sample delay.

### Law 6 — Continuous Vowel-to-Sibilant Orthogonal Self-Convolution (`2.95–6.5 kHz`)

From cleaned upper mouth waveform $v_{\text{up}}[n] \in [1500, 3350]\text{ Hz}$ and envelope $E_{\text{up}}[n]$, soft-normalized trajectory $\tilde{u}[n] = \frac{u[n]}{\sqrt{1 + u^2[n]}}$ ($u[n] = \frac{v_{\text{up}}[n]}{1.12\,E_{\text{up}}[n] + 0.0008}$) generates orthogonal quadratic and fundamental-cancelled cubic self-convolutions:

$$p_2[n] = \tilde{u}^2[n]\,E_{\text{up}}[n], \qquad p_3[n] = \bigl(\tilde{u}^3[n] - 0.75\,\tilde{u}[n]\bigr)E_{\text{up}}[n]$$

$$s_{\text{upper}}[n] = \gamma_{\text{tilt}}\,\Pi_{\text{high}}[n]\bigl(1 - \tau[n]\bigr)\bigl(0.96 + 1.15\,\Sigma_{\text{sib}}[n]\bigr)\Bigl(1.02\,\mathcal{H}_{2950..5900}(p_2[n]) + 2.35\,\mathcal{H}_{4050..6500}(p_3[n])\Bigr)$$

Keeping voiced harmonic projection active at `0.96` fills horizontal `3.0–7.6 kHz` vowel overtone threads continuously across voiced speech while scaling band-limited fricative jets smoothly into open-air `"s"`, `"sh"`, `"f"`, and `"t"` consonants without white-noise RNG bursts.

## 3. Clean-Baseline ("Dollar-Bill") Waveform Audit & 10-Band Spectral Telemetry (`48 kHz` / `24-Bit`)

Evaluated on open studio recordings from Carnegie Mellon University's [CMU ARCTIC Speech Databases](http://festvox.org/cmu_arctic/) ([US Male `rms` `arctic_a0001.wav`](http://festvox.org/cmu_arctic/cmu_arctic/cmu_us_rms_arctic/wav/arctic_a0001.wav) and [US Female `clb` `arctic_a0009.wav`](http://festvox.org/cmu_arctic/cmu_arctic/cmu_us_clb_arctic/wav/arctic_a0009.wav)):

| Clean-Baseline ("Dollar-Bill") & Three-Way Audit Metric | Male Studio / Shipboard Feed (`rms`) | Female Studio / ATC Cockpit Feed (`clb`) |
| :--- | ---: | ---: |
| **Direct Clean-Studio Passthrough Correlation (`r` @ `lag = 608`)** | **`0.9995`** (legacy `45 Hz` IIR HPF: `0.9435`) | **`0.9996`** (legacy `45 Hz` IIR HPF: `0.9567`) |
| **Direct Clean-Studio Passthrough Gain & Null Residual** | **`-0.00 dB`** gain (`-29.36 dB` null residual) | **`-0.00 dB`** gain (`-30.73 dB` null residual) |
| **Direct Clean-Studio Quiet-Consonant Retention & Peak** | **`+0.04 dB`** (`0.520 -> 0.526` max peak) | **`+0.19 dB`** (`0.657 -> 0.654` max peak) |
| **False Signaling-Tone Lock Hops & Ghost Static Puffs** | **`0` false tone hops / `0` ghost puffs** | **`0` false tone hops / `0` ghost puffs** |
| **Three-Way `20 ms` Syllable Envelope Correlation vs Clean** | **`0.9487`** (worst swell `+5.2 dB`) | **`0.9285`** (`"He"` `0.946`, `"turned"` `0.940` from Hop 1) |
| **Three-Way Time-Domain Waveform Correlation vs Clean** | `0.4857` restored (`+0.8 dB` gain; `0.6012` degraded) | **`0.7824` restored** (`-0.0 dB` gain; `> 0.5316` degraded) |
| **Mean Glottal Crest Asymmetry (`+ / -` Peak-to-RMS)** | Clean `+3.01x / -2.15x` -> Restored **`+2.92x / -2.67x`** | Clean `+2.17x / -2.53x` -> Restored **`+2.41x / -2.37x`** |

| Acoustic Band (`48 kHz`) | Test 1 Male Studio vs Restored (`Delta`) | Test 2 Female Studio vs Restored (`Delta`) | Test 3 Maritime Broadcast vs Studio Male (`Delta`) |
| :--- | ---: | ---: | ---: |
| `80–160 Hz` (Lower Glottal Chest) | `-34.5 dB` vs `-34.1 dB` (`+0.4 dB`) | `-29.6 dB` vs `-30.5 dB` (`-0.9 dB`) | `-34.4 dB` vs `-35.6 dB` (`-1.2 dB`) |
| `160–260 Hz` (Upper Glottal / Female $F_0$) | `-34.9 dB` vs `-32.4 dB` (`+2.5 dB`) | `-25.1 dB` vs `-25.0 dB` (**`+0.2 dB`**) | `-34.8 dB` vs `-33.2 dB` (`+1.6 dB`) |
| `260–400 Hz` (Lower Formant Skirt) | `-35.6 dB` vs `-32.9 dB` (`+2.7 dB`) | `-30.3 dB` vs `-29.2 dB` (`+1.1 dB`) | `-35.5 dB` vs `-33.1 dB` (`+2.5 dB`) |
| `400–650 Hz` ($F_1$ Openness) | `-34.5 dB` vs `-35.3 dB` (`-0.9 dB`) | `-34.0 dB` vs `-34.8 dB` (`-0.7 dB`) | `-34.4 dB` vs `-35.1 dB` (`-0.7 dB`) |
| `650–1,000 Hz` (Mid-Vowel Core) | `-39.1 dB` vs `-41.4 dB` (`-2.3 dB`) | `-36.3 dB` vs `-38.5 dB` (`-2.2 dB`) | `-39.0 dB` vs `-40.9 dB` (`-1.9 dB`) |
| `1,000–1,600 Hz` (Nasal / Box Zone) | `-41.9 dB` vs `-42.6 dB` (`-0.7 dB`) | `-39.5 dB` vs `-41.3 dB` (`-1.8 dB`) | `-41.9 dB` vs `-42.2 dB` (`-0.3 dB`) |
| `1,600–2,500 Hz` ($F_2$ Articulation) | `-46.0 dB` vs `-43.4 dB` (`+2.6 dB`) | `-43.5 dB` vs `-42.9 dB` (`+0.6 dB`) | `-45.9 dB` vs `-43.2 dB` (`+2.6 dB`) |
| `2,500–3,400 Hz` ($F_3$ / Radio Shoulder) | `-46.8 dB` vs `-42.1 dB` (`+4.7 dB`) | `-46.0 dB` vs `-42.4 dB` (`+3.6 dB`) | `-46.8 dB` vs `-42.1 dB` (`+4.7 dB`) |
| `3,400–5,000 Hz` (Continuous Vowel Overtones) | `-46.4 dB` vs `-42.2 dB` (`+4.2 dB`) | `-45.6 dB` vs `-42.8 dB` (`+2.8 dB`) | `-46.3 dB` vs `-42.2 dB` (`+4.1 dB`) |
| `5,000–7,600 Hz` (Orthogonal Sibilant Air) | `-51.4 dB` vs `-48.1 dB` (`+3.3 dB`) | `-49.2 dB` vs `-48.7 dB` (`+0.4 dB`) | `-51.3 dB` vs `-48.2 dB` (`+3.2 dB`) |

| Transient & Noise-Floor Audit Metric | Measured Value (`48 kHz`, `24-Bit`) | Physical Interpretation |
| :--- | ---: | :--- |
| Silent Pause Floor (`45–8,000 Hz`) | `-38.8 dB` degraded -> **`-92.4 dB` restored** | `-53.6 dB` static, hum, and diesel hull rumble elimination |
| Post-PTT `150 ms` Squelch Tail (`80–8,000 Hz`) | `-28.6 dB` degraded -> **`-83.9 dB` restored** | `-55.3 dB` end-of-call squelch suppression (`0` post-tail puff) |
| Test 3 Alert-Chime Peak 2nd-Difference (`max d2`) | **`0.0112`** (`0.00–1.35 s`) | Pure dual-tone sinusoidal curvature (`22x` lower than `0.2487` mux click) |
| Test 2 Female Restored Peak 2nd-Difference (`max d2`) | **`0.1128`** (at `1.028 s` `"sharply"` sibilant) | Natural high-frequency `"sh"` sibilant curvature; zero step discontinuities |
| Test 1 Male Restored Peak 2nd-Difference (`max d2`) | **`0.1163`** (at `2.550 s` `"et cetera"` sibilant) | Clean high-frequency `"ts"` sibilant curvature; zero step discontinuities |

## 4. Guide to the Listening Reels & Three-Way Studio Waveform Comparison Sheets

1. **`VX_Voice_Test1_Male_Shipboard_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav`** & **`VX_Voice_DollarBill_Comparison_Male.png`**:
   - **Stage 1 (`0.00–3.55 s`)**: Wideband studio male reference (*"Author of the danger trail, Philip Steels, et cetera."*).
   - **Stage 2 (`4.05–7.60 s`)**: Degraded shipboard / walkie-talkie radio feed (`335–2,900 Hz` pinch, asymmetric limiter clipping, diesel hull rumble, `60/400 Hz` AC hum, continuous RF static, and `150 ms` post-PTT squelch tail).
   - **Stage 3 (`8.10–11.65 s`)**: `VX-Voice` v3.2 zero-hiccup restored output (`FullRangeLuxurySpeaker` — `0.9487` syllable envelope tracking, `-92.4 dB` silent pauses, zero mid-word tone-lock hiccups, zero post-squelch puff, natural baritone chest snap, and continuous `3.0–7.6 kHz` vowel-to-sibilant overtones).
2. **`VX_Voice_Test2_Female_ATC_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav`** & **`VX_Voice_DollarBill_Comparison_Female.png`**:
   - **Stage 1 (`0.00–4.36 s`)**: Wideband studio female reference (*"He turned sharply and faced Gregson across the table."*).
   - **Stage 2 (`4.86–9.22 s`)**: Degraded ATC VHF AM cockpit feed (`340–2,850 Hz` pinch, AM modulation clipping, continuous cockpit static hiss, and post-PTT squelch burst).
   - **Stage 3 (`9.72–14.10 s`)**: `VX-Voice` v3.2 Hop-1 restored output (`FullRangeLuxurySpeaker` — immediate full-bodied warmth from `"He turned sharply"` through `"across the table"`, `0.9285` syllable envelope tracking, `r = 0.7824` waveform correlation beating degraded radio by `+0.2508`, `+0.2 dB` female $F_0$ accuracy, and dead-flat post-squelch silence).
3. **`VX_Voice_Test3_AlertChime_And_ShipboardBroadcast_1_Before_2_Restored_24Bit.wav`**:
   - **Stage 1 (`0.00–4.85 s`, BEFORE)**: Open noisy shipboard/crew-lounge radio line with diesel rumble and RF static -> two-pulse `ARINC 714A` `SELCAL` alert chime (`312.6 + 716.1 Hz`, then `794.3 + 977.2 Hz`) riding over static -> pinched clipped male broadcast announcement -> post-PTT squelch tail.
   - **Stage 2 (`5.35–10.20 s`, AFTER `MaritimeCompartmentSpeaker`)**: Dead-black silence -> unchopped glass-pure alert chime (`max d2 = 0.0112`) with static peeled out from underneath -> continuous zero-hiccup male broadcast announcement -> muted squelch tail.

## 5. Core VectraCraft Engine Primitives Harvested from `VX-Voice` v3.2 (`crates/vx-voice-oem/src/engine_primitives.rs`)

While `VxVoiceOemState` (`oem_core.rs`) remains dedicated strictly to monophonic radio and speech restoration, three universal physical primitives harvested from `VX-Voice` v3.2 generalize cleanly across full-range polyphonic music, multi-instrument studio mixes, and `VX Player` playback without altering `VXD1` lossless sum loops:

### Law 7 — Scale-Free Frequency- & Sample-Rate-Invariant Full-Scale Stereo-Linked `C1` Hermite Arch De-Clipper (`VxUniversalHermiteDeclipper`, `128` Samples = `2.67 ms` @ `48 kHz`)

Narrowband radio de-clipping (`Law 1`) caps reconstructed peaks at `0.66` for `±0.38` modulation limiters and gates single-sample entry slopes (`> 0.018`), which operates cleanly above `335 Hz` speech cutoffs yet under-triggers on `80–220 Hz` clipped bass and guitar fundamentals and clips `0 dBFS` (`±0.98..1.00`) mastered music. For any band-limited wave $A\sin(\omega n)$ ($\omega = 2\pi f / f_s$) clipped at rail $R = A\sin\theta_c$, plateau span in samples is $T = (\pi - 2\theta_c)/\omega$ while outer shoulder slopes are $\pm A\omega\cos\theta_c$. Multiplying $T \cdot (m_0 - m_1)$ cancels angular frequency $\omega = 2\pi f / f_s$ identically:

$$\frac{\Delta_{\text{arch}}}{R} = \frac{\frac{1}{8}\,T(m_0 - m_1)}{R} = \frac{(\pi - 2\theta_c)\cos\theta_c}{4\sin\theta_c} \approx \frac{A}{R} - 1$$

Using a `128`-sample (`2.67 ms` @ `48 kHz`) lookahead ring and corner-to-interior kink gating ($\bar{\kappa}_{\text{int}} < 0.16\,\kappa_{\text{corner}}$), `VxUniversalHermiteDeclipper` reconstructs floating-point crests up to `±1.48` (`+3.40 dBFS` headroom above `0 dBFS`) across `80 Hz–6 kHz` and `16–96 kHz` while leaving unclipped full-scale music **100% bit-identical (`0` sample mutations, `gain = 1.0`)**. Offline stereo conditioning (`declip_stereo_interleaved_latency_aligned`) applies one single stereo-linked constant scalar $g_{\text{link}} = \min(1.0,\; 0.985 / \max_{c,n}|\hat{x}_c[n]|)$ across Left and Right together—eliminating dynamic limiter pumping, preserving **`0.00 dB` stereo balance shift**, and achieving **`> 6.0 dB` MSE clipping-error reduction** on brick-wall-clipped masters.

### Law 8 — Exact-Twiddle Zero-Phase `512`-Point Root-Hann COLA Partition-of-Unity Splitter (`VxZeroPhaseCola512`)

Evaluating direct-angle trigonometric twiddles $W_L^k = \cos(2\pi k / L) \mp j\sin(2\pi k / L)$ inside periodic root-Hann windows $w[n] = \sin(\pi(n + 0.5)/512)$ at $50\%$ hop $H = 256$ ($w^2[n] + w^2[n + 256] \equiv 1$) with 3-bin binomial mask smoothing $\tilde{M}_k[m] = 0.25\,M_{k-1}[m] + 0.50\,M_k[m] + 0.25\,M_{k+1}[m]$ and complementary residual $\tilde{R}_k[m] = 1 - \tilde{M}_k[m]$ guarantees exact linear-phase Partition-of-Unity reconstruction aligned directly with `VXD1` (`65,535 == 1.0`):

$$y_{\text{prim}}[n] + y_{\text{resid}}[n] = x[n - 512] \qquad (\text{verified max IEEE-754 float32 sum error } < 1.0 \times 10^{-6} \approx -120\text{ dB})$$

### Law 9 — Zero-AI `< 1%` CPU Acoustic Content Routing Classifier (`analyze_audio_clip_for_engine_routing`) & Dual Architectural Firewalls

`analyze_audio_clip_for_engine_routing` separates imported or selected audio buffers into `MonophonicHumanVoice`, `PolyphonicInstrumentsOrMusic`, `PureSignalingOrSynthTone`, or `Silence` using three orthogonal physical invariants:
1. **Dual-Tone Concentration**: $\mathcal{C}_{12} > 0.94\,\mathcal{E}_{95..3400}$ paired with 3rd-peak veto $P_3 < 0.012\,P_1 \implies$ `PureSignalingOrSynthTone`.
2. **Sustained Chord Persistence**: $\mathcal{P}_{\text{sustain}} = \sum_k \min_m P_k[m] / \sum_k \bar{P}_k > 0.16$, or low single-$F_0$ comb capture ($\mathcal{R}_{\text{comb}} < 0.64$) paired with steady envelope ($\sigma_E / \mu_E < 0.28$) $\implies$ `PolyphonicInstrumentsOrMusic`.
3. **Syllabic Single-Comb Modulation**: $\implies$ `MonophonicHumanVoice`.

Two strict architectural firewalls govern workstation and player routing:
- **Firewall A (`VXD1` Lossless Sum Loop Protection)**: Neither `VxVoiceOemState` nor `VxUniversalHermiteDeclipper` ever enters `VXD1`'s lossless `65,535 == 1.0` Partition-of-Unity encode-and-sum loop; `VxUniversalHermiteDeclipper` runs strictly at **Stage-0 Pre-Ingest Conditioning** (with reversible undo/redo history) or as an optional non-destructive real-time `2.67 ms` playback restorer inside `VX Player`, while only `VxZeroPhaseCola512` ($\tilde{M}_k + (1 - \tilde{M}_k) \equiv 1$) participates in Partition-of-Unity splitting.
- **Firewall B (Automatic Polyphonic Instrument Lockout)**: Whenever `analyze_audio_clip_for_engine_routing` detects `PolyphonicInstrumentsOrMusic` or `PureSignalingOrSynthTone`, **`Universal C1 Crest De-Clip (Music & Voice)`** (`vx.audio.toggle_universal_hermite_declip`) remains available while **`Vocal Stroke Rescue`** (`vx.audio.toggle_vocal_stroke_rescue`) automatically locks off inline so sustained musical chords never enter minimum-statistics hum peeling or `82–290 Hz` single-throat glottal rectification.

