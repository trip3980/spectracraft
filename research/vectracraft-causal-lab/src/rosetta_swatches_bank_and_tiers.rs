// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Rosetta Master Swatch Bank (`RSB1`), Over-Edit Guardrail (`OverEditVerdict`),
//! 3-Tier DRM-Free Export, and Physical Specimen Harvester (`Laws 39, 41 & 42`).

use super::*;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

pub fn read_any_wav_bytes(wav: &[u8], max_seconds: f64) -> Result<(u32, Vec<f64>), &'static str> {
    if wav.len() < 44 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return Err("invalid RIFF WAVE header");
    }
    if !max_seconds.is_finite() || max_seconds <= 0.0 {
        return Err("invalid max_seconds bound");
    }
    let (mut sr, mut ch, mut bits, mut is_float) = (44_100_u32, 1_u16, 16_u16, false);
    let mut fmt_tag = 0_u16;
    let mut sub_fmt = 0_u16;
    let mut has_fmt = false;
    let mut data_body: Option<&[u8]> = None;
    let mut pos = 12_usize;
    while pos + 8 <= wav.len() {
        let cid = &wav[pos..pos + 4];
        let csz =
            u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        pos += 8;
        if pos.checked_add(csz).is_none_or(|end| end > wav.len()) {
            break;
        }
        let body = &wav[pos..pos + csz];
        if cid == b"fmt " && csz >= 16 {
            fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            ch = u16::from_le_bytes([body[2], body[3]]);
            sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits = u16::from_le_bytes([body[14], body[15]]);
            sub_fmt = if fmt_tag == 0xFFFE && csz >= 26 {
                u16::from_le_bytes([body[24], body[25]])
            } else {
                fmt_tag
            };
            is_float = fmt_tag == 3 || (fmt_tag == 0xFFFE && sub_fmt == 3);
            has_fmt = true;
        } else if cid == b"data" && data_body.is_none() {
            data_body = Some(body);
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
    }
    if !has_fmt {
        return Err("missing WAVE fmt chunk");
    }
    if ch == 0 || sr == 0 {
        return Err("invalid WAVE channel count or sample rate");
    }
    let supported_pcm =
        (fmt_tag == 1 || (fmt_tag == 0xFFFE && sub_fmt == 1)) && matches!(bits, 16 | 24 | 32);
    let supported_float = is_float && bits == 32;
    if !supported_pcm && !supported_float {
        return Err("unsupported WAVE format or bit depth");
    }
    let body = data_body.ok_or("WAVE data chunk empty or missing")?;
    let safe_sr = sr.clamp(8_000, 384_000);
    let bps = (bits as usize) / 8;
    let fb = bps.saturating_mul(ch as usize);
    if fb == 0 {
        return Err("invalid WAVE frame byte width");
    }
    let max_f = ((max_seconds.min(600.0) * f64::from(safe_sr)).round() as usize).max(1);
    let nf = (body.len() / fb).min(max_f);
    let mut mono = Vec::with_capacity(nf);
    for f in 0..nf {
        let mut acc = 0.0_f64;
        for c in 0..(ch as usize) {
            let o = f * fb + c * bps;
            if o + bps > body.len() {
                break;
            }
            let v = if bps == 2 {
                f64::from(i16::from_le_bytes([body[o], body[o + 1]])) / 32768.0
            } else if bps == 3 {
                let raw = ((body[o + 2] as i8 as i32) << 16)
                    | ((body[o + 1] as i32) << 8)
                    | (body[o] as i32);
                (raw as f64) / 8_388_608.0
            } else if bps == 4 && is_float {
                let fv = f32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]);
                if fv.is_finite() {
                    f64::from(fv)
                } else {
                    0.0
                }
            } else {
                let raw = i32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]);
                (raw as f64) / 2_147_483_648.0
            };
            acc += v;
        }
        mono.push(acc / f64::from(ch));
    }
    if mono.is_empty() {
        return Err("WAVE data chunk empty or missing");
    }
    Ok((safe_sr, mono))
}

const MAX_ROSETTA_WAV_FILE_BYTES: u64 = 256 * 1024 * 1024;

pub fn read_any_wav_file(path: &Path, max_seconds: f64) -> Result<(u32, Vec<f64>), &'static str> {
    let meta = fs::metadata(path).map_err(|_| "failed stating wav path")?;
    if !meta.is_file() {
        return Err("wav path is not a regular file");
    }
    if meta.len() > MAX_ROSETTA_WAV_FILE_BYTES {
        return Err("wav file exceeds 256 MiB safety cap");
    }
    let file = File::open(path).map_err(|_| "failed opening wav path")?;
    let mut wav = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_ROSETTA_WAV_FILE_BYTES + 1)
        .read_to_end(&mut wav)
        .map_err(|_| "failed reading wav path")?;
    if (wav.len() as u64) > MAX_ROSETTA_WAV_FILE_BYTES {
        return Err("wav stream exceeded 256 MiB safety cap");
    }
    read_any_wav_bytes(&wav, max_seconds)
}

