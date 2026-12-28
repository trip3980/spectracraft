// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! All-204 Rosetta Stone Catalog Audio Signature Bank (`RSB2`) & 4-Band Rosetta-Guided Healer Bridge.
//!
//! Connects every physical instrument, maker specimen, pickup wiring, and vocal archetype in
//! `crate::book_priors::CATALOG_204` (`204` entries) directly to `vc_reperform::rosetta_swatches::SonicSignatureV1`
//! (`68` bytes) plus `20` bytes of 4-band zero-phase speaker energy shares and broadband transient
//! crest priors (`88` bytes per entry; `17,960` bytes total `RSB2` bank protected by IEEE `CRC-32`).

use std::cmp::Ordering;
use std::f64::consts::{PI, TAU};

use vc_reperform::ingest_router::{heal_4band_with_rosetta_prior, Heal4BandSummary};
use vc_reperform::rosetta_swatches::{compare_sonic_signature, SonicSignatureV1};

use crate::book_priors::{
    InstrumentBookPrior, InstrumentFamily, PhysicalDispersionLaw, CATALOG_204,
};

/// Binary magic header for the `204`-entry `88-byte` Rosetta Stone Audio Signature Bank (`RSB2`).
pub const RSB2_BANK_MAGIC: [u8; 4] = *b"RSB2";
/// Total canonical instrument and vocal entries materialized from `CATALOG_204`.
pub const ROSETTA_204_COUNT: usize = 204;
/// Wire size per entry (`68-byte` `SonicSignatureV1` + `20-byte` 4-band and transient float32 tail).
pub const ROSETTA_204_ENTRY_WIRE_BYTES: usize = 88;
/// Total `RSB2` wire payload length (`8-byte` header + `204 * 88` bytes = `17,960` bytes).
pub const RSB2_TOTAL_WIRE_BYTES: usize = 8 + ROSETTA_204_COUNT * ROSETTA_204_ENTRY_WIRE_BYTES;
/// Expected deterministic IEEE `CRC-32` of the 204-entry `RSB2` bank built from `CATALOG_204`.
pub const EXPECTED_ROSETTA_204_RSB2_CRC32: u32 = 0x963B_DB25;

const BANK_WIN_N: usize = 1024;
const BANK_BINS_N: usize = BANK_WIN_N / 2 + 1;

/// Materialized `88-byte` Rosetta Stone audio signature pairing `SonicSignatureV1` (`68 B`)
/// with `4`-band zero-phase transducer energy shares and transient share (`20 B`).
#[derive(Clone, Debug, PartialEq)]
pub struct Rosetta204AudioSignature {
    pub id: &'static str,
    pub display_name: &'static str,
    pub family: InstrumentFamily,
    pub signature_v1: SonicSignatureV1,
    pub band_energy_share: [f64; 4],
    pub transient_share_pct: f64,
    pub wire_88_bytes: [u8; ROSETTA_204_ENTRY_WIRE_BYTES],
}

/// Complete materialized `204`-entry Rosetta Stone signature bank with deterministic IEEE `CRC-32`.
#[derive(Clone, Debug)]
pub struct Rosetta204SignatureBank {
    pub entries: Vec<Rosetta204AudioSignature>,
    pub rsb2_wire_bytes: Vec<u8>,
    pub crc32: u32,
}

/// Ranked catalog match produced when comparing an incoming recording against all `204` entries.
#[derive(Clone, Debug, PartialEq)]
pub struct Rosetta204CatalogMatch {
    pub id: &'static str,
    pub display_name: &'static str,
    pub family: InstrumentFamily,
    pub similarity_pct: f64,
    pub band_energy_share: [f64; 4],
}

/// Diagnostic receipt returned by `heal_stereo_with_rosetta_204_catalog`.
#[derive(Clone, Debug)]
pub struct Rosetta204HealReport {
    pub matched_rosetta_id: &'static str,
    pub matched_sub_bass_share: f64,
    pub heal_summary: Heal4BandSummary,
    pub healed_left: Vec<f64>,
    pub healed_right: Vec<f64>,
}

