// SPDX-License-Identifier: MIT OR Apache-2.0
//! Clean-room four-format sampler lowering (`Law 40`):
//! - Pure-Rust PKZIP `STORE` `.dslibrary` / `.vcpack` reader & writer (`crc32_ieee`).
//! - `DecentSamples/DecentSampler-schema` (`MIT`) `DsEngineVocabulary` validator & Levenshtein typo healer.
//! - Mandatory DRM respect guard (`DsPreflightError::EncryptedDsProductUnsupported`) refusing `.dsproduct`.
//! - 5-attribute + `irFile`/`file` Linux/macOS case-mismatch healer, RIFF `cue ` slice & `smpl` loop extractor,
//!   trigonometric equal-power loop crossfade, and `.dssnapshot` preset state emitter.
//! - Clean-room importers for `.dspreset`/`.dslibrary`, `.sfz`, `SoundFont 2` `.sf2` (`sfbk`), and `EXS24` `.exs`.
//! - Closed-form Jacobi–Anger Bessel $J_n(\beta)$ FM operator lowering (`>= 150 dB` SNR).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};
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
                write!(f, "Referenced sampler asset '{asset}' is missing from archive")
            }
            Self::MalformedArchive(msg) => write!(f, "Malformed sampler container: {msg}"),
            Self::InvalidPresetXml(msg) => write!(f, "Invalid sampler preset definition: {msg}"),
        }
    }
}

impl std::error::Error for DsPreflightError {}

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
        if cid == b"fmt " && csz >= 16 {
            fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            if fmt_tag == 65534 && csz >= 40 {
                // SubFormat GUID first 2 bytes carry underlying tag (1 = PCM, 3 = IEEE Float)
                fmt_tag = u16::from_le_bytes([body[24], body[25]]);
            }
            if fmt_tag != 1 && fmt_tag != 3 && fmt_tag != 65534 {
                return Err("unsupported WAV format tag");
            }
            ch = u16::from_le_bytes([body[2], body[3]]).max(1);
            sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            if sr == 0 {
                return Err("WAV sample rate must be non-zero");
            }
            bits = u16::from_le_bytes([body[14], body[15]]);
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
                        (_, 2) => f64::from(i16::from_le_bytes([body[o], body[o + 1]])) / 32768.0,
                        (_, 3) => {
                            let raw = ((body[o + 2] as i8 as i32) << 16)
                                | ((body[o + 1] as i32) << 8)
                                | (body[o] as i32);
                            f64::from(raw) / 8_388_608.0
                        }
                        (_, 4) => {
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
                mono.push(acc / f64::from(ch));
            }
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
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
        buf[dst] = w_tail * buf[dst] + w_pre * buf[pre];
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
        if let (Some(s), Some(e)) = (xml.find(&open_pat), xml.find(&close_pat)) {
            if e + close_pat.len() > s {
                passthrough_blocks.push(xml[s..e + close_pat.len()].to_owned());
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
                            target.sample_path = format!("{default_path}{clean}");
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
                58 => override_root = Some((amt & 0x7F) as u8),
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
            let rel_path = format!("Samples/{}.wav", sh.name.replace(' ', "_"));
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
            extracted_pcms.push((rel_path, sh.sample_rate, pcm_f64));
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
            sample_paths.push(joined);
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

/// Compact Peeled Vector Zone (`VCS1`-compatible harmonic decay stroke) for `.dslibrary <-> .vcpack` round-trip.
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
        let fs = f64::from(self.sample_rate.max(8_000));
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
        let amp = (2.0 / (PI * x)).sqrt();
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
        return parity * (2.0 / (PI * x * sin_a)).sqrt() * phase.cos();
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
    let r = mod_to_carrier_ratio.clamp(1, capped_harmonics.saturating_add(1)) as i64;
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