pub fn harvest_single_instrument_swatch_from_pcm(
    rosetta_id: &str,
    display_name: &str,
    nominal_midi: u8,
    textbook_formant_hz: f64,
    sr: u32,
    full_mono: &[f64],
) -> HarvestedRosettaSwatch {
    let safe_sr = sr.clamp(8_000, 384_000);
    let clean_owned: Option<Vec<f64>> = if full_mono.iter().all(|v| v.is_finite()) {
        None
    } else {
        Some(
            full_mono
                .iter()
                .map(|&x| if x.is_finite() { x } else { 0.0 })
                .collect(),
        )
    };
    let full_mono = clean_owned.as_deref().unwrap_or(full_mono);
    let peak_all = full_mono.iter().map(|x| x.abs()).fold(1.0e-9_f64, f64::max);
    let thresh = (0.14 * peak_all).max(1.0e-3);
    let mut onset_idx = 0_usize;
    for (i, &x) in full_mono.iter().enumerate() {
        if x.abs() >= thresh {
            onset_idx = i;
            break;
        }
    }

    let pre_end = onset_idx.saturating_sub(1024);
    let scale_norm = 0.5 / peak_all;
    let (room_snr_db, room_floor_opt) = if pre_end >= SWATCH_WIN_LEN {
        let pre_scaled: Vec<f64> = full_mono[..pre_end]
            .iter()
            .map(|&x| x * scale_norm)
            .collect();
        let pre_rms =
            (pre_scaled.iter().map(|&x| x * x).sum::<f64>() / (pre_scaled.len() as f64)).sqrt();
        let fl = estimate_pre_onset_bark_floor(&pre_scaled, safe_sr);
        let note_end = (onset_idx + (0.35 * f64::from(safe_sr)) as usize).min(full_mono.len());
        let note_rms = (full_mono[onset_idx..note_end]
            .iter()
            .map(|&x| (x * scale_norm).powi(2))
            .sum::<f64>()
            / ((note_end.saturating_sub(onset_idx)).max(1) as f64))
            .sqrt();
        let snr = 20.0 * (note_rms / pre_rms.max(1.0e-7)).log10();
        (snr, Some(fl))
    } else {
        (96.0, None)
    };

    let start = onset_idx.saturating_sub(512);
    let need = (0.35 * f64::from(safe_sr)).round() as usize;
    let end = (start + need).min(full_mono.len());
    let mut swatch_pcm: Vec<f64> = full_mono[start..end]
        .iter()
        .map(|&x| x * scale_norm)
        .collect();
    if swatch_pcm.len() < SWATCH_WIN_LEN {
        swatch_pcm.resize(SWATCH_WIN_LEN, 0.0);
    }
    let loc_pk = swatch_pcm
        .iter()
        .map(|x| x.abs())
        .fold(1.0e-9_f64, f64::max);
    for slot in &mut swatch_pcm {
        *slot *= 0.5 / loc_pk;
    }

    let clip = encode_vcs1_with_optional_room_floor(
        &swatch_pcm,
        safe_sr,
        26,
        room_floor_opt.as_ref(),
        0x517C_FA01_u64,
    );
    let ref_dense =
        encode_vcs1_with_optional_room_floor(&swatch_pcm, safe_sr, 52, None, 0x517C_FA01_u64);
    let tonal_spine_fidelity = pearson_correlation(
        &ref_dense.synthesize_wave(false),
        &clip.synthesize_wave(false),
    );
    let sig = extract_sonic_signature(&clip, &swatch_pcm);
    let detected_midi = (69.0 + 12.0 * (sig.observed_f0_hz / 440.0).log2())
        .round()
        .clamp(0.0, 127.0) as u8;
    let octave_bug_semitones =
        detect_octave_shift_semitones(sig.observed_f0_hz, nominal_midi).unwrap_or(0);
    let vcs1_bytes = clip.to_vcs1_bytes();

    HarvestedRosettaSwatch {
        rosetta_id: String::from(rosetta_id),
        display_name: String::from(display_name),
        nominal_midi,
        detected_midi,
        octave_bug_semitones,
        textbook_formant_hz: if textbook_formant_hz.is_finite() {
            textbook_formant_hz.max(0.0)
        } else {
            0.0
        },
        pre_onset_room_snr_db: room_snr_db,
        tonal_spine_fidelity,
        vcs1_bytes,
        signature: sig,
    }
}

pub fn harvest_single_instrument_swatch_wav(
    rosetta_id: &str,
    display_name: &str,
    nominal_midi: u8,
    textbook_formant_hz: f64,
    wav_path: &Path,
) -> Result<HarvestedRosettaSwatch, &'static str> {
    let (sr, full_mono) = read_any_wav_file(wav_path, 8.0)?;
    Ok(harvest_single_instrument_swatch_from_pcm(
        rosetta_id,
        display_name,
        nominal_midi,
        textbook_formant_hz,
        sr,
        &full_mono,
    ))
}

