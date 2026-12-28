// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Clean-room four-format sampler lowering (`Law 40`):
//! - Pure-Rust PKZIP `STORE` `.dslibrary` / `.vcpack` reader & writer (`crc32_ieee`).
//! - `DecentSamples/DecentSampler-schema` (`MIT`) `DsEngineVocabulary` validator & Levenshtein typo healer.
//! - Mandatory DRM respect guard (`DsPreflightError::EncryptedDsProductUnsupported`) refusing `.dsproduct`.
//! - 5-attribute + `irFile`/`file` Linux/macOS case-mismatch healer, RIFF `cue ` slice & `smpl` loop extractor,
//!   trigonometric equal-power loop crossfade, and `.dssnapshot` preset state emitter.
//! - Clean-room importers for `.dspreset`/`.dslibrary`, `.sfz`, `SoundFont 2` `.sf2` (`sfbk`), and `EXS24` `.exs`.
//! - Closed-form Jacobi-Anger Bessel $J_n(\beta)$ FM operator lowering (`>= 150 dB` SNR).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

use crate::containers::crc32_ieee;

/// Fallible pure-safe-Rust PKZIP (`STORE` method 0 with IEEE `CRC-32`) writer validating all `u16`/`u32` bounds.
pub fn try_write_pkzip_store(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, &'static str> {
    let entry_count =
        u16::try_from(entries.len()).map_err(|_| "PKZIP entry count exceeds u16::MAX")?;
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data) in entries {
        let name_b = name.as_bytes();
        let name_len =
            u16::try_from(name_b.len()).map_err(|_| "PKZIP entry path exceeds u16::MAX bytes")?;
        let size =
            u32::try_from(data.len()).map_err(|_| "PKZIP entry payload exceeds u32::MAX bytes")?;
        let local_offset = u32::try_from(out.len())
            .map_err(|_| "PKZIP local header offset exceeds u32::MAX bytes")?;
        let crc = crc32_ieee(data);

        // Local file header (0x04034b50)
        out.extend_from_slice(&0x0403_4B50_u32.to_le_bytes());
        out.extend_from_slice(&20_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes()); // STORE
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);

        // Central directory header (0x02014b50)
        central.extend_from_slice(&0x0201_4B50_u32.to_le_bytes());
        central.extend_from_slice(&20_u16.to_le_bytes());
        central.extend_from_slice(&20_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u32.to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let cd_offset = u32::try_from(out.len())
        .map_err(|_| "PKZIP central directory offset exceeds u32::MAX bytes")?;
    let cd_size = u32::try_from(central.len())
        .map_err(|_| "PKZIP central directory size exceeds u32::MAX bytes")?;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    Ok(out)
}

/// Writes a pure-safe-Rust PKZIP (`STORE` method 0 with IEEE `CRC-32`) archive for `.dslibrary` / `.vcpack`.
/// Entries or archive totals exceeding standard 32-bit PKZIP limits are omitted rather than wrapping `u16`/`u32` headers.
pub fn write_pkzip_store(entries: &[(&str, &[u8])]) -> Vec<u8> {
    if let Ok(archive) = try_write_pkzip_store(entries) {
        return archive;
    }
    let mut bounded: Vec<(&str, &[u8])> = Vec::new();
    let mut approx_offset = 0_usize;
    let mut approx_cd = 0_usize;
    for &(name, data) in entries {
        if bounded.len() >= usize::from(u16::MAX) {
            break;
        }
        if u16::try_from(name.len()).is_err() || u32::try_from(data.len()).is_err() {
            continue;
        }
        let next_offset = approx_offset
            .saturating_add(30)
            .saturating_add(name.len())
            .saturating_add(data.len());
        let next_cd = approx_cd.saturating_add(46).saturating_add(name.len());
        if u32::try_from(approx_offset).is_err()
            || u32::try_from(next_offset).is_err()
            || u32::try_from(next_cd).is_err()
        {
            break;
        }
        bounded.push((name, data));
        approx_offset = next_offset;
        approx_cd = next_cd;
    }
    try_write_pkzip_store(&bounded).unwrap_or_else(|_| {
        let mut empty = Vec::with_capacity(22);
        empty.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
        empty.extend_from_slice(&[0_u8; 18]);
        empty
    })
}

