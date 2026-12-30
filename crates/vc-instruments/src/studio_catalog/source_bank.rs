// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Isolated 138-source reference catalog loader supporting `<= 24 KiB` sharded JSON banks.

use super::{SourceCategory, SourceRadiation, SourceRegenKind, SourceSymbol, SpectralRegions};
use serde::Deserialize;
use std::sync::OnceLock;

pub(super) fn load_sharded_bank_json(
    bank_dir: &std::path::Path,
    array_key: &str,
) -> Option<String> {
    const MAX_SHARDED_BANK_ENTRIES: usize = 16_384;
    let index_raw = std::fs::read_to_string(bank_dir.join("INDEX.json")).ok()?;
    let index_val: serde_json::Value = serde_json::from_str(&index_raw).ok()?;
    let total = usize::try_from(index_val.get("total_entries")?.as_u64()?).ok()?;
    if total == 0 || total > MAX_SHARDED_BANK_ENTRIES {
        return None;
    }
    let shards = index_val.get("shards")?.as_array()?;
    let mut slots: Vec<Option<serde_json::Value>> = vec![None; total];
    for sh in shards {
        let fname = sh.get("file")?.as_str()?;
        let shard_raw = std::fs::read_to_string(bank_dir.join(fname)).ok()?;
        let shard_val: serde_json::Value = serde_json::from_str(&shard_raw).ok()?;
        let arr = shard_val.get(array_key)?.as_array()?;
        let idxs = shard_val.get("canonical_indices")?.as_array()?;
        if arr.len() != idxs.len() {
            return None;
        }
        for (obj, idx_v) in arr.iter().zip(idxs.iter()) {
            let c_idx = usize::try_from(idx_v.as_u64()?).ok()?;
            *slots.get_mut(c_idx)? = Some(obj.clone());
        }
    }
    let mut ordered = Vec::with_capacity(total);
    for opt in slots {
        ordered.push(opt?);
    }
    let mut wrapper = serde_json::Map::new();
    wrapper.insert(array_key.to_owned(), serde_json::Value::Array(ordered));
    serde_json::to_string(&serde_json::Value::Object(wrapper)).ok()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceRegenModel {
    pub model_id: String,
    pub model_label: String,
    pub family_kind: SourceRegenKind,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceEntry {
    pub id: String,
    pub name: String,
    pub category: SourceCategory,
    pub family: String,
    pub symbol: SourceSymbol,
    /// High-level synthesis model type hint ("string", "bowed", "voice", "wind", "brass", "membrane", "keyboard", "amp", "neutral").
    pub synthesis_model_hint: String,
    /// Published reference fundamental range (Hz). Informational only; NEVER filters or clamps cues.
    pub published_range_hz: Option<(f32, f32)>,
    /// Musical note compass corresponding to published fundamental range when pitched (e.g. "C2–A5").
    pub published_fundamental_notes: Option<String>,
    /// Published practical playing / overtone range (Hz). Informational only.
    pub published_practical_range_hz: Option<(f32, f32)>,
    pub spectral_regions: SpectralRegions,
    pub published_notes: String,
    pub source_references: Vec<String>,
    pub uncertainties: Vec<String>,
    pub radiation: SourceRadiation,
    pub regen_model: SourceRegenModel,
}

#[derive(Deserialize)]
struct RawSourceProfilesFile {
    sources: Vec<RawSourceProfileEntry>,
}

#[derive(Default, Deserialize)]
struct RawSpectralRegions {
    #[serde(default)]
    body_warmth_hz: Option<[f32; 2]>,
    #[serde(default)]
    presence_attack_hz: Option<[f32; 2]>,
    #[serde(default)]
    air_high_hz: Option<[f32; 2]>,
    #[serde(default)]
    formants_and_resonances_note: String,
}

#[derive(Deserialize)]
struct RawSourceRegenModel {
    model_id: String,
    model_label: String,
    family_kind: String,
    description: String,
}

#[derive(Deserialize)]
struct RawSourceProfileEntry {
    id: String,
    name: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    family: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    radiation: String,
    #[serde(default)]
    synthesis_model_hint: Option<String>,
    #[serde(default)]
    published_range_hz: Option<[f32; 2]>,
    #[serde(default)]
    published_fundamental_notes: Option<String>,
    #[serde(default)]
    published_practical_range_hz: Option<[f32; 2]>,
    #[serde(default)]
    spectral_regions: RawSpectralRegions,
    #[serde(default)]
    published_notes: String,
    #[serde(default)]
    source_references: Vec<String>,
    #[serde(default)]
    uncertainties: Vec<String>,
    #[serde(default)]
    regen_model: Option<RawSourceRegenModel>,
}

fn parse_source_category(s: &str) -> SourceCategory {
    match s {
        "Instrument" => SourceCategory::Instrument,
        "Human" => SourceCategory::Human,
        _ => SourceCategory::Unknown,
    }
}

fn parse_source_symbol(s: &str) -> SourceSymbol {
    match s {
        "guitar" => SourceSymbol::Guitar,
        "amp" => SourceSymbol::Amp,
        "bowed" => SourceSymbol::Bowed,
        "wind" => SourceSymbol::Wind,
        "brass" => SourceSymbol::Brass,
        "percussion" => SourceSymbol::Percussion,
        "keyboard" => SourceSymbol::Keyboard,
        "voice" => SourceSymbol::Voice,
        "ensemble" => SourceSymbol::Ensemble,
        _ => SourceSymbol::Unknown,
    }
}

fn parse_source_radiation(s: &str) -> SourceRadiation {
    match s {
        "forward_wide" => SourceRadiation::ForwardWide,
        "forward_cardioid" => SourceRadiation::ForwardCardioid,
        "dipole_open_back" => SourceRadiation::DipoleOpenBack,
        "directional_bell" => SourceRadiation::DirectionalBell,
        _ => SourceRadiation::Omni,
    }
}

fn parse_regen_kind(s: &str) -> SourceRegenKind {
    match s {
        "plucked_electric" => SourceRegenKind::PluckedElectric,
        "plucked_acoustic" | "string" => SourceRegenKind::PluckedAcoustic,
        "plucked_bass" | "bass" => SourceRegenKind::PluckedBass,
        "bowed_low" | "bowed" => SourceRegenKind::BowedLow,
        "bowed_high" => SourceRegenKind::BowedHigh,
        "woodwind_flute" | "flute" => SourceRegenKind::WoodwindFlute,
        "woodwind_reed" | "wind" | "reed" => SourceRegenKind::WoodwindReed,
        "brass_bright" | "brass" => SourceRegenKind::BrassBright,
        "brass_warm" => SourceRegenKind::BrassWarm,
        "voice_male" => SourceRegenKind::VoiceMale,
        "voice_female" | "voice" => SourceRegenKind::VoiceFemale,
        "voice_ensemble" => SourceRegenKind::VoiceEnsemble,
        "keyboard_struck" | "keyboard" => SourceRegenKind::KeyboardStruck,
        "keyboard_organ" => SourceRegenKind::KeyboardOrgan,
        "percussion" | "membrane" => SourceRegenKind::Percussion,
        "amp_cabinet" | "amp" => SourceRegenKind::AmpCabinet,
        _ => SourceRegenKind::Neutral,
    }
}

use super::embedded_blobs::SOURCE_PROFILES_JSON;
static SOURCE_CATALOG_CACHE: OnceLock<Vec<SourceEntry>> = OnceLock::new();

/// Parse an extensible `capture-reference` source catalog JSON string into `Vec<SourceEntry>`.
/// Adding or correcting entries requires zero engine code changes beyond reloading the catalog.
pub fn parse_source_catalog_json(json: &str) -> Result<Vec<SourceEntry>, String> {
    let parsed: RawSourceProfilesFile =
        serde_json::from_str(json).map_err(|e| format!("Invalid source catalog JSON: {e}"))?;
    Ok(parsed
        .sources
        .into_iter()
        .map(|r| {
            let (regen_model, hint_from_kind) = match r.regen_model {
                Some(rm) => {
                    let fk = parse_regen_kind(&rm.family_kind);
                    (
                        SourceRegenModel {
                            model_id: rm.model_id,
                            model_label: rm.model_label,
                            family_kind: fk,
                            description: rm.description,
                        },
                        fk.model_type_hint().to_string(),
                    )
                }
                None => {
                    let hint_str = r
                        .synthesis_model_hint
                        .as_deref()
                        .unwrap_or("neutral")
                        .to_ascii_lowercase();
                    let fk = parse_regen_kind(&hint_str);
                    (
                        SourceRegenModel {
                            model_id: format!("hint_{hint_str}"),
                            model_label: format!("Guided {} Model", fk.model_type_hint()),
                            family_kind: fk,
                            description: fk.physics_constraint().plausibility_note.to_string(),
                        },
                        fk.model_type_hint().to_string(),
                    )
                }
            };
            let synthesis_model_hint = r
                .synthesis_model_hint
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(hint_from_kind);
            SourceEntry {
                id: r.id,
                name: r.name,
                category: parse_source_category(&r.category),
                family: if r.family.is_empty() {
                    "Uncategorized".to_string()
                } else {
                    r.family
                },
                symbol: parse_source_symbol(&r.symbol),
                synthesis_model_hint,
                published_range_hz: r.published_range_hz.map(|[a, b]| (a, b)),
                published_fundamental_notes: r.published_fundamental_notes,
                published_practical_range_hz: r.published_practical_range_hz.map(|[a, b]| (a, b)),
                spectral_regions: SpectralRegions {
                    body_warmth_hz: r.spectral_regions.body_warmth_hz.map(|[a, b]| (a, b)),
                    presence_attack_hz: r.spectral_regions.presence_attack_hz.map(|[a, b]| (a, b)),
                    air_high_hz: r.spectral_regions.air_high_hz.map(|[a, b]| (a, b)),
                    formants_and_resonances_note: if r
                        .spectral_regions
                        .formants_and_resonances_note
                        .is_empty()
                    {
                        "No narrow resonance peaks assumed; missing data left explicit.".into()
                    } else {
                        r.spectral_regions.formants_and_resonances_note
                    },
                },
                published_notes: r.published_notes,
                source_references: r.source_references,
                uncertainties: r.uncertainties,
                radiation: parse_source_radiation(&r.radiation),
                regen_model,
            }
        })
        .collect())
}

/// Reloadable offline catalog loader: checks `SPECTRAL_SOURCE_CATALOG_PATH` (or local
/// `capture-reference/source-profiles-138.json`) so adding/editing entries requires no recompile,
/// falling back cleanly to the compile-time embedded catalog with zero network calls.
pub fn load_source_catalog_from_disk_or_embedded() -> Vec<SourceEntry> {
    if let Ok(path) = std::env::var("SPECTRAL_SOURCE_CATALOG_PATH") {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(entries) = parse_source_catalog_json(&text) {
                if !entries.is_empty() {
                    return entries;
                }
            }
        }
    }
    for shard_rel in [
        "vectracraft-mono/capture-reference/source_banks",
        "capture-reference/source_banks",
        "../../vectracraft-mono/capture-reference/source_banks",
    ] {
        if let Some(reassembled) =
            load_sharded_bank_json(std::path::Path::new(shard_rel), "sources")
        {
            if let Ok(entries) = parse_source_catalog_json(&reassembled) {
                if !entries.is_empty() {
                    return entries;
                }
            }
        }
    }
    for rel in [
        "vectracraft-mono/capture-reference/source-profiles-138.json",
        "capture-reference/source-profiles-138.json",
    ] {
        if let Ok(text) = std::fs::read_to_string(rel) {
            if let Ok(entries) = parse_source_catalog_json(&text) {
                if !entries.is_empty() {
                    return entries;
                }
            }
        }
    }
    source_catalog()
}

/// Canonical neutral/unspecified single-source catalog entry ID (index 0).
pub const DEFAULT_UNSPECIFIED_SOURCE_ID: &str = "unknown_unknown___unspecified_source";

/// Return the catalog index of the neutral `Unknown / Unspecified Source` entry (defaults to `0`).
/// Never guesses or defaults to a prototype instrument family such as guitar.
pub fn default_unspecified_source_index(sources: &[SourceEntry]) -> usize {
    sources
        .iter()
        .position(|s| s.id == DEFAULT_UNSPECIFIED_SOURCE_ID)
        .unwrap_or(0)
}

/// Locate a source entry and matching catalog index by canonical `id`.
pub fn find_source_by_id<'a>(
    sources: &'a [SourceEntry],
    id: &str,
) -> Option<(usize, &'a SourceEntry)> {
    sources.iter().enumerate().find(|(_, entry)| entry.id == id)
}

