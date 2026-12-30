// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dedicated Volume V GPUI Spoke Module (`Bite 5B`: Engineer Import Intent & Noise-Decoupled
//! Upward Body Lift, Multi-Signal `VCS1MSB1` `0%..100%` Body-Lift Dial & Pre-Heal Source Recovery,
//! `Rosetta 204` (`RSB2`) Top-3 Signature Match & 3-Stage 4-Band Stereo Fault Healer, and 4-Band
//! Transducer Audition Strip + 5-Layer `.dspreset` / `.sfz` Export).
//!
//! Routes strictly through the central `crate::app` hub shell (`Law 10` Anti-Web Hub-and-Spoke
//! Topology: zero sideways spoke-to-spoke imports and `< 900` lines).

#![forbid(unsafe_code)]

use crate::app::{ExportContainerChoice, VectraCraftGpuiApp, WorkstationHubState};
use vectracraft_mono::app_session::DisplayTake;
use vectracraft_mono::equal_depth_canvas::UniversalWav;
use vectracraft_mono::ingest_intent_body_lift::{
    EngineerImportOptions, PriorCodecSignalState, UserImportIntent,
    execute_idempotent_engineer_audio_import, measure_stereo_k_weighted_lufs,
};
use vectracraft_mono::ingest_router::IngestPolicy;
use vectracraft_mono::report_export::atomic_write_bytes;
use vectracraft_mono::rosetta_204_signature_bank::{
    Rosetta204CatalogMatch, Rosetta204HealReport, heal_stereo_with_rosetta_204_catalog,
    lookup_rosetta_204_index, match_top3_rosetta_204_signatures,
};
use vectracraft_mono::vc_codec::{
    CodecImportIntentTag, DecodedVcs1Pocket, FULL_SONG_STREAM_CHUNK_FRAMES,
    SIG_CLIPPED_CRESTS_RESTORED, SIG_DROPOUT_HOLES_BRIDGED, SIG_PASSIVE_ROOM_HISS_PEELED,
    SIG_SUB_PLOSIVE_CONTAINED, SIG_UPWARD_BODY_LIFT_APPLIED, TransducerBand, UnifiedZoneSpec,
    build_minimal_mp3_with_xing_vbr_frame0, build_minimal_riff_wav_16bit,
    build_multi_signal_codec_bundle, dial_carrier_between_source_and_lifted_body,
    embed_vcs1_in_mp3_id3v24, embed_vcs1_in_riff_wav, emit_decent_sampler_5layer_groups_xml,
    emit_sfz_5layer_regions, plan_idempotent_reimport, probe_and_decode_any_dual_codec_container,
    reconstruct_pre_heal_source_from_patches, split_stereo_zone_into_4band_and_transient_layers,
    stream_splice_full_song_transducer_bands,
};