/// Reads a PKZIP `STORE` archive and verifies every entry's IEEE `CRC-32` digest.
pub fn read_pkzip_store(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, &'static str> {
    let mut pos = 0_usize;
    let mut files = Vec::new();
    while pos + 4 <= zip.len() {
        let sig = u32::from_le_bytes([zip[pos], zip[pos + 1], zip[pos + 2], zip[pos + 3]]);
        if sig == 0x0201_4B50 || sig == 0x0605_4B50 {
            break;
        }
        if sig != 0x0403_4B50 || pos + 30 > zip.len() {
            return Err("invalid PKZIP local header");
        }
        let method = u16::from_le_bytes([zip[pos + 8], zip[pos + 9]]);
        if method != 0 {
            return Err("unsupported PKZIP compression method (expected STORE method 0)");
        }
        let crc_expect =
            u32::from_le_bytes([zip[pos + 14], zip[pos + 15], zip[pos + 16], zip[pos + 17]]);
        let comp_sz =
            u32::from_le_bytes([zip[pos + 18], zip[pos + 19], zip[pos + 20], zip[pos + 21]])
                as usize;
        let name_len = u16::from_le_bytes([zip[pos + 26], zip[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([zip[pos + 28], zip[pos + 29]]) as usize;
        let data_start = pos
            .saturating_add(30)
            .saturating_add(name_len)
            .saturating_add(extra_len);
        if data_start.saturating_add(comp_sz) > zip.len() {
            return Err("truncated PKZIP entry");
        }
        let name = std::str::from_utf8(&zip[pos + 30..pos + 30 + name_len])
            .map_err(|_| "non-UTF-8 archive path")?
            .replace('\\', "/");
        let payload = zip[data_start..data_start + comp_sz].to_vec();
        if crc32_ieee(&payload) != crc_expect {
            return Err("PKZIP CRC-32 mismatch");
        }
        files.push((name, payload));
        pos = data_start + comp_sz;
    }
    Ok(files)
}

/// Computes the Levenshtein edit distance between two ASCII parameter identifiers.
pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.is_empty() {
        return bb.len();
    }
    if bb.is_empty() {
        return ab.len();
    }
    let mut prev: Vec<usize> = (0..=bb.len()).collect();
    let mut curr = vec![0_usize; bb.len() + 1];
    for (i, &ca) in ab.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in bb.iter().enumerate() {
            let cost = usize::from(!ca.eq_ignore_ascii_case(&cb));
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bb.len()]
}

/// Clean-room validator for `DecentSamples/DecentSampler-schema` (`MIT`):
/// covers all 8 binding levels, 14 binding/control types, 4 sequence modes, engine parameters,
/// official suggestion aliases, and Levenshtein (`<= 2` edits) typo healing.
#[derive(Debug, Clone)]
pub struct DsEngineVocabulary {
    pub engine_version: String,
    pub levels: BTreeSet<String>,
    pub types: BTreeSet<String>,
    pub parameters: BTreeSet<String>,
    pub seq_modes: BTreeSet<String>,
    pub suggest_levels: BTreeMap<String, String>,
    pub suggest_types: BTreeMap<String, String>,
    pub suggest_params: BTreeMap<String, String>,
}

fn parse_json_escaped_string(src: &str) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    if bytes.first().copied() != Some(b'"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = src[1..].char_indices();
    while let Some((off, ch)) = chars.next() {
        match ch {
            '"' => return Some((out, 1 + off + 1)),
            '\\' => {
                let (_, esc) = chars.next()?;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let mut hex = String::with_capacity(4);
                        for _ in 0..4 {
                            let (_, hc) = chars.next()?;
                            hex.push(hc);
                        }
                        if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                            if let Some(decoded) = char::from_u32(cp) {
                                out.push(decoded);
                            }
                        }
                    }
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }
    None
}

fn find_json_key_value_offset(src: &str, target_key: &str) -> Option<usize> {
    let mut idx = 0_usize;
    let bytes = src.as_bytes();
    while idx < bytes.len() {
        if bytes[idx] == b'"' {
            let (parsed, consumed) = parse_json_escaped_string(&src[idx..])?;
            let after_str = idx + consumed;
            let trimmed = src[after_str..].trim_start();
            let ws_len = src[after_str..].len() - trimmed.len();
            if parsed == target_key && trimmed.starts_with(':') {
                return Some(after_str + ws_len + 1);
            }
            idx = after_str;
        } else {
            idx += 1;
        }
    }
    None
}

fn find_matching_json_block(src: &str, open_ch: u8, close_ch: u8) -> Option<&str> {
    let trimmed = src.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.first().copied() != Some(open_ch) {
        return None;
    }
    let mut depth = 0_usize;
    let mut idx = 0_usize;
    while idx < bytes.len() {
        let b = bytes[idx];
        if b == b'"' {
            let (_, consumed) = parse_json_escaped_string(&trimmed[idx..])?;
            idx += consumed;
            continue;
        }
        if b == open_ch {
            depth += 1;
        } else if b == close_ch {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(&trimmed[1..idx]);
            }
        }
        idx += 1;
    }
    None
}

fn extract_json_string_array(src: &str, key: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(val_off) = find_json_key_value_offset(src, key) else {
        return out;
    };
    let Some(inner) = find_matching_json_block(&src[val_off..], b'[', b']') else {
        return out;
    };
    let mut idx = 0_usize;
    let bytes = inner.as_bytes();
    while idx < bytes.len() {
        if bytes[idx] == b'"' {
            let Some((val, consumed)) = parse_json_escaped_string(&inner[idx..]) else {
                break;
            };
            out.insert(val);
            idx += consumed;
        } else {
            idx += 1;
        }
    }
    out
}

fn extract_json_string_map(src: &str, parent_key: &str, map_key: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(parent_off) = find_json_key_value_offset(src, parent_key) else {
        return out;
    };
    let Some(parent_body) = find_matching_json_block(&src[parent_off..], b'{', b'}') else {
        return out;
    };
    let Some(map_off) = find_json_key_value_offset(parent_body, map_key) else {
        return out;
    };
    let Some(inner) = find_matching_json_block(&parent_body[map_off..], b'{', b'}') else {
        return out;
    };
    let mut idx = 0_usize;
    let bytes = inner.as_bytes();
    while idx < bytes.len() {
        if bytes[idx] == b'"' {
            let Some((k_str, k_len)) = parse_json_escaped_string(&inner[idx..]) else {
                break;
            };
            idx += k_len;
            while idx < bytes.len() && (bytes[idx].is_ascii_whitespace() || bytes[idx] == b':') {
                idx += 1;
            }
            if idx >= bytes.len() || bytes[idx] != b'"' {
                break;
            }
            let Some((v_str, v_len)) = parse_json_escaped_string(&inner[idx..]) else {
                break;
            };
            out.insert(k_str, v_str);
            idx += v_len;
        } else {
            idx += 1;
        }
    }
    out
}

impl Default for DsEngineVocabulary {
    fn default() -> Self {
        Self::default_embedded()
    }
}

impl DsEngineVocabulary {
    /// Builds a self-contained embedded `MIT`-schema vocabulary (`8` levels, `14` types, `4` seqModes,
    /// core parameters, and legacy suggestion maps) so standalone offline callers need zero external files.
    pub fn default_embedded() -> Self {
        let levels = [
            "instrument",
            "group",
            "tag",
            "effect",
            "bus",
            "modulator",
            "ui",
            "midi",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        let types = [
            "amp",
            "control",
            "effect",
            "filter",
            "general",
            "modulator",
            "note_sequence",
            "ui",
            "knob",
            "labeled-knob",
            "slider",
            "button",
            "menu",
            "label",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        let seq_modes = ["always", "random", "true_random", "round_robin"]
            .into_iter()
            .map(String::from)
            .collect();

        let parameters = [
            "AMP_VOLUME",
            "PAN",
            "GLOBAL_TUNING",
            "GLOBAL_TRANSPOSE",
            "GROUP_TUNING",
            "ENABLED",
            "GROUP_ENABLED",
            "TAG_ENABLED",
            "ENV_ATTACK",
            "ENV_DECAY",
            "ENV_SUSTAIN",
            "ENV_RELEASE",
            "ENV_ATTACK_CURVE",
            "ENV_DECAY_CURVE",
            "ENV_RELEASE_CURVE",
            "FX_WET_LEVEL",
            "FX_DRY_LEVEL",
            "FX_ROOM_SIZE",
            "FX_DAMPING",
            "FX_DELAY_TIME",
            "FX_FEEDBACK",
            "FX_FILTER_FREQUENCY",
            "FX_FILTER_RESONANCE",
            "FX_DRIVE",
            "FX_MIX",
            "FX_IR_FILE",
            "FX_CHORUS_DEPTH",
            "FX_CHORUS_RATE",
            "FX_PHASER_RATE",
            "FX_REVERB_WET_LEVEL",
            "VALUE",
            "VISIBLE",
            "X",
            "Y",
            "SAMPLE_START",
            "SAMPLE_END",
            "LOOP_START",
            "LOOP_END",
            "LOOP_CROSSFADE",
            "MOD_AMOUNT",
            "LFO_FREQUENCY",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        let mut suggest_levels = BTreeMap::new();
        suggest_levels.insert(String::from("global"), String::from("instrument"));
        suggest_levels.insert(String::from("groups"), String::from("group"));

        let mut suggest_types = BTreeMap::new();
        suggest_types.insert(String::from("knob"), String::from("control"));
        suggest_types.insert(String::from("amp_env"), String::from("amp"));

        let mut suggest_params = BTreeMap::new();
        suggest_params.insert(String::from("GROUP_VOLUME"), String::from("AMP_VOLUME"));
        suggest_params.insert(String::from("VOLUME"), String::from("AMP_VOLUME"));
        suggest_params.insert(String::from("CUTOFF"), String::from("FX_FILTER_FREQUENCY"));
        suggest_params.insert(
            String::from("RESONANCE"),
            String::from("FX_FILTER_RESONANCE"),
        );

        Self {
            engine_version: String::from("1.48.0"),
            levels,
            types,
            parameters,
            seq_modes,
            suggest_levels,
            suggest_types,
            suggest_params,
        }
    }

    /// Parses an external `DecentSamples/DecentSampler-schema/engine-vocabulary.json` (`MIT`) document.
    pub fn from_mit_json(json_text: &str) -> Self {
        let mut base = Self::default_embedded();
        if let Some(v_off) = find_json_key_value_offset(json_text, "version") {
            let trimmed = json_text[v_off..].trim_start();
            if let Some((ver, _)) = parse_json_escaped_string(trimmed) {
                base.engine_version = ver;
            }
        }
        let parsed_levels = extract_json_string_array(json_text, "levels");
        if !parsed_levels.is_empty() {
            base.levels = parsed_levels;
        }
        let parsed_types = extract_json_string_array(json_text, "types");
        if !parsed_types.is_empty() {
            base.types = parsed_types;
        }
        let parsed_params = extract_json_string_array(json_text, "parameters");
        if !parsed_params.is_empty() {
            base.parameters = parsed_params;
        }
        let parsed_seq = extract_json_string_array(json_text, "seqModes");
        if !parsed_seq.is_empty() {
            base.seq_modes = parsed_seq;
        }
        for (k, v) in extract_json_string_map(json_text, "suggestions", "levels") {
            base.suggest_levels.insert(k, v);
        }
        for (k, v) in extract_json_string_map(json_text, "suggestions", "types") {
            base.suggest_types.insert(k, v);
        }
        for (k, v) in extract_json_string_map(json_text, "suggestions", "parameters") {
            base.suggest_params.insert(k, v);
        }
        base
    }

    fn nearest_suggestion<'a>(target: &str, vocab_set: &'a BTreeSet<String>) -> Option<&'a str> {
        let mut best: Option<(&'a str, usize)> = None;
        for cand in vocab_set {
            let d = levenshtein_distance(target, cand);
            if d <= 2 && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((cand.as_str(), d));
            }
        }
        best.map(|(s, _)| s)
    }

    /// Validates `(level, type, parameter)` and auto-heals legacy aliases or `<= 2`-edit typos.
    pub fn validate_and_heal_binding(
        &self,
        level: &str,
        btype: &str,
        param: &str,
    ) -> Result<(String, String, String, Vec<String>), String> {
        let mut notes = Vec::new();

        let healed_level = if let Some(rep) = self.suggest_levels.get(level) {
            if !self.levels.contains(level) {
                notes.push(format!("healed level '{level}' -> '{rep}'"));
                rep.clone()
            } else {
                level.to_owned()
            }
        } else if self.levels.contains(level) {
            level.to_owned()
        } else if let Some(near) = Self::nearest_suggestion(level, &self.levels) {
            notes.push(format!("healed typo level '{level}' -> '{near}'"));
            near.to_owned()
        } else {
            return Err(format!("unknown DecentSampler binding level '{level}'"));
        };

        let healed_type = if let Some(rep) = self.suggest_types.get(btype) {
            if btype == "knob" || !self.types.contains(btype) {
                notes.push(format!("healed type '{btype}' -> '{rep}'"));
                rep.clone()
            } else {
                btype.to_owned()
            }
        } else if self.types.contains(btype) {
            btype.to_owned()
        } else if let Some(near) = Self::nearest_suggestion(btype, &self.types) {
            notes.push(format!("healed typo type '{btype}' -> '{near}'"));
            near.to_owned()
        } else {
            return Err(format!("unknown DecentSampler binding type '{btype}'"));
        };

        let healed_param = if self.parameters.contains(param) {
            param.to_owned()
        } else if let Some(rep) = self.suggest_params.get(param) {
            notes.push(format!("healed parameter '{param}' -> '{rep}'"));
            rep.clone()
        } else if let Some(near) = Self::nearest_suggestion(param, &self.parameters) {
            notes.push(format!("healed typo parameter '{param}' -> '{near}'"));
            near.to_owned()
        } else {
            return Err(format!("unknown DecentSampler binding parameter '{param}'"));
        };

        Ok((healed_level, healed_type, healed_param, notes))
    }
}

/// Preflight & clean-room sampler import error taxonomy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DsPreflightError {
    /// Clean-room DRM respect guard: encrypted commercial `.dsproduct` archives are strictly refused.
    EncryptedDsProductUnsupported(String),
    /// A sample, impulse response, or UI image path referenced in XML is missing from the archive/folder.
    MissingReferencedAsset(String),
    /// Malformed PKZIP, RIFF `sfbk`, or binary `EXS24` container structure.
    MalformedArchive(String),
    /// Invalid `.dspreset` or `.sfz` syntax or schema violation.
    InvalidPresetXml(String),
}

impl fmt::Display for DsPreflightError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EncryptedDsProductUnsupported(path) => write!(
                f,
                "Encrypted/commercial '.dsproduct' archive '{path}' is intentionally unsupported: vc-codec respects creator DRM and only imports open unencrypted formats (.dslibrary, .dspreset, .sfz, .sf2, .exs)."
            ),
            Self::MissingReferencedAsset(asset) => {
                write!(
                    f,
                    "Referenced sampler asset '{asset}' is missing from archive"
                )
            }
            Self::MalformedArchive(msg) => write!(f, "Malformed sampler container: {msg}"),
            Self::InvalidPresetXml(msg) => write!(f, "Invalid sampler preset definition: {msg}"),
        }
    }
}