/// Validate an explicit `source_index` against the active source catalog without silently clamping
/// out-of-range indices to another instrument.
pub fn get_validated_source(
    sources: &[SourceEntry],
    index: usize,
) -> std::result::Result<&SourceEntry, String> {
    if sources.is_empty() {
        return Err("Source catalog is empty".to_string());
    }
    sources.get(index).ok_or_else(|| {
        format!(
            "source_index {index} out of bounds for source catalog of {} entries",
            sources.len()
        )
    })
}

/// Return distinct [`SourceCategory`] values present in `sources` in canonical catalog order.
pub fn catalog_categories(sources: &[SourceEntry]) -> Vec<SourceCategory> {
    let mut out = Vec::with_capacity(SourceCategory::ALL.len());
    for cat in SourceCategory::ALL {
        if sources.iter().any(|s| s.category == cat) {
            out.push(cat);
        }
    }
    out
}

/// Return distinct `family` names within `category` in first-appearance catalog order.
pub fn catalog_families_for_category(
    sources: &[SourceEntry],
    category: SourceCategory,
) -> Vec<String> {
    let mut families: Vec<String> = Vec::new();
    for entry in sources.iter().filter(|s| s.category == category) {
        if !families.iter().any(|f| f == &entry.family) {
            families.push(entry.family.clone());
        }
    }
    families
}

