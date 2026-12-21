# SpectraCraft Study 9: Real Acoustic Sample-Library Validation — Solving the "Electric Keyboard vs. Living Wood" Engine Gap (Laws 20–22)

**Document ID**: `07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md`\
**Status**: Executed on **59 Real Studio Microphone Recordings** (`44.1 kHz / 16-bit` Anechoic Recordings from the University of Iowa Electronic Music Studios MIS Archive: Raimundo 118 Wooden Guitar across `pp`/`mf`/`ff`, Bowed Wooden Cello, Bowed Wooden Violin, Double-Reed Oboe, and Vibrato Bb Trumpet)\
**Companion Code & Real-Audio Demos**: `spectracraft_study9_real_samples_lab.py`, `SpectraCraft_Study9_Real_Raimundo118_Guitar_4Stage.wav`, `SpectraCraft_Study9_Real_Cello_And_VibratoTrumpet_4Stage.wav`

## 1. Why Study 9 Moved From Simulated Physics to Real Studio Sample Libraries

Synthetic simulations in Studies 1–8 left a perceptual and physical gap: **pure mathematical sine banks with constant pitch and straight exponential decay feel like an electric keyboard rather than a living wooden, reed, or brass instrument**, and risked chorusing against real human pitch micro-drift or imposing a guitar-centric `2.65 kHz` presence curve onto non-guitar instruments.

To test those limits against real wood, rosin, reeds, and brass, Study 9 extracted **59 untouched `44.1 kHz` anechoic studio recordings** from the University of Iowa Musical Instrument Samples archive (recorded with fixed microphone gain across `pp`, `mf`, and `ff` using Neumann KM 84 and Earthworks QTC-40 measurement microphones).

## 2. Forensic Autopsy of Real Wood vs. "Electric Keyboard" Synthesis

Direct measurement of the untouched studio recordings uncovered three physical behaviors absent from standard deterministic oscillator banks:

### 2.1 Nonlinear Pluck Tension Pitch-Sag (`+8.7` to `+24.59 Cents` on Real Wooden Guitar)

Because transverse string displacement stretches the physical wire ($\Delta T(t) \propto \int_0^L (\partial_x y)^2 dx$), a real wooden Raimundo 118 guitar does **not** start at its steady sustain pitch:

| Raimundo 118 Wooden Guitar Dynamic Tier (Fixed Mic Gain) | Real Notes | Mean Peak Amplitude | Onset Tension Pitch-Sag (Attack vs. Sustain) | Non-Exponential Wood/Polarization Beating (dB SD) | Upper Presence (`1.6–5.5 kHz`) to Chest (`75–350 Hz`) Ratio |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `pp` (Soft pluck) | 4 | 0.103 | **+12.60 cents** | 0.98 dB | \-37.01 dB |
| `mf` (Medium pluck) | 5 | 0.176 | **+8.70 cents** | **2.97 dB** | \-41.48 dB |
| `ff` (Hard pluck) | 7 | 0.360 | **+24.59 cents** | 1.06 dB | **-29.49 dB (`+12.0 dB` bloom)** |

*(An electric keyboard or static modal oscillator starts at `0.00 cents` sag and `0.00 dB` envelope undulation.)*

### 2.2 Dual-Polarization Wooden Breathing vs. Air-Column Stability & Distinct Presence Formants

Across the five real instrument families, neither envelope decay nor upper-presence formants follow a single universal template:

| Real Studio Instrument | Real Notes | Measured Low Body Peak | Measured Upper Presence Formant | Sustain Pitch Drift / Vibrato (cents SD) | Non-Exponential Envelope Breathing (dB SD) |
| :--- | ---: | ---: | ---: | ---: | ---: |
| **Raimundo 118 Wooden Guitar** | 13 | 118 Hz | **958 Hz** (+ nail air on `ff`) | 4.57 cents | **1.24 dB** |
| **Wooden Cello (`arco`)** | 10 | 840 Hz | **1,798 Hz** | 2.22 cents | **1.57 dB** |
| **Wooden Violin (`arco`)** | 5 | 452 Hz | **2,164 Hz** | 1.82 cents | **1.18 dB** |
| **Wooden Oboe (double reed)** | 10 | 770 Hz | **1,384 Hz** | 1.68 cents | **0.32 dB** |
| **Brass Bb Trumpet (`vibrato`)** | 10 | 818 Hz | **1,303 Hz** | 4.53 cents | **0.35 dB** |

**Physical Insight**: Plucked and bowed wooden strings exhibit **`3.5x–8x` stronger non-exponential harmonic breathing (`1.18–2.97 dB`)** than double-reed and brass air columns (`0.32–0.35 dB`) because orthogonal vertical and horizontal string polarizations continuously exchange energy across the compliant wooden bridge.

## 3. Real-Recording Re-Bodying Benchmark: "Electric Keyboard" Layer vs. "Living Wood" Adaptive Engine (`48` Real Studio Notes)

Every real studio note was degraded into a hollowed stem (`-14 dB` chest attenuation below `2.45 f_0`, mid-harmonic notch at `4.2 f_0`, and `2.4–6.0 kHz` off-harmonic AI fizz) and compared directly against the **actual original untouched University of Iowa studio recording**:

* **Study 8 "Electric Keyboard" Layer**: Static note-median $f_0$, straight exponential decay, ungated upper harmonics, and fixed `2.65 kHz` string curve.
* **Study 9 "Living Wood" Adaptive Layer**:
  1. Continuous sample-level instantaneous carrier tracking $f_0(t)$ capturing pluck tension pitch-sag, bow drift, and human vibrato.
  2. Heterodyned amplitude-weighted phase locking on every partial + **Phase-Locking Value ($\text{PLV}^3$) Confidence Gating** on upper partials ($m \ge 7$) to prevent chorusing when pitch wobbles.
  3. **Organic Envelope Breathing Transfer**: Modulates reconstructed harmonics with the surviving mid-harmonic wood/bow/breath micro-envelope ratio rather than a synthetic straight exponential.
  4. **Track-Learned Multi-Band Formant Envelope + Zero-Label Physical Excitation-Family Chest Prior** (distinguishing impulsive plucked wooden cavities from sustained bowed plates and steady reed/brass air columns purely from surviving mid-harmonic decay & breathing statistics).

| Real Studio Instrument (`48` Notes Total) | Living Wood Wins vs. Keyboard Layer | Chorusing Roughness Excess (dB; Lower = Cleaner): Keyboard vs. **Living Wood** | Phase-Coherent Match to Actual Studio Recording (dB; Higher = Better): Lipstick / Keyboard / **Living Wood** |
| :--- | ---: | ---: | ---: |
| **Raimundo 118 Wooden Guitar** (`13`) | **13 / 13 (`100%`)** | \-7.84 dB vs. **-10.59 dB** | 2.94 dB / 3.04 dB / **7.01 dB** |
| **Wooden Cello (`arco`)** (`10`) | **9 / 10 (`90%`)** | **+5.53 dB (Severe Chorus)** vs. **-2.43 dB** | 1.92 dB / 2.64 dB / **6.83 dB** |
| **Wooden Violin (`arco`)** (`5`) | **4 / 5 (`80%`)** | **-1.68 dB (+10.7 dB Chorus)** vs. **-9.94 dB** | \-4.92 dB / 2.35 dB / **2.81 dB** |
| **Wooden Oboe (double reed)** (`10`) | **8 / 10 (`80%`)** | \-6.26 dB vs. **-5.22 dB** | \-4.79 dB / 0.17 dB / **1.32 dB** |
| **Brass Bb Trumpet (`vibrato`)** (`10`) | **10 / 10 (`100%`)** | \-3.55 dB vs. **-5.61 dB** | \-4.41 dB / 1.19 dB / **3.70 dB** |

### Two Honest Real-Audio Bottlenecks Exposed (Where Work Still Remains)

1. **Instrument-Adaptive Upper Harmonic Cutoff for Off-Harmonic De-Fizzing**: On soft nylon guitar bass notes (`82–120 Hz`), the real anechoic instrument is naturally silent (`-85 dB`) above `2.4 kHz`, so using a fixed `6.5 kHz` low-pass ceiling left `2.4–6.0 kHz` off-harmonic AI fizz inside upper Bark bands (`21.7 dB` high-Bark error). Production de-fizzing must track each note's **actual highest phase-locked harmonic $m_{\max,\text{PLV}} f_0(t)$** rather than a fixed `6.5 kHz` cutoff.
2. **High-Register Reed & Violin Spectral Sensitivity**: On higher-pitched Oboe and Violin notes (`260–500 Hz` fundamentals), even phase-locked enrichment nudged raw Bark magnitude error slightly (`7.24 -> 8.54 dB` on oboe; `5.51 -> 6.19 dB` on violin) when all notes were globally low-cut, proving that **when all notes lack low-anchor calibration, upper-register reed/violin vector gain should default to conservative blend (`<= 35%`) on the non-destructive slider**.

## 4. Constitutional Laws 20–22 ("De-Keyboarding Laws") for Google AI Studio

Append Laws 20–22 to `01_SPECTRACRAFT_BIBLE.md`:

* **Law 20 (Continuous Tension-Sag & Micro-Pitch Carrier Locking)**: Never drive Vector Re-Bodying layers from a static note-mean pitch $\bar{f}_0$, which fails on real plucked string tension pitch-sag (`+8.7` to `+24.6 cents`) and causes `+7.9 to +10.7 dB` metallic chorusing on bowed strings and vibrato brass. Always integrate instantaneous multi-harmonic carrier frequency $f_0(t)$ sample-by-sample and gate upper partials ($m \ge 7$) by $\text{PLV}(t)^3$.
* **Law 21 (Organic Polarization & Bow/Breath Envelope Transfer)**: Never synthesize missing harmonic layers with dead-straight exponential envelopes (`0 dB` breathing), which sound like an electric keyboard against real wood (`1.18–2.97 dB` natural dual-polarization bridge beating). Transfer the surviving mid-harmonic anchor micro-breathing ratio $A_{\text{anchor}}(t)/\hat{A}_{\text{exp}}(t)$ onto reconstructed vector layers.
* **Law 22 (Track-Learned Multi-Formant Admittance & Dynamic Upper-Harmonic De-Fizz Cutoff)**: Never hardcode a guitar `2.65 kHz` presence peak onto cello (`1.80 kHz`), violin (`2.16 kHz`), oboe (`1.38 kHz`), or trumpet (`1.30 kHz`). Learn the upper formant profile from surviving healthy track harmonics, infer physical excitation family (plucked cavity vs. bowed plate vs. reed/brass column) when low chest anchors are globally absent, and set off-harmonic de-fizz filtering dynamically at $1.15 \times m_{\max,\text{PLV}} f_0(t)$.