impl std::error::Error for DsPreflightError {}

fn is_offset_in_xml_comment(xml: &str, target_offset: usize) -> bool {
    let mut cursor = 0_usize;
    while let Some(rel_open) = xml[cursor..].find("<!--") {
        let open_pos = cursor + rel_open;
        if open_pos > target_offset {
            return false;
        }
        let body_start = open_pos + 4;
        let close_end = xml[body_start..]
            .find("-->")
            .map_or(xml.len(), |rel_close| body_start + rel_close + 3);
        if target_offset < close_end {
            return true;
        }
        cursor = close_end;
    }
    false
}

fn strip_xml_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut cursor = 0_usize;
    while let Some(rel_open) = xml[cursor..].find("<!--") {
        let open_pos = cursor + rel_open;
        out.push_str(&xml[cursor..open_pos]);
        let body_start = open_pos + 4;
        if let Some(rel_close) = xml[body_start..].find("-->") {
            cursor = body_start + rel_close + 3;
        } else {
            return out;
        }
    }
    out.push_str(&xml[cursor..]);
    out
}

/// Mandatory DRM preflight + Linux/macOS case-mismatch healer across all 5 UI/sample path attributes
/// (`path`, `bgImage`, `pushedImage`, `trackImage`, `knobImage`) plus `irFile` and `file`.
pub fn preflight_and_heal_dspreset_paths(
    preset_xml: &str,
    archive_paths: &[String],
) -> Result<(String, Vec<String>), DsPreflightError> {
    if let Some(locked) = archive_paths
        .iter()
        .find(|p| p.to_ascii_lowercase().ends_with(".dsproduct"))
    {
        return Err(DsPreflightError::EncryptedDsProductUnsupported(
            locked.clone(),
        ));
    }
    if preset_xml.to_ascii_lowercase().contains(".dsproduct") {
        return Err(DsPreflightError::EncryptedDsProductUnsupported(
            String::from(".dsproduct reference inside preset XML"),
        ));
    }

    let mut healed_xml = preset_xml.to_owned();
    let mut fixes = Vec::new();
    for attr in [
        "path",
        "bgImage",
        "pushedImage",
        "trackImage",
        "knobImage",
        "irFile",
        "file",
    ] {
        let pat = format!("{attr}=\"");
        let mut search_from = 0_usize;
        while let Some(rel_idx) = healed_xml[search_from..].find(&pat) {
            let attr_pos = search_from + rel_idx;
            if is_offset_in_xml_comment(&healed_xml, attr_pos) {
                search_from = attr_pos + pat.len();
                continue;
            }
            if attr_pos > 0 && !healed_xml.as_bytes()[attr_pos - 1].is_ascii_whitespace() {
                search_from = attr_pos + pat.len();
                continue;
            }
            let val_start = attr_pos + pat.len();
            let Some(rel_end) = healed_xml[val_start..].find('"') else {
                break;
            };
            let val_end = val_start + rel_end;
            let orig_slice = healed_xml[val_start..val_end].to_owned();
            let raw_val = orig_slice.replace('\\', "/");

            if raw_val.contains('.') {
                if archive_paths.iter().any(|ap| ap == &raw_val) {
                    if raw_val != orig_slice {
                        fixes.push(format!("@{attr}=\"{orig_slice}\" -> \"{raw_val}\""));
                        healed_xml.replace_range(val_start..val_end, &raw_val);
                        search_from = val_start + raw_val.len() + 1;
                        continue;
                    }
                } else if let Some(exact_disk) = archive_paths
                    .iter()
                    .find(|ap| ap.eq_ignore_ascii_case(&raw_val))
                {
                    fixes.push(format!("@{attr}=\"{raw_val}\" -> \"{exact_disk}\""));
                    healed_xml.replace_range(val_start..val_end, exact_disk);
                    search_from = val_start + exact_disk.len() + 1;
                    continue;
                } else {
                    return Err(DsPreflightError::MissingReferencedAsset(raw_val));
                }
            }
            search_from = val_end + 1;
        }
    }
    Ok((healed_xml, fixes))
}