#[inline]
fn bank_hann_step(f: f64, f0: f64, f1: f64) -> f64 {
    if f <= f0 {
        0.0
    } else if f >= f1 {
        1.0
    } else {
        0.5 * (1.0 - (PI * (f - f0) / (f1 - f0)).cos())
    }
}

#[inline]
fn bank_amp_to_db(a: f64) -> f64 {
    if !a.is_finite() || a <= 1.0e-15 {
        -300.0
    } else {
        20.0 * a.log10()
    }
}

/// Pure-`std` IEEE `802.3` `CRC-32` digest verifying deterministic `RSB2` bank materialization.
pub fn crc32_rsb2(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn bank_fft_radix2_inplace(re: &mut [f64], im: &mut [f64]) {
    let n = re.len().min(im.len());
    if n <= 1 || !n.is_power_of_two() {
        return;
    }
    let mut j = 0_usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2_usize;
    while len <= n {
        let ang = -TAU / (len as f64);
        let (wlen_im, wlen_re) = ang.sin_cos();
        let half = len >> 1;
        let mut i = 0_usize;
        while i < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let nw_re = w_re * wlen_re - w_im * wlen_im;
                let nw_im = w_re * wlen_im + w_im * wlen_re;
                w_re = nw_re;
                w_im = nw_im;
            }
            i += len;
        }
        len <<= 1;
    }
}