/// Packs a slice of `HarvestedRosettaSwatch` records into a compact `RSB1` Master Swatch Bank (`~6.94 KB`/instrument).
pub fn pack_rosetta_swatch_bank(swatches: &[HarvestedRosettaSwatch]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8_usize.saturating_add(swatches.len().saturating_mul(7100)));
    out.extend_from_slice(&RSB1_BANK_MAGIC);
    out.push(1_u8); // format version 1
    out.extend_from_slice(&(swatches.len().min(u16::MAX as usize) as u16).to_le_bytes());
    for sw in swatches.iter().take(u16::MAX as usize) {
        let id_b = sw.rosetta_id.as_bytes();
        let name_b = sw.display_name.as_bytes();
        let id_len = id_b.len().min(255);
        let name_len = name_b.len().min(255);
        out.push(id_len as u8);
        out.extend_from_slice(&id_b[..id_len]);
        out.push(name_len as u8);
        out.extend_from_slice(&name_b[..name_len]);
        out.push(sw.nominal_midi);
        out.push(sw.detected_midi);
        out.push(sw.octave_bug_semitones as u8);
        out.extend_from_slice(&(sw.textbook_formant_hz as f32).to_le_bytes());
        out.extend_from_slice(&(sw.pre_onset_room_snr_db as f32).to_le_bytes());
        out.extend_from_slice(&(sw.tonal_spine_fidelity as f32).to_le_bytes());
        out.extend_from_slice(&sw.signature.to_68_bytes());
        out.extend_from_slice(&(sw.signature.dominant_formant_hz as f32).to_le_bytes());
        out.extend_from_slice(&(sw.signature.phase_coherence as f32).to_le_bytes());
        for &sh in &sw.signature.donor_tonal_bark_share {
            out.extend_from_slice(&(sh as f32).to_le_bytes());
        }
        for &hr in &sw.signature.harmonic_amp_ratios {
            out.extend_from_slice(&(hr as f32).to_le_bytes());
        }
        for &ar in &sw.signature.natural_bark_air_ratios {
            out.extend_from_slice(&(ar as f32).to_le_bytes());
        }
        out.extend_from_slice(&(sw.vcs1_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&sw.vcs1_bytes);
    }
    out
}