fn escape_xml_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// Emits a DecentSampler `.dssnapshot` XML state document preserving control indices and tuning offsets.
pub fn emit_dssnapshot_xml(
    snapshot_name: &str,
    preset_rel_path: &str,
    controls: &[(usize, &str, &str, f32)],
    global_tuning_semi: f32,
    global_transpose_semi: i32,
) -> String {
    let safe_name = escape_xml_attr(snapshot_name);
    let safe_path = escape_xml_attr(preset_rel_path);
    let safe_tuning = if global_tuning_semi.is_finite() {
        global_tuning_semi
    } else {
        0.0
    };
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DecentSamplerSnapshot formatVersion=\"1\" name=\"{safe_name}\">\n  <preset path=\"{safe_path}\"/>\n  <controls>\n"
    );
    for &(idx, ctype, label, val) in controls {
        let safe_type = escape_xml_attr(ctype);
        let safe_label = escape_xml_attr(label);
        let safe_val = if val.is_finite() { val } else { 0.0 };
        s.push_str(&format!(
            "    <control index=\"{idx}\" type=\"{safe_type}\" label=\"{safe_label}\" value=\"{safe_val:.4}\"/>\n"
        ));
    }
    s.push_str(&format!(
        "  </controls>\n  <settings globalTuning=\"{safe_tuning:.2}\" globalTranspose=\"{}\"/>\n</DecentSamplerSnapshot>\n",
        global_transpose_semi.clamp(-48, 48)
    ));
    s
}

/// Extracts RIFF WAV `cue ` chunk frame offsets sorted and deduplicated.
pub fn extract_riff_wav_cue_slices(wav: &[u8]) -> Vec<u32> {
    if wav.len() < 44 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return Vec::new();
    }
    let mut slices = Vec::new();
    let mut pos = 12_usize;
    while pos + 8 <= wav.len() {
        let cid = &wav[pos..pos + 4];
        let csz =
            u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        pos += 8;
        if pos.saturating_add(csz) > wav.len() {
            break;
        }
        if cid == b"cue " && csz >= 4 {
            let max_pts = (csz - 4) / 24;
            let n_pts = (u32::from_le_bytes([wav[pos], wav[pos + 1], wav[pos + 2], wav[pos + 3]])
                as usize)
                .min(max_pts);
            for i in 0..n_pts {
                let rec = pos + 4 + i.saturating_mul(24);
                if rec.saturating_add(24) <= pos + csz {
                    let sample_offset = u32::from_le_bytes([
                        wav[rec + 20],
                        wav[rec + 21],
                        wav[rec + 22],
                        wav[rec + 23],
                    ]);
                    slices.push(sample_offset);
                }
            }
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
    }
    slices.sort_unstable();
    slices.dedup();
    slices
}

pub type WavSmplMeta = (u8, u32, u32);
pub type WavSmplDecodeResult = Result<(u32, Vec<f64>, Option<WavSmplMeta>), &'static str>;

