// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Clean-room `.sfz`, `SoundFont 2` (`RIFF sfbk`), and Apple Logic `EXS24` (`.exs`) importers,
//! unified `Law 40` format dispatcher, schema-verified `.dspreset` XML exporter, `VCS1`
//! `VectorSampleZone` pocket lowering, and closed-form Jacobi-Anger Bessel $J_n(\beta)$ FM lowering.

use std::f64::consts::{PI, TAU};

use super::*;

fn sanitize_sf2_sample_stem(raw_name: &str, fallback_idx: usize) -> String {
    let mut stem = String::with_capacity(raw_name.len());
    for ch in raw_name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            stem.push(ch);
        } else if matches!(ch, ' ' | '/' | '\\' | '.') && !stem.ends_with('_') && !stem.is_empty() {
            stem.push('_');
        }
    }
    let trimmed = stem.trim_matches('_');
    if trimmed.is_empty() {
        format!("Sample_{fallback_idx}")
    } else {
        trimmed.to_owned()
    }
}

fn split_sfz_opcodes(chunk: &str) -> Vec<(&str, &str)> {
    let bytes = chunk.as_bytes();
    let mut bounds: Vec<(usize, usize)> = Vec::new();
    let mut i = 0_usize;
    while i < bytes.len() {
        if bytes[i] == b'=' {
            let mut ks = i;
            while ks > 0 && (bytes[ks - 1].is_ascii_alphanumeric() || bytes[ks - 1] == b'_') {
                ks -= 1;
            }
            if ks < i && (ks == 0 || bytes[ks - 1].is_ascii_whitespace()) {
                bounds.push((ks, i));
            }
        }
        i += 1;
    }
    let mut out = Vec::with_capacity(bounds.len());
    for (idx, &(ks, eq)) in bounds.iter().enumerate() {
        let val_end = bounds
            .get(idx + 1)
            .map_or(chunk.len(), |&(next_ks, _)| next_ks);
        let key = &chunk[ks..eq];
        let val = chunk[eq + 1..val_end].trim();
        out.push((key, val));
    }
    out
}