pub fn unpack_rosetta_swatch_bank(
    bytes: &[u8],
) -> Result<Vec<HarvestedRosettaSwatch>, &'static str> {
    if bytes.len() < 7 || bytes[0..4] != RSB1_BANK_MAGIC {
        return Err("invalid RSB1 magic header");
    }
    if bytes[4] != 1 {
        return Err("unsupported RSB1 format version");
    }
    let count = u16::from_le_bytes([bytes[5], bytes[6]]) as usize;
    let mut pos = 7_usize;
    let mut out = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        if pos >= bytes.len() {
            return Err("truncated RSB1 id length");
        }
        let id_len = bytes[pos] as usize;
        pos += 1;
        if bytes.len().saturating_sub(pos) <= id_len {
            return Err("truncated RSB1 id string");
        }
        let rosetta_id = std::str::from_utf8(&bytes[pos..pos + id_len])
            .map_err(|_| "invalid UTF-8 rosetta_id")?
            .to_string();
        pos += id_len;
        let name_len = bytes[pos] as usize;
        pos += 1;
        let fixed_entry_bytes = 15_usize + 68 + 8 + 40 + 48 + 40 + 4;
        if bytes.len().saturating_sub(pos) < name_len.saturating_add(fixed_entry_bytes) {
            return Err("truncated RSB1 swatch entry");
        }
        let display_name = std::str::from_utf8(&bytes[pos..pos + name_len])
            .map_err(|_| "invalid UTF-8 display_name")?
            .to_string();
        pos += name_len;
        let nominal_midi = bytes[pos];
        let detected_midi = bytes[pos + 1];
        let octave_bug_semitones = bytes[pos + 2] as i8;
        pos += 3;
        let read_finite_f64 = |off: usize, fallback: f64| -> f64 {
            let v = f64::from(f32::from_le_bytes([
                bytes[off],
                bytes[off + 1],
                bytes[off + 2],
                bytes[off + 3],
            ]));
            if v.is_finite() {
                v
            } else {
                fallback
            }
        };
        let textbook_formant_hz = read_finite_f64(pos, 0.0);
        let pre_onset_room_snr_db = read_finite_f64(pos + 4, 0.0);
        let tonal_spine_fidelity = read_finite_f64(pos + 8, 0.0);
        pos += 12;

        let mut sig_raw = [0_u8; 68];
        sig_raw.copy_from_slice(&bytes[pos..pos + 68]);
        pos += 68;
        let mut signature = SonicSignatureV1::from_68_bytes(&sig_raw);
        signature.dominant_formant_hz = read_finite_f64(pos, 0.0).max(0.0);
        signature.phase_coherence = read_finite_f64(pos + 4, 0.0).clamp(0.0, 1.0);
        pos += 8;
        for slot in &mut signature.donor_tonal_bark_share {
            *slot = read_finite_f64(pos, 0.0).clamp(0.0, 1.0);
            pos += 4;
        }
        for slot in &mut signature.harmonic_amp_ratios {
            *slot = read_finite_f64(pos, 0.0).max(0.0);
            pos += 4;
        }
        for slot in &mut signature.natural_bark_air_ratios {
            *slot = read_finite_f64(pos, 0.0).max(0.0);
            pos += 4;
        }
        let vcs_len =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        pos += 4;
        if bytes.len().saturating_sub(pos) < vcs_len {
            return Err("truncated RSB1 embedded VCS1 bytes");
        }
        let vcs1_bytes = bytes[pos..pos + vcs_len].to_vec();
        pos += vcs_len;

        out.push(HarvestedRosettaSwatch {
            rosetta_id,
            display_name,
            nominal_midi,
            detected_midi,
            octave_bug_semitones,
            textbook_formant_hz,
            pre_onset_room_snr_db,
            tonal_spine_fidelity,
            vcs1_bytes,
            signature,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwatchMatchEntry {
    pub rosetta_id: String,
    pub display_name: String,
    pub similarity_pct: f64,
    pub distance: f64,
}

pub fn classify_against_swatch_bank(
    unknown_pcm: &[f64],
    sr: u32,
    bank: &[HarvestedRosettaSwatch],
) -> Vec<SwatchMatchEntry> {
    let clip = encode_vcs1_with_optional_room_floor(
        unknown_pcm,
        sr.clamp(8_000, 384_000),
        26,
        None,
        0x9999,
    );
    let sig = extract_sonic_signature(&clip, unknown_pcm);
    let mut ranked: Vec<SwatchMatchEntry> = bank
        .iter()
        .map(|sw| {
            let (distance, similarity_pct) = compare_sonic_signature(&sig, &sw.signature);
            SwatchMatchEntry {
                rosetta_id: sw.rosetta_id.clone(),
                display_name: sw.display_name.clone(),
                similarity_pct,
                distance,
            }
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.similarity_pct
            .partial_cmp(&a.similarity_pct)
            .unwrap_or(Ordering::Equal)
    });
    ranked
}

pub fn match_top3_rosetta_swatches(
    unknown_pcm: &[f64],
    sr: u32,
    bank: &[HarvestedRosettaSwatch],
) -> Vec<SwatchMatchEntry> {
    let mut all = classify_against_swatch_bank(unknown_pcm, sr, bank);
    all.truncate(3);
    all
}

/// Four-regime diagnostic guardrail auditing Layer-4 working edits against baseline and Rosetta swatch (`Law 42`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverEditVerdict {
    Balanced,
    ExcessiveBrightness,
    BodyStarved,
    PhaseHollowed,
}

impl OverEditVerdict {
    pub fn is_healthy(self) -> bool {
        matches!(self, Self::Balanced)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::ExcessiveBrightness => "Excessive Brightness",
            Self::BodyStarved => "Body Starved",
            Self::PhaseHollowed => "Phase Hollowed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverEditAuditReport {
    pub verdict: OverEditVerdict,
    pub master_match_before_pct: f64,
    pub master_match_after_pct: f64,
    pub attack_dulling_ratio: f64,
    pub mid_body_loss_db: f64,
    pub brightness_excess_db: f64,
    pub phase_coherence_drop: f64,
}

pub fn audit_working_take_over_edit(
    baseline_pcm: &[f64],
    baseline_sig: &SonicSignatureV1,
    working_pcm: &[f64],
    working_sig: &SonicSignatureV1,
    master_swatch_sig: &SonicSignatureV1,
) -> OverEditAuditReport {
    let (_, master_match_before_pct) = compare_sonic_signature(baseline_sig, master_swatch_sig);
    let (_, master_match_after_pct) = compare_sonic_signature(working_sig, master_swatch_sig);
    let finite_or = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
    let base_att = finite_or(baseline_sig.attack_rise_ms, 1.5).max(1.0);
    let work_att = finite_or(working_sig.attack_rise_ms, base_att).max(1.0);
    let attack_dulling_ratio = (work_att / base_att).clamp(0.0, 100.0);

    let n = baseline_pcm.len().min(working_pcm.len());
    let finite_sq = |x: f64| {
        if x.is_finite() {
            let s = x.clamp(-1.0e6, 1.0e6);
            s * s
        } else {
            0.0
        }
    };
    let base_rms =
        (baseline_pcm[..n].iter().map(|&x| finite_sq(x)).sum::<f64>() / (n.max(1) as f64)).sqrt();
    let work_rms =
        (working_pcm[..n].iter().map(|&x| finite_sq(x)).sum::<f64>() / (n.max(1) as f64)).sqrt();
    let mid_body_loss_db =
        (20.0 * (base_rms.max(1.0e-12) / work_rms.max(1.0e-12)).log10()).max(0.0);

    let base_frost = finite_or(baseline_sig.hf_air_frost_db, 0.0);
    let master_frost = finite_or(master_swatch_sig.hf_air_frost_db, base_frost);
    let work_frost = finite_or(working_sig.hf_air_frost_db, base_frost);
    let ref_frost = base_frost.max(master_frost);
    let brightness_excess_db = (work_frost - ref_frost).max(0.0);
    let base_coh = finite_or(baseline_sig.phase_coherence, 0.5).clamp(0.0, 1.0);
    let work_coh = finite_or(working_sig.phase_coherence, base_coh).clamp(0.0, 1.0);
    let phase_coherence_drop = (base_coh - work_coh).max(0.0);

    let verdict = if phase_coherence_drop > 0.18 {
        OverEditVerdict::PhaseHollowed
    } else if brightness_excess_db > 4.5 {
        OverEditVerdict::ExcessiveBrightness
    } else if mid_body_loss_db > 1.75 || attack_dulling_ratio > 1.38 {
        OverEditVerdict::BodyStarved
    } else {
        OverEditVerdict::Balanced
    };

    OverEditAuditReport {
        verdict,
        master_match_before_pct,
        master_match_after_pct,
        attack_dulling_ratio,
        mid_body_loss_db,
        brightness_excess_db,
        phase_coherence_drop,
    }
}

/// Three clean, DRM-free export tiers separating studio archival from bare consumer playback (`Law 42`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTier {
    /// Rosetta Master Catalog card (`RMS1` + kilobyte `VCS1` swatch + `SonicSignatureV1` 68-byte descriptor).
    RosettaMasterCatalog,
    /// Pure consumer audio (`16`-bit RIFF WAVE, zero DRM, zero extra metadata chunks).
    ConsumerPlayOnly,
    /// Studio DAW Dual-Codec (`24`-bit RIFF WAVE + `vcs1` pocket for `O(1)` vector reopening).
    DawDualCodec,
}

impl ExportTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::RosettaMasterCatalog => "Tier 1: Rosetta Master Swatch (RMS1, DRM-Free)",
            Self::ConsumerPlayOnly => "Tier 2: Consumer Play-Only (16-bit PCM, Zero Pocket)",
            Self::DawDualCodec => "Tier 3: DAW Dual-Codec (24-bit PCM + VCS1 Pocket)",
        }
    }
}