/// Decodes 16-bit, 24-bit, or 32-bit PCM/Float WAVs (`WAVE_FORMAT_PCM = 1`, `WAVE_FORMAT_IEEE_FLOAT = 3`,
/// and `WAVE_FORMAT_EXTENSIBLE = 65534`) plus optional RIFF `smpl` `(unity_midi, loop_start, loop_end)`.
pub fn decode_any_pcm_wav_and_smpl(wav: &[u8]) -> WavSmplDecodeResult {
    if wav.len() < 44 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return Err("invalid RIFF WAVE header");
    }
    let (mut sr, mut ch, mut bits, mut fmt_tag) = (48_000_u32, 1_u16, 16_u16, 1_u16);
    let mut saw_fmt = false;
    let mut mono = Vec::new();
    let mut smpl_meta: Option<(u8, u32, u32)> = None;
    let mut pos = 12_usize;

    while pos + 8 <= wav.len() {
        let cid = &wav[pos..pos + 4];
        let csz =
            u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        pos += 8;
        if pos.saturating_add(csz) > wav.len() {
            break;
        }
        let body = &wav[pos..pos + csz];
        if cid == b"fmt " {
            if csz < 16 {
                return Err("truncated WAV fmt chunk");
            }
            fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            if fmt_tag == 65534 {
                if csz < 40 {
                    return Err("truncated WAVE_FORMAT_EXTENSIBLE fmt chunk");
                }
                fmt_tag = u16::from_le_bytes([body[24], body[25]]);
            }
            if fmt_tag != 1 && fmt_tag != 3 {
                return Err("unsupported WAV format tag");
            }
            let raw_ch = u16::from_le_bytes([body[2], body[3]]);
            if raw_ch == 0 {
                return Err("WAV channel count must be non-zero");
            }
            ch = raw_ch;
            sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            if sr == 0 {
                return Err("WAV sample rate must be non-zero");
            }
            bits = u16::from_le_bytes([body[14], body[15]]);
            if fmt_tag == 3 && bits != 32 {
                return Err("WAVE_FORMAT_IEEE_FLOAT requires 32-bit samples");
            }
            if fmt_tag == 1 && !matches!(bits, 16 | 24 | 32) {
                return Err("expected 16-bit, 24-bit, or 32-bit PCM WAV");
            }
            saw_fmt = true;
        } else if cid == b"smpl" && csz >= 36 {
            let unity = u32::from_le_bytes([body[12], body[13], body[14], body[15]]).min(127) as u8;
            let nloops = u32::from_le_bytes([body[28], body[29], body[30], body[31]]) as usize;
            let (ls, le) = if nloops >= 1 && csz >= 60 {
                (
                    u32::from_le_bytes([body[44], body[45], body[46], body[47]]),
                    u32::from_le_bytes([body[48], body[49], body[50], body[51]]),
                )
            } else {
                (0, 0)
            };
            smpl_meta = Some((unity, ls, le));
        } else if cid == b"data" {
            if !saw_fmt {
                return Err("WAV data chunk precedes fmt chunk");
            }
            let bytes_per_smp = (bits as usize) / 8;
            let frame_bytes = bytes_per_smp.saturating_mul(ch as usize);
            if !matches!(bytes_per_smp, 2..=4) || frame_bytes == 0 {
                return Err("expected 16-bit, 24-bit, or 32-bit WAV");
            }
            let nf = csz / frame_bytes;
            mono.reserve(nf.min(1_048_576));
            for f in 0..nf {
                let mut acc = 0.0_f64;
                for c in 0..(ch as usize) {
                    let o = f * frame_bytes + c * bytes_per_smp;
                    let v = match (fmt_tag, bytes_per_smp) {
                        (3, 4) => {
                            let sample = f32::from_le_bytes([
                                body[o],
                                body[o + 1],
                                body[o + 2],
                                body[o + 3],
                            ]);
                            if sample.is_finite() {
                                f64::from(sample)
                            } else {
                                0.0
                            }
                        }
                        (1, 2) => f64::from(i16::from_le_bytes([body[o], body[o + 1]])) / 32768.0,
                        (1, 3) => {
                            let raw = ((body[o + 2] as i8 as i32) << 16)
                                | ((body[o + 1] as i32) << 8)
                                | (body[o] as i32);
                            f64::from(raw) / 8_388_608.0
                        }
                        (1, 4) => {
                            f64::from(i32::from_le_bytes([
                                body[o],
                                body[o + 1],
                                body[o + 2],
                                body[o + 3],
                            ])) / 2_147_483_648.0
                        }
                        _ => 0.0,
                    };
                    acc += v;
                }
                let mean = acc / f64::from(ch);
                let clean_mean = if mean.is_finite() && mean.abs() >= 1.0e-15 {
                    mean
                } else {
                    0.0
                };
                mono.push(clean_mean);
            }
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
    }
    if !saw_fmt {
        return Err("missing WAV fmt chunk");
    }
    Ok((sr, mono, smpl_meta))
}

/// Applies trigonometric `equal_power` (`cos/sin`) or `linear` loop crossfade in place across `loop_start..loop_end`.
pub fn apply_loop_crossfade(
    buf: &mut [f64],
    loop_start: usize,
    loop_end: usize,
    xfade_len: usize,
    equal_power: bool,
) {
    let xlen = xfade_len
        .min(loop_start)
        .min(loop_end.saturating_sub(loop_start) / 2);
    if xlen == 0 || loop_end > buf.len() {
        return;
    }
    for i in 0..xlen {
        let u = (i as f64) / (xlen as f64);
        let (w_tail, w_pre) = if equal_power {
            ((0.5 * PI * u).cos(), (0.5 * PI * u).sin())
        } else {
            (1.0 - u, u)
        };
        let dst = loop_end - xlen + i;
        let pre = loop_start - xlen + i;
        let tail_val = if buf[dst].is_finite() { buf[dst] } else { 0.0 };
        let pre_val = if buf[pre].is_finite() { buf[pre] } else { 0.0 };
        let blended = w_tail * tail_val + w_pre * pre_val;
        buf[dst] = if blended.is_finite() && blended.abs() >= 1.0e-15 {
            blended
        } else {
            0.0
        };
    }
}

/// Normalizes MIDI note tokens across Yamaha/DecentSampler (`C3 = 60`) vs SFZ/IPN (`C4 = 60`).
pub fn parse_note_token(s: &str, yamaha_c3_is_60: bool) -> Result<u8, &'static str> {
    let t = s.trim();
    if let Ok(n) = t.parse::<u8>() {
        return Ok(n.min(127));
    }
    let b = t.as_bytes();
    if b.is_empty() {
        return Err("empty note token");
    }
    let pc = match b[0].to_ascii_uppercase() {
        b'C' => 0_i32,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return Err("invalid pitch class"),
    };
    let (acc, idx) = if b.len() > 1 && b[1] == b'#' {
        (1_i32, 2_usize)
    } else if b.len() > 1 && (b[1] == b'b' || b[1] == b'B') {
        (-1_i32, 2_usize)
    } else {
        (0_i32, 1_usize)
    };
    let oct: i32 = t[idx..].parse().map_err(|_| "invalid octave")?;
    if !(-4..=12).contains(&oct) {
        return Err("octave out of MIDI range");
    }
    let base = if yamaha_c3_is_60 { 24_i32 } else { 12_i32 };
    Ok((base + oct * 12 + pc + acc).clamp(0, 127) as u8)
}

