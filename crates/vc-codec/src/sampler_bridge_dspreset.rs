// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Clean-room `.dspreset` / `.dslibrary` unified catalog structs and XML importers
//! peeled from `crates/vc-codec/src/sampler_bridge.rs`.

use super::{
    parse_note_token, preflight_and_heal_dspreset_paths, read_pkzip_store,
    sanitize_relative_sampler_path, strip_xml_comments, unescape_xml_attr, DsEngineVocabulary,
    DsPreflightError,
};

fn find_xml_open_tag(haystack: &str, tag_name: &str) -> Option<usize> {
    let pat = format!("<{tag_name}");
    let mut search_from = 0_usize;
    while let Some(rel) = haystack[search_from..].find(&pat) {
        let pos = search_from + rel;
        let next_idx = pos + pat.len();
        let boundary_ok = match haystack.as_bytes().get(next_idx).copied() {
            Some(b) => b.is_ascii_whitespace() || b == b'/' || b == b'>',
            None => false,
        };
        if boundary_ok {
            return Some(pos);
        }
        search_from = next_idx;
    }
    None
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
        let close_pat = format!("</{blk_name}>");
        if let Some(s) = find_xml_open_tag(xml, blk_name) {
            if let Some(rel_e) = xml[s..].find(&close_pat) {
                let end_idx = s + rel_e + close_pat.len();
                passthrough_blocks.push(xml[s..end_idx].to_owned());
            }
        }
    }

    let mut bindings = Vec::new();
    let mut bcur = xml;
    while let Some(bi) = find_xml_open_tag(bcur, "binding") {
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
    if let Some(gi) = find_xml_open_tag(xml, "groups") {
        let gafter = &xml[gi..];
        if let Some(ge) = gafter.find('>') {
            let gtag = &gafter[..=ge];
            def_atk = parse_finite_f32_attr(gtag, "attack", def_atk)?;
            def_rel = parse_finite_f32_attr(gtag, "release", def_rel)?;
        }
    }

    let mut zones = Vec::new();
    let mut scur = xml;
    while let Some(si) = find_xml_open_tag(scur, "sample") {
        let after = &scur[si..];
        let Some(ei) = after.find('>') else {
            return Err(String::from("unclosed <sample> tag"));
        };
        let stag = &after[..=ei];
        scur = &after[ei + 1..];

        let raw_path_attr =
            xml_attr(stag, "path").ok_or_else(|| String::from("sample missing path"))?;
        let unescaped_path = unescape_xml_attr(raw_path_attr);
        let path = sanitize_relative_sampler_path(&unescaped_path, "Sample.wav");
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

#[cfg(test)]
mod passthrough_block_tests {
    use super::*;

    #[test]
    fn passthrough_blocks_ignores_prefix_tag_midicc_inside_ui() {
        let xml = "<DecentSampler><ui><midiCC number=\"1\"/></ui><midi><cc number=\"7\"/></midi><groups><group><sample path=\"a.wav\" rootNote=\"60\"/></group></groups></DecentSampler>";
        let cat = import_and_validate_dspreset(xml, &DsEngineVocabulary::default_embedded())
            .expect("valid dspreset");
        assert_eq!(cat.passthrough_blocks[0], "<ui><midiCC number=\"1\"/></ui>");
        assert_eq!(cat.passthrough_blocks[1], "<midi><cc number=\"7\"/></midi>");
    }
}
