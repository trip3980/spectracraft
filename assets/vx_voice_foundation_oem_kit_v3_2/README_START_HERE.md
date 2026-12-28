# VectraCraft `VX-Voice` Foundation & OEM Reference Starter Kit (v3.2)

**Author & Rights Holder:** Robert Malcolm Sawin III / VectraCraft  
**Source-Available Research License:** `legal/LICENSE-VCSAL-1.0.md` (`LicenseRef-VectraCraft-Source-Available-1.0`)  
**Commercial Production License:** `legal/LICENSE-COMMERCIAL.md`  
**Mandatory Peripheral Scope Notice:** `legal/NON_SAFETY_OF_LIFE_PERIPHERAL_NOTICE.txt`

## Purpose of This Kit

`VX-Voice` v3.2 is a hardware-agnostic, zero-heap (`#![no_std]`, `#![forbid(unsafe_code)]`, `17,440 bytes` static SRAM per channel, `12.67 ms` total pipeline delay at `48 kHz`) physical vocal-stroke restoration engine for spoken human voice channels and dual-tone signaling chimes.

Unlike equalizer boosts that amplify background static and add hollow comb-filter ring—and unlike heavy neural networks that demand megabytes of memory and high battery draw—`VX-Voice` reconstructs damaged narrowband radio, walkie-talkie, intercom, archival, and field-microphone speech by tracing surviving vocal-tract physics while leaving unspoiled studio speech `99.95%` untouched.

This package serves two communities under a dual-track license:

1. **Open Scientific Inquiry, Academic Study & Personal Bench Tinkering (Free under `VCSAL-1.0`)**: Researchers, students, audio scientists, amateur-radio experimenters, and independent hobbyists may read the white paper, inspect every equation and line of `#![no_std]` Rust, audit the three-way studio waveform sheets, listen to the `24-bit` A/B/C reels, and run non-commercial bench experiments at zero cost.
2. **Commercial Hardware & Software Production (Paid License under `LICENSE-COMMERCIAL.md`)**: Manufacturers, radio and speaker vendors, enterprise fleet operators, and commercial software publishers who embed, distribute, or monetize `VX-Voice` in commercial hardware, firmware, accessories, or paid applications must obtain a commercial production license from VectraCraft.

## Package Contents

| Path | Description |
| :--- | :--- |
| `src/vx_voice_oem.rs` | Self-contained `#![no_std]`, `#![forbid(unsafe_code)]` Rust DSP engine + `9` conformance unit tests (`0` external crates) |
| `include/vx_voice_oem.h` | ANSI C99 static-memory factory header (`VX_VOICE_OEM_DECLARE_STATIC_STATE`, `17,440 bytes` LP64 state) |
| `docs/VX_Voice_Whitepaper_And_Mathematical_Specification_v3_2.md` | Plain-English discovery narrative, six physical vocal-stroke equations, and `48 kHz` / `24-bit` 10-band telemetry |
| `docs/PRIOR_ART_AND_INNOVATION_LEDGER.md` | Transparent scientific lineage separating zero copied code, borrowed textbook foundations, and five original VectraCraft synthesis inventions |
| `charts/VX_Voice_DollarBill_Comparison_Female.png` | Three-way Clean Studio vs. Degraded ATC Radio vs. `VX-Voice` v3.2 waveform, `20 ms` syllable envelope, and glottal-cycle audit (Female) |
| `charts/VX_Voice_DollarBill_Comparison_Male.png` | Three-way Clean Studio vs. Degraded Shipboard Radio vs. `VX-Voice` v3.2 waveform, `20 ms` syllable envelope, and glottal-cycle audit (Male) |
| `audio/VX_Voice_Test1_Male_Shipboard_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav` | `24-bit` `48 kHz` three-stage listening reel (1. Studio Male -> 2. Pinched/Clipped Shipboard Radio -> 3. `VX-Voice` v3.2 Restored) |
| `audio/VX_Voice_Test2_Female_ATC_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav` | `24-bit` `48 kHz` three-stage listening reel (1. Studio Female -> 2. Pinched/Clipped ATC Cockpit Radio -> 3. `VX-Voice` v3.2 Restored) |
| `audio/VX_Voice_Test3_AlertChime_And_ShipboardBroadcast_1_Before_2_Restored_24Bit.wav` | `24-bit` `48 kHz` two-stage listening reel (`ARINC 714A` SELCAL dual-tone chime + shipboard broadcast Before vs. Restored) |
| `legal/LICENSE-VCSAL-1.0.md` | VectraCraft Source-Available License 1.0 (free academic, scientific, and personal non-commercial bench rights) |
| `legal/LICENSE-COMMERCIAL.md` | Commercial OEM & software production licensing terms |
| `legal/NON_SAFETY_OF_LIFE_PERIPHERAL_NOTICE.txt` | Mandatory non-mission-critical peripheral scope and receive-path integration boundary |

## Voice-Only Physics Boundary

`VX-Voice` models monophonic human vocal-fold closure (`82-290 Hz` asymmetric pressure pulses) and turbulent mouth-jet overtones (`3.0-7.6 kHz`), plus dual-tone signaling chimes (`SELCAL` / `DTMF`). Do not route polyphonic musical instruments, sustained chords (`> 512 ms`), percussion, or full master music mixes through `VX-Voice`: route standalone speech recordings at Stage-0 pre-ingest, and route musical vocals strictly as isolated vocal stems after stem separation.
