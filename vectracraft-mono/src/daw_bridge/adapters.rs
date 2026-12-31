// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Target-specific DAW interchange adapters (Adobe Audition, Logic Pro, Generic DAW, SoundCraft).
use super::*;

// ---------------------------------------------------------------------------
// 1. Adobe Audition adapter (Markers Panel TSV + Multitrack .sesx XML)
// ---------------------------------------------------------------------------

pub struct AdobeAuditionAdapter;

impl EditorInterchangeAdapter for AdobeAuditionAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::AdobeAudition
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        let mut written = Vec::new();

        // Standard Adobe Audition Markers Panel TSV format.
        let mut tsv = String::from("Name\tStart\tDuration\tTime Format\tType\tDescription\n");
        for m in ctx.markers {
            let marker_type = if clamp_marker_seconds(m.duration_s) > 0.001 {
                "Subclip"
            } else {
                "Cue"
            };
            tsv.push_str(&format!(
                "{}\t{}\t{}\tdecimal\t{}\t{}\n",
                tsv_sanitize(&m.name),
                format_hms_ms(m.start_s),
                format_hms_ms(m.duration_s),
                marker_type,
                tsv_sanitize(&m.comment),
            ));
        }
        written.push(write_asset(
            out_dir,
            "audition-markers.csv",
            "audition_markers_tsv",
            tsv.as_bytes(),
        )?);

        // Minimal standards-compliant Adobe Audition multitrack .sesx XML referencing relative stems.
        let max_samples = ctx.stems.iter().map(|s| s.sample_count).max().unwrap_or(0);
        let duration_s = max_samples as f64 / f64::from(ctx.sample_rate.max(1));
        let mut xml = String::new();
        xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n");
        xml.push_str("<!DOCTYPE sesx>\n");
        xml.push_str("<sesx version=\"1.9\">\n");
        xml.push_str(&format!(
            "  <session appVersion=\"14.0\" audioChannelType=\"mono\" bitDepth=\"{}\" duration=\"{:.6}\" sampleRate=\"{}\">\n",
            ctx.bit_depth.bits(),
            duration_s,
            ctx.sample_rate
        ));
        xml.push_str(&format!(
            "    <name>{}</name>\n",
            xml_escape(ctx.session_title)
        ));
        xml.push_str("    <tracks>\n");
        for (idx, stem) in ctx.stems.iter().enumerate() {
            let track_id = idx + 1;
            xml.push_str(&format!(
                "      <audioTrack automationLaneOpenState=\"false\" id=\"{track_id}\" index=\"{track_id}\" select=\"false\" visible=\"true\">\n"
            ));
            xml.push_str(&format!(
                "        <trackParameters><name>{}</name></trackParameters>\n",
                xml_escape(&stem.name)
            ));
            xml.push_str(&format!(
                "        <audioClip clipAutoCrossfade=\"true\" crossFadeHeadClipID=\"-1\" crossFadeTailClipID=\"-1\" endPoint=\"{}\" fileID=\"{idx}\" hue=\"180\" id=\"{track_id}\" name=\"{}\" offline=\"false\" select=\"false\" sourceInPoint=\"0\" sourceOutPoint=\"{}\" startPoint=\"0\" zOrder=\"0\"/>\n",
                stem.sample_count,
                xml_escape(&stem.name),
                stem.sample_count,
            ));
            xml.push_str("      </audioTrack>\n");
        }
        xml.push_str("    </tracks>\n");
        xml.push_str("    <files>\n");
        for (idx, stem) in ctx.stems.iter().enumerate() {
            xml.push_str(&format!(
                "      <file id=\"{idx}\" importerPrivateSettings=\"\" mediaHandler=\"AmioWav\" relativePath=\"{}\"/>\n",
                xml_escape(&stem.relative_path)
            ));
        }
        xml.push_str("    </files>\n");
        xml.push_str("  </session>\n");
        xml.push_str("</sesx>\n");

        let sesx_name = format!("{}.sesx", ctx.session_slug);
        written.push(write_asset(
            out_dir,
            &sesx_name,
            "audition_sesx",
            xml.as_bytes(),
        )?);
        Ok(written)
    }
}