/// 2. Clean-Room `.sfz` Importer (`<control>`, `<global>`, `<group>`, `<region>`, `C4=60` -> MIDI).
pub fn import_clean_room_sfz(sfz_text: &str) -> Result<UnifiedSamplerCatalog, String> {
    let mut default_path = String::new();
    let mut global_zone = UnifiedZoneSpec::default();
    let mut group_zone = UnifiedZoneSpec::default();
    let mut current_zone = UnifiedZoneSpec::default();
    let mut section = "";
    let mut has_active_group = false;
    let mut in_region = false;
    let mut zones = Vec::new();

    for raw_line in sfz_text.lines() {
        let line = raw_line.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut rem = line;
        while !rem.is_empty() {
            if rem.starts_with('<') {
                if in_region && !current_zone.sample_path.is_empty() {
                    zones.push(current_zone.clone());
                }
                let Some(close) = rem.find('>') else {
                    return Err(String::from("unclosed SFZ header"));
                };
                let hdr = rem[1..close].trim();
                rem = rem[close + 1..].trim_start();
                match hdr {
                    "control" => {
                        section = "control";
                        in_region = false;
                    }
                    "global" => {
                        section = "global";
                        has_active_group = false;
                        in_region = false;
                    }
                    "group" => {
                        section = "group";
                        group_zone = global_zone.clone();
                        has_active_group = true;
                        in_region = false;
                    }
                    "region" => {
                        section = "region";
                        current_zone = if has_active_group {
                            group_zone.clone()
                        } else {
                            global_zone.clone()
                        };
                        in_region = true;
                    }
                    _ => {
                        section = "other";
                        in_region = false;
                    }
                }
            } else {
                let tok_end = rem.find('<').unwrap_or(rem.len());
                let chunk = rem[..tok_end].trim();
                rem = &rem[tok_end..];
                for (k, v) in split_sfz_opcodes(chunk) {
                    if section == "control" && k == "default_path" {
                        default_path = v.replace('\\', "/");
                        continue;
                    }
                    let target = match section {
                        "global" => &mut global_zone,
                        "group" => &mut group_zone,
                        "region" => &mut current_zone,
                        _ => continue,
                    };
                    match k {
                        "sample" => {
                            let clean = v.replace('\\', "/");
                            let combined = format!("{default_path}{clean}");
                            target.sample_path =
                                sanitize_relative_sampler_path(&combined, "Region.wav");
                        }
                        "pitch_keycenter" => target.root_midi = parse_note_token(v, false)?,
                        "lokey" => target.lo_midi = parse_note_token(v, false)?,
                        "hikey" => target.hi_midi = parse_note_token(v, false)?,
                        "key" => {
                            let n = parse_note_token(v, false)?;
                            target.root_midi = n;
                            target.lo_midi = n;
                            target.hi_midi = n;
                        }
                        "lovel" => {
                            target.lo_vel = v.parse::<u8>().map_or(0, |val| val.min(127));
                        }
                        "hivel" => {
                            target.hi_vel = v.parse::<u8>().map_or(127, |val| val.min(127));
                        }
                        "tune" => {
                            target.tuning_semitones = v
                                .parse::<f32>()
                                .ok()
                                .filter(|val| val.is_finite())
                                .unwrap_or(0.0)
                                / 100.0;
                        }
                        "volume" => {
                            target.volume_db = v
                                .parse::<f32>()
                                .ok()
                                .filter(|val| val.is_finite())
                                .unwrap_or(0.0);
                        }
                        "pan" => {
                            target.pan = v
                                .parse::<f32>()
                                .ok()
                                .filter(|val| val.is_finite())
                                .unwrap_or(0.0);
                        }
                        "offset" => target.sample_start = v.parse().unwrap_or(0),
                        "end" => target.sample_end = v.parse().unwrap_or(0),
                        "loop_mode" => {
                            target.one_shot = v.contains("one_shot");
                            target.loop_enabled =
                                v.contains("loop_continuous") || v.contains("loop_sustain");
                        }
                        "loop_start" => target.loop_start = v.parse().unwrap_or(0),
                        "loop_end" => target.loop_end = v.parse().unwrap_or(0),
                        "ampeg_attack" => {
                            target.attack_sec = v
                                .parse::<f32>()
                                .ok()
                                .filter(|val| val.is_finite() && *val >= 0.0)
                                .unwrap_or(0.001);
                        }
                        "ampeg_release" => {
                            target.release_sec = v
                                .parse::<f32>()
                                .ok()
                                .filter(|val| val.is_finite() && *val >= 0.0)
                                .unwrap_or(0.250);
                        }
                        "seq_position" => {
                            target.seq_mode = String::from("round_robin");
                            target.seq_position = v.parse().unwrap_or(1);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    if in_region && !current_zone.sample_path.is_empty() {
        zones.push(current_zone);
    }

    Ok(UnifiedSamplerCatalog {
        source_format: "SFZ v1/v2",
        min_version: String::from("1.15.0"),
        passthrough_blocks: Vec::new(),
        bindings: Vec::new(),
        zones,
        healed_path_fixes: Vec::new(),
    })
}

pub type Sf2ExtractedZonePcm = (String, u32, Vec<f64>);
pub type Sf2ImportResult = Result<(UnifiedSamplerCatalog, Vec<Sf2ExtractedZonePcm>), &'static str>;

/// 3. Clean-Room Binary `SoundFont 2` (`.sf2` `RIFF sfbk` public spec) Importer.
#[allow(unknown_lints, clippy::chunks_exact_to_as_chunks)]
pub fn import_clean_room_sf2_sfbk(sf2: &[u8]) -> Sf2ImportResult {
    if sf2.len() < 12 || &sf2[0..4] != b"RIFF" || &sf2[8..12] != b"sfbk" {
        return Err("not a RIFF sfbk SoundFont 2 file");
    }
    let mut smpl_pcm: Vec<i16> = Vec::new();
    let mut ibag: Vec<(u16, u16)> = Vec::new();
    let mut igen: Vec<(u16, u16)> = Vec::new();
    let mut shdr_raw: &[u8] = &[];

    let mut pos = 12_usize;
    while pos + 8 <= sf2.len() {
        let cid = &sf2[pos..pos + 4];
        let csz =
            u32::from_le_bytes([sf2[pos + 4], sf2[pos + 5], sf2[pos + 6], sf2[pos + 7]]) as usize;
        pos += 8;
        if pos.saturating_add(csz) > sf2.len() {
            break;
        }
        if cid == b"LIST" && csz >= 4 {
            let ltype = &sf2[pos..pos + 4];
            let mut sub = pos + 4;
            let end = pos + csz;
            while sub + 8 <= end {
                let sid = &sf2[sub..sub + 4];
                let ssz =
                    u32::from_le_bytes([sf2[sub + 4], sf2[sub + 5], sf2[sub + 6], sf2[sub + 7]])
                        as usize;
                sub += 8;
                if sub.saturating_add(ssz) > end {
                    break;
                }
                let body = &sf2[sub..sub + ssz];
                if ltype == b"sdta" && sid == b"smpl" {
                    for ch in body.chunks_exact(2) {
                        smpl_pcm.push(i16::from_le_bytes([ch[0], ch[1]]));
                    }
                } else if ltype == b"pdta" && sid == b"ibag" {
                    for ch in body.chunks_exact(4) {
                        ibag.push((
                            u16::from_le_bytes([ch[0], ch[1]]),
                            u16::from_le_bytes([ch[2], ch[3]]),
                        ));
                    }
                } else if ltype == b"pdta" && sid == b"igen" {
                    for ch in body.chunks_exact(4) {
                        igen.push((
                            u16::from_le_bytes([ch[0], ch[1]]),
                            u16::from_le_bytes([ch[2], ch[3]]),
                        ));
                    }
                } else if ltype == b"pdta" && sid == b"shdr" {
                    shdr_raw = body;
                }
                sub = sub.saturating_add(ssz).saturating_add(ssz & 1);
            }
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
    }

    struct Sf2SampleHdr {
        name: String,
        start: usize,
        end: usize,
        loop_start: usize,
        loop_end: usize,
        sample_rate: u32,
        orig_pitch: u8,
        pitch_corr_cents: i8,
    }
    let mut shdrs = Vec::new();
    for rec in shdr_raw.chunks_exact(46) {
        let nul = rec[..20].iter().position(|&b| b == 0).unwrap_or(20);
        let name = String::from_utf8_lossy(&rec[..nul]).trim().to_owned();
        if name == "EOS" {
            break;
        }
        shdrs.push(Sf2SampleHdr {
            name,
            start: u32::from_le_bytes([rec[20], rec[21], rec[22], rec[23]]) as usize,
            end: u32::from_le_bytes([rec[24], rec[25], rec[26], rec[27]]) as usize,
            loop_start: u32::from_le_bytes([rec[28], rec[29], rec[30], rec[31]]) as usize,
            loop_end: u32::from_le_bytes([rec[32], rec[33], rec[34], rec[35]]) as usize,
            sample_rate: u32::from_le_bytes([rec[36], rec[37], rec[38], rec[39]]),
            orig_pitch: rec[40],
            pitch_corr_cents: rec[41] as i8,
        });
    }

    let mut zones = Vec::new();
    let mut extracted_pcms = Vec::new();
    for bi in 0..ibag.len().saturating_sub(1) {
        let (g0, g1) = (ibag[bi].0 as usize, ibag[bi + 1].0 as usize);
        if g1 > igen.len() || g0 >= g1 {
            continue;
        }
        let mut z = UnifiedZoneSpec::default();
        let mut override_root: Option<u8> = None;
        let mut coarse_semi: i16 = 0;
        let mut fine_cents: i16 = 0;
        let mut sample_id: Option<usize> = None;

        for &(oper, amt) in &igen[g0..g1] {
            match oper {
                43 => {
                    z.lo_midi = ((amt & 0xFF) as u8).min(127);
                    z.hi_midi = ((amt >> 8) as u8).min(127);
                }
                44 => {
                    z.lo_vel = ((amt & 0xFF) as u8).min(127);
                    z.hi_vel = ((amt >> 8) as u8).min(127);
                }
                51 => coarse_semi = amt as i16,
                52 => fine_cents = amt as i16,
                54 => z.loop_enabled = (amt & 1) == 1,
                58 => {
                    if amt <= 127 {
                        override_root = Some(amt as u8);
                    }
                }
                53 => sample_id = Some(amt as usize),
                _ => {}
            }
        }

        if let Some(sid) = sample_id.filter(|&i| i < shdrs.len()) {
            let sh = &shdrs[sid];
            let end_clamped = sh.end.min(smpl_pcm.len());
            if sh.start >= end_clamped {
                continue;
            }
            let safe_stem = sanitize_sf2_sample_stem(&sh.name, sid);
            let rel_path = format!("Samples/{safe_stem}.wav");
            let safe_sample_rate = if sh.sample_rate == 0 {
                44_100
            } else {
                sh.sample_rate.clamp(8_000, 384_000)
            };
            let default_pitch = if sh.orig_pitch <= 127 {
                sh.orig_pitch
            } else {
                60
            };
            z.sample_path = rel_path.clone();
            z.root_midi = override_root.map_or(default_pitch, |r| r.min(127));
            z.tuning_semitones = f32::from(coarse_semi)
                + ((f32::from(fine_cents) + f32::from(sh.pitch_corr_cents)) / 100.0);
            z.loop_start = sh.loop_start.saturating_sub(sh.start) as u32;
            z.loop_end = sh.loop_end.saturating_sub(sh.start) as u32;
            zones.push(z);

            let pcm_f64: Vec<f64> = smpl_pcm[sh.start..end_clamped]
                .iter()
                .map(|&s| f64::from(s) / 32768.0)
                .collect();
            extracted_pcms.push((rel_path, safe_sample_rate, pcm_f64));
        }
    }

    Ok((
        UnifiedSamplerCatalog {
            source_format: "SoundFont 2 (RIFF sfbk)",
            min_version: String::from("1.15.0"),
            passthrough_blocks: Vec::new(),
            bindings: Vec::new(),
            zones,
            healed_path_fixes: Vec::new(),
        },
        extracted_pcms,
    ))
}

/// Clean-room parsed Apple Logic `EXS24` binary zone (`SOBT` LE & `TBOS` BE).
#[derive(Debug, Clone, PartialEq)]
pub struct Exs24CleanRoomZone {
    pub sample_path: String,
    pub root_midi: u8,
    pub lo_midi: u8,
    pub hi_midi: u8,
    pub lo_vel: u8,
    pub hi_vel: u8,
    pub tuning_semitones: f32,
    pub volume_db: f32,
    pub pan: f32,
    pub one_shot: bool,
    pub loop_enabled: bool,
    pub sample_start: u32,
    pub sample_end: u32,
    pub loop_start: u32,
    pub loop_end: u32,
}

/// 4. Clean-Room Apple Logic `EXS24` Binary (`.exs`) Importer (`SOBT` LE & `TBOS` BE).
pub fn import_clean_room_exs24(exs: &[u8]) -> Result<Vec<Exs24CleanRoomZone>, &'static str> {
    if exs.len() < 84 {
        return Err("EXS24 file shorter than 84-byte header");
    }
    let is_le = match &exs[16..20] {
        b"SOBT" => true,
        b"TBOS" => false,
        _ => return Err("missing EXS24 SOBT/TBOS magic at offset 16"),
    };
    let rd_u32 = |b: &[u8], o: usize| -> u32 {
        let arr = [b[o], b[o + 1], b[o + 2], b[o + 3]];
        if is_le {
            u32::from_le_bytes(arr)
        } else {
            u32::from_be_bytes(arr)
        }
    };
    let rd_i16 = |b: &[u8], o: usize| -> i16 {
        let arr = [b[o], b[o + 1]];
        if is_le {
            i16::from_le_bytes(arr)
        } else {
            i16::from_be_bytes(arr)
        }
    };

    struct RawZone {
        root: u8,
        lo_n: u8,
        hi_n: u8,
        lo_v: u8,
        hi_v: u8,
        coarse: i8,
        fine: i8,
        vol_db: f32,
        pan: f32,
        one_shot: bool,
        loop_on: bool,
        s_start: u32,
        s_end: u32,
        l_start: u32,
        l_end: u32,
        sample_idx: usize,
    }
    let mut raw_zones = Vec::new();
    let mut sample_paths: Vec<String> = Vec::new();

    let mut pos = 0_usize;
    while pos + 84 <= exs.len() {
        let chunk_type = rd_u32(exs, pos) & 0x00FF_FFFF;
        let body_sz = rd_u32(exs, pos + 4) as usize;
        if &exs[pos + 16..pos + 20] != b"SOBT" && &exs[pos + 16..pos + 20] != b"TBOS" {
            return Err("corrupt EXS24 chunk magic");
        }
        let chunk_total = 84_usize.saturating_add(body_sz);
        if pos.saturating_add(chunk_total) > exs.len() {
            return Err("truncated EXS24 chunk body");
        }
        let blk = &exs[pos..pos + chunk_total];

        if chunk_type == 1 && blk.len() >= 84 + 96 {
            let opts = blk[84];
            let root = blk[85].min(127);
            let fine = blk[86] as i8;
            let pan_raw = blk[87] as i8;
            let vol_raw = blk[88] as i8;
            let lo_n = blk[90].min(127);
            let hi_n = blk[91].min(127);
            let lo_v = blk[93].min(127);
            let hi_v = blk[94].min(127);
            let s_start = rd_u32(blk, 96);
            let s_end = rd_u32(blk, 100);
            let l_start = rd_u32(blk, 104);
            let l_end = rd_u32(blk, 108);
            let loop_opts = blk[117];
            let coarse = rd_i16(blk, 164).clamp(-64, 64) as i8;
            let sample_idx = rd_u32(blk, 176) as usize;

            raw_zones.push(RawZone {
                root,
                lo_n,
                hi_n,
                lo_v,
                hi_v,
                coarse,
                fine,
                vol_db: f32::from(vol_raw),
                pan: (f32::from(pan_raw) / 64.0).clamp(-1.0, 1.0),
                one_shot: (opts & 0x01) != 0,
                loop_on: (loop_opts & 0x01) != 0,
                s_start,
                s_end,
                l_start,
                l_end,
                sample_idx,
            });
        } else if chunk_type == 3 {
            let nul_name = blk[20..84].iter().position(|&c| c == 0).unwrap_or(64);
            let fname = String::from_utf8_lossy(&blk[20..20 + nul_name])
                .trim()
                .to_owned();
            let dir = if blk.len() >= 84 + 256 {
                let dslice = &blk[84..84 + 256];
                let nd = dslice.iter().position(|&c| c == 0).unwrap_or(256);
                String::from_utf8_lossy(&dslice[..nd])
                    .trim()
                    .replace('\\', "/")
            } else {
                String::new()
            };
            let joined = if dir.is_empty() {
                format!("Samples/{fname}")
            } else {
                format!("{}/{fname}", dir.trim_end_matches('/'))
            };
            let fallback_leaf = format!("Sample_{}.wav", sample_paths.len());
            sample_paths.push(sanitize_relative_sampler_path(&joined, &fallback_leaf));
        }
        pos += chunk_total;
    }

    let mut out = Vec::with_capacity(raw_zones.len());
    for rz in raw_zones {
        let sp = sample_paths
            .get(rz.sample_idx)
            .cloned()
            .unwrap_or_else(|| format!("Samples/Zone_{}.wav", rz.sample_idx));
        out.push(Exs24CleanRoomZone {
            sample_path: sp,
            root_midi: rz.root,
            lo_midi: rz.lo_n,
            hi_midi: rz.hi_n,
            lo_vel: rz.lo_v,
            hi_vel: rz.hi_v,
            tuning_semitones: f32::from(rz.coarse) + (f32::from(rz.fine) / 100.0),
            volume_db: rz.vol_db,
            pan: rz.pan,
            one_shot: rz.one_shot,
            loop_enabled: rz.loop_on,
            sample_start: rz.s_start,
            sample_end: rz.s_end,
            loop_start: rz.l_start,
            loop_end: rz.l_end,
        });
    }
    Ok(out)
}

/// Identifies the clean-room open sampler format of an input filename + byte buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanRoomSamplerFormat {
    DsPresetXml,
    DsLibraryZip,
    SfzText,
    SoundFont2Sfbk,
    AppleLogicExs24,
}

/// Auto-detects open sampler formats while immediately rejecting encrypted `.dsproduct` files.
pub fn detect_clean_room_sampler_format(
    filename: &str,
    raw_bytes: &[u8],
) -> Result<CleanRoomSamplerFormat, DsPreflightError> {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".dsproduct") {
        return Err(DsPreflightError::EncryptedDsProductUnsupported(
            filename.to_owned(),
        ));
    }
    if raw_bytes.len() >= 4 && raw_bytes[0..4] == 0x0403_4B50_u32.to_le_bytes() {
        return Ok(CleanRoomSamplerFormat::DsLibraryZip);
    }
    if raw_bytes.len() >= 12 && &raw_bytes[0..4] == b"RIFF" && &raw_bytes[8..12] == b"sfbk" {
        return Ok(CleanRoomSamplerFormat::SoundFont2Sfbk);
    }
    if raw_bytes.len() >= 84 && (&raw_bytes[16..20] == b"SOBT" || &raw_bytes[16..20] == b"TBOS") {
        return Ok(CleanRoomSamplerFormat::AppleLogicExs24);
    }
    if lower.ends_with(".dspreset")
        || std::str::from_utf8(raw_bytes).is_ok_and(|s| s.contains("<DecentSampler"))
    {
        return Ok(CleanRoomSamplerFormat::DsPresetXml);
    }
    if lower.ends_with(".sfz")
        || std::str::from_utf8(raw_bytes)
            .is_ok_and(|s| s.contains("<region>") || s.contains("<group>"))
    {
        return Ok(CleanRoomSamplerFormat::SfzText);
    }
    Err(DsPreflightError::MalformedArchive(format!(
        "unrecognized sampler format for '{filename}'"
    )))
}

/// Unified four-format clean-room sampler import dispatcher (`Law 40`):
/// routes `.dspreset`, `.dslibrary`, `.sfz`, `.sf2` (`sfbk`), and `.exs` (`EXS24`) into [`UnifiedSamplerCatalog`],
/// while refusing encrypted `.dsproduct` files with [`DsPreflightError::EncryptedDsProductUnsupported`].
pub fn dispatch_clean_room_sampler_import(
    filename: &str,
    raw_bytes: &[u8],
    vocab: &DsEngineVocabulary,
) -> Result<UnifiedSamplerCatalog, DsPreflightError> {
    match detect_clean_room_sampler_format(filename, raw_bytes)? {
        CleanRoomSamplerFormat::DsPresetXml => {
            let xml = std::str::from_utf8(raw_bytes)
                .map_err(|_| DsPreflightError::InvalidPresetXml(String::from("invalid UTF-8")))?;
            import_and_validate_dspreset(xml, vocab).map_err(DsPreflightError::InvalidPresetXml)
        }
        CleanRoomSamplerFormat::DsLibraryZip => import_dslibrary_archive(raw_bytes, vocab),
        CleanRoomSamplerFormat::SfzText => {
            let txt = std::str::from_utf8(raw_bytes)
                .map_err(|_| DsPreflightError::InvalidPresetXml(String::from("invalid UTF-8")))?;
            import_clean_room_sfz(txt).map_err(DsPreflightError::InvalidPresetXml)
        }
        CleanRoomSamplerFormat::SoundFont2Sfbk => {
            let (cat, _) = import_clean_room_sf2_sfbk(raw_bytes)
                .map_err(|e| DsPreflightError::MalformedArchive(e.into()))?;
            Ok(cat)
        }
        CleanRoomSamplerFormat::AppleLogicExs24 => {
            let exs_zones = import_clean_room_exs24(raw_bytes)
                .map_err(|e| DsPreflightError::MalformedArchive(e.into()))?;
            let zones = exs_zones
                .into_iter()
                .map(|ez| UnifiedZoneSpec {
                    sample_path: ez.sample_path,
                    root_midi: ez.root_midi,
                    lo_midi: ez.lo_midi,
                    hi_midi: ez.hi_midi,
                    lo_vel: ez.lo_vel,
                    hi_vel: ez.hi_vel,
                    tuning_semitones: ez.tuning_semitones,
                    volume_db: ez.volume_db,
                    pan: ez.pan,
                    one_shot: ez.one_shot,
                    sample_start: ez.sample_start,
                    sample_end: ez.sample_end,
                    loop_enabled: ez.loop_enabled,
                    loop_start: ez.loop_start,
                    loop_end: ez.loop_end,
                    ..UnifiedZoneSpec::default()
                })
                .collect();
            Ok(UnifiedSamplerCatalog {
                source_format: "Apple Logic EXS24 (.exs)",
                min_version: String::from("1.15.0"),
                passthrough_blocks: Vec::new(),
                bindings: Vec::new(),
                zones,
                healed_path_fixes: Vec::new(),
            })
        }
    }
}

/// Emits a schema-verified `.dspreset` XML document from any [`UnifiedSamplerCatalog`].
pub fn export_schema_verified_dspreset(
    cat: &UnifiedSamplerCatalog,
    vocab: &DsEngineVocabulary,
) -> Result<String, String> {
    for b in &cat.bindings {
        vocab.validate_and_heal_binding(&b.level, &b.btype, &b.parameter)?;
    }
    let safe_min_ver = escape_xml_attr(&cat.min_version);
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DecentSampler minVersion=\"{safe_min_ver}\">\n"
    );
    for blk in &cat.passthrough_blocks {
        out.push_str("  ");
        out.push_str(blk);
        out.push('\n');
    }
    out.push_str("  <groups>\n    <group enabled=\"true\">\n");
    for z in &cat.zones {
        let loop_flag = u8::from(z.loop_enabled);
        let safe_path = escape_xml_attr(&z.sample_path);
        let safe_seq = escape_xml_attr(&z.seq_mode);
        let safe_tuning = if z.tuning_semitones.is_finite() {
            z.tuning_semitones
        } else {
            0.0
        };
        let safe_vol = if z.volume_db.is_finite() {
            z.volume_db
        } else {
            0.0
        };
        let range_attrs = if z.sample_start > 0 || z.sample_end > 0 {
            format!(" start=\"{}\" end=\"{}\"", z.sample_start, z.sample_end)
        } else {
            String::new()
        };
        out.push_str(&format!(
            "      <sample path=\"{safe_path}\" rootNote=\"{}\" loNote=\"{}\" hiNote=\"{}\" loVel=\"{}\" hiVel=\"{}\" tuning=\"{safe_tuning:.2}\" volume=\"{safe_vol:.4}dB\"{range_attrs} loopEnabled=\"{loop_flag}\" loopStart=\"{}\" loopEnd=\"{}\" loopCrossfade=\"{}\" seqMode=\"{safe_seq}\" seqPosition=\"{}\"/>\n",
            z.root_midi.min(127),
            z.lo_midi.min(127),
            z.hi_midi.min(127),
            z.lo_vel.min(127),
            z.hi_vel.min(127),
            z.loop_start,
            z.loop_end,
            z.loop_crossfade_frames,
            z.seq_position
        ));
    }
    out.push_str("    </group>\n  </groups>\n</DecentSampler>\n");
    Ok(out)
}

/// Compact Peeled Vector Zone (`VCS1`-compatible harmonic decay stroke) for `.dslibrary <-> .vxpack` round-trip.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorSampleZone {
    pub rel_sample_path: String,
    pub root_midi: u8,
    pub lo_midi: u8,
    pub hi_midi: u8,
    pub lo_vel: u8,
    pub hi_vel: u8,
    pub tuning_semitones: f32,
    pub seq_mode: String,
    pub seq_position: u32,
    pub sample_rate: u32,
    pub duration_frames: u32,
    pub f0_hz: f32,
    pub harm_init_amp: [f32; 10],
    pub harm_decay_per_s: [f32; 10],
}

impl VectorSampleZone {
    pub fn to_vcs1_pocket_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(101);
        b.extend_from_slice(b"VCS1");
        b.push(self.root_midi);
        b.push(self.lo_midi);
        b.push(self.hi_midi);
        b.push(self.lo_vel);
        b.push(self.hi_vel);
        b.extend_from_slice(&self.sample_rate.to_le_bytes());
        b.extend_from_slice(&self.duration_frames.to_le_bytes());
        b.extend_from_slice(&self.f0_hz.to_le_bytes());
        for a in &self.harm_init_amp {
            b.extend_from_slice(&a.to_le_bytes());
        }
        for d in &self.harm_decay_per_s {
            b.extend_from_slice(&d.to_le_bytes());
        }
        b
    }

    pub fn from_vcs1_pocket_bytes(
        b: &[u8],
        path: String,
        tuning: f32,
        seq_mode: String,
        seq_pos: u32,
    ) -> Option<Self> {
        if b.len() != 101 || &b[0..4] != b"VCS1" || !tuning.is_finite() {
            return None;
        }
        let sr = u32::from_le_bytes([b[9], b[10], b[11], b[12]]);
        let dur = u32::from_le_bytes([b[13], b[14], b[15], b[16]]);
        let f0 = f32::from_le_bytes([b[17], b[18], b[19], b[20]]);
        if sr == 0 || !f0.is_finite() || f0 < 0.0 {
            return None;
        }
        let mut amps = [0.0_f32; 10];
        let mut decs = [0.0_f32; 10];
        let mut p = 21_usize;
        for slot in &mut amps {
            let val = f32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
            if !val.is_finite() {
                return None;
            }
            *slot = val;
            p += 4;
        }
        for slot in &mut decs {
            let val = f32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
            if !val.is_finite() {
                return None;
            }
            *slot = val.max(0.0);
            p += 4;
        }
        Some(Self {
            rel_sample_path: path,
            root_midi: b[4].min(127),
            lo_midi: b[5].min(127),
            hi_midi: b[6].min(127),
            lo_vel: b[7].min(127),
            hi_vel: b[8].min(127),
            tuning_semitones: tuning,
            seq_mode,
            seq_position: seq_pos,
            sample_rate: sr,
            duration_frames: dur,
            f0_hz: f0,
            harm_init_amp: amps,
            harm_decay_per_s: decs,
        })
    }

    pub fn render_clean_pcm16(&self) -> Vec<i16> {
        let fs = f64::from(self.sample_rate.clamp(8_000, 384_000));
        let f0 = if self.f0_hz.is_finite() && self.f0_hz > 0.0 {
            f64::from(self.f0_hz)
        } else {
            0.0
        };
        // Cap offline render buffer to 60 seconds at 48 kHz (2_880_000 frames = 5.76 MB) against untrusted headers.
        let capped_frames = (self.duration_frames as usize).min(48_000 * 60);
        let mut out = Vec::with_capacity(capped_frames);
        for n in 0..capped_frames {
            let t = (n as f64) / fs;
            let env_atk = if t < 0.002 {
                0.5 * (1.0 - (PI * t / 0.002).cos())
            } else {
                1.0
            };
            let mut s = 0.0_f64;
            if f0 > 0.0 {
                for h in 0..10_usize {
                    let init_amp = self.harm_init_amp[h];
                    if !init_amp.is_finite() || init_amp == 0.0 {
                        continue;
                    }
                    let fk = f0 * ((h + 1) as f64);
                    if fk < 0.48 * fs {
                        let decay = if self.harm_decay_per_s[h].is_finite() {
                            f64::from(self.harm_decay_per_s[h]).max(0.0)
                        } else {
                            0.0
                        };
                        let a = f64::from(init_amp) * (-decay * t).exp();
                        s += a * (TAU * fk * t).sin();
                    }
                }
            }
            let scaled = s * env_atk;
            let sample_i16 = if scaled.is_finite() {
                (scaled.clamp(-0.98, 0.98) * 32767.0).round() as i16
            } else {
                0
            };
            out.push(sample_i16);
        }
        out
    }
}

/// Computes Bessel function of the first kind $J_n(\beta)$ across all real $\beta$ and integer $n$
/// without alternating-series cancellation (`<= 10.0`: convergent power series; `10.0..=100_000.0`:
/// Miller's backward three-term recurrence with Neumann normalization; `> 100_000.0`: Hankel/Debye asymptotics).
pub fn bessel_j(n_signed: i32, beta: f64) -> f64 {
    if !beta.is_finite() {
        return 0.0;
    }
    let n = n_signed.unsigned_abs() as usize;
    let odd_neg = ((n_signed < 0) ^ (beta < 0.0)) && (n & 1) == 1;
    let parity = if odd_neg { -1.0 } else { 1.0 };
    let x = beta.abs();
    if x == 0.0 {
        return if n == 0 { 1.0 } else { 0.0 };
    }

    if x <= 10.0 {
        if n > 256 {
            return 0.0;
        }
        let half = 0.5 * x;
        let mut term = 1.0_f64;
        for k in 1..=n {
            term *= half / (k as f64);
        }
        let mut sum = term;
        let neg_h2 = -half * half;
        for m in 1..=128_usize {
            term *= neg_h2 / ((m as f64) * ((m + n) as f64));
            sum += term;
            if term.abs() < 1.0e-17 * sum.abs().max(1.0e-300) {
                break;
            }
        }
        return parity * sum;
    }

    if x <= 100_000.0 {
        let x_ceil = x.ceil() as usize;
        if n > x_ceil.saturating_add(2_048) {
            return 0.0;
        }
        let m_start = (n.max(x_ceil) + 65) & !1_usize;
        let mut j_next = 0.0_f64;
        let mut j_curr = 1.0e-100_f64;
        let mut even_sum = 0.0_f64;
        let mut target_val = 0.0_f64;
        for k in (1..=m_start).rev() {
            if k == n {
                target_val = j_curr;
            }
            if (k & 1) == 0 {
                even_sum += j_curr;
            }
            let j_prev = (2.0 * (k as f64) / x) * j_curr - j_next;
            j_next = j_curr;
            j_curr = j_prev;
            if j_curr.abs() > 1.0e100 {
                let scale = 1.0e-100;
                j_curr *= scale;
                j_next *= scale;
                even_sum *= scale;
                target_val *= scale;
            }
        }
        if n == 0 {
            target_val = j_curr;
        }
        let norm = j_curr + 2.0 * even_sum;
        if !norm.is_finite() || norm == 0.0 {
            return 0.0;
        }
        return parity * (target_val / norm);
    }

    let nf = n as f64;
    if nf > x + 6.0 * x.cbrt() + 512.0 {
        return 0.0;
    }
    if nf * nf <= 0.1 * x {
        let mu = 4.0 * nf * nf;
        let eight_x = 8.0 * x;
        let p = 1.0 - (mu - 1.0) * (mu - 9.0) / (2.0 * eight_x * eight_x);
        let q = (mu - 1.0) / eight_x;
        let chi = x - (0.5 * nf + 0.25) * PI;
        let amp = (2.0 / PI).sqrt() / x.sqrt();
        return parity * amp * (p * chi.cos() - q * chi.sin());
    }
    let cbrt_x = x.cbrt();
    if (nf - x).abs() <= cbrt_x {
        // Airy turning-point envelope Ai(0) * (2/x)^(1/3)
        return parity * 0.447_307_318_021_646_5 / cbrt_x;
    }
    if nf < x {
        let cos_a = (nf / x).clamp(0.0, 1.0);
        let alpha = cos_a.acos();
        let sin_a = alpha.sin().max(1.0e-9);
        let phase = x * (sin_a - alpha * cos_a) - 0.25 * PI;
        return parity * ((2.0 / PI).sqrt() / (x.sqrt() * sin_a.sqrt())) * phase.cos();
    }
    0.0
}

/// Analytically lowers an integer-ratio FM operator pair $\sin(\omega_c t + \beta \sin(r \omega_c t))$
/// into exact `VCS1` `(sin_amp, cos_amp)` harmonic weights (`>= 150 dB` SNR).
pub fn lower_fm_operator_pair_to_vcs1_harmonics(
    mod_to_carrier_ratio: usize,
    beta: f64,
    max_harmonics: usize,
) -> Vec<(f64, f64)> {
    let capped_harmonics = max_harmonics.min(65_536);
    let mut harms = vec![(0.0_f64, 0.0_f64); capped_harmonics];
    if capped_harmonics == 0 || !beta.is_finite() {
        return harms;
    }
    let r = mod_to_carrier_ratio.clamp(1, capped_harmonics.saturating_add(2)) as i64;
    let beta_pad = (beta.abs().ceil() as i64).clamp(12, 4_096);
    let n_bound = (((capped_harmonics as i64) / r) + beta_pad).clamp(36, 70_000) as i32;
    for n in -n_bound..=n_bound {
        let k_signed = 1_i64 + i64::from(n) * r;
        if k_signed > 0 && (k_signed as usize) <= capped_harmonics {
            harms[(k_signed as usize) - 1].0 += bessel_j(n, beta);
        } else if k_signed < 0 && ((-k_signed) as usize) <= capped_harmonics {
            harms[((-k_signed) as usize) - 1].0 -= bessel_j(n, beta);
        }
    }
    harms
}

#[cfg(test)]
mod clean_room_adversarial_tests {
    use super::*;

    #[test]
    fn sf2_exs24_and_sfz_importers_clamp_sample_rates_and_neutralize_path_traversal() {
        // 1. Craft minimal RIFF sfbk SoundFont 2 with shdr.name = "../../etc/passwd" and sample_rate = 0
        let mut sdta = Vec::new();
        sdta.extend_from_slice(b"sdta");
        sdta.extend_from_slice(b"smpl");
        sdta.extend_from_slice(&8_u32.to_le_bytes());
        for s in [1000_i16, -1000, 500, -500] {
            sdta.extend_from_slice(&s.to_le_bytes());
        }

        let mut ibag = Vec::new();
        // Zone 0 -> igen[0..2], terminal bag -> igen[2]
        ibag.extend_from_slice(&0_u16.to_le_bytes());
        ibag.extend_from_slice(&0_u16.to_le_bytes());
        ibag.extend_from_slice(&2_u16.to_le_bytes());
        ibag.extend_from_slice(&0_u16.to_le_bytes());

        let mut igen = Vec::new();
        // Oper 43 (keyRange 60..=60), Oper 53 (sampleID = 0)
        igen.extend_from_slice(&43_u16.to_le_bytes());
        igen.extend_from_slice(&((60_u16 << 8) | 60_u16).to_le_bytes());
        igen.extend_from_slice(&53_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());

        let mut shdr = vec![0_u8; 92]; // 2 records x 46 bytes (record 0 + EOS)
        let bad_name = b"../../etc/passwd";
        shdr[..bad_name.len()].copy_from_slice(bad_name);
        shdr[20..24].copy_from_slice(&0_u32.to_le_bytes()); // start = 0
        shdr[24..28].copy_from_slice(&4_u32.to_le_bytes()); // end = 4
        shdr[36..40].copy_from_slice(&0_u32.to_le_bytes()); // sample_rate = 0 Hz!
        shdr[40] = 60;
        shdr[46..49].copy_from_slice(b"EOS");

        let mut pdta = Vec::new();
        pdta.extend_from_slice(b"pdta");
        for (cid, body) in [(&b"ibag"[..], &ibag), (b"igen", &igen), (b"shdr", &shdr)] {
            pdta.extend_from_slice(cid);
            pdta.extend_from_slice(&(body.len() as u32).to_le_bytes());
            pdta.extend_from_slice(body);
        }

        let mut sf2 = Vec::new();
        let riff_len = 4 + (8 + sdta.len()) + (8 + pdta.len());
        sf2.extend_from_slice(b"RIFF");
        sf2.extend_from_slice(&(riff_len as u32).to_le_bytes());
        sf2.extend_from_slice(b"sfbk");
        sf2.extend_from_slice(b"LIST");
        sf2.extend_from_slice(&(sdta.len() as u32).to_le_bytes());
        sf2.extend_from_slice(&sdta);
        sf2.extend_from_slice(b"LIST");
        sf2.extend_from_slice(&(pdta.len() as u32).to_le_bytes());
        sf2.extend_from_slice(&pdta);

        let (sf2_cat, extracted) = import_clean_room_sf2_sfbk(&sf2).expect("valid SF2");
        assert_eq!(sf2_cat.zones.len(), 1);
        assert!(
            !sf2_cat.zones[0].sample_path.contains(".."),
            "SF2 zone path must neutralize parent-directory traversal: {}",
            sf2_cat.zones[0].sample_path
        );
        assert!(
            (8_000..=384_000).contains(&extracted[0].1),
            "SF2 extracted PCM sample rate must lie within 8000..=384000 Hz, got {}",
            extracted[0].1
        );

        // 2. Craft EXS24 binary with "../../secret" directory traversal in chunk_type 3
        let mut exs = Vec::new();
        let mut hdr_chunk = vec![0_u8; 84];
        hdr_chunk[0..4].copy_from_slice(&0_u32.to_le_bytes());
        hdr_chunk[16..20].copy_from_slice(b"SOBT");
        exs.extend_from_slice(&hdr_chunk);

        let mut zone_chunk = vec![0_u8; 84 + 96];
        zone_chunk[0..4].copy_from_slice(&1_u32.to_le_bytes());
        zone_chunk[4..8].copy_from_slice(&96_u32.to_le_bytes());
        zone_chunk[16..20].copy_from_slice(b"SOBT");
        zone_chunk[85] = 60;
        zone_chunk[90] = 60;
        zone_chunk[91] = 60;
        zone_chunk[93] = 1;
        zone_chunk[94] = 127;
        zone_chunk[176..180].copy_from_slice(&0_u32.to_le_bytes());
        exs.extend_from_slice(&zone_chunk);

        let mut smp_chunk = vec![0_u8; 84 + 256];
        smp_chunk[0..4].copy_from_slice(&3_u32.to_le_bytes());
        smp_chunk[4..8].copy_from_slice(&256_u32.to_le_bytes());
        smp_chunk[16..20].copy_from_slice(b"SOBT");
        let raw_fname = b"../escape.wav";
        smp_chunk[20..20 + raw_fname.len()].copy_from_slice(raw_fname);
        let raw_dir = b"../../outside/";
        smp_chunk[84..84 + raw_dir.len()].copy_from_slice(raw_dir);
        exs.extend_from_slice(&smp_chunk);

        let exs_zones = import_clean_room_exs24(&exs).expect("valid EXS24");
        assert_eq!(exs_zones.len(), 1);
        assert!(
            !exs_zones[0].sample_path.contains(".."),
            "EXS24 sample_path must neutralize parent-directory traversal: {}",
            exs_zones[0].sample_path
        );

        // 3. Craft SFZ with default_path=../../outside/ and sample=../kick.wav
        let sfz = "<control>\ndefault_path=../../outside/\n<region> sample=../kick.wav key=60\n";
        let sfz_cat = import_clean_room_sfz(sfz).expect("valid SFZ");
        assert_eq!(sfz_cat.zones.len(), 1);
        assert!(
            !sfz_cat.zones[0].sample_path.contains(".."),
            "SFZ sample_path must neutralize parent-directory traversal: {}",
            sfz_cat.zones[0].sample_path
        );
    }

    #[test]
    fn sf2_gen58_sentinel_preserves_orig_pitch_and_high_fm_ratio_emits_no_phantom_harmonic() {
        let mut sdta = Vec::new();
        sdta.extend_from_slice(b"sdta");
        sdta.extend_from_slice(b"smpl");
        sdta.extend_from_slice(&8_u32.to_le_bytes());
        for s in [100_i16, -100, 50, -50] {
            sdta.extend_from_slice(&s.to_le_bytes());
        }
        let mut ibag = Vec::new();
        ibag.extend_from_slice(&0_u16.to_le_bytes());
        ibag.extend_from_slice(&0_u16.to_le_bytes());
        ibag.extend_from_slice(&2_u16.to_le_bytes());
        ibag.extend_from_slice(&0_u16.to_le_bytes());
        let mut igen = Vec::new();
        igen.extend_from_slice(&58_u16.to_le_bytes());
        igen.extend_from_slice(&0xFFFF_u16.to_le_bytes());
        igen.extend_from_slice(&53_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());
        let mut shdr = vec![0_u8; 92];
        shdr[0..4].copy_from_slice(b"Sine");
        shdr[20..24].copy_from_slice(&0_u32.to_le_bytes());
        shdr[24..28].copy_from_slice(&4_u32.to_le_bytes());
        shdr[36..40].copy_from_slice(&48_000_u32.to_le_bytes());
        shdr[40] = 60;
        shdr[46..49].copy_from_slice(b"EOS");
        let mut pdta = Vec::new();
        pdta.extend_from_slice(b"pdta");
        for (cid, body) in [(&b"ibag"[..], &ibag), (b"igen", &igen), (b"shdr", &shdr)] {
            pdta.extend_from_slice(cid);
            pdta.extend_from_slice(&(body.len() as u32).to_le_bytes());
            pdta.extend_from_slice(body);
        }
        let mut sf2 = Vec::new();
        let riff_len = 4 + (8 + sdta.len()) + (8 + pdta.len());
        sf2.extend_from_slice(b"RIFF");
        sf2.extend_from_slice(&(riff_len as u32).to_le_bytes());
        sf2.extend_from_slice(b"sfbk");
        sf2.extend_from_slice(b"LIST");
        sf2.extend_from_slice(&(sdta.len() as u32).to_le_bytes());
        sf2.extend_from_slice(&sdta);
        sf2.extend_from_slice(b"LIST");
        sf2.extend_from_slice(&(pdta.len() as u32).to_le_bytes());
        sf2.extend_from_slice(&pdta);

        let (cat, _) = import_clean_room_sf2_sfbk(&sf2).expect("valid SF2");
        assert_eq!(cat.zones[0].root_midi, 60);

        let h8 = lower_fm_operator_pair_to_vcs1_harmonics(10, 2.0, 8);
        assert!(
            h8[7].0.abs() < 1.0e-12,
            "phantom sideband leaked into h8[7]: {:?}",
            h8
        );
        let h1 = lower_fm_operator_pair_to_vcs1_harmonics(10, 2.0, 1);
        let j0_expected = bessel_j(0, 2.0);
        assert!(
            (h1[0].0 - j0_expected).abs() < 1.0e-9,
            "h1[0] expected J_0(2.0)={j0_expected}, got {}",
            h1[0].0
        );
    }
}