pub fn write_clean_wav_tier(
    pcm: &[f64],
    sample_rate: u32,
    bits: u16,
    optional_vcs1: Option<&[u8]>,
) -> Vec<u8> {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let bps = ((bits / 8).clamp(2, 3)) as u32;
    let pocket_len_u32 = optional_vcs1.and_then(|p| u32::try_from(p.len()).ok());
    let pocket_total = pocket_len_u32
        .and_then(|plen| plen.checked_add(plen & 1)?.checked_add(8))
        .unwrap_or(0);
    let include_pocket = optional_vcs1.is_some() && pocket_total > 0;
    let max_data_bytes = u32::MAX.saturating_sub(44).saturating_sub(pocket_total);
    let max_samples = (max_data_bytes / bps) as usize;
    let used_pcm = &pcm[..pcm.len().min(max_samples)];
    let data_bytes = (used_pcm.len() as u32).saturating_mul(bps);
    let data_pad = data_bytes & 1;
    let riff_sz = 36_u32
        .saturating_add(data_bytes)
        .saturating_add(data_pad)
        .saturating_add(if include_pocket { pocket_total } else { 0 });

    let mut w = Vec::with_capacity((riff_sz as usize).saturating_add(8));
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&riff_sz.to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16_u32.to_le_bytes());
    w.extend_from_slice(&1_u16.to_le_bytes());
    w.extend_from_slice(&1_u16.to_le_bytes());
    w.extend_from_slice(&safe_sr.to_le_bytes());
    w.extend_from_slice(&safe_sr.saturating_mul(bps).to_le_bytes());
    w.extend_from_slice(&(bps as u16).to_le_bytes());
    w.extend_from_slice(&((bps * 8) as u16).to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_bytes.to_le_bytes());
    for &x in used_pcm {
        let cl = if x.is_finite() {
            x.clamp(-0.999_9, 0.999_9)
        } else {
            0.0
        };
        if bps == 3 {
            let q = (cl * 8_388_607.0).round() as i32;
            let le = q.to_le_bytes();
            w.extend_from_slice(&[le[0], le[1], le[2]]);
        } else {
            let q = (cl * 32767.0).round() as i16;
            w.extend_from_slice(&q.to_le_bytes());
        }
    }
    if data_pad == 1 {
        w.push(0);
    }
    if include_pocket {
        if let Some(p) = optional_vcs1 {
            w.extend_from_slice(b"vcs1");
            w.extend_from_slice(&(p.len() as u32).to_le_bytes());
            w.extend_from_slice(p);
            if (p.len() & 1) == 1 {
                w.push(0);
            }
        }
    }
    w
}