// ---------------------------------------------------------------------------
// 2. Logic Pro adapter (Sample-accurate markers CSV + AU/ARA interchange JSON)
// ---------------------------------------------------------------------------

pub struct LogicProAdapter;

impl EditorInterchangeAdapter for LogicProAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::LogicPro
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        let mut written = Vec::new();

        let mut csv =
            String::from("Number,Name,StartTime,Duration,StartSample,LengthSamples,Kind,Comment\n");
        for (idx, m) in ctx.markers.iter().enumerate() {
            let start_sample = sec_to_samples(m.start_s, ctx.sample_rate);
            let len_samples = sec_to_samples(m.duration_s, ctx.sample_rate);
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                idx + 1,
                csv_escape(&m.name),
                format_hms_ms(m.start_s),
                format_hms_ms(m.duration_s),
                start_sample,
                len_samples,
                m.kind.label(),
                csv_escape(&m.comment),
            ));
        }
        written.push(write_asset(
            out_dir,
            "logic-markers.csv",
            "logic_markers_csv",
            csv.as_bytes(),
        )?);

        let manifest = serde_json::json!({
            "schema_version": 1,
            "format": "logic-pro-interchange",
            "host_target": "Logic Pro (AU / ARA2 / WAV Stem Import)",
            "session_title": ctx.session_title,
            "sample_rate": ctx.sample_rate,
            "bit_depth": ctx.bit_depth.bits(),
            "source_signature_note": ctx.source_signature_note,
            "original_audio_opened": false,
            "tracks": ctx.stems.iter().enumerate().map(|(i, s)| serde_json::json!({
                "track_index": i + 1,
                "name": sanitize_display_text(&s.name, "Stem", 160),
                "relative_wav_path": s.relative_path,
                "start_sample": 0,
                "length_samples": s.sample_count,
                "channels": 1,
                "sha256": s.sha256,
            })).collect::<Vec<_>>(),
            "markers": ctx.markers.iter().enumerate().map(|(i, m)| serde_json::json!({
                "number": i + 1,
                "name": sanitize_display_text(&m.name, "Marker", 160),
                "start_s": clamp_marker_seconds(m.start_s),
                "duration_s": clamp_marker_seconds(m.duration_s),
                "start_sample": sec_to_samples(m.start_s, ctx.sample_rate),
                "length_samples": sec_to_samples(m.duration_s, ctx.sample_rate),
                "kind": m.kind,
                "comment": sanitize_display_text(&m.comment, "", 512),
            })).collect::<Vec<_>>(),
            "au_preset_state": ctx.engine_state,
        });
        let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
        written.push(write_asset(
            out_dir,
            "logic-interchange.json",
            "logic_interchange_json",
            &manifest_bytes,
        )?);
        Ok(written)
    }
}

// ---------------------------------------------------------------------------
// 3. Generic DAW / Audio Editor adapter (Standard CSV + interchange JSON)
// ---------------------------------------------------------------------------

pub struct GenericDawAdapter;

impl EditorInterchangeAdapter for GenericDawAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::GenericDaw
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        let mut written = Vec::new();

        let mut csv = String::from("Name,StartSec,DurationSec,StartSample,Kind,Comment\n");
        for m in ctx.markers {
            csv.push_str(&format!(
                "{},{:.6},{:.6},{},{},{}\n",
                csv_escape(&m.name),
                clamp_marker_seconds(m.start_s),
                clamp_marker_seconds(m.duration_s),
                sec_to_samples(m.start_s, ctx.sample_rate),
                m.kind.label(),
                csv_escape(&m.comment),
            ));
        }
        written.push(write_asset(
            out_dir,
            "markers.csv",
            "markers_csv",
            csv.as_bytes(),
        )?);

        let sanitized_markers: Vec<SessionMarker> = ctx
            .markers
            .iter()
            .map(|m| SessionMarker {
                name: sanitize_display_text(&m.name, "Marker", 160),
                start_s: clamp_marker_seconds(m.start_s),
                duration_s: clamp_marker_seconds(m.duration_s),
                kind: m.kind,
                comment: sanitize_display_text(&m.comment, "", 512),
            })
            .collect();
        let manifest = serde_json::json!({
            "schema_version": 1,
            "format": "vectracraft-daw-interchange",
            "session_title": ctx.session_title,
            "sample_rate": ctx.sample_rate,
            "bit_depth": ctx.bit_depth.bits(),
            "source_signature_note": ctx.source_signature_note,
            "original_audio_opened": false,
            "stems": ctx.stems.iter().map(|s| serde_json::json!({
                "name": sanitize_display_text(&s.name, "Stem", 160),
                "slug": s.slug,
                "relative_path": s.relative_path,
                "channels": 1,
                "sample_count": s.sample_count,
                "sha256": s.sha256,
            })).collect::<Vec<_>>(),
            "markers": sanitized_markers,
            "engine_state": ctx.engine_state,
        });
        let bytes = serde_json::to_vec_pretty(&manifest)?;
        written.push(write_asset(
            out_dir,
            "daw-interchange.json",
            "daw_interchange_json",
            &bytes,
        )?);
        Ok(written)
    }
}