/// Parses DecentSampler `volume` strings (`"-8.55dB"` in dB OR `"0.5"` linear gain).
pub fn parse_ds_volume_to_db(raw: &str) -> f32 {
    let t = raw.trim();
    if let Some(num) = t.strip_suffix("dB").or_else(|| t.strip_suffix("db")) {
        num.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)
    } else if let Ok(lin) = t.parse::<f32>() {
        if !lin.is_finite() {
            0.0
        } else if lin <= 1.0e-6 {
            -96.0
        } else {
            20.0 * lin.log10()
        }
    } else {
        0.0
    }
}

/// Unified Clean-Room Zone Record spanning `.dspreset`/`.dslibrary`, `.sfz`, `.sf2` (`sfbk`), and `EXS24` `.exs`.
#[derive(Debug, Clone, PartialEq)]
pub struct UnifiedZoneSpec {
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
    pub sample_start: u32,
    pub sample_end: u32,
    pub loop_enabled: bool,
    pub loop_start: u32,
    pub loop_end: u32,
    pub loop_crossfade_frames: u32,
    pub seq_mode: String,
    pub seq_position: u16,
    pub attack_sec: f32,
    pub release_sec: f32,
}

impl Default for UnifiedZoneSpec {
    fn default() -> Self {
        Self {
            sample_path: String::new(),
            root_midi: 60,
            lo_midi: 0,
            hi_midi: 127,
            lo_vel: 0,
            hi_vel: 127,
            tuning_semitones: 0.0,
            volume_db: 0.0,
            pan: 0.0,
            one_shot: false,
            sample_start: 0,
            sample_end: 0,
            loop_enabled: false,
            loop_start: 0,
            loop_end: 0,
            loop_crossfade_frames: 0,
            seq_mode: String::from("always"),
            seq_position: 1,
            attack_sec: 0.001,
            release_sec: 0.250,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedBinding {
    pub level: String,
    pub btype: String,
    pub parameter: String,
    pub position: u32,
    pub heal_notes: Vec<String>,
}

/// Unified clean-room sampler catalog produced by all 4 open format importers.
#[derive(Debug, Clone)]
pub struct UnifiedSamplerCatalog {
    pub source_format: &'static str,
    pub min_version: String,
    pub passthrough_blocks: Vec<String>,
    pub bindings: Vec<ValidatedBinding>,
    pub zones: Vec<UnifiedZoneSpec>,
    pub healed_path_fixes: Vec<String>,
}

fn xml_attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("{key}=\"");
    let mut search_from = 0_usize;
    while let Some(rel) = tag[search_from..].find(&pat) {
        let match_pos = search_from + rel;
        if match_pos == 0 || tag.as_bytes()[match_pos - 1].is_ascii_whitespace() {
            let s = match_pos + pat.len();
            let e = tag[s..].find('"')? + s;
            return Some(&tag[s..e]);
        }
        search_from = match_pos + pat.len();
    }
    None
}

fn parse_finite_f32_attr(tag: &str, key: &str, default_val: f32) -> Result<f32, String> {
    let Some(raw) = xml_attr(tag, key) else {
        return Ok(default_val);
    };
    let parsed: f32 = raw
        .trim()
        .parse()
        .map_err(|_| format!("invalid numeric {key}=\"{raw}\""))?;
    if !parsed.is_finite() {
        return Err(format!("non-finite numeric {key}=\"{raw}\""));
    }
    Ok(parsed)
}

fn parse_checked_ds_volume_db(tag: &str) -> Result<f32, String> {
    let Some(raw) = xml_attr(tag, "volume") else {
        return Ok(0.0);
    };
    let t = raw.trim();
    if let Some(num) = t.strip_suffix("dB").or_else(|| t.strip_suffix("db")) {
        let db: f32 = num
            .trim()
            .parse()
            .map_err(|_| format!("invalid dB volume=\"{raw}\""))?;
        if !db.is_finite() {
            return Err(format!("non-finite dB volume=\"{raw}\""));
        }
        Ok(db)
    } else {
        let lin: f32 = t
            .parse()
            .map_err(|_| format!("invalid linear volume=\"{raw}\""))?;
        if !lin.is_finite() || lin < 0.0 {
            return Err(format!("non-finite or negative linear volume=\"{raw}\""));
        }
        Ok(if lin <= 1.0e-6 {
            -96.0
        } else {
            20.0 * lin.log10()
        })
    }
}

/// 1A. Clean-Room `.dspreset` XML importer + `MIT` `DsEngineVocabulary` validator.
pub fn import_and_validate_dspreset(
    xml: &str,
    vocab: &DsEngineVocabulary,
) -> Result<UnifiedSamplerCatalog, String> {
    if xml.to_ascii_lowercase().contains(".dsproduct") {
        return Err(String::from("Encrypted .dsproduct presets are unsupported"));
    }
    let clean_xml = strip_xml_comments(xml);
    let xml = clean_xml.as_str();
    let min_version = xml_attr(xml, "minVersion").unwrap_or("1.15.0").to_owned();

    let mut passthrough_blocks = Vec::new();
    for blk_name in [
        "ui",
        "effects",
        "midi",
        "buses",
        "modulators",
        "noteSequences",
        "arpeggiator",
        "tags",
        "controlStyles",
    ] {
        let open_pat = format!("<{blk_name}");
        let close_pat = format!("</{blk_name}>");
        if let Some(s) = xml.find(&open_pat) {
            if let Some(rel_e) = xml[s..].find(&close_pat) {
                let end_idx = s + rel_e + close_pat.len();
                passthrough_blocks.push(xml[s..end_idx].to_owned());
            }
        }
    }

    let mut bindings = Vec::new();
    let mut bcur = xml;
    while let Some(bi) = bcur.find("<binding ") {
        let after = &bcur[bi..];
        let Some(ei) = after.find('>') else {
            return Err(String::from("unclosed <binding> tag"));
        };
        let btag = &after[..=ei];
        bcur = &after[ei + 1..];

        let lvl = xml_attr(btag, "level").ok_or_else(|| String::from("binding missing level"))?;
        let bty = xml_attr(btag, "type").ok_or_else(|| String::from("binding missing type"))?;
        let prm =
            xml_attr(btag, "parameter").ok_or_else(|| String::from("binding missing parameter"))?;
        let pos = xml_attr(btag, "position")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);

        let (hl, ht, hp, notes) = vocab.validate_and_heal_binding(lvl, bty, prm)?;
        bindings.push(ValidatedBinding {
            level: hl,
            btype: ht,
            parameter: hp,
            position: pos,
            heal_notes: notes,
        });
    }

    let (mut def_atk, mut def_rel) = (0.001_f32, 0.250_f32);
    if let Some(gi) = xml.find("<groups") {
        let gafter = &xml[gi..];
        if let Some(ge) = gafter.find('>') {
            let gtag = &gafter[..=ge];
            def_atk = parse_finite_f32_attr(gtag, "attack", def_atk)?;
            def_rel = parse_finite_f32_attr(gtag, "release", def_rel)?;
        }
    }

    let mut zones = Vec::new();
    let mut scur = xml;
    while let Some(si) = scur.find("<sample ") {
        let after = &scur[si..];
        let Some(ei) = after.find('>') else {
            return Err(String::from("unclosed <sample> tag"));
        };
        let stag = &after[..=ei];
        scur = &after[ei + 1..];

        let path = xml_attr(stag, "path")
            .ok_or_else(|| String::from("sample missing path"))?
            .replace('\\', "/");
        let root_midi = parse_note_token(
            xml_attr(stag, "rootNote").ok_or_else(|| String::from("sample missing rootNote"))?,
            true,
        )?;
        let lo_midi = xml_attr(stag, "loNote")
            .map(|v| parse_note_token(v, true))
            .transpose()?
            .unwrap_or(0);
        let hi_midi = xml_attr(stag, "hiNote")
            .map(|v| parse_note_token(v, true))
            .transpose()?
            .unwrap_or(127);
        let lo_vel = xml_attr(stag, "loVel")
            .and_then(|v| v.parse::<u8>().ok())
            .map_or(0, |v| v.min(127));
        let hi_vel = xml_attr(stag, "hiVel")
            .and_then(|v| v.parse::<u8>().ok())
            .map_or(127, |v| v.min(127));
        let tuning_semitones = parse_finite_f32_attr(stag, "tuning", 0.0)?;
        let volume_db = parse_checked_ds_volume_db(stag)?;
        let pan = parse_finite_f32_attr(stag, "pan", 0.0)?;
        let sample_start = xml_attr(stag, "start")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let sample_end = xml_attr(stag, "end")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let loop_enabled = matches!(xml_attr(stag, "loopEnabled"), Some("1" | "true" | "TRUE"));
        let loop_start = xml_attr(stag, "loopStart")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let loop_end = xml_attr(stag, "loopEnd")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let loop_crossfade_frames = xml_attr(stag, "loopCrossfade")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let seq_mode = xml_attr(stag, "seqMode").unwrap_or("always").to_owned();
        if !vocab.seq_modes.contains(&seq_mode) {
            return Err(format!("invalid seqMode '{seq_mode}'"));
        }
        let seq_position = xml_attr(stag, "seqPosition")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        let attack_sec = parse_finite_f32_attr(stag, "attack", def_atk)?;
        let release_sec = parse_finite_f32_attr(stag, "release", def_rel)?;

        zones.push(UnifiedZoneSpec {
            sample_path: path,
            root_midi,
            lo_midi,
            hi_midi,
            lo_vel,
            hi_vel,
            tuning_semitones,
            volume_db,
            pan,
            one_shot: false,
            sample_start,
            sample_end,
            loop_enabled,
            loop_start,
            loop_end,
            loop_crossfade_frames,
            seq_mode,
            seq_position,
            attack_sec,
            release_sec,
        });
    }

    Ok(UnifiedSamplerCatalog {
        source_format: "DecentSampler .dspreset",
        min_version,
        passthrough_blocks,
        bindings,
        zones,
        healed_path_fixes: Vec::new(),
    })
}

/// 1B. Clean-Room `.dslibrary` PKZIP archive importer running DRM preflight + 5-attribute case healing.
pub fn import_dslibrary_archive(
    zip_bytes: &[u8],
    vocab: &DsEngineVocabulary,
) -> Result<UnifiedSamplerCatalog, DsPreflightError> {
    let entries =
        read_pkzip_store(zip_bytes).map_err(|e| DsPreflightError::MalformedArchive(e.into()))?;
    let all_paths: Vec<String> = entries.iter().map(|(n, _)| n.clone()).collect();
    if let Some(locked) = all_paths
        .iter()
        .find(|p| p.to_ascii_lowercase().ends_with(".dsproduct"))
    {
        return Err(DsPreflightError::EncryptedDsProductUnsupported(
            locked.clone(),
        ));
    }
    let (preset_path, preset_raw) = entries
        .iter()
        .find(|(n, _)| n.to_ascii_lowercase().ends_with(".dspreset"))
        .ok_or_else(|| {
            DsPreflightError::MalformedArchive(String::from("no .dspreset found in .dslibrary"))
        })?;
    let root_dir = preset_path.rsplit_once('/').map_or("", |(d, _)| d);
    let rel_paths: Vec<String> = all_paths
        .iter()
        .map(|p| {
            if !root_dir.is_empty() {
                p.strip_prefix(&format!("{root_dir}/"))
                    .unwrap_or(p.as_str())
                    .to_owned()
            } else {
                p.clone()
            }
        })
        .collect();
    let raw_xml = std::str::from_utf8(preset_raw)
        .map_err(|_| DsPreflightError::InvalidPresetXml(String::from("invalid UTF-8")))?;
    let (healed_xml, fixes) = preflight_and_heal_dspreset_paths(raw_xml, &rel_paths)?;
    let mut cat = import_and_validate_dspreset(&healed_xml, vocab)
        .map_err(DsPreflightError::InvalidPresetXml)?;
    cat.source_format = "DecentSampler .dslibrary";
    cat.healed_path_fixes = fixes;
    Ok(cat)
}

#[path = "sampler_bridge_clean_room.rs"]
mod sampler_bridge_clean_room;
pub use sampler_bridge_clean_room::*;

#[cfg(test)]
mod adversarial_tests {
    use super::*;