impl WorkstationHubState {
    /// Executes idempotent engineer-intent audio import (`0%` archival vs upward body lift) and
    /// packages a reversible `MultiSignalCodecBundle` (`VCS1MSB1`) with `RSB2` Rosetta 204 binding.
    pub fn execute_intent_import_and_build_bundle(
        &mut self,
        wav: &UniversalWav,
    ) -> (Vec<f32>, Vec<f32>, f64) {
        let prior_state = self.active_multi_signal_bundle.as_ref().map(|bundle_ref| {
            let mask = bundle_ref.ledger.signal_mask;
            PriorCodecSignalState {
                already_upward_body_lift: f64::from(bundle_ref.ledger.upward_body_lift_amount),
                already_peeled_room_hiss: (mask & SIG_PASSIVE_ROOM_HISS_PEELED) != 0,
                already_healed_faults: (mask
                    & (SIG_DROPOUT_HOLES_BRIDGED
                        | SIG_CLIPPED_CRESTS_RESTORED
                        | SIG_SUB_PLOSIVE_CONTAINED))
                    != 0,
                original_source_lufs: Some(f64::from(bundle_ref.ledger.source_lufs)),
            }
        });
        let opts = EngineerImportOptions::with_upward_body_lift(
            self.import_intent,
            self.import_body_lift_amount,
        );
        let res = execute_idempotent_engineer_audio_import(
            wav,
            opts,
            prior_state,
            IngestPolicy::default(),
        );
        let out_l_f64 = res.wav.ch_data.first().cloned().unwrap_or_default();
        let out_r_f64 = if res.wav.ch_data.len() > 1 {
            res.wav.ch_data[1].clone()
        } else {
            out_l_f64.clone()
        };
        let measured_lufs =
            measure_stereo_k_weighted_lufs(&out_l_f64, &out_r_f64, res.wav.sample_rate);
        self.last_engineer_import_lufs = Some(measured_lufs);
        self.ingest_route_receipt = Some(res.route_receipt.clone());

        let raw_l_f64 = wav.ch_data.first().cloned().unwrap_or_default();
        let raw_r_f64 = if wav.ch_data.len() > 1 {
            wav.ch_data[1].clone()
        } else {
            raw_l_f64.clone()
        };
        let top3 = match_top3_rosetta_204_signatures(
            &raw_l_f64,
            res.wav.sample_rate,
            &self.rosetta_204_bank,
        );
        let matched_idx = top3.first().and_then(|m| lookup_rosetta_204_index(m.id));
        let sig_88 = matched_idx
            .and_then(|idx| self.rosetta_204_bank.entries.get(usize::from(idx)))
            .map(|entry| entry.wire_88_bytes);
        self.top3_rosetta_204_matches = top3;

        let finite_f32 = |v: f64| -> f32 {
            let f = v as f32;
            if f.is_finite() { f } else { 0.0 }
        };
        let raw_l_f32: Vec<f32> = raw_l_f64.iter().map(|&v| finite_f32(v)).collect();
        let raw_r_f32: Vec<f32> = raw_r_f64.iter().map(|&v| finite_f32(v)).collect();
        let healed_l_f32: Vec<f32> = res
            .healed_pre_lift_left
            .iter()
            .map(|&v| finite_f32(v))
            .collect();
        let healed_r_f32: Vec<f32> = res
            .healed_pre_lift_right
            .iter()
            .map(|&v| finite_f32(v))
            .collect();
        let carrier_l_f32: Vec<f32> = out_l_f64.iter().map(|&v| finite_f32(v)).collect();
        let carrier_r_f32: Vec<f32> = out_r_f64.iter().map(|&v| finite_f32(v)).collect();

        let intent_tag = match self.import_intent {
            UserImportIntent::CatalogSampleZone => CodecImportIntentTag::CatalogSampleZone,
            UserImportIntent::SoloMicrophoneTake => CodecImportIntentTag::SoloMicrophoneTake,
            UserImportIntent::PolyphonicFullTrack => CodecImportIntentTag::PolyphonicFullTrack,
        };
        let mut mask = 0_u16;
        if self.import_body_lift_amount > 0.0 {
            mask |= SIG_UPWARD_BODY_LIFT_APPLIED | SIG_PASSIVE_ROOM_HISS_PEELED;
        }
        if res.heal_summary.repaired_dropout_spans > 0 {
            mask |= SIG_DROPOUT_HOLES_BRIDGED;
        }
        if res.heal_summary.declipped_plateaus > 0 {
            mask |= SIG_CLIPPED_CRESTS_RESTORED;
        }
        if res.heal_summary.attenuated_sub_plosive_frames > 0 {
            mask |= SIG_SUB_PLOSIVE_CONTAINED;
        }

        let bundle = build_multi_signal_codec_bundle(
            res.wav.sample_rate.clamp(8_000, 384_000),
            intent_tag,
            mask,
            matched_idx,
            sig_88,
            self.import_body_lift_amount as f32,
            res.input_lufs as f32,
            measured_lufs as f32,
            if self.import_body_lift_amount > 0.0 {
                -1.8
            } else {
                0.0
            },
            u16::try_from(res.heal_summary.repaired_dropout_spans).unwrap_or(u16::MAX),
            u16::try_from(res.heal_summary.declipped_plateaus).unwrap_or(u16::MAX),
            u32::try_from(res.heal_summary.attenuated_sub_plosive_frames).unwrap_or(u32::MAX),
            &raw_l_f32,
            &raw_r_f32,
            &healed_l_f32,
            &healed_r_f32,
            &carrier_l_f32,
            &carrier_r_f32,
        );
        self.carrier_body_dial_0_to_1 = 1.0;
        self.volume_v_status_note = format!(
            "VCS1MSB1 ready · {:.1} -> {:.1} LUFS (lift {:.0}%, patches {})",
            res.input_lufs,
            measured_lufs,
            self.import_body_lift_amount * 100.0,
            bundle.sparse_fault_patches.len()
        );
        self.active_carrier_stereo = Some((
            res.wav.sample_rate,
            carrier_l_f32.clone(),
            carrier_r_f32.clone(),
        ));
        self.active_multi_signal_bundle = Some(bundle);
        (carrier_l_f32, carrier_r_f32, measured_lufs)
    }