// ---------------------------------------------------------------------------
// 4. ArtCraft SoundCraft adapter (aligned with craft-scraft-format schema)
// ---------------------------------------------------------------------------

pub struct SoundCraftAdapter;

impl EditorInterchangeAdapter for SoundCraftAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::SoundCraft
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        // Aligned with `craft-scraft-format` (`Source`, `FileFormat::Wav`, `TrackKind::Audio`,
        // `MemoryLocation`, `MarkerKind::Marker` / `MarkerKind::Selection`, `Audio Files/` layout).
        let sources: Vec<serde_json::Value> = ctx
            .stems
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                serde_json::json!({
                    "id": idx + 1,
                    "name": sanitize_display_text(&s.name, "Stem", 160),
                    "path": s.relative_path,
                    "channels": 1,
                    "frames": s.sample_count,
                    "sample_rate": ctx.sample_rate,
                    "format": "Wav",
                    "sha256": s.sha256,
                })
            })
            .collect();

        let tracks: Vec<serde_json::Value> = ctx
            .stems
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                let clean_name = sanitize_display_text(&s.name, "Stem", 160);
                serde_json::json!({
                    "id": idx + 1,
                    "name": clean_name,
                    "kind": "Audio",
                    "channel_format": "Mono",
                    "clips": [{
                        "id": idx + 1,
                        "name": clean_name,
                        "source_id": idx + 1,
                        "start": 0,
                        "end": s.sample_count,
                        "source_offset": 0,
                    }],
                })
            })
            .collect();

        let memory_locations: Vec<serde_json::Value> = ctx
            .markers
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                let start = sec_to_samples(m.start_s, ctx.sample_rate);
                let len = sec_to_samples(m.duration_s, ctx.sample_rate);
                let kind = if len > 0 { "Selection" } else { "Marker" };
                serde_json::json!({
                    "id": idx + 1,
                    "number": (idx + 1) as u32,
                    "name": sanitize_display_text(&m.name, "Marker", 160),
                    "kind": kind,
                    "start": start,
                    "end": start + len,
                    "comments": sanitize_display_text(&m.comment, "", 512),
                    "ruler": 1,
                })
            })
            .collect();

        let doc = serde_json::json!({
            "schema_version": 1,
            "format": "soundcraft-interchange",
            "compatible_crate": "craft-scraft-format",
            "session_extension": "scraft",
            "name": ctx.session_title,
            "sample_rate": ctx.sample_rate,
            "bit_depth": ctx.bit_depth.bits(),
            "source_signature_note": ctx.source_signature_note,
            "original_audio_opened": false,
            "sources": sources,
            "tracks": tracks,
            "memory_locations": memory_locations,
            "vectracraft_engine_state": ctx.engine_state,
        });
        let bytes = serde_json::to_vec_pretty(&doc)?;
        let filename = format!("{}.scraft.json", ctx.session_slug);
        Ok(vec![write_asset(
            out_dir,
            &filename,
            "soundcraft_scraft_json",
            &bytes,
        )?])
    }
}