/// Return `(catalog_index, &SourceEntry)` pairs matching `(category, family)` in catalog order.
pub fn catalog_sources_for_category_and_family<'a>(
    sources: &'a [SourceEntry],
    category: SourceCategory,
    family: &str,
) -> Vec<(usize, &'a SourceEntry)> {
    sources
        .iter()
        .enumerate()
        .filter(|(_, s)| s.category == category && s.family == family)
        .collect()
}

/// Full offline 138-source frequency & resonance catalog from `capture-reference/source-profiles-138.json`.
/// Zero runtime network access; published ranges are reference only and never clamp cues.
pub fn source_catalog() -> Vec<SourceEntry> {
    SOURCE_CATALOG_CACHE
        .get_or_init(|| parse_source_catalog_json(SOURCE_PROFILES_JSON).unwrap_or_default())
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_sharded_bank_json_rejects_unbounded_or_zero_total_entries_without_oom() {
        let dir =
            std::env::temp_dir().join(format!("vc_source_bank_oom_guard_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(
            dir.join("INDEX.json"),
            r#"{"total_entries": 4294967295, "shards": []}"#,
        )
        .unwrap();
        assert!(load_sharded_bank_json(&dir, "sources").is_none());

        std::fs::write(
            dir.join("INDEX.json"),
            r#"{"total_entries": 0, "shards": []}"#,
        )
        .unwrap();
        assert!(load_sharded_bank_json(&dir, "sources").is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