    /// Re-grades the active `MultiSignalCodecBundle` carrier continuously between `0.0` (source
    /// dynamics) and `1.0` (delivered upward body lift).
    pub fn dial_multi_signal_body(
        &mut self,
        dial_0_to_1: f32,
    ) -> Option<(u32, Vec<f32>, Vec<f32>)> {
        let clamped = if dial_0_to_1.is_finite() {
            dial_0_to_1.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.carrier_body_dial_0_to_1 = clamped;
        let (sr, ref carr_l, ref carr_r) = self.active_carrier_stereo.clone()?;
        let bundle = self.active_multi_signal_bundle.as_ref()?;
        let (out_l, out_r) =
            dial_carrier_between_source_and_lifted_body(sr, carr_l, carr_r, bundle, clamped);
        self.volume_v_status_note = format!(
            "Dialed VCS1MSB1 carrier to {:.0}% body lift ({} frames @ {} Hz).",
            clamped * 100.0,
            out_l.len(),
            sr
        );
        Some((sr, out_l, out_r))
    }

    /// Reconstructs the pre-heal archival baseline via `dial_carrier_between_source_and_lifted_body`
    /// (`0.0`), `reconstruct_pre_heal_source_from_patches`, and `plan_idempotent_reimport`.
    pub fn recover_pre_heal_source_stereo(&mut self) -> Option<(u32, Vec<f32>, Vec<f32>)> {
        let (sr, ref carr_l, ref carr_r) = self.active_carrier_stereo.clone()?;
        let bundle = self.active_multi_signal_bundle.as_ref()?;
        let (base_l, base_r) =
            dial_carrier_between_source_and_lifted_body(sr, carr_l, carr_r, bundle, 0.0);
        let (rec_l, rec_r) = reconstruct_pre_heal_source_from_patches(
            &base_l,
            &base_r,
            &bundle.sparse_fault_patches,
        );
        let guard =
            plan_idempotent_reimport(bundle, carr_l, carr_r, self.import_body_lift_amount as f32);
        self.carrier_body_dial_0_to_1 = 0.0;
        self.volume_v_status_note = format!(
            "Recovered pre-heal source ({} Q15 patches) · Re-import Δlift {:.2}, skip-heal={}",
            bundle.sparse_fault_patches.len(),
            guard.incremental_upward_body_lift,
            guard.skip_redundant_fault_heal
        );
        Some((sr, rec_l, rec_r))
    }

    /// Matches Top-3 `Rosetta204SignatureBank` (`RSB2`) priors against `mono_pcm`.
    pub fn match_rosetta_204_top3(
        &mut self,
        mono_pcm: &[f64],
        sample_rate: u32,
    ) -> Vec<Rosetta204CatalogMatch> {
        let top = match_top3_rosetta_204_signatures(mono_pcm, sample_rate, &self.rosetta_204_bank);
        if let Some(best) = top.first() {
            self.volume_v_status_note = format!(
                "RSB2 Top-1: {} ({:.1}% similarity · CRC 0x{:08X})",
                best.display_name, best.similarity_pct, self.rosetta_204_bank.crc32
            );
        }
        self.top3_rosetta_204_matches = top.clone();
        top
    }

    /// Repairs stereo audio using the 3-stage 4-band Rosetta 204 fault healer.
    pub fn heal_stereo_rosetta_204(
        &mut self,
        sample_rate: u32,
        left: &[f64],
        right: &[f64],
        instrument_id: Option<&str>,
    ) -> Rosetta204HealReport {
        let rep = heal_stereo_with_rosetta_204_catalog(
            sample_rate,
            left,
            right,
            instrument_id,
            0.98,
            &self.rosetta_204_bank,
        );
        self.volume_v_status_note = format!(
            "RSB2 4-Band Healer ({}) · dropouts {}, declip {}, plosives {}",
            rep.matched_rosetta_id,
            rep.heal_summary.repaired_dropout_spans,
            rep.heal_summary.declipped_plateaus,
            rep.heal_summary.attenuated_sub_plosive_frames
        );
        self.last_rosetta_204_heal = Some(rep.clone());
        rep
    }

    /// Streams `left`/`right` through `stream_splice_full_song_transducer_bands` and decomposes
    /// 5 sampler layers via `split_stereo_zone_into_4band_and_transient_layers` +
    /// `recombine_with_layer_gains_db`.
    pub fn audition_transducer_band_or_transient(
        &mut self,
        sample_rate: u32,
        left: &[f32],
        right: &[f32],
        band_filter: Option<TransducerBand>,
        transient_only: bool,
    ) -> (Vec<f32>, Vec<f32>, f64) {
        self.active_transducer_band_filter = band_filter;
        self.transient_solo_active = transient_only;
        let n = left.len().min(right.len());
        if n == 0 {
            return (Vec::new(), Vec::new(), -120.0);
        }
        let safe_sr = sample_rate.clamp(8_000, 384_000);
        let mut streamed_band_l = Vec::with_capacity(n);
        let mut streamed_band_r = Vec::with_capacity(n);
        let receipt = stream_splice_full_song_transducer_bands(
            safe_sr,
            n as u64,
            FULL_SONG_STREAM_CHUNK_FRAMES,
            |offset, out_l, out_r| {
                let s0 = usize::try_from(offset).unwrap_or(n).min(n);
                let count = out_l.len().min(out_r.len()).min(n.saturating_sub(s0));
                out_l[..count].copy_from_slice(&left[s0..s0 + count]);
                out_r[..count].copy_from_slice(&right[s0..s0 + count]);
                count
            },
            |chunk| {
                if let Some(band) = band_filter {
                    let b_idx = band.index();
                    streamed_band_l.extend_from_slice(chunk.band_left[b_idx]);
                    streamed_band_r.extend_from_slice(chunk.band_right[b_idx]);
                } else {
                    for frame_idx in 0..chunk.frames {
                        let mut sum_l = 0.0_f32;
                        let mut sum_r = 0.0_f32;
                        for b_idx in 0..chunk.band_left.len() {
                            sum_l += chunk.band_left[b_idx][frame_idx];
                            sum_r += chunk.band_right[b_idx][frame_idx];
                        }
                        streamed_band_l.push(sum_l);
                        streamed_band_r.push(sum_r);
                    }
                }
            },
        );
        let split_set =
            split_stereo_zone_into_4band_and_transient_layers(sample_rate, &left[..n], &right[..n]);
        let (out_l, out_r) = if transient_only {
            split_set.recombine_with_layer_gains_db(&[-96.0, -96.0, -96.0, -96.0, 0.0])
        } else if band_filter.is_some() {
            (streamed_band_l, streamed_band_r)
        } else {
            split_set.recombine_with_layer_gains_db(&[0.0, 0.0, 0.0, 0.0, 0.0])
        };
        self.last_4band_layer_set = Some(split_set);
        (out_l, out_r, receipt.null_residual_dbfs)
    }

    /// Generates 5-layer `DecentSampler` `<groups>` XML and `SFZ` `CC70..CC74` region definitions
    /// for `stem_prefix` (`SubBassBody`, `LowMidBody`, `VocalPresenceBody`, `TrebleAirBody`,
    /// `BroadbandAttackTransient`).
    pub fn build_5layer_sampler_definitions(
        &mut self,
        sample_rate: u32,
        left: &[f32],
        right: &[f32],
        stem_prefix: &str,
        root_midi: u8,
    ) -> (String, String) {
        let split_set = split_stereo_zone_into_4band_and_transient_layers(sample_rate, left, right);
        self.last_4band_layer_set = Some(split_set);
        let zone = UnifiedZoneSpec {
            sample_path: format!("{stem_prefix}.wav"),
            root_midi: root_midi.min(127),
            lo_midi: 0,
            hi_midi: 127,
            lo_vel: 1,
            hi_vel: 127,
            ..UnifiedZoneSpec::default()
        };
        let groups_xml = emit_decent_sampler_5layer_groups_xml(&zone, stem_prefix);
        let dspreset_doc = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DecentSampler minVersion=\"1.0.0\">\n{groups_xml}</DecentSampler>\n"
        );
        let sfz_doc = emit_sfz_5layer_regions(&zone, stem_prefix);
        self.last_5layer_export_preview = Some((dspreset_doc.clone(), sfz_doc.clone()));
        (dspreset_doc, sfz_doc)
    }
}