fn measure_4band_energy_shares(windowed_slice: &[f64], sample_rate: u32) -> [f64; 4] {
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let mut re = [0.0_f64; BANK_WIN_N];
    let mut im = [0.0_f64; BANK_WIN_N];
    for (i, slot) in re.iter_mut().enumerate() {
        let s = windowed_slice.get(i).copied().unwrap_or(0.0);
        let clean_s = if s.is_finite() {
            s.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
        let w = (PI * ((i as f64) + 0.5) / (BANK_WIN_N as f64)).sin();
        *slot = clean_s * w;
    }
    bank_fft_radix2_inplace(&mut re, &mut im);
    let df = fs / (BANK_WIN_N as f64);
    let mut b_e = [0.0_f64; 4];
    for k in 0..BANK_BINS_N {
        let fk = (k as f64) * df;
        let c1 = bank_hann_step(fk, 60.0, 125.0);
        let c2 = bank_hann_step(fk, 240.0, 410.0);
        let c3 = bank_hann_step(fk, 2_550.0, 3_950.0);
        let m = [1.0 - c1, c1 * (1.0 - c2), c2 * (1.0 - c3), c3];
        let p = re[k] * re[k] + im[k] * im[k];
        for (dst, &mk) in b_e.iter_mut().zip(m.iter()) {
            *dst += p * mk * mk;
        }
    }
    let tot = (b_e[0] + b_e[1] + b_e[2] + b_e[3]).max(1.0e-18);
    [b_e[0] / tot, b_e[1] / tot, b_e[2] / tot, b_e[3] / tot]
}

/// Synthesizes the deterministic `4,096`-frame physical calibration specimen for one `InstrumentBookPrior`
/// and extracts the `88-byte` `Rosetta204AudioSignature` (`SonicSignatureV1` + 4-band shares).
pub fn derive_rosetta_signature_for_prior(prior: &InstrumentBookPrior) -> Rosetta204AudioSignature {
    let sr = 44_100_u32;
    let fs = f64::from(sr);
    let dur_frames = 4_096_usize;

    let raw_f0_lo = if prior.f0_range_hz.0.is_finite() {
        prior.f0_range_hz.0
    } else {
        110.0
    };
    let raw_f0_hi = if prior.f0_range_hz.1.is_finite() {
        prior.f0_range_hz.1
    } else {
        raw_f0_lo * 4.0
    };
    let f_min = raw_f0_lo.clamp(16.0, 4_000.0);
    let f_max = raw_f0_hi.clamp(f_min, 8_000.0);
    let ref_f0 = (f_min * f_max).sqrt().clamp(32.7, 1_318.5);
    let dom_formant = prior
        .modal_or_formant_hz
        .first()
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(ref_f0 * 2.0)
        .clamp(40.0, 12_000.0);

    let is_perc = prior.family == InstrumentFamily::TunedAndAcousticPercussion;
    let (is_odd, stiff_b) = match prior.dispersion {
        PhysicalDispersionLaw::CylindricalClosedOdd => (true, 0.0),
        PhysicalDispersionLaw::StiffStringFletcher(b) => (
            false,
            if b.is_finite() {
                b.clamp(0.0, 0.02)
            } else {
                0.0
            },
        ),
        PhysicalDispersionLaw::ScaleMappedPiano(_) => (false, 0.000_35),
        _ => (false, 0.000_1),
    };

    let att_tau = if is_perc { 0.001_8 } else { 0.008_5 };
    let raw_slow_decay = if prior.decay_fast_slow_db_per_s.1.is_finite() {
        prior.decay_fast_slow_db_per_s.1
    } else {
        6.0
    };
    let dec_slope_db_s = -raw_slow_decay.abs().clamp(0.8, 60.0);
    let dec_rate = (-dec_slope_db_s / 8.685_889_638).clamp(0.5, 18.0);
    let tilt_db = match prior.family {
        InstrumentFamily::BrassInstruments => -4.5,
        InstrumentFamily::HumanVocalArchetypes => -7.2,
        InstrumentFamily::BowedStrings => -5.4,
        _ => -6.0,
    };

    let mut pcm = vec![0.0_f64; dur_frames];
    let mut pk = 1.0e-12_f64;
    let mut sq = 0.0_f64;
    let mut harmonic_amp_ratios = [0.0_f64; 12];

    for (h_idx, slot) in harmonic_amp_ratios.iter_mut().enumerate() {
        let h = h_idx + 1;
        if is_odd && (h % 2 == 0) {
            *slot = 0.02;
            continue;
        }
        let oct = (h as f64).log2();
        let mut amp = 10.0_f64.powf((tilt_db * oct) / 20.0);
        let fh = (h as f64) * ref_f0 * (1.0 + stiff_b * ((h * h) as f64)).sqrt();
        for &fm in prior.modal_or_formant_hz.iter().take(4) {
            if !fm.is_finite() || fm <= 0.0 {
                continue;
            }
            let bw = (0.24 * fm).max(40.0);
            let u = (fh - fm) / bw;
            amp *= 1.0 + 1.25 / (1.0 + u * u);
        }
        *slot = amp;
    }
    let h1_norm = harmonic_amp_ratios[0].max(1.0e-9);
    for slot in &mut harmonic_amp_ratios {
        *slot = (*slot / h1_norm).clamp(0.000_5, 8.0);
    }

    for (i, pcm_slot) in pcm.iter_mut().enumerate() {
        let t = (i as f64) / fs;
        let env = (1.0 - (-t / att_tau).exp()) * (-dec_rate * t).exp();
        let mut s = 0.0_f64;
        for (h_idx, &amp) in harmonic_amp_ratios.iter().enumerate() {
            let h = h_idx + 1;
            if is_odd && (h % 2 == 0) {
                continue;
            }
            let ratio = prior
                .overtone_ratios
                .get(h_idx)
                .copied()
                .filter(|r| r.is_finite() && *r > 0.0)
                .unwrap_or(h as f64);
            let fh = ratio * ref_f0 * (1.0 + stiff_b * ((h * h) as f64)).sqrt();
            if fh >= 0.46 * fs {
                break;
            }
            s += amp * (TAU * fh * t + 0.17 * (h as f64)).sin();
        }
        let val = env * s;
        *pcm_slot = val;
        pk = pk.max(val.abs());
        sq += val * val;
    }

    let rms = (sq / (dur_frames as f64)).sqrt().max(1.0e-12);
    let crest_db = (bank_amp_to_db(pk) - bank_amp_to_db(rms)).clamp(1.5, 36.0);
    let shares = measure_4band_energy_shares(&pcm[256..256 + BANK_WIN_N], sr);
    let transient_share_pct = if is_perc { 14.5 } else { 3.2 };

    let mut body_formant_shape = [0.0_f64; 8];
    for (idx, slot) in body_formant_shape.iter_mut().enumerate() {
        if let Some(&fm) = prior.modal_or_formant_hz.get(idx) {
            *slot = if fm.is_finite() { fm } else { 0.0 };
        }
    }

    let low_warmth_share_db = 10.0 * (shares[0] + shares[1]).max(1.0e-6).log10();
    let hf_air_frost_db = 10.0 * shares[3].max(1.0e-6).log10();
    let donor_tonal_bark_share = [
        (shares[0] * 0.6).clamp(1.0e-4, 0.45),
        (shares[0] * 0.4 + shares[1] * 0.3).clamp(1.0e-4, 0.45),
        (shares[1] * 0.7).clamp(1.0e-4, 0.45),
        (shares[2] * 0.30).clamp(1.0e-4, 0.45),
        (shares[2] * 0.25).clamp(1.0e-4, 0.45),
        (shares[2] * 0.25).clamp(1.0e-4, 0.45),
        (shares[2] * 0.20).clamp(1.0e-4, 0.45),
        (shares[3] * 0.50).clamp(1.0e-4, 0.45),
        (shares[3] * 0.35).clamp(1.0e-4, 0.45),
        (shares[3] * 0.15).clamp(1.0e-4, 0.45),
    ];

    let signature_v1 = SonicSignatureV1 {
        observed_f0_hz: ref_f0,
        harmonic_tilt_db_per_oct: tilt_db,
        even_odd_balance_db: if is_odd { -14.0 } else { 0.0 },
        stiffness_dispersion_b: stiff_b,
        harmonic_amp_ratios,
        body_formant_shape,
        donor_tonal_bark_share,
        natural_bark_air_ratios: [0.002; 10],
        low_warmth_share_db,
        dominant_formant_hz: dom_formant,
        hf_air_frost_db,
        crest_factor_db: crest_db,
        attack_rise_ms: (att_tau * 2_200.0).max(1.5),
        decay_slope_db_per_s: dec_slope_db_s,
        phase_coherence: 0.92,
    };

    let mut wire_88_bytes = [0_u8; ROSETTA_204_ENTRY_WIRE_BYTES];
    wire_88_bytes[0..68].copy_from_slice(&signature_v1.to_68_bytes());
    let tail_f32: [f32; 5] = [
        shares[0] as f32,
        shares[1] as f32,
        shares[2] as f32,
        shares[3] as f32,
        transient_share_pct as f32,
    ];
    for (idx, &val) in tail_f32.iter().enumerate() {
        let clean = if val.is_finite() { val } else { 0.0 };
        let off = 68 + idx * 4;
        wire_88_bytes[off..off + 4].copy_from_slice(&clean.to_le_bytes());
    }

    Rosetta204AudioSignature {
        id: prior.id,
        display_name: prior.display_name,
        family: prior.family,
        signature_v1,
        band_energy_share: shares,
        transient_share_pct,
        wire_88_bytes,
    }
}

/// Materializes all `204` `CATALOG_204` physical instrument and vocal audio signatures into the
/// deterministic `17,960-byte` `RSB2` bank with IEEE `CRC-32` verification.
pub fn materialize_rosetta_204_signature_bank() -> Rosetta204SignatureBank {
    let mut entries = Vec::with_capacity(ROSETTA_204_COUNT);
    let mut rsb2_wire_bytes = Vec::with_capacity(RSB2_TOTAL_WIRE_BYTES);
    rsb2_wire_bytes.extend_from_slice(&RSB2_BANK_MAGIC);
    rsb2_wire_bytes.extend_from_slice(&(ROSETTA_204_COUNT as u32).to_le_bytes());

    for prior in &CATALOG_204 {
        let sig = derive_rosetta_signature_for_prior(prior);
        rsb2_wire_bytes.extend_from_slice(&sig.wire_88_bytes);
        entries.push(sig);
    }
    let crc32 = crc32_rsb2(&rsb2_wire_bytes);
    Rosetta204SignatureBank {
        entries,
        rsb2_wire_bytes,
        crc32,
    }
}

/// Resolves the canonical `0..204` `CATALOG_204` index for Dual-Codec `VCS1MSB1` embedding.
pub fn lookup_rosetta_204_index(instrument_id: &str) -> Option<u16> {
    CATALOG_204
        .iter()
        .position(|p| p.id == instrument_id)
        .and_then(|idx| u16::try_from(idx).ok())
}

/// Looks up one Rosetta Stone `88-byte` signature by canonical `CATALOG_204` `id`.
pub fn lookup_rosetta_204_signature(instrument_id: &str) -> Option<Rosetta204AudioSignature> {
    CATALOG_204
        .iter()
        .find(|p| p.id == instrument_id)
        .map(derive_rosetta_signature_for_prior)
}

/// Matches an arbitrary mono audio slice against all `204` materialized Rosetta Stone signatures,
/// returning the Top-3 ranked physical matches by 4-band + `SonicSignatureV1` similarity.
pub fn match_top3_rosetta_204_signatures(
    mono_pcm: &[f64],
    sample_rate: u32,
    bank: &Rosetta204SignatureBank,
) -> Vec<Rosetta204CatalogMatch> {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let slice = if mono_pcm.len() >= BANK_WIN_N {
        &mono_pcm[..BANK_WIN_N]
    } else {
        mono_pcm
    };
    let obs_shares = measure_4band_energy_shares(slice, safe_sr);
    let mut pk = 1.0e-12_f64;
    let mut sq = 0.0_f64;
    for &v in mono_pcm {
        let c = if v.is_finite() {
            v.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
        pk = pk.max(c.abs());
        sq += c * c;
    }
    let rms = (sq / (mono_pcm.len().max(1) as f64)).sqrt().max(1.0e-12);
    let obs_crest = (bank_amp_to_db(pk) - bank_amp_to_db(rms)).clamp(1.5, 36.0);

    let mut probe_sig = bank
        .entries
        .first()
        .map(|e| e.signature_v1)
        .unwrap_or(SonicSignatureV1::from_68_bytes(&[0_u8; 68]));
    probe_sig.low_warmth_share_db = 10.0 * (obs_shares[0] + obs_shares[1]).max(1.0e-6).log10();
    probe_sig.hf_air_frost_db = 10.0 * obs_shares[3].max(1.0e-6).log10();
    probe_sig.crest_factor_db = obs_crest;

    let mut scored: Vec<Rosetta204CatalogMatch> = bank
        .entries
        .iter()
        .map(|entry| {
            let (_, sig_sim_pct) = compare_sonic_signature(&probe_sig, &entry.signature_v1);
            let l1_band: f64 = obs_shares
                .iter()
                .zip(entry.band_energy_share.iter())
                .map(|(a, b)| (a - b).abs())
                .sum();
            let band_sim_pct = (100.0 * (1.0 - 0.5 * l1_band)).clamp(0.0, 100.0);
            let similarity_pct = (0.45 * sig_sim_pct + 0.55 * band_sim_pct).clamp(0.0, 100.0);
            Rosetta204CatalogMatch {
                id: entry.id,
                display_name: entry.display_name,
                family: entry.family,
                similarity_pct,
                band_energy_share: entry.band_energy_share,
            }
        })
        .collect();

    scored.sort_by(|a, b| {
        b.similarity_pct
            .partial_cmp(&a.similarity_pct)
            .unwrap_or(Ordering::Equal)
    });
    scored.truncate(3);
    scored
}

/// Repairs stereo audio using the 4-band + Rosetta-signature healer (`C1` Cubic Hermite dropout
/// bridge, sign-consistent 2-step smoothed `C1` Cubic Hermite declipper, and Band-0 `18-90 Hz`
/// plosive containment anchored to either the named `instrument_id` or the best-matched Rosetta
/// Stone prior from `bank`).
pub fn heal_stereo_with_rosetta_204_catalog(
    sample_rate: u32,
    left: &[f64],
    right: &[f64],
    instrument_id: Option<&str>,
    clip_rail: f64,
    bank: &Rosetta204SignatureBank,
) -> Rosetta204HealReport {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let safe_rail = if clip_rail.is_finite() && clip_rail > 0.0 {
        clip_rail.clamp(1.0e-4, 10.0)
    } else {
        0.95
    };
    let matched_entry = instrument_id
        .and_then(|target_id| bank.entries.iter().find(|e| e.id == target_id))
        .or_else(|| {
            let top = match_top3_rosetta_204_signatures(left, safe_sr, bank);
            top.first()
                .and_then(|m| bank.entries.iter().find(|e| e.id == m.id))
        });

    let (matched_rosetta_id, matched_sub_bass_share) = match matched_entry {
        Some(e) => (e.id, e.band_energy_share[0]),
        None => ("steinway_model_b_211_uiowa", 0.05),
    };

    let (healed_left, healed_right, heal_summary) =
        heal_4band_with_rosetta_prior(safe_sr, left, right, safe_rail, matched_sub_bass_share);
    Rosetta204HealReport {
        matched_rosetta_id,
        matched_sub_bass_share,
        heal_summary,
        healed_left,
        healed_right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_1_SQRT_2;

    #[test]
    fn verify_hydrogen_install_rosetta_204_bank_and_4band_healer() {
        let bank_a = materialize_rosetta_204_signature_bank();
        let bank_b = materialize_rosetta_204_signature_bank();
        assert_eq!(bank_a.crc32, EXPECTED_ROSETTA_204_RSB2_CRC32);

        // 1. All 204 Rosetta Stone priors materialize deterministically into 17,960 bytes
        assert_eq!(bank_a.entries.len(), ROSETTA_204_COUNT);
        assert_eq!(bank_a.rsb2_wire_bytes.len(), RSB2_TOTAL_WIRE_BYTES);
        assert_eq!(&bank_a.rsb2_wire_bytes[0..4], b"RSB2");
        assert_eq!(
            bank_a.crc32, bank_b.crc32,
            "RSB2 CRC-32 must be bit-identical across runs"
        );

        for entry in &bank_a.entries {
            let sum_shares: f64 = entry.band_energy_share.iter().sum();
            assert!(
                (sum_shares - 1.0).abs() < 1.0e-6,
                "4-band shares for {} must sum to 1.0, got {sum_shares}",
                entry.id
            );
            let mut raw68 = [0_u8; 68];
            raw68.copy_from_slice(&entry.wire_88_bytes[0..68]);
            let roundtrip = SonicSignatureV1::from_68_bytes(&raw68);
            assert!((roundtrip.observed_f0_hz - entry.signature_v1.observed_f0_hz).abs() < 0.05);
        }

        // Verify iconic Rosetta Stone lookups
        let steinway = lookup_rosetta_204_signature("steinway_model_b_211_uiowa")
            .expect("steinway_model_b_211_uiowa in CATALOG_204");
        let strad = lookup_rosetta_204_signature("stradivari_1715_titian_violin")
            .expect("stradivari_1715_titian_violin in CATALOG_204");
        assert!(strad.signature_v1.observed_f0_hz > steinway.signature_v1.observed_f0_hz);

        // 2. Prove 4-Band + Rosetta Signature Healer beats single-band wideband HPF + linear bridge by >= +6.0 dB
        let sr = 44_100_u32;
        let fs = f64::from(sr);
        let n = 44_100_usize;
        let mut clean_l = vec![0.0_f64; n];
        let mut clean_r = vec![0.0_f64; n];
        for (i, (sl, sr_slot)) in clean_l.iter_mut().zip(clean_r.iter_mut()).enumerate() {
            let t = (i as f64) / fs;
            let env = 0.65 + 0.25 * (TAU * 1.5 * t).sin();
            let note = env
                * (0.42 * (TAU * 261.63 * t).sin()
                    + 0.26 * (TAU * 523.25 * t + 0.3).sin()
                    + 0.16 * (TAU * 1_046.50 * t + 0.7).sin()
                    + 0.08 * (TAU * 3_135.96 * t + 1.1).sin());
            *sl = note.clamp(-0.78, 0.78);
            *sr_slot = (0.94 * note).clamp(-0.78, 0.78);
        }

        let mut dmg_l = clean_l.clone();
        let mut dmg_r = clean_r.clone();
        // Inject +12 dB 38 Hz plosive boom + hard 0.45 rail clip + three 18-sample buffer dropouts
        for i in 6_000..36_000 {
            let u = ((i - 6_000) as f64) / 30_000.0;
            let boom = 0.34 * (PI * u).sin() * (TAU * 38.0 * ((i as f64) / fs)).sin();
            dmg_l[i] += boom;
            dmg_r[i] += boom;
        }
        let rail = 0.45_f64;
        for (sl, sr_slot) in dmg_l.iter_mut().zip(dmg_r.iter_mut()) {
            *sl = sl.clamp(-rail, rail);
            *sr_slot = sr_slot.clamp(-rail, rail);
        }
        let dropouts = [10_000_usize, 21_000, 31_000];
        for &ds in &dropouts {
            for k in 0..18 {
                dmg_l[ds + k] = 0.0;
                dmg_r[ds + k] = 0.0;
            }
        }

        let snr_of = |tl: &[f64], tr: &[f64]| -> f64 {
            let mut sig = 0.0_f64;
            let mut err = 0.0_f64;
            for i in 0..n {
                sig += clean_l[i] * clean_l[i] + clean_r[i] * clean_r[i];
                let dl = tl[i] - clean_l[i];
                let dr = tr[i] - clean_r[i];
                err += dl * dl + dr * dr;
            }
            10.0 * (sig / err.max(1.0e-18)).log10()
        };

        // Baseline single-band wideband IIR HPF (shifts midrange phase!) + linear gap bridge
        let mut wb_l = dmg_l.clone();
        let mut wb_r = dmg_r.clone();
        for buf in [&mut wb_l, &mut wb_r] {
            for &ds in &dropouts {
                let v0 = buf[ds - 1];
                let v1 = buf[ds + 18];
                for k in 0..18 {
                    let u = ((k + 1) as f64) / 19.0;
                    buf[ds + k] = (1.0 - u) * v0 + u * v1;
                }
            }
            let w0 = TAU * 65.0 / fs;
            let cw = w0.cos();
            let alpha = w0.sin() / (2.0 * FRAC_1_SQRT_2);
            let a0 = 1.0 + alpha;
            let (b0, b1, b2, a1, a2) = (
                ((1.0 + cw) * 0.5) / a0,
                -(1.0 + cw) / a0,
                ((1.0 + cw) * 0.5) / a0,
                (-2.0 * cw) / a0,
                (1.0 - alpha) / a0,
            );
            let (mut z1, mut z2) = (0.0_f64, 0.0_f64);
            for x in buf.iter_mut() {
                let y = b0 * (*x) + z1;
                z1 = b1 * (*x) - a1 * y + z2;
                z2 = b2 * (*x) - a2 * y;
                *x = y;
            }
        }
        let wb_snr = snr_of(&wb_l, &wb_r);

        let report = heal_stereo_with_rosetta_204_catalog(
            sr,
            &dmg_l,
            &dmg_r,
            Some("steinway_model_b_211_uiowa"),
            rail,
            &bank_a,
        );
        let ros_snr = snr_of(&report.healed_left, &report.healed_right);
        assert_eq!(report.matched_rosetta_id, "steinway_model_b_211_uiowa");
        assert!(
            ros_snr - wb_snr >= 6.0,
            "4-Band Rosetta Healer ({ros_snr:.2} dB) must beat single-band wideband HPF ({wb_snr:.2} dB) by >= +6.0 dB"
        );
    }

    #[test]
    fn rosetta_204_matcher_and_healer_survive_1e200_overflow_nan_priors_and_extreme_rates() {
        let bank = materialize_rosetta_204_signature_bank();
        assert_eq!(bank.crc32, EXPECTED_ROSETTA_204_RSB2_CRC32);

        let mut custom_prior = CATALOG_204[0];
        custom_prior.f0_range_hz = (f64::NAN, f64::INFINITY);
        custom_prior.dispersion = PhysicalDispersionLaw::StiffStringFletcher(f64::NAN);
        custom_prior.decay_fast_slow_db_per_s = (f64::NAN, f64::NEG_INFINITY);
        const BAD_MODES: [f64; 2] = [f64::NAN, -200.0];
        const BAD_RATIOS: [f64; 3] = [f64::NAN, -1.0, f64::INFINITY];
        custom_prior.modal_or_formant_hz = &BAD_MODES;
        custom_prior.overtone_ratios = &BAD_RATIOS;
        let custom_sig = derive_rosetta_signature_for_prior(&custom_prior);
        assert!(custom_sig.band_energy_share.iter().all(|s| s.is_finite()));
        assert!(custom_sig.signature_v1.observed_f0_hz.is_finite());
        assert!(custom_sig.signature_v1.crest_factor_db.is_finite());

        let mut poisoned_pcm = vec![1.0e200_f64; 2_048];
        poisoned_pcm[0] = f64::NAN;
        poisoned_pcm[1] = f64::INFINITY;
        poisoned_pcm[2] = f64::NEG_INFINITY;
        poisoned_pcm[3] = 1.0e-310;

        for &sr in &[0_u32, 8_000, 384_000, u32::MAX] {
            let empty_matches = match_top3_rosetta_204_signatures(&[], sr, &bank);
            assert_eq!(empty_matches.len(), 3);
            assert!(empty_matches.iter().all(|m| m.similarity_pct.is_finite()));

            let matches = match_top3_rosetta_204_signatures(&poisoned_pcm, sr, &bank);
            assert_eq!(matches.len(), 3);
            assert!(
                matches
                    .iter()
                    .all(|m| m.similarity_pct.is_finite()
                        && (0.0..=100.0).contains(&m.similarity_pct))
            );

            let empty_heal =
                heal_stereo_with_rosetta_204_catalog(sr, &[], &[], None, f64::NAN, &bank);
            assert!(empty_heal.healed_left.is_empty() && empty_heal.healed_right.is_empty());

            let short_l = [f64::NAN, 0.99, -0.99, f64::INFINITY, 1.0e-310];
            let short_r = [0.2, f64::NEG_INFINITY, 0.0, 0.1, -0.1];
            let healed = heal_stereo_with_rosetta_204_catalog(
                sr,
                &short_l,
                &short_r,
                Some("unknown_instrument_id"),
                f64::NAN,
                &bank,
            );
            assert!(healed.healed_left.iter().all(|v| v.is_finite()));
            assert!(healed.healed_right.iter().all(|v| v.is_finite()));
        }
    }
}