pub fn export_by_tier(
    tier: ExportTier,
    rosetta_id: &str,
    clip: &Vcs1VectorClip,
    sig: &SonicSignatureV1,
) -> Vec<u8> {
    let rendered_pcm = clip.synthesize_wave(true);
    let vcs1 = clip.to_vcs1_bytes();
    match tier {
        ExportTier::RosettaMasterCatalog => {
            let mut buf = Vec::with_capacity(84 + rosetta_id.len() + vcs1.len());
            buf.extend_from_slice(&RMS1_CARD_MAGIC);
            let id_b = rosetta_id.as_bytes();
            let id_len = id_b.len().min(u16::MAX as usize);
            buf.extend_from_slice(&(id_len as u16).to_le_bytes());
            buf.extend_from_slice(&id_b[..id_len]);
            buf.extend_from_slice(&sig.to_68_bytes());
            buf.extend_from_slice(&(vcs1.len() as u32).to_le_bytes());
            buf.extend_from_slice(&vcs1);
            buf
        }
        ExportTier::ConsumerPlayOnly => {
            write_clean_wav_tier(&rendered_pcm, clip.sample_rate, 16, None)
        }
        ExportTier::DawDualCodec => {
            write_clean_wav_tier(&rendered_pcm, clip.sample_rate, 24, Some(&vcs1))
        }
    }
}

/// Synthesizes a deterministic `0.35 s` physical book-prior calibration specimen when raw studio WAV
/// stems are offline, allowing `harvest-swatches` or startup fallback to materialize a deterministic
/// `RSB1` swatch from physical modal/dispersion parameters.
#[allow(clippy::too_many_arguments)]
pub fn synthesize_physical_swatch_specimen(
    f0_hz: f64,
    stiffness_b: f64,
    formants_hz: &[f64],
    tilt_db_per_oct: f64,
    even_gain: f64,
    attack_ms: f64,
    decay_db_per_s: f64,
    sr: u32,
) -> Vec<f64> {
    let safe_sr = sr.clamp(8_000, 384_000);
    let fs = f64::from(safe_sr);
    let lead_in = 1024_usize;
    let active_len = (0.35 * fs).round() as usize;
    let mut pcm = vec![0.0_f64; lead_in + active_len];
    let f0 = if f0_hz.is_finite() {
        f0_hz.clamp(32.7, 2093.0)
    } else {
        220.0
    };
    let b_coeff = if stiffness_b.is_finite() {
        stiffness_b.clamp(0.0, 0.015)
    } else {
        0.0
    };
    let safe_tilt = if tilt_db_per_oct.is_finite() {
        tilt_db_per_oct.clamp(-36.0, 12.0)
    } else {
        -6.0
    };
    let safe_even_gain = if even_gain.is_finite() {
        even_gain.clamp(0.0, 4.0)
    } else {
        1.0
    };
    let safe_attack_ms = if attack_ms.is_finite() {
        attack_ms.clamp(1.5, 250.0)
    } else {
        10.0
    };
    let safe_decay_db = if decay_db_per_s.is_finite() {
        decay_db_per_s.min(-1.5)
    } else {
        -6.0
    };
    let att_tau = (safe_attack_ms * 0.001) / 2.2;
    let dec_rate = (-safe_decay_db / 8.685_889_6).clamp(0.15, 18.0);

    for i in 0..active_len {
        let t = (i as f64) / fs;
        let att = 1.0 - (-t / att_tau).exp();
        let env = att * (-dec_rate * t).exp();
        let mut s = 0.0_f64;
        for p in 1..=14_usize {
            let pf = p as f64;
            let fk = pf * f0 * (1.0 + b_coeff * pf * pf).sqrt();
            if fk >= 0.45 * fs {
                break;
            }
            let oct = pf.log2();
            let mut amp = 10.0_f64.powf((safe_tilt * oct) / 20.0);
            if p % 2 == 0 {
                amp *= safe_even_gain;
            }
            for &fm in formants_hz.iter().take(4) {
                if fm.is_finite() && fm > 30.0 {
                    let bw = (0.22 * fm).max(35.0);
                    let u = (fk - fm) / bw;
                    amp *= 1.0 + 1.35 / (1.0 + u * u);
                }
            }
            let partial_decay = (-0.18 * (pf - 1.0) * dec_rate * t).exp();
            s += amp * partial_decay * (TAU * fk * t + 0.13 * pf).sin();
        }
        pcm[lead_in + i] = env * s;
    }
    let pk = pcm
        .iter()
        .map(|x| if x.is_finite() { x.abs() } else { 0.0 })
        .fold(1.0e-9_f64, f64::max);
    for slot in &mut pcm {
        *slot = if slot.is_finite() {
            *slot * (0.5 / pk)
        } else {
            0.0
        };
    }
    pcm
}