impl VectraCraftGpuiApp {
    // --- Subsystem 11: Engineer Import Intent & Noise-Decoupled Upward Body Lift ---

    pub fn cycle_engineer_import_intent(&mut self) {
        self.hub.import_intent = match self.hub.import_intent {
            UserImportIntent::CatalogSampleZone => UserImportIntent::SoloMicrophoneTake,
            UserImportIntent::SoloMicrophoneTake => UserImportIntent::PolyphonicFullTrack,
            UserImportIntent::PolyphonicFullTrack => UserImportIntent::CatalogSampleZone,
        };
        self.request_repaint();
    }

    pub fn set_import_body_lift_amount(&mut self, amount_0_to_1: f64) {
        self.hub.import_body_lift_amount = if amount_0_to_1.is_finite() {
            amount_0_to_1.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.request_repaint();
    }

    pub fn run_engineer_intent_body_lift_import(&mut self) {
        let Some(wav) = self.build_active_universal_wav() else {
            self.error_banner =
                Some("Load an audio take before running Engineer Intent Import.".to_owned());
            self.request_repaint();
            return;
        };
        let sr = wav.sample_rate;
        let (carr_l, carr_r, lufs) = self.hub.execute_intent_import_and_build_bundle(&wav);
        self.stage_volume_v_preview_samples(
            sr,
            &carr_l,
            &carr_r,
            format!(
                "vol-v-intent-lift-{:.2}-lufs-{:.1}",
                self.hub.import_body_lift_amount, lufs
            ),
        );
        self.select_take(DisplayTake::CandidatePreview);
        self.mark_workstation_dirty("Engineer Import Intent & Upward Body Lift");
        self.status_line = self.hub.volume_v_status_note.clone();
        self.error_banner = None;
        self.request_repaint();
    }

    // --- Subsystem 12: Multi-Signal VCS1MSB1 0..100% Body-Lift Dial & Source Recovery ---

    pub fn build_and_probe_active_multi_signal_bundle(&mut self) {
        let Some(wav) = self.build_active_universal_wav() else {
            self.error_banner = Some(
                "Load an audio take before packaging a VCS1MSB1 Multi-Signal Bundle.".to_owned(),
            );
            self.request_repaint();
            return;
        };
        let sr = wav.sample_rate;
        let (carr_l, carr_r, _lufs) = self.hub.execute_intent_import_and_build_bundle(&wav);
        let Some(bundle) = self.hub.active_multi_signal_bundle.as_ref() else {
            self.request_repaint();
            return;
        };
        let pocket = bundle.to_vcs1_bytes();
        let safe_sr = sr.clamp(8_000, 384_000);
        let pcm16: Vec<i16> = carr_l
            .iter()
            .take((safe_sr as usize).saturating_mul(4))
            .map(|&s| {
                let clamped = if s.is_finite() {
                    s.clamp(-0.999, 0.999)
                } else {
                    0.0
                };
                (clamped * 32_767.0).round() as i16
            })
            .collect();
        let container_bytes = match self.hub.export_container {
            ExportContainerChoice::Id3v24Mp3 => {
                let mp3 = build_minimal_mp3_with_xing_vbr_frame0(3);
                embed_vcs1_in_mp3_id3v24(&mp3, &pocket).unwrap_or_else(|_| pocket.clone())
            }
            _ => {
                let riff = build_minimal_riff_wav_16bit(&pcm16, sr, 1);
                embed_vcs1_in_riff_wav(&riff, &pocket).unwrap_or_else(|_| pocket.clone())
            }
        };
        match probe_and_decode_any_dual_codec_container(&container_bytes) {
            Ok(Some((kind, DecodedVcs1Pocket::MultiSignalBundle(decoded)))) => {
                let msg = format!(
                    "Probed VCS1MSB1 in {kind:?} ({} B pocket, src {:.1} LUFS -> carrier {:.1} LUFS, CRC 0x{:08X}).",
                    pocket.len(),
                    decoded.ledger.source_lufs,
                    decoded.ledger.carrier_lufs,
                    decoded.ledger.carrier_pcm_crc32
                );
                self.hub.volume_v_status_note = msg.clone();
                self.hub.last_export_summary = Some(msg.clone());
                self.status_line = msg;
                self.error_banner = None;
            }
            Ok(_) => {
                self.error_banner = Some(
                    "Container probe succeeded without VCS1MSB1 MultiSignalBundle tag.".to_owned(),
                );
            }
            Err(err) => {
                self.error_banner = Some(format!("Multi-signal Dual-Codec probe failed: {err:?}"));
            }
        }
        self.stage_volume_v_preview_samples(sr, &carr_l, &carr_r, "vcs1msb1-packaged".to_owned());
        self.request_repaint();
    }

    pub fn set_multi_signal_carrier_body_dial(&mut self, dial_0_to_1: f32) {
        if self.hub.active_multi_signal_bundle.is_none()
            && let Some(wav) = self.build_active_universal_wav()
        {
            let _ = self.hub.execute_intent_import_and_build_bundle(&wav);
        }
        if let Some((sr, out_l, out_r)) = self.hub.dial_multi_signal_body(dial_0_to_1) {
            self.stage_volume_v_preview_samples(
                sr,
                &out_l,
                &out_r,
                format!("vcs1msb1-dial-{:.3}", self.hub.carrier_body_dial_0_to_1),
            );
            self.select_take(DisplayTake::CandidatePreview);
            self.status_line = self.hub.volume_v_status_note.clone();
            self.error_banner = None;
        }
        self.request_repaint();
    }

    pub fn recover_pre_heal_original_from_bundle(&mut self) {
        if self.hub.active_multi_signal_bundle.is_none()
            && let Some(wav) = self.build_active_universal_wav()
        {
            let _ = self.hub.execute_intent_import_and_build_bundle(&wav);
        }
        if let Some((sr, rec_l, rec_r)) = self.hub.recover_pre_heal_source_stereo() {
            self.stage_volume_v_preview_samples(
                sr,
                &rec_l,
                &rec_r,
                "vcs1msb1-recovered-pre-heal".to_owned(),
            );
            self.select_take(DisplayTake::CandidatePreview);
            self.status_line = self.hub.volume_v_status_note.clone();
            self.error_banner = None;
        } else {
            self.error_banner =
                Some("Load an audio take before recovering pre-heal source baseline.".to_owned());
        }
        self.request_repaint();
    }

    // --- Subsystem 13: Rosetta 204 RSB2 Signature Match & 3-Stage 4-Band Stereo Healer ---

    pub fn run_rosetta_204_signature_match(&mut self) {
        let Some((sr, left, _right)) = self.active_stereo_f32() else {
            self.error_banner =
                Some("Load an audio take before matching Rosetta 204 signatures.".to_owned());
            self.request_repaint();
            return;
        };
        let mono_f64: Vec<f64> = left.iter().map(|&x| f64::from(x)).collect();
        let _top = self.hub.match_rosetta_204_top3(&mono_f64, sr);
        self.status_line = self.hub.volume_v_status_note.clone();
        self.error_banner = None;
        self.request_repaint();
    }

    pub fn run_rosetta_204_four_band_stereo_heal(&mut self) {
        let Some((sr, left, right)) = self.active_stereo_f32() else {
            self.error_banner = Some(
                "Load an audio take before running Rosetta 204 4-Band Stereo Healer.".to_owned(),
            );
            self.request_repaint();
            return;
        };
        let left_f64: Vec<f64> = left.iter().map(|&x| f64::from(x)).collect();
        let right_f64: Vec<f64> = right.iter().map(|&x| f64::from(x)).collect();
        let preferred_id = self.hub.top3_rosetta_204_matches.first().map(|m| m.id);
        let rep = self
            .hub
            .heal_stereo_rosetta_204(sr, &left_f64, &right_f64, preferred_id);
        let healed_l: Vec<f32> = rep
            .healed_left
            .iter()
            .map(|&v| {
                let f = v as f32;
                if f.is_finite() { f } else { 0.0 }
            })
            .collect();
        let healed_r: Vec<f32> = rep
            .healed_right
            .iter()
            .map(|&v| {
                let f = v as f32;
                if f.is_finite() { f } else { 0.0 }
            })
            .collect();
        self.stage_volume_v_preview_samples(
            sr,
            &healed_l,
            &healed_r,
            format!("rsb2-healed-{}", rep.matched_rosetta_id),
        );
        self.select_take(DisplayTake::CandidatePreview);
        self.mark_workstation_dirty("Rosetta 204 4-Band Stereo Heal");
        self.status_line = self.hub.volume_v_status_note.clone();
        self.error_banner = None;
        self.request_repaint();
    }

    // --- Subsystem 14: 4-Band Transducer Audition Strip & 5-Layer .dspreset/.sfz Export ---

    pub fn select_transducer_band_audition(
        &mut self,
        band: Option<TransducerBand>,
        transient_only: bool,
    ) {
        let Some((sr, left, right)) = self.active_stereo_f32() else {
            self.error_banner =
                Some("Load an audio take before auditioning 4-Band Transducer streams.".to_owned());
            self.request_repaint();
            return;
        };
        let (out_l, out_r, null_db) =
            self.hub
                .audition_transducer_band_or_transient(sr, &left, &right, band, transient_only);
        let tag = if transient_only {
            "BroadbandAttackTransient"
        } else if let Some(b) = band {
            b.label()
        } else {
            "All 4 Transducer Bands (Unity Sum)"
        };
        self.stage_volume_v_preview_samples(
            sr,
            &out_l,
            &out_r,
            format!("transducer-audition-{tag}"),
        );
        self.select_take(DisplayTake::CandidatePreview);
        self.status_line = format!("Transducer Audition: {tag} · Archival Null {null_db:.1} dBFS.");
        self.error_banner = None;
        self.request_repaint();
    }

    pub fn generate_5layer_dspreset_and_sfz_preview(&mut self) {
        let (sr, left, right) = self.active_stereo_f32().unwrap_or_else(|| {
            let synth: Vec<f32> = (0..4_096)
                .map(|idx| {
                    (0.3 * (std::f64::consts::TAU * 220.0 * (idx as f64) / 48_000.0).sin()) as f32
                })
                .collect();
            (48_000, synth.clone(), synth)
        });
        let stem = sanitize_sampler_export_stem(
            self.session.source_name.as_deref(),
            "VectraCraft_Zone",
        );
        let (ds_xml, sfz_txt) =
            self.hub
                .build_5layer_sampler_definitions(sr, &left, &right, &stem, 60);
        self.status_line = format!(
            "Generated 5-Layer .dspreset ({} B) + .sfz ({} B, CC70..CC74) for {stem}.",
            ds_xml.len(),
            sfz_txt.len()
        );
        self.error_banner = None;
        self.request_repaint();
    }

    pub fn trigger_export_5layer_dspreset_and_sfz_to_folder(&mut self) {
        self.generate_5layer_dspreset_and_sfz_preview();
        let Some((ds_xml, sfz_txt)) = self.hub.last_5layer_export_preview.clone() else {
            return;
        };
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            let stem = sanitize_sampler_export_stem(
                self.session.source_name.as_deref(),
                "VectraCraft_Zone",
            );
            let ds_path = dir.join(format!("{stem}_5layer.dspreset"));
            let sfz_path = dir.join(format!("{stem}_5layer.sfz"));
            match (
                atomic_write_bytes(&ds_path, ds_xml.as_bytes()),
                atomic_write_bytes(&sfz_path, sfz_txt.as_bytes()),
            ) {
                (Ok(()), Ok(())) => {
                    self.status_line = format!(
                        "Exported 5-Layer .dspreset & .sfz -> {} / {}",
                        ds_path.display(),
                        sfz_path.display()
                    );
                    self.error_banner = None;
                }
                (Err(err), _) | (_, Err(err)) => {
                    self.error_banner = Some(format!("5-Layer sampler export failed: {err}"));
                }
            }
            self.request_repaint();
        }
    }
}