    #[test]
    fn decode_wav_rejects_truncated_wave_format_extensible_header() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&44_u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&0xFFFE_u16.to_le_bytes()); // WAVE_FORMAT_EXTENSIBLE with only 16 bytes
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&48_000_u32.to_le_bytes());
        wav.extend_from_slice(&96_000_u32.to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&8_u32.to_le_bytes());
        wav.extend_from_slice(&[0_u8; 8]);
        assert!(
            decode_any_pcm_wav_and_smpl(&wav).is_err(),
            "Truncated 16-byte WAVE_FORMAT_EXTENSIBLE fmt chunk must be rejected"
        );
    }

    #[test]
    fn apply_loop_crossfade_sanitizes_nan_inf_and_subnormal_values() {
        let mut buf = vec![0.25_f64; 64];
        buf[20] = f64::NAN;
        buf[44] = f64::INFINITY;
        buf[21] = 1.0e-22;
        buf[45] = 1.0e-22;
        apply_loop_crossfade(&mut buf, 24, 48, 8, true);
        assert!(buf[40..48]
            .iter()
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
    }

    #[test]
    fn dspreset_passthrough_handles_preceding_stray_close_tag_and_vector_zone_clamps_384khz() {
        let xml = r#"<DecentSampler minVersion="1.0.0"><!-- </effects> --><effects><effect type="reverb"/></effects><groups><group><sample path="a.wav" rootNote="60" loNote="60" hiNote="60" loVel="1" hiVel="127"/></group></groups></DecentSampler>"#;
        let vocab = DsEngineVocabulary::default_embedded();
        let cat = import_and_validate_dspreset(xml, &vocab).expect("valid dspreset");
        assert!(
            cat.passthrough_blocks
                .iter()
                .any(|b| b == "<effects><effect type=\"reverb\"/></effects>"),
            "Passthrough extraction must pair open tag with subsequent closing tag"
        );

        let zone = VectorSampleZone {
            rel_sample_path: String::from("a.wav"),
            root_midi: 60,
            lo_midi: 60,
            hi_midi: 60,
            lo_vel: 1,
            hi_vel: 127,
            tuning_semitones: 0.0,
            seq_mode: String::from("always"),
            seq_position: 1,
            sample_rate: u32::MAX,
            duration_frames: 64,
            f0_hz: 440.0,
            harm_init_amp: [0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            harm_decay_per_s: [1.0; 10],
        };
        let pcm_extreme = zone.render_clean_pcm16();
        let mut zone_384 = zone;
        zone_384.sample_rate = 384_000;
        let pcm_384 = zone_384.render_clean_pcm16();
        assert_eq!(pcm_extreme, pcm_384);
    }

    #[test]
    fn decode_wav_rejects_missing_fmt_zero_channels_16bit_float_and_flushes_subnormals() {
        // Breaking input 1: RIFF WAVE with data chunk before any fmt chunk
        let mut no_fmt_wav = Vec::new();
        no_fmt_wav.extend_from_slice(b"RIFF");
        no_fmt_wav.extend_from_slice(&40_u32.to_le_bytes());
        no_fmt_wav.extend_from_slice(b"WAVE");
        no_fmt_wav.extend_from_slice(b"data");
        no_fmt_wav.extend_from_slice(&32_u32.to_le_bytes());
        no_fmt_wav.extend_from_slice(&[0x10_u8; 32]);
        assert!(
            decode_any_pcm_wav_and_smpl(&no_fmt_wav).is_err(),
            "WAV without preceding fmt chunk must be rejected"
        );

        // Breaking input 2: WAVE_FORMAT_IEEE_FLOAT (tag 3) with 16-bit sample width
        let mut float16_wav = Vec::new();
        float16_wav.extend_from_slice(b"RIFF");
        float16_wav.extend_from_slice(&44_u32.to_le_bytes());
        float16_wav.extend_from_slice(b"WAVEfmt ");
        float16_wav.extend_from_slice(&16_u32.to_le_bytes());
        float16_wav.extend_from_slice(&3_u16.to_le_bytes()); // IEEE_FLOAT
        float16_wav.extend_from_slice(&1_u16.to_le_bytes()); // 1 channel
        float16_wav.extend_from_slice(&48_000_u32.to_le_bytes());
        float16_wav.extend_from_slice(&96_000_u32.to_le_bytes());
        float16_wav.extend_from_slice(&2_u16.to_le_bytes());
        float16_wav.extend_from_slice(&16_u16.to_le_bytes()); // 16-bit float (unsupported)
        float16_wav.extend_from_slice(b"data");
        float16_wav.extend_from_slice(&8_u32.to_le_bytes());
        float16_wav.extend_from_slice(&[0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C]);
        assert!(
            decode_any_pcm_wav_and_smpl(&float16_wav).is_err(),
            "16-bit WAVE_FORMAT_IEEE_FLOAT must not be misdecoded as signed 16-bit PCM"
        );

        // Breaking input 3: zero-channel fmt header
        let mut zero_ch_wav = float16_wav.clone();
        zero_ch_wav[20..22].copy_from_slice(&1_u16.to_le_bytes()); // PCM
        zero_ch_wav[22..24].copy_from_slice(&0_u16.to_le_bytes()); // 0 channels
        assert!(
            decode_any_pcm_wav_and_smpl(&zero_ch_wav).is_err(),
            "0-channel RIFF WAVE header must be rejected"
        );

        // Breaking input 4: 32-bit float WAV containing subnormal 1.0e-38_f32 and NaN samples
        let mut subnormal_wav = Vec::new();
        subnormal_wav.extend_from_slice(b"RIFF");
        subnormal_wav.extend_from_slice(&44_u32.to_le_bytes());
        subnormal_wav.extend_from_slice(b"WAVEfmt ");
        subnormal_wav.extend_from_slice(&16_u32.to_le_bytes());
        subnormal_wav.extend_from_slice(&3_u16.to_le_bytes());
        subnormal_wav.extend_from_slice(&1_u16.to_le_bytes());
        subnormal_wav.extend_from_slice(&48_000_u32.to_le_bytes());
        subnormal_wav.extend_from_slice(&192_000_u32.to_le_bytes());
        subnormal_wav.extend_from_slice(&4_u16.to_le_bytes());
        subnormal_wav.extend_from_slice(&32_u16.to_le_bytes());
        subnormal_wav.extend_from_slice(b"data");
        subnormal_wav.extend_from_slice(&8_u32.to_le_bytes());
        subnormal_wav.extend_from_slice(&1.0e-38_f32.to_le_bytes());
        subnormal_wav.extend_from_slice(&0.25_f32.to_le_bytes());
        let (_, mono, _) = decode_any_pcm_wav_and_smpl(&subnormal_wav).expect("valid 32f WAV");
        assert_eq!(mono.len(), 2);
        assert_eq!(
            mono[0], 0.0,
            "Subnormal IEEE float sample must flush to 0.0"
        );
        assert!((mono[1] - 0.25).abs() < 1.0e-6);
    }

    #[test]
    fn dspreset_preflight_and_importer_ignore_commented_out_samples_and_bindings() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<DecentSampler minVersion="1.15.0">
  <!-- <sample path="Samples/missing_draft.wav" rootNote="60"/> -->
  <!-- <binding level="nonexistent_level" type="nonexistent_type" parameter="NONEXISTENT_PARAM"/> -->
  <groups>
    <group>
      <sample path="samples/piano_c4.wav" rootNote="60" loNote="60" hiNote="60"/>
    </group>
  </groups>
</DecentSampler>"#;
        let archive_files = vec![String::from("Samples/Piano_C4.wav")];
        let (healed_xml, fixes) =
            preflight_and_heal_dspreset_paths(xml, &archive_files).expect("commented path ignored");
        assert_eq!(fixes.len(), 1);
        let vocab = DsEngineVocabulary::default_embedded();
        let catalog =
            import_and_validate_dspreset(&healed_xml, &vocab).expect("commented tags ignored");
        assert_eq!(catalog.zones.len(), 1);
        assert_eq!(catalog.zones[0].sample_path, "Samples/Piano_C4.wav");
        assert!(catalog.bindings.is_empty());
    }
}