/// Offline CLI harvester scanning `--input-dir` for `.wav` files and writing `RSB1` bank to `out_path`.
pub fn harvest_directory_to_rsb1(
    input_dir: &Path,
    out_path: &Path,
) -> Result<Vec<HarvestedRosettaSwatch>, String> {
    let rd = fs::read_dir(input_dir).map_err(|e| {
        format!(
            "failed reading input directory {}: {e}",
            input_dir.display()
        )
    })?;
    let mut wav_paths = Vec::new();
    for entry_res in rd {
        let entry = entry_res.map_err(|e| format!("dir entry error: {e}"))?;
        let p = entry.path();
        let is_wav = p
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"));
        if p.is_file() && is_wav {
            wav_paths.push(p);
        }
    }
    wav_paths.sort();
    if wav_paths.is_empty() {
        return Err(format!("no .wav files found in {}", input_dir.display()));
    }

    let mut swatches = Vec::with_capacity(wav_paths.len());
    for p in &wav_paths {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("specimen");
        let clean_id: String = stem
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let (sr, full_mono) = read_any_wav_file(p, 8.0)
            .map_err(|e| format!("failed reading {}: {e}", p.display()))?;
        let f0_est = blind_discover_f0_hz(&full_mono, sr);
        let est_midi = (69.0 + 12.0 * (f0_est / 440.0).log2())
            .round()
            .clamp(0.0, 127.0) as u8;
        let sw = harvest_single_instrument_swatch_from_pcm(
            &clean_id,
            stem,
            est_midi,
            (f0_est * 2.0).clamp(110.0, 3500.0),
            sr,
            &full_mono,
        );
        swatches.push(sw);
    }

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed creating parent dir {}: {e}", parent.display()))?;
        }
    }
    let bytes = pack_rosetta_swatch_bank(&swatches);
    fs::write(out_path, &bytes)
        .map_err(|e| format!("failed writing RSB1 bank {}: {e}", out_path.display()))?;
    Ok(swatches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonic_signature_68_byte_wire_and_rsb1_roundtrip() {
        let sr = 44_100_u32;
        let guitar_a2 = synthesize_physical_swatch_specimen(
            110.0,
            0.000_05,
            &[98.0, 204.0, 410.0, 2150.0],
            -7.5,
            1.15,
            4.5,
            -9.5,
            sr,
        );
        let guitar_e2 = synthesize_physical_swatch_specimen(
            82.41,
            0.000_05,
            &[98.0, 204.0, 410.0, 2150.0],
            -7.5,
            1.15,
            5.0,
            -9.2,
            sr,
        );
        let cello_g2 = synthesize_physical_swatch_specimen(
            98.0,
            0.000_02,
            &[190.0, 520.0, 1150.0],
            -5.2,
            0.85,
            68.0,
            -3.0,
            sr,
        );

        let sw_guitar = harvest_single_instrument_swatch_from_pcm(
            "hauser_1937_segovia_classical",
            "Hauser 1937 Classical Guitar",
            45,
            204.0,
            sr,
            &guitar_a2,
        );
        let sw_cello = harvest_single_instrument_swatch_from_pcm(
            "montagnana_cremonese_concert_cello",
            "Montagnana Concert Cello",
            43,
            190.0,
            sr,
            &cello_g2,
        );

        assert!(sw_guitar.tonal_spine_fidelity > 0.995);
        assert_eq!(sw_guitar.octave_bug_semitones, 0);
        // Verify blind -12/+12 octave bug detector catches Yamaha/Roland C3 vs C4 mismatch
        assert_eq!(detect_octave_shift_semitones(261.63, 48), Some(12));
        assert_eq!(detect_octave_shift_semitones(130.81, 60), Some(-12));
        assert_eq!(detect_octave_shift_semitones(261.63, 60), None);

        let raw68 = sw_guitar.signature.to_68_bytes();
        assert_eq!(raw68.len(), 68);
        let dec68 = SonicSignatureV1::from_68_bytes(&raw68);
        assert!((dec68.observed_f0_hz - sw_guitar.signature.observed_f0_hz).abs() < 0.05);

        let bank = vec![sw_guitar.clone(), sw_cello.clone()];
        let rsb1 = pack_rosetta_swatch_bank(&bank);
        let unpacked = unpack_rosetta_swatch_bank(&rsb1).expect("unpack RSB1");
        assert_eq!(unpacked.len(), 2);
        assert_eq!(unpacked[0].rosetta_id, "hauser_1937_segovia_classical");
        let clip_rt =
            Vcs1VectorClip::from_vcs1_bytes(&unpacked[0].vcs1_bytes).expect("VCS1 roundtrip");
        assert_eq!(clip_rt.sample_rate, sr);

        // Pitch-invariant Top-3 matching: E2 note on same guitar ranks guitar #1 ahead of cello
        let top = match_top3_rosetta_swatches(&guitar_e2, sr, &unpacked);
        assert_eq!(top[0].rosetta_id, "hauser_1937_segovia_classical");
        assert!(top[0].similarity_pct > top[1].similarity_pct);

        // Verify 3-Tier DRM-free export & OverEditVerdict
        let clip_g = Vcs1VectorClip::from_vcs1_bytes(&sw_guitar.vcs1_bytes).expect("clip");
        let t1 = export_by_tier(
            ExportTier::RosettaMasterCatalog,
            &sw_guitar.rosetta_id,
            &clip_g,
            &sw_guitar.signature,
        );
        let t2 = export_by_tier(
            ExportTier::ConsumerPlayOnly,
            &sw_guitar.rosetta_id,
            &clip_g,
            &sw_guitar.signature,
        );
        let t3 = export_by_tier(
            ExportTier::DawDualCodec,
            &sw_guitar.rosetta_id,
            &clip_g,
            &sw_guitar.signature,
        );
        assert_eq!(&t1[0..4], b"RMS1");
        assert!(!t2.windows(4).any(|w| w == b"vcs1"));
        assert!(t3.windows(4).any(|w| w == b"vcs1"));

        let balanced = audit_working_take_over_edit(
            &guitar_a2,
            &sw_guitar.signature,
            &guitar_a2,
            &sw_guitar.signature,
            &sw_guitar.signature,
        );
        assert_eq!(balanced.verdict, OverEditVerdict::Balanced);

        let starved_pcm: Vec<f64> = guitar_a2.iter().map(|&x| x * 0.55).collect();
        let starved = audit_working_take_over_edit(
            &guitar_a2,
            &sw_guitar.signature,
            &starved_pcm,
            &sw_guitar.signature,
            &sw_guitar.signature,
        );
        assert_eq!(starved.verdict, OverEditVerdict::BodyStarved);
    }

    #[test]
    fn adversarial_rosetta_swatches_rejects_nan_overflow_and_unbounded_sr() {
        // A1: hypot overflow on (1.0e200, 0.0) & NaN bin isolation
        let num_bins = SWATCH_WIN_LEN / 2 + 1;
        let mut spec = vec![(0.0_f64, 0.0_f64); num_bins];
        spec[12] = (1.0e200, 0.0);
        spec[18] = (f64::NAN, f64::INFINITY);
        let ridges = pack_swatch_spectrum_to_ridges(&spec, false, 4);
        assert!(!ridges.is_empty());
        match ridges[0] {
            QuantizedGaborRidge::Primary5 { coeffs_i16, .. } => {
                assert_eq!(coeffs_i16[2].0, 32767);
            }
            QuantizedGaborRidge::Secondary3 { .. } => panic!("expected Primary5"),
        }

        // A2 & A3: unbounded sr = u32::MAX clamped to <= 384_000 and NaN room_bark_floor ignored
        let tone: Vec<f64> = (0..4096)
            .map(|i| 0.3 * (TAU * 220.0 * (i as f64) / 48_000.0).sin())
            .collect();
        let nan_floor = [f64::NAN; 10];
        let clip_hi_sr =
            encode_vcs1_with_optional_room_floor(&tone, u32::MAX, 8, Some(&nan_floor), 7);
        assert!(clip_hi_sr.sample_rate <= 384_000);

        // A4: extract_sonic_signature with f32::INFINITY mean_f0_hz & NaN PCM sample
        let mut bad_clip = clip_hi_sr.clone();
        bad_clip.mean_f0_hz = f32::INFINITY;
        let mut bad_pcm = tone.clone();
        bad_pcm[0] = f64::NAN;
        let sig = extract_sonic_signature(&bad_clip, &bad_pcm);
        assert!(sig.observed_f0_hz.is_finite() && sig.observed_f0_hz <= 4200.0);
        assert!(sig.crest_factor_db.is_finite());
        assert!(sig.attack_rise_ms.is_finite() && sig.attack_rise_ms >= 1.5);

        // A5: compare_sonic_signature with attack_rise_ms == 0.0 and NaN fields
        let mut zero_att = sig;
        zero_att.attack_rise_ms = 0.0;
        let (dist_z, pct_z) = compare_sonic_signature(&zero_att, &sig);
        assert!(dist_z.is_finite() && pct_z.is_finite());
        let mut nan_sig = sig;
        nan_sig.attack_rise_ms = f64::NAN;
        nan_sig.hf_air_frost_db = f64::NAN;
        nan_sig.phase_coherence = f64::NAN;
        let (dist_n, pct_n) = compare_sonic_signature(&nan_sig, &sig);
        assert!(dist_n.is_finite() && pct_n.is_finite());

        // A7: audit_working_take_over_edit must never leak NaN fields
        let rep = audit_working_take_over_edit(&tone, &sig, &bad_pcm, &nan_sig, &sig);
        assert!(rep.attack_dulling_ratio.is_finite());
        assert!(rep.mid_body_loss_db.is_finite());
        assert!(rep.brightness_excess_db.is_finite());
        assert!(rep.phase_coherence_drop.is_finite());
        assert!(rep.master_match_after_pct.is_finite());

        assert!(
            (pearson_correlation(&[1.0e100, -1.0e100], &[1.0e100, -1.0e100]) - 1.0).abs() < 1.0e-9
        );
        let loud_tone: Vec<f64> = (0..4096)
            .map(|i| 1.0e150 * (TAU * 220.0 * (i as f64) / 48_000.0).sin())
            .collect();
        let loud_f0 = blind_discover_f0_hz(&loud_tone, 48_000);
        assert!(loud_f0.is_finite() && (loud_f0 - 220.0).abs() < 5.0);
        let loud_clip = encode_vcs1_with_optional_room_floor(&loud_tone, 48_000, 8, None, 11);
        assert!(loud_clip.mean_f0_hz.is_finite());
    }
}