fn sanitize_sampler_export_stem(raw_name: Option<&str>, fallback: &str) -> String {
    let raw = raw_name.unwrap_or(fallback).trim();
    let without_ext = raw
        .strip_suffix(".wav")
        .or_else(|| raw.strip_suffix(".WAV"))
        .unwrap_or(raw);
    let mut cleaned = String::with_capacity(without_ext.len());
    for ch in without_ext.chars() {
        if matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || ch.is_control() {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", "_");
    }
    let trimmed = cleaned
        .trim_matches(|ch: char| ch == '.' || ch == '_' || ch.is_whitespace());
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use vectracraft_mono::settings_store::VectraCraftSettings;

    #[test]
    fn sanitized_5layer_sampler_export_stem_strips_slashes_and_traversal() {
        let hum_label = sanitize_sampler_export_stem(
            Some("Guitar [XLR/Hi-Z Hum Cleanse].wav"),
            "VectraCraft_Zone",
        );
        assert!(!hum_label.contains('/'));
        assert!(!hum_label.contains('\\'));
        assert!(!hum_label.contains(".."));
        let export_dir = Path::new("/tmp/vc_5layer_export");
        assert_eq!(
            export_dir
                .join(format!("{hum_label}_5layer.dspreset"))
                .parent(),
            Some(export_dir)
        );

        let traversal = sanitize_sampler_export_stem(Some("../../etc/passwd"), "VectraCraft_Zone");
        assert!(!traversal.contains('/'));
        assert!(!traversal.contains(".."));
        assert_eq!(
            export_dir
                .join(format!("{traversal}_5layer.sfz"))
                .parent(),
            Some(export_dir)
        );
        assert_eq!(
            sanitize_sampler_export_stem(Some("///...///"), "VectraCraft_Zone"),
            "VectraCraft_Zone"
        );
    }

    #[test]
    fn volume_v_doorknobs_execute_end_to_end() {
        let sr = 44_100_u32;
        let frames = 4_096_usize;
        let mut left_f64 = Vec::with_capacity(frames);
        let mut right_f64 = Vec::with_capacity(frames);
        for n in 0..frames {
            let t = (n as f64) / f64::from(sr);
            let env = if n < 512 { 0.70 } else { 0.07 };
            let sample_val = env
                * (0.65 * (std::f64::consts::TAU * 220.0 * t).sin()
                    + 0.25 * (std::f64::consts::TAU * 660.0 * t).sin());
            left_f64.push(sample_val);
            right_f64.push(sample_val * 0.97);
        }

        let mut hub = WorkstationHubState::new(&VectraCraftSettings::default());
        assert_eq!(hub.codec_inventory.native_codecs.len(), 24);
        assert_eq!(hub.rosetta_204_bank.entries.len(), 204);

        let mut dropout_l = left_f64.clone();
        let mut dropout_r = right_f64.clone();
        for slot in &mut dropout_l[1_100..1_112] {
            *slot = 0.0;
        }
        for slot in &mut dropout_r[1_100..1_112] {
            *slot = 0.0;
        }
        let univ = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: Vec::from([dropout_l.clone(), dropout_r.clone()]),
        };
        hub.import_intent = UserImportIntent::SoloMicrophoneTake;
        hub.import_body_lift_amount = 0.0;
        let (_arch_l, _arch_r, arch_lufs) = hub.execute_intent_import_and_build_bundle(&univ);
        hub.active_multi_signal_bundle = None;
        hub.import_body_lift_amount = 0.70;
        let (_lift_l, _lift_r, lift_lufs) = hub.execute_intent_import_and_build_bundle(&univ);
        assert!(lift_lufs >= arch_lufs - 0.5);

        let (_sr0, dialed_zero_l, _dialed_zero_r) = hub.dial_multi_signal_body(0.0).unwrap();
        let (_sr1, dialed_full_l, _dialed_full_r) = hub.dial_multi_signal_body(1.0).unwrap();
        assert_eq!(dialed_zero_l.len(), dialed_full_l.len());
        let (_sr_rec, rec_l, _rec_r) = hub.recover_pre_heal_source_stereo().unwrap();
        assert_eq!(rec_l.len(), frames);

        let top3 = hub.match_rosetta_204_top3(&left_f64, sr);
        assert_eq!(top3.len(), 3);
        let heal_rep = hub.heal_stereo_rosetta_204(sr, &dropout_l, &dropout_r, Some(top3[0].id));
        assert!(heal_rep.heal_summary.repaired_dropout_spans >= 1);

        let left_f32: Vec<f32> = left_f64.iter().map(|&v| v as f32).collect();
        let right_f32: Vec<f32> = right_f64.iter().map(|&v| v as f32).collect();
        let (aud_l, _aud_r, null_db) = hub.audition_transducer_band_or_transient(
            sr,
            &left_f32,
            &right_f32,
            Some(TransducerBand::LowMidWoofer),
            false,
        );
        assert_eq!(aud_l.len(), frames);
        assert!(null_db < -110.0);
        let (ds_xml, sfz_txt) =
            hub.build_5layer_sampler_definitions(sr, &left_f32, &right_f32, "Samples/Note_A3", 57);
        assert!(ds_xml.contains("<groups>") && ds_xml.contains("SubBassBody"));
        assert!(sfz_txt.contains("<region>") && sfz_txt.contains("amplitude_oncc70=100"));
    }
}
