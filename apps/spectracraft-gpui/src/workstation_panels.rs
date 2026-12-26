// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Phase 4 Native GPUI Workstation Modals, Inspector Cards & Off-Thread Controllers.
//!
//! Wires previously headless `spectracraft-mono`, `sc-reperform`, `sc-instruments`, and `vc-codec`
//! modules into the native GPUI desktop surface without touching audio/canvas thread seams:
//! 1. Persistent Preferences Modal (`settings_store::{load_settings, save_settings, reset_settings}`).
//! 2. Non-blocking Release / Dependency Update Badge & Modal (`update_manager`).
//! 3. Disk-backed `RevisionLedger`, Reversible `Flatten`/`Unflatten` (`vc_codec`), and Dirty-Close Modal.
//! 4. Off-thread Multi-File Batch Queue (`Laws 31–34`: `MirrorReceiptV2` + `RealRecordingWassersteinHealer`).
//! 5. Bedroom Conditioning (`translation_layer`), 4-Format Clean-Room Sampler Import (`vc_codec::sampler_bridge`
//!    with `.dsproduct` DRM refusal), and 5-Container Dual-Codec / 3-Tier DRM-Free Export (`Laws 38 & 42`).
//! 6. Searchable 972-Microphone Picker (`studio_catalog::mic_catalog`), Timeline `MarkerKind` Flags
//!    (`daw_bridge::SessionMarker`), and Four-Layer Triangulation + Top-3 Rosetta Swatch Inspector (`Laws 39–44`).
//! 7. `RFC-0029` Keyboard Shortcut Overlay (`?` / `Cmd+K`) and Loudness-Matched A/B Instant `Bypass` (`B`).

#![forbid(unsafe_code)]

use crate::app::SpectraCraftGpuiApp;
use crate::inspector::artcraft_slider_row;
use crate::theme;
use gpui::{Context, IntoElement, div, prelude::*, px};
use spectracraft_mono::app_session::{AudioArtifact, AudioOrigin, DisplayTake};
use spectracraft_mono::book_priors::{
    DEFAULT_RSB1_RELATIVE_PATH, InstrumentFamily, PhysicalDispersionLaw,
    load_rosetta_204_catalog_with_optional_rsb1, synthesize_swatch_for_book_prior,
};
use spectracraft_mono::codec_and_library_autodiscovery::{
    AutoDiscoveryScanConfig, DiscoveryPassSummary, DiscoveryStateLedger,
    OptInIngestedSamplerCatalog, UniversalCodecInventory, default_platform_host_codec_roots,
    discover_universal_codec_inventory,
};
use spectracraft_mono::daw_bridge::{MarkerKind, SessionMarker};
use spectracraft_mono::equal_depth_canvas::{
    EqualDepthConfig, EqualDepthWaveImageResult, UniversalWav, apply_dynamic_velocity_blend,
    build_locked_two_take_ab_wav_24bit, rerecord_to_equal_depth_studio_canvas,
};
use spectracraft_mono::four_layer_triangulation::{
    FourLayerTriangulationConfig, GuardrailStatus, solve_four_layer_triangulation,
};
use spectracraft_mono::ingest_intent_body_lift::{
    EngineerImportOptions, PriorCodecSignalState, UserImportIntent,
    execute_idempotent_engineer_audio_import, measure_stereo_k_weighted_lufs,
};
use spectracraft_mono::ingest_router::{
    IngestMode, IngestPolicy, IngestRouteReceipt, route_incoming_audio_asset,
};
use spectracraft_mono::non_destructive_batch_mirror::{
    BatchMirrorRunReport, BatchOutputMode, StandaloneVectorExtension,
};
use spectracraft_mono::platform;
use spectracraft_mono::real_recording_acoustic_guard_and_healer::RealRecordingWassersteinHealer;
use spectracraft_mono::report_export::atomic_write_bytes;
use spectracraft_mono::rosetta_204_signature_bank::{
    Rosetta204CatalogMatch, Rosetta204HealReport, Rosetta204SignatureBank,
    heal_stereo_with_rosetta_204_catalog, lookup_rosetta_204_index,
    match_top3_rosetta_204_signatures, materialize_rosetta_204_signature_bank,
};
use spectracraft_mono::rosetta_swatches::{
    ExportTier, HarvestedRosettaSwatch, OverEditAuditReport, SwatchMatchEntry,
    audit_working_take_over_edit, encode_vcs1_with_optional_room_floor, export_by_tier,
    extract_sonic_signature, match_top3_rosetta_swatches,
};
use spectracraft_mono::rosetta_v2_contract::{
    PhysicalDispersionKind, RosettaFamily, RosettaPriorView,
};
use spectracraft_mono::scvec_v2_engine::{
    MirrorReceiptV2, RosettaMirrorVerdict, audit_outgest_with_rosetta_receipt,
    ingest_with_rosetta_prior, outgest_with_rosetta_prior,
};
use spectracraft_mono::session_ledger::{DryRevisionMeta, RevisionLedger};
use spectracraft_mono::settings_store::{
    SpectraCraftSettings, load_settings, reset_settings, save_settings,
};
use spectracraft_mono::soft_track_rerecorder::{
    SoftTrackReRecordResult, rerecord_soft_track_to_24bit_headroom,
};
use spectracraft_mono::studio_catalog::{MicEntry, mic_catalog};
use spectracraft_mono::translation_layer::{
    BedroomProfile, analyze_from_bedroom_recording, condition_bedroom_for_analysis,
};
use spectracraft_mono::update_manager::{
    UpdateCheckReport, apply_download_later, apply_not_now, run_update_check,
};
use spectracraft_mono::vc_codec::{
    BiquadTransfer, BoundedWaveImageLruCache, CodecImportIntentTag, ColdMicroBurstReceipt,
    CompoundFlattenReceipt, DecodedVcs1Pocket, DsEngineVocabulary, DsPreflightError,
    DualCodecContainerKind, FULL_SONG_STREAM_CHUNK_FRAMES, FlatStereoZoneArena,
    MASTER_TICKS_PER_SEC, MultiSignalCodecBundle, PartialStroke, PrecomputedMcltKernel1024,
    ResonatorStroke, SIG_CLIPPED_CRESTS_RESTORED, SIG_DROPOUT_HOLES_BRIDGED,
    SIG_PASSIVE_ROOM_HISS_PEELED, SIG_SUB_PLOSIVE_CONTAINED, SIG_UPWARD_BODY_LIFT_APPLIED,
    SamplerSplitLayerSet, SteffenSpline, TonalTubePrimitive, TransducerBand, TransientStrokeAtom,
    UnifiedZoneSpec, VectorCanvasLayer, VectorCodecSceneV1, VirtualZoneDescriptor, WaveImageTier,
    ZeroHandleVirtualMount, build_minimal_m4a_header, build_minimal_mp3_with_xing_vbr_frame0,
    build_minimal_riff_wav_16bit, build_mixed_pkzip_dslibrary, build_multi_signal_codec_bundle,
    count_open_file_descriptors, dial_carrier_between_source_and_lifted_body,
    dispatch_clean_room_sampler_import, embed_vcs1_in_mp3_id3v24, embed_vcs1_in_riff_wav,
    emit_decent_sampler_5layer_groups_xml, emit_sfz_5layer_regions,
    encode_flac_chained_vcs1_blocks, flatten_layers_to_compound_vector, hz_to_cents,
    inject_m4a_uuid_vcs1_pocket, lift_stereo_zone_to_flat_arena,
    mount_loose_wav_folder_zero_handle, mount_pkzip_dslibrary_zero_handle,
    plan_idempotent_reimport, probe_and_decode_any_dual_codec_container,
    probe_any_dual_codec_container, reconstruct_pre_heal_source_from_patches,
    split_stereo_zone_into_4band_and_transient_layers, stream_cold_note_on_first_block,
    stream_splice_full_song_transducer_bands, unflatten_compound_layer,
    warm_zone_from_onset_into_lru, write_dual_codec_aiff, write_dual_codec_bw64,
};
use spectracraft_mono::visualization::{FrequencyScale, SpectrogramColorMap};
use std::path::{Path, PathBuf};

/// Default bounded RAM budget (`256 MiB`) for ephemeral Tight-Gabor Wave-Image LRU streaming (`Law 47`).
const DEFAULT_WAVE_IMAGE_LRU_BUDGET_BYTES: usize = 256 * 1024 * 1024;

/// Active Phase-4 workstation modal sheet (mutually exclusive overlay).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveWorkstationModal {
    Preferences,
    UpdateManager,
    BatchQueue,
    SamplerImport,
    DualCodecExport,
    MicPicker,
    ShortcutOverlay,
    DirtyCloseConfirm,
}

/// Pending action gated behind the Dirty-Close Confirmation Modal when `is_dirty` is true.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingDirtyCloseTarget {
    CloseSession,
    QuitApplication,
}

/// Selectable Dual-Codec / Pure-Vector output container format (`Law 38`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportContainerChoice {
    RiffWav,
    BroadcastBw64,
    Rfc9639Flac,
    AppleAiff,
    IsoBmffM4a,
    Id3v24Mp3,
    PureVcpack,
}

impl ExportContainerChoice {
    pub const ALL: [Self; 7] = [
        Self::RiffWav,
        Self::BroadcastBw64,
        Self::Rfc9639Flac,
        Self::AppleAiff,
        Self::IsoBmffM4a,
        Self::Id3v24Mp3,
        Self::PureVcpack,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::RiffWav => ".wav (RIFF + vcs1/vcrc)",
            Self::BroadcastBw64 => ".bw64 (ITU-R BS.2088 64-bit)",
            Self::Rfc9639Flac => ".flac (RFC 9639 Shards)",
            Self::AppleAiff => ".aiff (80-bit IEEE + VCS1)",
            Self::IsoBmffM4a => ".m4a (ISO-BMFF uuid Pocket)",
            Self::Id3v24Mp3 => ".mp3 (ID3v2.4 Unsync PRIV)",
            Self::PureVcpack => ".vcpack (Pure VCS1 Stream)",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::RiffWav => "wav",
            Self::BroadcastBw64 => "bw64",
            Self::Rfc9639Flac => "flac",
            Self::AppleAiff => "aiff",
            Self::IsoBmffM4a => "m4a",
            Self::Id3v24Mp3 => "mp3",
            Self::PureVcpack => "vcpack",
        }
    }
}

/// Active Layer-1..4 view tab inside the Four-Layer Triangulation Inspector (`Laws 39–44`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriangulationLayerFocus {
    OriginalTake,
    PureVectorTwin,
    RosettaTop3Swatches,
    WorkingTriangulatedTake,
}

impl TriangulationLayerFocus {
    pub const ALL: [Self; 4] = [
        Self::OriginalTake,
        Self::PureVectorTwin,
        Self::RosettaTop3Swatches,
        Self::WorkingTriangulatedTake,
    ];

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::OriginalTake => "L1 Original",
            Self::PureVectorTwin => "L2 100% Vector",
            Self::RosettaTop3Swatches => "L3 Rosetta Top-3",
            Self::WorkingTriangulatedTake => "L4 Working Take",
        }
    }
}

/// Per-file summary row in the `Laws 31–34` Batch Queue drawer.
#[derive(Debug, Clone)]
pub struct BatchStemJobRow {
    pub path: PathBuf,
    pub sample_rate: u32,
    pub micro_dropouts_detected: usize,
    pub micro_dropouts_healed: usize,
    pub receipt: Option<MirrorReceiptV2>,
    pub verdict_badge: String,
    pub passed_perceptual_gate: bool,
}

/// Cached Four-Layer Triangulation + Top-3 Rosetta Swatch audit summary for the active session.
#[derive(Debug, Clone)]
pub struct TriangulationAuditSummary {
    pub top3_swatches: Vec<SwatchMatchEntry>,
    pub selected_swatch_idx: usize,
    pub layer1_to_layer2_corr: f64,
    pub tonal_spine_fidelity: f64,
    pub match_before_pct: f64,
    pub match_after_pct: f64,
    pub low_body_restored_db: f64,
    pub hf_frost_reduction_db: f64,
    pub pothole_recovery_db: f64,
    pub guardrail_status: GuardrailStatus,
    pub over_edit_audit: OverEditAuditReport,
}

/// Summary of the most recent Clean-Room Sampler Import or DRM refusal (`Law 40`).
#[derive(Debug, Clone)]
pub struct SamplerImportSummary {
    pub source_name: String,
    pub format_label: String,
    pub zone_count: usize,
    pub healed_binding_count: usize,
    pub drm_refused: bool,
    pub detail: String,
}

/// Loudness-matched A/B Instant Bypass snapshot (`RFC-0029`, `B` keybinding).
#[derive(Debug, Clone, Copy)]
pub struct LoudnessBypassState {
    pub active: bool,
    pub prior_take: DisplayTake,
    pub matched_delta_db: f64,
}

/// Consolidated Phase-4 GPUI state attached to `SpectraCraftGpuiApp`.
pub struct WorkstationHubState {
    pub active_modal: Option<ActiveWorkstationModal>,
    pub pending_dirty_close: Option<PendingDirtyCloseTarget>,
    pub is_dirty: bool,
    pub revision_ledger: RevisionLedger,
    pub recorded_revision_count: u64,
    pub prefs_draft: SpectraCraftSettings,
    pub preferred_sample_rate_hz: u32,
    pub rosetta_rsb1_path: PathBuf,
    pub default_export_tier: ExportTier,
    pub export_container: ExportContainerChoice,
    pub last_export_summary: Option<String>,
    pub update_report: Option<UpdateCheckReport>,
    pub update_online_opt_in: bool,
    pub update_busy: bool,
    pub update_status_note: String,
    pub flatten_layers: Vec<VectorCanvasLayer>,
    pub flatten_receipt: Option<CompoundFlattenReceipt>,
    pub batch_queue: Vec<BatchStemJobRow>,
    pub batch_running: bool,
    pub bedroom_enabled: bool,
    pub last_bedroom_profile: Option<BedroomProfile>,
    pub last_bedroom_note_count: Option<usize>,
    pub last_sampler_import: Option<SamplerImportSummary>,
    pub mic_catalog_entries: Vec<MicEntry>,
    pub mic_filter_query: String,
    pub mic_page_offset: usize,
    pub custom_markers: Vec<SessionMarker>,
    pub draft_marker_kind: MarkerKind,
    pub triangulation_focus: TriangulationLayerFocus,
    pub triangulation_donor_strength: f64,
    pub triangulation_summary: Option<TriangulationAuditSummary>,
    pub bypass: LoudnessBypassState,
    pub virtual_mount: ZeroHandleVirtualMount,
    pub wave_image_lru: BoundedWaveImageLruCache,
    pub baseline_open_fds: usize,
    pub retained_mount_open_fds: usize,
    pub active_mounted_zone_idx: usize,
    pub last_microburst_receipt: Option<ColdMicroBurstReceipt>,
    pub last_flat_arena: Option<FlatStereoZoneArena>,
    pub equal_depth_raw_wav: Option<UniversalWav>,
    pub equal_depth_result: Option<EqualDepthWaveImageResult>,
    pub soft_track_result: Option<SoftTrackReRecordResult>,
    pub ingest_route_receipt: Option<IngestRouteReceipt>,
    pub velocity_offset_blend: f64,
    pub equal_depth_take_two_active: bool,
    pub last_two_take_export_note: Option<String>,
    pub shadow_mirror_source_root: PathBuf,
    pub shadow_mirror_output_path: PathBuf,
    pub shadow_mirror_mode: BatchOutputMode,
    pub shadow_mirror_ext: StandaloneVectorExtension,
    pub last_batch_mirror_report: Option<BatchMirrorRunReport>,
    pub shadow_mirror_status: String,
    pub discovery_ledger_path: PathBuf,
    pub custom_library_scan_roots: Vec<PathBuf>,
    pub codec_inventory: UniversalCodecInventory,
    pub discovery_ledger: DiscoveryStateLedger,
    pub opted_in_catalog: OptInIngestedSamplerCatalog,
    pub last_discovery_summary: Option<DiscoveryPassSummary>,
    pub import_intent: UserImportIntent,
    pub import_body_lift_amount: f64,
    pub last_engineer_import_lufs: Option<f64>,
    pub active_multi_signal_bundle: Option<MultiSignalCodecBundle>,
    pub active_carrier_stereo: Option<(u32, Vec<f32>, Vec<f32>)>,
    pub carrier_body_dial_0_to_1: f32,
    pub volume_v_status_note: String,
    pub rosetta_204_bank: Rosetta204SignatureBank,
    pub top3_rosetta_204_matches: Vec<Rosetta204CatalogMatch>,
    pub last_rosetta_204_heal: Option<Rosetta204HealReport>,
    pub active_transducer_band_filter: Option<TransducerBand>,
    pub transient_solo_active: bool,
    pub last_4band_layer_set: Option<SamplerSplitLayerSet>,
    pub last_5layer_export_preview: Option<(String, String)>,
}

impl WorkstationHubState {
    pub fn new(initial_settings: &SpectraCraftSettings) -> Self {
        let ledger_root =
            std::env::temp_dir().join(format!("spectracraft-gpui-ledger-{}", std::process::id()));
        let ledger = RevisionLedger::new(
            "gpui-live-session".to_owned(),
            "GPUI Live Workstation Session".to_owned(),
            false,
            ledger_root.join("source.wav"),
            ledger_root.join("verify"),
            ledger_root.join("work"),
            ledger_root.join("dry.wav"),
            ledger_root.join("cues.json"),
        );
        let initial_fds = count_open_file_descriptors();
        let mut discovery_ledger = DiscoveryStateLedger::default();
        let boot_discovery_cfg = AutoDiscoveryScanConfig {
            library_roots: Vec::new(),
            host_codec_roots: default_platform_host_codec_roots(),
            max_depth: 1,
            max_entries: 64,
            run_codec_self_tests: false,
        };
        let codec_inventory =
            discover_universal_codec_inventory(&boot_discovery_cfg, &mut discovery_ledger);
        let rosetta_204_bank = materialize_rosetta_204_signature_bank();
        let shadow_src = ledger_root.join("shadow_source");
        let shadow_out = ledger_root.join("shadow_mirror");
        let shadow_ext = StandaloneVectorExtension::Vcs1;
        let shadow_mode = BatchOutputMode::MirroredVectorFolder {
            mirror_root: shadow_out.clone(),
            extension: shadow_ext,
        };
        Self {
            active_modal: None,
            pending_dirty_close: None,
            is_dirty: false,
            revision_ledger: ledger,
            recorded_revision_count: 0,
            prefs_draft: initial_settings.clone(),
            preferred_sample_rate_hz: 48_000,
            rosetta_rsb1_path: PathBuf::from(DEFAULT_RSB1_RELATIVE_PATH),
            default_export_tier: ExportTier::DawDualCodec,
            export_container: ExportContainerChoice::RiffWav,
            last_export_summary: None,
            update_report: None,
            update_online_opt_in: false,
            update_busy: false,
            update_status_note: "Offline pin audit ready (zero background telemetry).".to_owned(),
            flatten_layers: Vec::new(),
            flatten_receipt: None,
            batch_queue: Vec::new(),
            batch_running: false,
            bedroom_enabled: false,
            last_bedroom_profile: None,
            last_bedroom_note_count: None,
            last_sampler_import: None,
            mic_catalog_entries: mic_catalog(),
            mic_filter_query: String::new(),
            mic_page_offset: 0,
            custom_markers: Vec::new(),
            draft_marker_kind: MarkerKind::CuePoint,
            triangulation_focus: TriangulationLayerFocus::WorkingTriangulatedTake,
            triangulation_donor_strength: 0.85,
            triangulation_summary: None,
            bypass: LoudnessBypassState {
                active: false,
                prior_take: DisplayTake::Dry,
                matched_delta_db: 0.0,
            },
            virtual_mount: ZeroHandleVirtualMount::new(),
            wave_image_lru: BoundedWaveImageLruCache::new(DEFAULT_WAVE_IMAGE_LRU_BUDGET_BYTES),
            baseline_open_fds: initial_fds,
            retained_mount_open_fds: 0,
            active_mounted_zone_idx: 0,
            last_microburst_receipt: None,
            last_flat_arena: None,
            equal_depth_raw_wav: None,
            equal_depth_result: None,
            soft_track_result: None,
            ingest_route_receipt: None,
            velocity_offset_blend: 0.0,
            equal_depth_take_two_active: false,
            last_two_take_export_note: None,
            shadow_mirror_source_root: shadow_src,
            shadow_mirror_output_path: shadow_out,
            shadow_mirror_mode: shadow_mode,
            shadow_mirror_ext: shadow_ext,
            last_batch_mirror_report: None,
            shadow_mirror_status:
                "Non-destructive shadow mirror ready (0% mutation to source folders).".to_owned(),
            discovery_ledger_path: ledger_root.join("discovery_state_ledger.json"),
            custom_library_scan_roots: Vec::new(),
            codec_inventory,
            discovery_ledger,
            opted_in_catalog: OptInIngestedSamplerCatalog::default(),
            last_discovery_summary: None,
            import_intent: UserImportIntent::SoloMicrophoneTake,
            import_body_lift_amount: 0.0,
            last_engineer_import_lufs: None,
            active_multi_signal_bundle: None,
            active_carrier_stereo: None,
            carrier_body_dial_0_to_1: 1.0,
            volume_v_status_note:
                "Volume V VCS1MSB1 multi-signal dial & RSB2 204-prior bank ready.".to_owned(),
            rosetta_204_bank,
            top3_rosetta_204_matches: Vec::new(),
            last_rosetta_204_heal: None,
            active_transducer_band_filter: None,
            transient_solo_active: false,
            last_4band_layer_set: None,
            last_5layer_export_preview: None,
        }
    }

    pub fn filtered_mics(&self) -> Vec<(usize, &MicEntry)> {
        let q = self.mic_filter_query.trim().to_ascii_lowercase();
        self.mic_catalog_entries
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                if q.is_empty() {
                    true
                } else {
                    m.brand.to_ascii_lowercase().contains(&q)
                        || m.model.to_ascii_lowercase().contains(&q)
                        || m.pattern.label().to_ascii_lowercase().contains(&q)
                }
            })
            .collect()
    }

    /// Executes idempotent engineer-intent audio import (`0%` archival vs upward body lift) and
    /// packages a reversible `MultiSignalCodecBundle` (`VCS1MSB1`) with `RSB2` Rosetta 204 binding.
    pub fn execute_intent_import_and_build_bundle(
        &mut self,
        wav: &UniversalWav,
    ) -> (Vec<f32>, Vec<f32>, f64) {
        let prior_state = self.active_multi_signal_bundle.as_ref().map(|b| {
            let mask = b.ledger.signal_mask;
            PriorCodecSignalState {
                already_upward_body_lift: f64::from(b.ledger.upward_body_lift_amount),
                already_peeled_room_hiss: (mask & SIG_PASSIVE_ROOM_HISS_PEELED) != 0,
                already_healed_faults: (mask
                    & (SIG_DROPOUT_HOLES_BRIDGED
                        | SIG_CLIPPED_CRESTS_RESTORED
                        | SIG_SUB_PLOSIVE_CONTAINED))
                    != 0,
                original_source_lufs: Some(f64::from(b.ledger.source_lufs)),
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
            .map(|e| e.wire_88_bytes);
        self.top3_rosetta_204_matches = top3;

        let raw_l_f32: Vec<f32> = raw_l_f64.iter().map(|&v| v as f32).collect();
        let raw_r_f32: Vec<f32> = raw_r_f64.iter().map(|&v| v as f32).collect();
        let healed_l_f32: Vec<f32> = res.healed_pre_lift_left.iter().map(|&v| v as f32).collect();
        let healed_r_f32: Vec<f32> = res
            .healed_pre_lift_right
            .iter()
            .map(|&v| v as f32)
            .collect();
        let carrier_l_f32: Vec<f32> = out_l_f64.iter().map(|&v| v as f32).collect();
        let carrier_r_f32: Vec<f32> = out_r_f64.iter().map(|&v| v as f32).collect();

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
            res.wav.sample_rate,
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
            res.heal_summary.repaired_dropout_spans as u16,
            res.heal_summary.declipped_plateaus as u16,
            res.heal_summary.attenuated_sub_plosive_frames as u32,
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
        let mut streamed_band_l = Vec::with_capacity(n);
        let mut streamed_band_r = Vec::with_capacity(n);
        let receipt = stream_splice_full_song_transducer_bands(
            sample_rate,
            n as u64,
            FULL_SONG_STREAM_CHUNK_FRAMES,
            |offset, out_l, out_r| {
                let s0 = offset as usize;
                let count = out_l.len().min(n.saturating_sub(s0));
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
                    streamed_band_l.extend_from_slice(chunk.reconstructed_left);
                    streamed_band_r.extend_from_slice(chunk.reconstructed_right);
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

fn map_prior_to_rosetta_view(
    book: &'static spectracraft_mono::book_priors::InstrumentBookPrior,
) -> RosettaPriorView<'static> {
    let family = match book.family {
        InstrumentFamily::GrandAndUprightPianos => RosettaFamily::GrandAndUprightPianos,
        InstrumentFamily::ElectromechanicalAndPipeKeys => {
            RosettaFamily::ElectromechanicalAndPipeKeys
        }
        InstrumentFamily::BowedStrings => RosettaFamily::BowedStrings,
        InstrumentFamily::AcousticAndWorldPluckedStrings => {
            RosettaFamily::AcousticAndWorldPluckedStrings
        }
        InstrumentFamily::ElectricGuitarsAndBasses => RosettaFamily::ElectricGuitarsAndBasses,
        InstrumentFamily::WoodwindsAndFreeReeds => RosettaFamily::WoodwindsAndFreeReeds,
        InstrumentFamily::BrassInstruments => RosettaFamily::BrassInstruments,
        InstrumentFamily::TunedAndAcousticPercussion => RosettaFamily::TunedAndAcousticPercussion,
        InstrumentFamily::HumanVocalArchetypes => RosettaFamily::HumanVocalArchetypes,
    };
    let dispersion = match book.dispersion {
        PhysicalDispersionLaw::ScaleMappedPiano(preset) => {
            let b = spectracraft_mono::book_priors::PianoScaleParameters::for_model(preset)
                .predicted_inharmonicity_b(60);
            PhysicalDispersionKind::StiffStringFletcher(b)
        }
        PhysicalDispersionLaw::StiffStringFletcher(b) => {
            PhysicalDispersionKind::StiffStringFletcher(b)
        }
        PhysicalDispersionLaw::CantileverTineOrReed => PhysicalDispersionKind::CantileverTineOrReed,
        PhysicalDispersionLaw::UndercutArchBar => PhysicalDispersionKind::UndercutArchBar,
        PhysicalDispersionLaw::FreeTubeVirtualPitch => PhysicalDispersionKind::FreeTubeVirtualPitch,
        PhysicalDispersionLaw::AirLoadedKettleMembrane => {
            PhysicalDispersionKind::AirLoadedKettleMembrane
        }
        PhysicalDispersionLaw::SyahiHarmonicMembrane => {
            PhysicalDispersionKind::SyahiHarmonicMembrane
        }
        PhysicalDispersionLaw::HammeredShellFacet => PhysicalDispersionKind::HammeredShellFacet,
        PhysicalDispersionLaw::CarillonBellShell => PhysicalDispersionKind::CarillonBellShell,
        PhysicalDispersionLaw::CylindricalClosedOdd => PhysicalDispersionKind::CylindricalClosedOdd,
        PhysicalDispersionLaw::ConicalOrOpenHarmonic => {
            PhysicalDispersionKind::ConicalOrOpenHarmonic
        }
        PhysicalDispersionLaw::GlottalSourceFilterLf(rd, _) => {
            PhysicalDispersionKind::GlottalSourceFilterLf(rd)
        }
    };
    RosettaPriorView {
        id: book.id,
        family,
        dispersion,
        f0_range_hz: book.f0_range_hz,
        overtone_ratios: book.overtone_ratios,
        characteristic_cutoff_or_peak_hz: book.characteristic_cutoff_or_peak_hz,
        loaded_q_or_brassiness: book.loaded_q_or_brassiness.max(0.8),
        decay_fast_slow_db_per_s: book.decay_fast_slow_db_per_s,
    }
}

fn rms_dbfs_f32(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -120.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            v * v
        })
        .sum();
    let rms = (sum_sq / (samples.len() as f64)).sqrt();
    if rms <= 1.0e-12 {
        -120.0
    } else {
        20.0 * rms.log10()
    }
}

/// Runs one deterministic `Laws 31–34` stem audit + micro-dropout heal pass on `samples`.
pub fn execute_batch_stem_pass(
    path: PathBuf,
    samples_f32: &[f32],
    sample_rate: u32,
) -> BatchStemJobRow {
    let sr = sample_rate.clamp(8_000, 384_000);
    let max_frames = (sr as usize).saturating_mul(4).min(samples_f32.len());
    let pcm_f64: Vec<f64> = samples_f32[..max_frames]
        .iter()
        .map(|&x| if x.is_finite() { f64::from(x) } else { 0.0 })
        .collect();

    let hop = ((sr as usize) / 100).max(64);
    let mut frame_rms = Vec::new();
    let mut pos = 0_usize;
    while pos + hop <= pcm_f64.len() {
        let e = pcm_f64[pos..pos + hop].iter().map(|&v| v * v).sum::<f64>() / (hop as f64);
        frame_rms.push(e.sqrt());
        pos += hop;
    }
    let dropout_frames =
        RealRecordingWassersteinHealer::detect_sub6frame_micro_dropouts(&frame_rms, -12.0);
    let healer = RealRecordingWassersteinHealer::new(1024, sr);
    let mut working = pcm_f64;
    let mut healed_count = 0_usize;
    for &fi in dropout_frames.iter().take(4) {
        let g0 = fi.saturating_mul(hop);
        let g1 = (g0 + hop).min(working.len().saturating_sub(20));
        if g0 >= 20 && g1 > g0 {
            let (healed, telem) = healer.heal_mid_bend_dropout(&working, g0, g1);
            working = healed;
            if telem.used_optimal_transport || telem.fallback_to_vertical_hermite {
                healed_count += 1;
            }
        }
    }

    let catalog = load_rosetta_204_catalog_with_optional_rsb1(None);
    let Some(first_prior) = catalog.first() else {
        return BatchStemJobRow {
            path,
            sample_rate: sr,
            micro_dropouts_detected: dropout_frames.len(),
            micro_dropouts_healed: healed_count,
            receipt: None,
            verdict_badge: "Catalog Unavailable".to_owned(),
            passed_perceptual_gate: false,
        };
    };
    let view = map_prior_to_rosetta_view(first_prior.book);
    let doc = ingest_with_rosetta_prior(&working, sr, &view);
    let rendered = outgest_with_rosetta_prior(&doc, sr, &view);
    let f0_nom = ((view.f0_range_hz.0 * view.f0_range_hz.1).sqrt()).clamp(55.0, 880.0);
    let verdict = audit_outgest_with_rosetta_receipt(&rendered, sr, &doc.receipt, &view, f0_nom);
    let (passed, badge) = match &verdict {
        RosettaMirrorVerdict::PassedCleanPerceptualParity {
            rms_err_db,
            max_valley_excess_db,
            ..
        } => (
            true,
            format!(
                "PASS · MirrorReceiptV2 (RMS err {rms_err_db:+.1} dB, valley {max_valley_excess_db:+.1} dB)"
            ),
        ),
        other => (false, format!("GATE WARN · {other:?}")),
    };

    BatchStemJobRow {
        path,
        sample_rate: sr,
        micro_dropouts_detected: dropout_frames.len(),
        micro_dropouts_healed: healed_count,
        receipt: Some(doc.receipt),
        verdict_badge: badge,
        passed_perceptual_gate: passed,
    }
}

/// Builds a two-layer `VectorCanvasLayer` stack from the active `Performance` (or a deterministic
/// fallback note when empty) so `flatten_layers_to_compound_vector` and `unflatten_compound_layer`
/// operate on live session geometry (`Laws 35–36`).
pub fn build_live_canvas_layers(app: &SpectraCraftGpuiApp) -> (Vec<VectorCanvasLayer>, u64) {
    let sr = app
        .session
        .dry
        .as_ref()
        .map(|d| d.sample_rate)
        .unwrap_or(app.hub.preferred_sample_rate_hz)
        .max(8_000);
    let dur_s = app
        .session
        .dry
        .as_ref()
        .map(|d| d.duration_s())
        .unwrap_or(1.0)
        .clamp(0.25, 600.0);
    let dur_ticks =
        ((dur_s * (MASTER_TICKS_PER_SEC as f64)).round() as u64).max(MASTER_TICKS_PER_SEC / 4);

    let mut base_hz = 220.0_f64;
    if let Some(perf) = app.session.performance.as_deref()
        && let Some(first_note) = perf.notes().first()
        && let Some(&hz0) = first_note.hz.first()
        && hz0.is_finite()
        && hz0 > 20.0
    {
        base_hz = hz0;
    }
    let c0 = hz_to_cents(base_hz);
    let spine = SteffenSpline::from_points(&[
        (0, c0 as f32),
        (dur_ticks / 2, (c0 + 4.0) as f32),
        (dur_ticks, (c0 - 2.0) as f32),
    ]);
    let pan = SteffenSpline::constant(dur_ticks, 0.0);
    let make_layer = |layer_id: u32, amp_scale: f32, eq_db: f64| VectorCanvasLayer {
        layer_id,
        role_folder: 1,
        optional_brush_hint: Some(1),
        live_filters: vec![BiquadTransfer::peaking_eq(
            f64::from(sr),
            base_hz * 2.0,
            1.2,
            eq_db,
        )],
        live_filter_ref_sr: sr,
        tonal_tubes: vec![TonalTubePrimitive {
            spine_id: 101,
            start_tick: 0,
            end_tick: dur_ticks,
            pan_azimuth: pan.clone(),
            spine_cents: spine.clone(),
            partials: (1..=6_usize)
                .map(|h| PartialStroke {
                    freq_ratio: h as f32,
                    initial_phase_rad: 0.15 * (h as f32),
                    amp_lin: SteffenSpline::from_points(&[
                        (0, amp_scale / (h as f32)),
                        (dur_ticks, (amp_scale * 0.35) / (h as f32)),
                    ]),
                })
                .collect(),
        }],
        resonators: vec![ResonatorStroke {
            start_tick: 0,
            end_tick: dur_ticks,
            center_hz: (base_hz * 0.9).clamp(80.0, 2400.0) as f32,
            q_factor: 5.5,
            noise_stream_tag: 0x5C20_0000_u64 + u64::from(layer_id),
            amp_lin: SteffenSpline::constant(dur_ticks, 0.0015 * amp_scale),
        }],
        transients: vec![TransientStrokeAtom {
            start_tick: dur_ticks / 16,
            duration_ticks: (MASTER_TICKS_PER_SEC / 250).max(1),
            center_hz: (base_hz * 4.0).clamp(400.0, 8000.0) as f32,
            bandwidth_q: 2.2,
            peak_amp: 0.03 * amp_scale,
            pan_azimuth: 0.0,
        }],
    };

    (
        vec![make_layer(1, 0.18, 2.5), make_layer(2, 0.09, -1.5)],
        dur_ticks,
    )
}

/// Encodes the active take into any of the 5 Dual-Codec containers or pure `.vcpack` (`Law 38`)
/// and verifies its roundtrip CRC-32 pocket via `probe_any_dual_codec_container`, or emits one of
/// the 3 DRM-Free Export Tiers (`Law 42`).
pub fn build_dual_codec_or_tier_bytes(
    samples_f32: &[f32],
    sample_rate: u32,
    layers: &[VectorCanvasLayer],
    dur_ticks: u64,
    container: ExportContainerChoice,
    tier: ExportTier,
    rosetta_id: &str,
) -> Result<(Vec<u8>, String), String> {
    let sr = sample_rate.clamp(8_000, 384_000);
    // Stream full archival takes (up to 10 minutes / 600 s) without legacy 6 s truncation.
    let max_n = samples_f32.len().min((sr as usize).saturating_mul(600));
    let active_slice = &samples_f32[..max_n];
    let band_receipt = stream_splice_full_song_transducer_bands(
        sr,
        max_n as u64,
        FULL_SONG_STREAM_CHUNK_FRAMES,
        |offset, out_l, out_r| {
            let start = offset as usize;
            let n = out_l.len().min(active_slice.len().saturating_sub(start));
            for ((&s, l_slot), r_slot) in active_slice[start..start + n]
                .iter()
                .zip(out_l[..n].iter_mut())
                .zip(out_r[..n].iter_mut())
            {
                let clean = if s.is_finite() { s } else { 0.0 };
                *l_slot = clean;
                *r_slot = clean;
            }
            n
        },
        |_chunk| {},
    );
    let band_summary = band_receipt.one_line_summary();

    if matches!(container, ExportContainerChoice::RiffWav)
        && !matches!(tier, ExportTier::DawDualCodec)
    {
        let swatch_n = max_n.min((sr as usize).saturating_mul(30));
        let pcm_f64: Vec<f64> = active_slice[..swatch_n]
            .iter()
            .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
            .collect();
        let clip = encode_vcs1_with_optional_room_floor(&pcm_f64, sr, 28, None, 0x2026_0042);
        let sig = extract_sonic_signature(&clip, &pcm_f64);
        let tier_bytes = export_by_tier(tier, rosetta_id, &clip, &sig);
        return Ok((
            tier_bytes,
            format!(
                "{} ({} frames, DRM-Free) · {}",
                tier.label(),
                max_n,
                band_summary
            ),
        ));
    }

    let pcm16: Vec<i16> = active_slice
        .iter()
        .map(|&s| {
            let clean = if s.is_finite() { f64::from(s) } else { 0.0 };
            (clean.clamp(-0.999, 0.999) * 32_767.0).round() as i16
        })
        .collect();

    let scene = VectorCodecSceneV1 {
        duration_ticks: dur_ticks.max(1),
        preroll_ticks: ((MASTER_TICKS_PER_SEC / 20).max(1)) as u32,
        master_glue_gain_lin: SteffenSpline::constant(dur_ticks.max(1), 1.0),
        layers: layers.to_vec(),
    };
    let vcs1_payload = scene.to_vcs1_bytes();

    let (bytes, expected_kind) = match container {
        ExportContainerChoice::RiffWav => {
            let base = build_minimal_riff_wav_16bit(&pcm16, sr, 1);
            let dual = embed_vcs1_in_riff_wav(&base, &vcs1_payload)
                .map_err(|e| format!("RIFF Dual-Codec pocket write failed: {e:?}"))?;
            (dual, DualCodecContainerKind::RiffWav)
        }
        ExportContainerChoice::BroadcastBw64 => (
            write_dual_codec_bw64(&pcm16, sr, 1, &vcs1_payload),
            DualCodecContainerKind::BroadcastBw64,
        ),
        ExportContainerChoice::Rfc9639Flac => (
            encode_flac_chained_vcs1_blocks(&vcs1_payload, 4096),
            DualCodecContainerKind::Rfc9639Flac,
        ),
        ExportContainerChoice::AppleAiff => (
            write_dual_codec_aiff(&pcm16, sr, &vcs1_payload),
            DualCodecContainerKind::AppleAiff,
        ),
        ExportContainerChoice::IsoBmffM4a => {
            let base_m4a = build_minimal_m4a_header();
            (
                inject_m4a_uuid_vcs1_pocket(&base_m4a, &vcs1_payload),
                DualCodecContainerKind::IsoBmffM4a,
            )
        }
        ExportContainerChoice::Id3v24Mp3 => {
            let base_mp3 = build_minimal_mp3_with_xing_vbr_frame0(2);
            let dual_mp3 = embed_vcs1_in_mp3_id3v24(&base_mp3, &vcs1_payload)
                .map_err(|e| format!("MP3 ID3v2.4 Dual-Codec pocket write failed: {e:?}"))?;
            (dual_mp3, DualCodecContainerKind::Id3v24Mp3)
        }
        ExportContainerChoice::PureVcpack => {
            (vcs1_payload.clone(), DualCodecContainerKind::RawVcs1)
        }
    };

    let Some((probed_kind, probed_payload)) = probe_any_dual_codec_container(&bytes) else {
        return Err("Dual-Codec CRC-32 self-probe verification failed after encoding.".to_owned());
    };
    if probed_kind != expected_kind || probed_payload != vcs1_payload {
        return Err("Dual-Codec container pocket mismatch during self-verification.".to_owned());
    }

    Ok((
        bytes,
        format!(
            "{} · {} ({} B pocket, CRC-32 verified) · {}",
            container.label(),
            tier.label(),
            vcs1_payload.len(),
            band_summary
        ),
    ))
}

impl SpectraCraftGpuiApp {
    /// Records a session mutation into the in-memory/disk `RevisionLedger` lineage counter and
    /// sets `is_dirty = true` so closing prompts before discarding unsaved edits.
    pub fn mark_workstation_dirty(&mut self, revision_label: &str) {
        self.hub.is_dirty = true;
        self.hub.recorded_revision_count = self.hub.recorded_revision_count.saturating_add(1);
        let meta = DryRevisionMeta {
            parent_run_id: self
                .hub
                .revision_ledger
                .active_dry_run_id()
                .map(str::to_owned),
            stage1_base_run_id: None,
            is_stage2_edit: self.hub.recorded_revision_count > 1,
            source_index: Some(self.session.selected_source_idx),
            label: Some(revision_label.to_owned()),
        };
        if let Some(lbl) = meta.label.as_deref()
            && !lbl.is_empty()
        {
            self.hub.revision_ledger.label = lbl.to_owned();
        }
    }

    pub fn clear_workstation_dirty(&mut self) {
        self.hub.is_dirty = false;
        self.hub.pending_dirty_close = None;
    }

    /// Requests closing the current session; opens the Dirty-Close Confirmation Modal if `is_dirty`.
    pub fn request_close_session_guarded(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        if self.hub.is_dirty && self.session.source.is_some() {
            self.hub.pending_dirty_close = Some(PendingDirtyCloseTarget::CloseSession);
            self.hub.active_modal = Some(ActiveWorkstationModal::DirtyCloseConfirm);
            cx.notify();
        } else {
            self.close_current_session(cx);
        }
    }

    /// Requests quitting the workstation; opens the Dirty-Close Confirmation Modal if `is_dirty`.
    pub fn request_quit_app_guarded(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        if self.hub.is_dirty && self.session.source.is_some() {
            self.hub.pending_dirty_close = Some(PendingDirtyCloseTarget::QuitApplication);
            self.hub.active_modal = Some(ActiveWorkstationModal::DirtyCloseConfirm);
            cx.notify();
        } else {
            self.schedule_shutdown();
            cx.quit();
        }
    }

    pub fn confirm_dirty_discard(&mut self, cx: &mut Context<Self>) {
        let target = self.hub.pending_dirty_close.take();
        self.hub.is_dirty = false;
        self.hub.active_modal = None;
        match target {
            Some(PendingDirtyCloseTarget::QuitApplication) => {
                self.schedule_shutdown();
                cx.quit();
            }
            Some(PendingDirtyCloseTarget::CloseSession) | None => {
                self.close_current_session(cx);
            }
        }
    }

    pub fn open_workstation_modal(
        &mut self,
        modal: ActiveWorkstationModal,
        cx: &mut Context<Self>,
    ) {
        self.open_menu = None;
        if matches!(modal, ActiveWorkstationModal::Preferences) {
            let snap = load_settings(self.settings_dir.as_deref());
            self.hub.prefs_draft = snap.settings;
        }
        self.hub.active_modal = Some(modal);
        cx.notify();
    }

    pub fn close_workstation_modal(&mut self, cx: &mut Context<Self>) {
        self.hub.active_modal = None;
        self.hub.pending_dirty_close = None;
        cx.notify();
    }

    /// Step active microphone axial capsule roll (`MicAim::roll_y_deg`, `-180..=180` deg).
    pub fn step_active_mic_roll(&mut self, roll_delta_deg: f32, cx: &mut Context<Self>) {
        if !roll_delta_deg.is_finite() {
            return;
        }
        let mut rig = self.session.rig.clone();
        let idx = rig.selected_mic.min(rig.mics.len().saturating_sub(1));
        if let Some(slot) = rig.mics.get_mut(idx) {
            let next = f64::from(slot.aim.roll_y_deg) + f64::from(roll_delta_deg);
            let wrapped = if next.is_finite() {
                ((next + 180.0).rem_euclid(360.0) - 180.0).clamp(-180.0, 180.0)
            } else {
                0.0
            };
            slot.aim.roll_y_deg = wrapped as f32;
        }
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
            self.mark_workstation_dirty("Adjust Mic Roll");
        }
        cx.notify();
    }

    /// Loudness-matched A/B Instant `Bypass` (`RFC-0029`, `B` keybinding): toggles between the
    /// processed take (`Dry` / `Capture` / `CandidatePreview`) and `Original` while computing the
    /// exact integrated RMS delta in dB so loudness bias never skews listening comparisons.
    pub fn toggle_loudness_matched_bypass(&mut self, cx: &mut Context<Self>) {
        let orig_rms = self
            .session
            .source
            .as_ref()
            .map(|s| rms_dbfs_f32(&s.samples))
            .unwrap_or(-120.0);
        let proc_rms = self
            .session
            .capture
            .as_ref()
            .filter(|_| !self.session.capture_stale)
            .or(self.session.dry.as_ref())
            .map(|a| rms_dbfs_f32(&a.samples))
            .unwrap_or(orig_rms);
        let delta_db = (orig_rms - proc_rms).clamp(-24.0, 24.0);

        if self.hub.bypass.active {
            self.hub.bypass.active = false;
            self.hub.bypass.matched_delta_db = delta_db;
            let restore = self.hub.bypass.prior_take;
            self.select_take(restore, cx);
            self.status_line = format!(
                "Bypass OFF — Restored {:?} take (loudness match {:+.2} dB).",
                restore, delta_db
            );
        } else {
            if self.session.source.is_none() {
                self.status_line = "Load a WAV or Demo Ref before toggling A/B Bypass.".to_owned();
                cx.notify();
                return;
            }
            let current = self.session.display.take;
            self.hub.bypass.prior_take = if current == DisplayTake::Original {
                DisplayTake::Dry
            } else {
                current
            };
            self.hub.bypass.active = true;
            self.hub.bypass.matched_delta_db = delta_db;
            self.select_take(DisplayTake::Original, cx);
            self.status_line = format!(
                "Loudness-Matched A/B Bypass ON — Monitoring Original ({:+.2} dB RMS match).",
                delta_db
            );
        }
        cx.notify();
    }

    /// Saves edited Preferences atomically through `settings_store::save_settings` and applies
    /// live display/seed defaults immediately.
    pub fn apply_and_save_preferences(&mut self, cx: &mut Context<Self>) {
        let mut clean = self.hub.prefs_draft.clone();
        clean.sanitize();
        match save_settings(self.settings_dir.as_deref(), clean) {
            Ok(snap) => {
                self.settings = snap.settings.clone();
                self.hub.prefs_draft = snap.settings.clone();
                self.session.display.scale = match snap.settings.workspace.frequency_scale.as_str()
                {
                    "linear" => FrequencyScale::Linear,
                    "mel" => FrequencyScale::Mel,
                    _ => FrequencyScale::Log,
                };
                self.session.display.color_map =
                    SpectrogramColorMap::from_pref_str(&snap.settings.workspace.color_map);
                let seed = snap.settings.reconstruct.default_seed.max(1);
                self.session.reconstruct_draft_seed = seed;
                self.error_banner = None;
                self.status_line = format!(
                    "Preferences saved atomically ({} Hz, {}, report {}, theme {}).",
                    self.hub.preferred_sample_rate_hz,
                    self.hub.default_export_tier.label(),
                    self.settings.report.default_export_format.to_uppercase(),
                    self.settings.artcraft.theme
                );
                self.hub.active_modal = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Failed to save preferences: {err}"));
            }
        }
        cx.notify();
    }

    /// Resets all preferences to factory defaults via `settings_store::reset_settings`.
    pub fn reset_preferences_to_defaults(&mut self, cx: &mut Context<Self>) {
        match reset_settings(self.settings_dir.as_deref()) {
            Ok(snap) => {
                self.settings = snap.settings.clone();
                self.hub.prefs_draft = snap.settings;
                self.hub.preferred_sample_rate_hz = 48_000;
                self.hub.default_export_tier = ExportTier::DawDualCodec;
                self.hub.rosetta_rsb1_path = PathBuf::from(DEFAULT_RSB1_RELATIVE_PATH);
                self.error_banner = None;
                self.status_line = "Preferences reset to factory defaults.".to_owned();
            }
            Err(err) => {
                self.error_banner = Some(format!("Failed to reset preferences: {err}"));
            }
        }
        cx.notify();
    }

    /// Runs `update_manager::run_update_check` off the UI thread (offline-safe `online: false` by default).
    pub fn trigger_update_check(&mut self, online: bool, cx: &mut Context<Self>) {
        if self.hub.update_busy {
            return;
        }
        self.hub.update_busy = true;
        self.hub.update_online_opt_in = online;
        self.hub.update_status_note = if online {
            "Checking pinned craft-libs & crates.io releases off-thread...".to_owned()
        } else {
            "Auditing local Cargo.toml & craft-libs pins offline...".to_owned()
        };
        let ws_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let settings_dir = self.settings_dir.clone();
        cx.spawn(async move |weak_view, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { run_update_check(&ws_root, settings_dir.as_deref(), online) })
                .await;
            let _ = weak_view.update(cx, |this, cx| {
                this.hub.update_busy = false;
                this.hub.update_status_note = report.summary.clone();
                this.status_line = format!("Update Check: {}", report.summary);
                this.hub.update_report = Some(report);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn dismiss_update_not_now(&mut self, cx: &mut Context<Self>) {
        let notice_id = self
            .hub
            .update_report
            .as_ref()
            .map(|r| r.latest_notice_id.clone())
            .unwrap_or_else(|| "manual-dismiss".to_owned());
        match apply_not_now(self.settings_dir.as_deref(), &notice_id) {
            Ok(res) => {
                self.hub.update_status_note = res.message.clone();
                self.status_line = res.message;
                self.error_banner = None;
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        cx.notify();
    }

    pub fn stage_update_download_later(&mut self, cx: &mut Context<Self>) {
        if self.hub.update_busy {
            return;
        }
        self.hub.update_busy = true;
        self.hub.update_status_note =
            "Staging update lockfile in isolated temp workspace...".to_owned();
        let ws_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let settings_dir = self.settings_dir.clone();
        let target = self
            .hub
            .update_report
            .as_ref()
            .and_then(|r| r.staged_target.clone());
        cx.spawn(async move |weak_view, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    apply_download_later(&ws_root, settings_dir.as_deref(), target.as_deref())
                        .map_err(|e| e.to_string())
                })
                .await;
            let _ = weak_view.update(cx, |this, cx| {
                this.hub.update_busy = false;
                match outcome {
                    Ok(res) => {
                        this.hub.update_status_note = res.message.clone();
                        this.status_line = res.message;
                        this.error_banner = None;
                    }
                    Err(err) => {
                        this.hub.update_status_note = format!("Stage notice: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Executes `Law 35–36` Reversible `Flatten Layers` via `vc_codec::flatten_layers_to_compound_vector`,
    /// storing `CompoundFlattenReceipt` for instant 1-click `Unflatten`.
    pub fn flatten_active_vector_layers(&mut self, cx: &mut Context<Self>) {
        let (source_layers, dur_ticks) = if self.hub.flatten_layers.len() >= 2 {
            (self.hub.flatten_layers.clone(), MASTER_TICKS_PER_SEC)
        } else {
            build_live_canvas_layers(self)
        };
        let before_count = source_layers.len();
        let (compound, receipt) =
            flatten_layers_to_compound_vector(source_layers, 900, 1, dur_ticks, 18.0);
        let tube_count = compound.tonal_tubes.len();
        self.hub.flatten_layers = vec![compound];
        self.hub.flatten_receipt = Some(receipt);
        self.mark_workstation_dirty("Flatten Vector Layers");
        self.status_line = format!(
            "Flattened {before_count} layers -> 1 WKB-baked compound layer ({tube_count} co-spine tube; 1-click Unflatten ready)."
        );
        cx.notify();
    }

    /// Restores the exact pre-flatten `VectorCanvasLayer` stack from `CompoundFlattenReceipt`.
    pub fn unflatten_active_vector_layers(&mut self, cx: &mut Context<Self>) {
        let Some(receipt) = self.hub.flatten_receipt.take() else {
            return;
        };
        let restored = unflatten_compound_layer(receipt);
        let count = restored.len();
        self.hub.flatten_layers = restored;
        self.mark_workstation_dirty("Unflatten Vector Layers");
        self.status_line =
            format!("Unflattened compound vector back into {count} live-filter layers verbatim.");
        cx.notify();
    }

    /// Runs `translation_layer::{condition_bedroom_for_analysis, analyze_from_bedroom_recording}`
    /// off-thread on the loaded source recording (zero raw bedroom PCM passthrough).
    pub fn run_bedroom_conditioning_analysis(&mut self, cx: &mut Context<Self>) {
        let Some(src) = self.session.source.clone() else {
            self.error_banner =
                Some("Open a WAV or Demo Ref before running Bedroom Conditioning.".to_owned());
            cx.notify();
            return;
        };
        self.hub.bedroom_enabled = true;
        self.status_line =
            "Conditioning noisy/reverberant bedroom cues off-thread (0.0% raw PCM passthrough)..."
                .to_owned();
        cx.spawn(async move |weak_view, cx| {
            let outcome: (BedroomProfile, usize) = cx
                .background_executor()
                .spawn(async move {
                    let (_clean_buf, quick_prof) =
                        condition_bedroom_for_analysis(&src.samples, src.sample_rate);
                    match analyze_from_bedroom_recording(&src.samples, src.sample_rate) {
                        Ok(translated) => (
                            translated.bedroom_profile,
                            translated.performance.notes().len(),
                        ),
                        Err(_) => (quick_prof, 0),
                    }
                })
                .await;
            let _ = weak_view.update(cx, |this, cx| {
                let (profile, note_count) = outcome;
                this.status_line = format!(
                    "Bedroom Conditioning complete: SNR {:+.1} dB (gain {:+.1} dB), hum {}, {} clean cues extracted.",
                    profile.estimated_snr_db,
                    profile.conditioned_snr_gain_db,
                    profile
                        .mains_hum_hz
                        .map_or_else(|| "none".to_owned(), |h| format!("{h:.0} Hz")),
                    note_count
                );
                this.hub.last_bedroom_profile = Some(profile);
                this.hub.last_bedroom_note_count = Some(note_count);
                this.error_banner = None;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Runs Four-Layer Variational Triangulation (`solve_four_layer_triangulation`), Top-3 Rosetta
    /// Swatch classification (`match_top3_rosetta_swatches`), and Over-Edit Guardrail auditing
    /// (`audit_working_take_over_edit`) off-thread (`Laws 39, 41–44`).
    pub fn run_four_layer_triangulation_audit(&mut self, cx: &mut Context<Self>) {
        let Some(basis) = self
            .session
            .dry
            .clone()
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load a WAV or Demo Ref before running Four-Layer Triangulation.".to_owned());
            cx.notify();
            return;
        };
        let working_opt = self
            .session
            .capture
            .clone()
            .filter(|_| !self.session.capture_stale)
            .or_else(|| self.session.dry.clone());
        let donor_strength = self.hub.triangulation_donor_strength;
        let rsb1_path = self.hub.rosetta_rsb1_path.clone();
        let selected_prior_idx = self.session.resolved_book_prior_index();
        self.status_line =
            "Running Four-Layer Triangulation & Top-3 Rosetta Swatch Match off-thread..."
                .to_owned();

        cx.spawn(async move |weak_view, cx| {
            let summary = cx
                .background_executor()
                .spawn(async move {
                    let sr = basis.sample_rate.max(8_000);
                    let max_frames = basis.samples.len().min((sr as usize).saturating_mul(3));
                    let orig_pcm: Vec<f64> = basis.samples[..max_frames]
                        .iter()
                        .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
                        .collect();
                    let work_pcm_opt: Option<Vec<f64>> = working_opt.map(|w| {
                        let wn = w.samples.len().min(max_frames);
                        w.samples[..wn]
                            .iter()
                            .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
                            .collect()
                    });

                    let catalog =
                        load_rosetta_204_catalog_with_optional_rsb1(Some(rsb1_path.as_path()));
                    let mut swatch_bank: Vec<HarvestedRosettaSwatch> = Vec::with_capacity(8);
                    if let Some(chosen) =
                        catalog.get(selected_prior_idx).or_else(|| catalog.first())
                    {
                        swatch_bank.push(chosen.effective_swatch(sr));
                    }
                    for step_idx in [0_usize, 29, 61, 97, 131, 167, 199] {
                        if let Some(entry) = catalog.get(step_idx)
                            && !swatch_bank.iter().any(|s| s.rosetta_id == entry.book.id)
                        {
                            swatch_bank.push(synthesize_swatch_for_book_prior(entry.book, sr));
                        }
                    }
                    let top3 = match_top3_rosetta_swatches(&orig_pcm, sr, &swatch_bank);
                    let active_swatch = swatch_bank.first().cloned().unwrap_or_else(|| {
                        synthesize_swatch_for_book_prior(
                            &spectracraft_mono::book_priors::CATALOG_204[0],
                            sr,
                        )
                    });

                    let cfg = FourLayerTriangulationConfig {
                        sample_rate: sr,
                        donor_strength,
                        working_take_blend: 0.35,
                        pothole_probe_window_s: (0.10, 0.30),
                    };
                    let res = solve_four_layer_triangulation(
                        &orig_pcm,
                        None,
                        &active_swatch,
                        work_pcm_opt.as_deref(),
                        &cfg,
                    );
                    let base_clip =
                        encode_vcs1_with_optional_room_floor(&orig_pcm, sr, 24, None, 0x7701);
                    let base_sig = extract_sonic_signature(&base_clip, &orig_pcm);
                    let work_clip = encode_vcs1_with_optional_room_floor(
                        &res.layer4_working_pcm,
                        sr,
                        24,
                        None,
                        0x7702,
                    );
                    let work_sig = extract_sonic_signature(&work_clip, &res.layer4_working_pcm);
                    let over_edit = audit_working_take_over_edit(
                        &orig_pcm,
                        &base_sig,
                        &res.layer4_working_pcm,
                        &work_sig,
                        &active_swatch.signature,
                    );

                    TriangulationAuditSummary {
                        top3_swatches: top3,
                        selected_swatch_idx: 0,
                        layer1_to_layer2_corr: res.layer1_to_layer2_corr,
                        tonal_spine_fidelity: res.layer2_tonal_spine_fidelity,
                        match_before_pct: res.match_before_pct,
                        match_after_pct: res.match_after_pct,
                        low_body_restored_db: res.low_body_restored_db,
                        hf_frost_reduction_db: res.hf_frost_reduction_db,
                        pothole_recovery_db: res.pothole_recovery_db,
                        guardrail_status: res.guardrail_status,
                        over_edit_audit: over_edit,
                    }
                })
                .await;

            let _ = weak_view.update(cx, |this, cx| {
                let top_name = summary
                    .top3_swatches
                    .first()
                    .map(|s| format!("{} ({:.1}%)", s.display_name, s.similarity_pct))
                    .unwrap_or_else(|| "Rosetta Swatch".to_owned());
                this.status_line = format!(
                    "Four-Layer Triangulation ready — Top Swatch: {top_name} · Guardrail: {}.",
                    summary.over_edit_audit.verdict.label()
                );
                this.hub.triangulation_summary = Some(summary);
                this.error_banner = None;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Enqueues the currently loaded session (or user-selected WAV files) into the `Laws 31–34`
    /// Batch Queue and runs `MirrorReceiptV2` + `RealRecordingWassersteinHealer` off-thread.
    pub fn enqueue_current_take_and_run_batch(&mut self, cx: &mut Context<Self>) {
        if self.hub.batch_running {
            return;
        }
        let Some(art) = self
            .session
            .dry
            .clone()
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load a WAV or Demo Ref before running the Batch Queue.".to_owned());
            cx.notify();
            return;
        };
        let label_path = self
            .session
            .source_path
            .clone()
            .unwrap_or_else(|| PathBuf::from("builtin_six_note_ref.wav"));
        self.hub.batch_running = true;
        self.status_line =
            "Running Laws 31–34 Batch Queue (Wasserstein Micro-Dropout Healer + MirrorReceiptV2)..."
                .to_owned();
        cx.spawn(async move |weak_view, cx| {
            let row =
                cx.background_executor()
                    .spawn(async move {
                        execute_batch_stem_pass(label_path, &art.samples, art.sample_rate)
                    })
                    .await;
            let _ = weak_view.update(cx, |this, cx| {
                this.hub.batch_running = false;
                this.status_line = format!("Batch Queue finished: {}", row.verdict_badge);
                this.hub.batch_queue.push(row);
                this.error_banner = None;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Imports a clean-room sampler patch/archive (`.dslibrary`, `.dspreset`, `.sfz`, `.sf2`, `.exs`)
    /// via `vc_codec::dispatch_clean_room_sampler_import`, explicitly surfacing `.dsproduct` DRM refusal.
    pub fn import_sampler_bytes(
        &mut self,
        path_or_name: &str,
        bytes: &[u8],
        cx: &mut Context<Self>,
    ) {
        let vocab = DsEngineVocabulary::default_embedded();
        match dispatch_clean_room_sampler_import(path_or_name, bytes, &vocab) {
            Ok(catalog) => {
                let summary = SamplerImportSummary {
                    source_name: path_or_name.to_owned(),
                    format_label: format!("{:?}", catalog.source_format),
                    zone_count: catalog.zones.len(),
                    healed_binding_count: catalog.healed_path_fixes.len(),
                    drm_refused: false,
                    detail: format!(
                        "Imported {} clean-room zone(s) ({} healed binding/path notes).",
                        catalog.zones.len(),
                        catalog.healed_path_fixes.len()
                    ),
                };
                self.status_line = format!("Sampler Import ({path_or_name}): {}", summary.detail);
                self.hub.last_sampler_import = Some(summary);
                self.error_banner = None;
                self.mark_workstation_dirty("Import Clean-Room Sampler");
            }
            Err(DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                let refusal = format!(
                    "Refused DRM-encrypted .dsproduct ({path_or_name}): {msg} — SpectraCraft supports only open DRM-free .dslibrary/.dspreset/.sfz/.sf2/.exs."
                );
                self.hub.last_sampler_import = Some(SamplerImportSummary {
                    source_name: path_or_name.to_owned(),
                    format_label: "EncryptedDsProduct (Refused)".to_owned(),
                    zone_count: 0,
                    healed_binding_count: 0,
                    drm_refused: true,
                    detail: refusal.clone(),
                });
                self.error_banner = Some(refusal);
            }
            Err(other) => {
                let msg = format!("Sampler import failed for {path_or_name}: {other:?}");
                self.error_banner = Some(msg);
            }
        }
        cx.notify();
    }

    pub fn trigger_sampler_file_picker(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::pick_sampler_or_library_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "dslibrary" {
                self.mount_dslibrary_archive_zero_copy(&path, cx);
                return;
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("patch.sfz")
                .to_owned();
            match std::fs::read(&path) {
                Ok(bytes) => self.import_sampler_bytes(&name, &bytes, cx),
                Err(err) => {
                    self.error_banner = Some(format!("Could not read {}: {err}", path.display()));
                    cx.notify();
                }
            }
        }
    }

    /// Mounts a loose `.wav` / `.sfz` sample folder with zero retained file descriptors (`Laws 45–47`).
    pub fn mount_folder_zero_copy(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let fd_before = count_open_file_descriptors();
        match mount_loose_wav_folder_zero_handle(folder) {
            Ok((mut discovered, scanned_bytes)) => {
                let base_id = self.hub.virtual_mount.zones.len();
                for (offset, zone) in discovered.iter_mut().enumerate() {
                    zone.zone_id = base_id + offset;
                }
                let added = discovered.len();
                self.hub.virtual_mount.zones.extend(discovered);
                self.hub.virtual_mount.total_header_bytes_scanned += scanned_bytes;
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.baseline_open_fds = fd_after;
                if added > 0 {
                    self.hub.active_mounted_zone_idx = base_id;
                    self.audition_mounted_zone_cold_microburst(base_id, cx);
                }
                self.status_line = format!(
                    "Zero-Copy Mount ({}): +{added} zone(s), {} B headers scanned, Open FDs retained: {}.",
                    folder.display(),
                    scanned_bytes,
                    self.hub.retained_mount_open_fds
                );
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Zero-Copy folder mount refused for {}: {err:?}",
                    folder.display()
                ));
            }
        }
        cx.notify();
    }

    /// Mounts a `STORE` + `DEFLATE` PKZIP `.dslibrary` archive via `EOCD` Central Directory scan
    /// without extracting files to disk or retaining open file descriptors (`Law 47`).
    pub fn mount_dslibrary_archive_zero_copy(
        &mut self,
        archive_path: &Path,
        cx: &mut Context<Self>,
    ) {
        let fd_before = count_open_file_descriptors();
        match mount_pkzip_dslibrary_zero_handle(archive_path) {
            Ok(mut discovered) => {
                let base_id = self.hub.virtual_mount.zones.len();
                for (offset, zone) in discovered.iter_mut().enumerate() {
                    zone.zone_id = base_id + offset;
                }
                let added = discovered.len();
                self.hub.virtual_mount.zones.extend(discovered);
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.baseline_open_fds = fd_after;
                if added > 0 {
                    self.hub.active_mounted_zone_idx = base_id;
                    self.audition_mounted_zone_cold_microburst(base_id, cx);
                }
                self.status_line = format!(
                    "Zero-Copy .dslibrary Mount ({}): +{added} zone(s), Open FDs retained: {}.",
                    archive_path.display(),
                    self.hub.retained_mount_open_fds
                );
                self.error_banner = None;
            }
            Err(DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                self.error_banner = Some(format!(
                    "Refused DRM-encrypted .dsproduct ({}): {msg}",
                    archive_path.display()
                ));
            }
            Err(other) => {
                self.error_banner = Some(format!(
                    "Zero-Copy .dslibrary mount failed for {}: {other:?}",
                    archive_path.display()
                ));
            }
        }
        cx.notify();
    }

    pub fn trigger_mount_loose_folder_zero_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            self.mount_folder_zero_copy(&dir, cx);
        }
    }

    pub fn trigger_mount_dslibrary_zero_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::pick_sampler_or_library_file() {
            self.mount_dslibrary_archive_zero_copy(&path, cx);
        }
    }

    /// Streams the `Law 46` Causal `1,024`-Frame First-Block Micro-Burst for `zone_idx`, warms the
    /// remaining tail into `BoundedWaveImageLruCache`, and lifts stereo/mono audio into the 4-buffer
    /// `FlatStereoZoneArena` (`Law 47`).
    pub fn audition_mounted_zone_cold_microburst(
        &mut self,
        zone_idx: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(zone) = self.hub.virtual_mount.zones.get(zone_idx).cloned() else {
            self.error_banner = Some("No mounted virtual zone at requested index.".to_owned());
            cx.notify();
            return;
        };
        let fd_before = count_open_file_descriptors();
        let tier = WaveImageTier::TierBQ15BlockFloat;
        match stream_cold_note_on_first_block(&zone, 0, tier, &mut self.hub.wave_image_lru) {
            Ok(burst) => {
                let _ = warm_zone_from_onset_into_lru(&zone, 0, tier, &mut self.hub.wave_image_lru);
                let left = burst
                    .first_block_planar
                    .first()
                    .cloned()
                    .unwrap_or_default();
                let right = if burst.first_block_planar.len() > 1 {
                    burst.first_block_planar[1].clone()
                } else {
                    left.clone()
                };
                if !left.is_empty() {
                    let kernel = PrecomputedMcltKernel1024::new();
                    let arena = lift_stereo_zone_to_flat_arena(
                        zone.label.clone(),
                        zone.midi_root,
                        zone.bits_per_sample,
                        &left,
                        &right,
                        zone.sample_rate,
                        &kernel,
                    );
                    self.hub.last_flat_arena = Some(arena);
                }
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.active_mounted_zone_idx = zone_idx;
                self.status_line = format!(
                    "Law 46 Micro-Burst ({}) · {} src frames read · LRU {:.2} / {:.0} MB · Open FDs: {}.",
                    zone.label,
                    burst.frames_read_from_source,
                    (self.hub.wave_image_lru.current_ram_bytes as f64) / (1024.0 * 1024.0),
                    (self.hub.wave_image_lru.max_ram_bytes as f64) / (1024.0 * 1024.0),
                    self.hub.retained_mount_open_fds
                );
                self.hub.last_microburst_receipt = Some(burst);
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Cold Note-On micro-burst failed for {}: {err:?}",
                    zone.label
                ));
            }
        }
        cx.notify();
    }

    /// Runs an in-memory + temp-archive self-test verifying mixed `STORE` + `DEFLATE` `.dslibrary`
    /// Zero-Handle mounting, `Law 46` `1,024`-frame causal micro-burst, `BoundedWaveImageLruCache`,
    /// and 4-buffer `FlatStereoZoneArena` with `0` retained open file descriptors.
    pub fn run_zero_handle_dslibrary_selftest(&mut self, cx: &mut Context<Self>) {
        let sr = 48_000_u32;
        let frames = 4_096_usize;
        let mut pcm_i16 = Vec::with_capacity(frames);
        for n in 0..frames {
            let t = (n as f64) / f64::from(sr);
            let env = (-3.2 * t).exp();
            let s = (0.45 * env * (std::f64::consts::TAU * 220.0 * t).sin() * 32767.0)
                .round()
                .clamp(-32767.0, 32767.0) as i16;
            pcm_i16.push(s);
        }
        let wav_bytes = build_minimal_riff_wav_16bit(&pcm_i16, sr, 1);
        let dspreset_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<DecentSampler minVersion="1.0.0">
  <groups>
    <group>
      <sample path="Samples/A3_pp.wav" rootNote="57" loNote="55" hiNote="59" loVel="1" hiVel="64"/>
      <sample path="Samples/A3_ff.wav" rootNote="57" loNote="55" hiNote="59" loVel="65" hiVel="127"/>
    </group>
  </groups>
</DecentSampler>"#;
        let pkzip_bytes = build_mixed_pkzip_dslibrary(&[
            ("ConcertGrand.dspreset", dspreset_xml, true),
            ("Samples/A3_pp.wav", &wav_bytes, false),
            ("Samples/A3_ff.wav", &wav_bytes, true),
        ]);
        let temp_archive = std::env::temp_dir().join(format!(
            "spectracraft-zero-handle-selftest-{}.dslibrary",
            std::process::id()
        ));
        match atomic_write_bytes(&temp_archive, &pkzip_bytes) {
            Ok(()) => {
                self.mount_dslibrary_archive_zero_copy(&temp_archive, cx);
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Could not stage self-test .dslibrary archive: {err}"
                ));
                cx.notify();
            }
        }
    }

    pub(crate) fn build_active_universal_wav(&self) -> Option<UniversalWav> {
        let src = self.session.source.as_ref()?;
        let bits = self
            .session
            .import_inspection
            .as_ref()
            .map(|info| {
                if info.sample_format_label.contains("24") {
                    24_u16
                } else if info.sample_format_label.contains("32") {
                    32_u16
                } else {
                    16_u16
                }
            })
            .unwrap_or(16_u16);
        let ch: Vec<f64> = src
            .samples
            .iter()
            .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
            .collect();
        Some(UniversalWav {
            channels: 2,
            sample_rate: src.sample_rate,
            bits_per_sample: bits,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![ch.clone(), ch],
        })
    }

    fn commit_blended_equal_depth_preview(&mut self) {
        let Some(res) = &self.hub.equal_depth_result else {
            return;
        };
        let blended = apply_dynamic_velocity_blend(
            &res.out_channels,
            res.receipt.original_capture_gain_offset_db,
            self.hub.velocity_offset_blend,
        );
        let Some(mono_ch) = blended.first() else {
            return;
        };
        if mono_ch.is_empty() {
            return;
        }
        let mono_f32: Vec<f32> = mono_ch
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
        let parent_id = self.session.source.as_ref().map(|a| a.id);
        let next_id = self.session.allocate_artifact_id();
        let digest = format!(
            "law49-equal-depth-lufs-{:.1}-blend-{:.3}",
            res.receipt.out_lufs_active, self.hub.velocity_offset_blend
        );
        if let Ok(art) = AudioArtifact::new_mono(
            next_id,
            AudioOrigin::PostDryCapture,
            res.sample_rate,
            mono_f32,
            parent_id,
            digest,
        ) {
            let _ = self.session.stage_equal_depth_candidate_preview(art);
        }
    }

    /// Runs `route_incoming_audio_asset`, `rerecord_to_equal_depth_studio_canvas` (`Law 49`),
    /// `rerecord_soft_track_to_24bit_headroom` (`Law 48`), and `lift_stereo_zone_to_flat_arena`
    /// (`Law 47`) on the active source take, staging `Take 2 (Equal-Depth 24-Bit Re-Record)`.
    pub fn run_equal_depth_studio_rerecord(&mut self, cx: &mut Context<Self>) {
        let Some(raw_wav) = self.build_active_universal_wav() else {
            self.error_banner = Some(
                "Load a WAV or Built-in Six-Note Ref before running Equal-Depth 24-Bit Re-Record."
                    .to_owned(),
            );
            cx.notify();
            return;
        };
        let source_label = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "active_take.wav".to_owned());
        let policy = IngestPolicy {
            label: source_label.clone(),
            prefer_zero_copy_mount: false,
            ..IngestPolicy::default()
        };
        let route = route_incoming_audio_asset(&raw_wav, policy);
        let cfg = EqualDepthConfig {
            label: source_label.clone(),
            ..EqualDepthConfig::default()
        };
        let eq_res = rerecord_to_equal_depth_studio_canvas(&raw_wav, cfg);
        let soft_res = rerecord_soft_track_to_24bit_headroom(&raw_wav, -2.20, None);

        let left_f32: Vec<f32> = eq_res
            .out_channels
            .first()
            .map(|c| c.iter().map(|&v| v as f32).collect())
            .unwrap_or_default();
        let right_f32: Vec<f32> = if eq_res.out_channels.len() > 1 {
            eq_res.out_channels[1].iter().map(|&v| v as f32).collect()
        } else {
            left_f32.clone()
        };
        if !left_f32.is_empty() {
            let kernel = PrecomputedMcltKernel1024::new();
            let arena = lift_stereo_zone_to_flat_arena(
                source_label,
                60,
                24,
                &left_f32,
                &right_f32,
                eq_res.sample_rate,
                &kernel,
            );
            self.hub.last_flat_arena = Some(arena);
        }

        let summary = format!(
            "{} · {}b container -> {:.2} true bits (Δ={:.1} LSB) · {:.1} -> {:.1} LUFS · Peel {:.1}% · Soft Adv {:+.1} dB",
            route.mode.badge_label(),
            eq_res.receipt.container_bits,
            eq_res.receipt.detected_true_bits,
            eq_res.receipt.detected_quantum_lsb,
            eq_res.receipt.raw_lufs_active,
            eq_res.receipt.out_lufs_active,
            eq_res.receipt.peel_strength_pct,
            soft_res.diagnostics.hiss_advantage_over_fader_db
        );
        self.hub.equal_depth_raw_wav = Some(raw_wav);
        self.hub.equal_depth_result = Some(eq_res);
        self.hub.soft_track_result = Some(soft_res);
        self.hub.ingest_route_receipt = Some(route);
        self.commit_blended_equal_depth_preview();
        self.hub.equal_depth_take_two_active = true;
        self.select_take(DisplayTake::CandidatePreview, cx);
        self.mark_workstation_dirty("Equal-Depth 24-Bit Studio Re-Record");
        self.status_line = summary;
        self.error_banner = None;
        cx.notify();
    }

    /// Switches sample-accurately between `Take 1 (Untouched Raw)` and
    /// `Take 2 (Equal-Depth 24-Bit Re-Record)` in the Center-Pane canvas.
    pub fn select_locked_equal_depth_ab_take(&mut self, take_two: bool, cx: &mut Context<Self>) {
        if take_two && self.hub.equal_depth_result.is_none() {
            self.run_equal_depth_studio_rerecord(cx);
            return;
        }
        self.hub.equal_depth_take_two_active = take_two;
        if take_two {
            self.commit_blended_equal_depth_preview();
            self.select_take(DisplayTake::CandidatePreview, cx);
            self.status_line =
                "Locked A/B Audition: Take 2 (Equal-Depth 24-Bit Re-Record) active.".to_owned();
        } else {
            self.select_take(DisplayTake::Original, cx);
            self.status_line = "Locked A/B Audition: Take 1 (Untouched Raw) active.".to_owned();
        }
        cx.notify();
    }

    /// Updates the Right-Pane `Dynamic Velocity Blend` (`0%` consistent `-16.0 LUFS` Studio Canvas
    /// `<->` `100%` Original Capture Dynamic Spread) in `32-bit` floating point without re-introducing
    /// preamp hiss or low-bit quantization grit (`Law 49`).
    pub fn set_equal_depth_velocity_blend(&mut self, blend_0_to_1: f64, cx: &mut Context<Self>) {
        let clamped = if blend_0_to_1.is_finite() {
            blend_0_to_1.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.hub.velocity_offset_blend = clamped;
        if self.hub.equal_depth_result.is_some() {
            self.commit_blended_equal_depth_preview();
            if self.hub.equal_depth_take_two_active {
                self.select_take(DisplayTake::CandidatePreview, cx);
            }
        }
        cx.notify();
    }

    /// Exports a locked Two-Take `24-Bit` stereo A/B `.wav` (`Take 1 = Untouched Raw`,
    /// `Take 2 = Equal-Depth 24-Bit Re-Record`, aligned at playable onset frame `n0`).
    pub fn export_locked_two_take_ab_to_path(&mut self, dest_path: &Path, cx: &mut Context<Self>) {
        if self.hub.equal_depth_result.is_none() || self.hub.equal_depth_raw_wav.is_none() {
            self.run_equal_depth_studio_rerecord(cx);
        }
        let (Some(raw_wav), Some(eq_res)) =
            (&self.hub.equal_depth_raw_wav, &self.hub.equal_depth_result)
        else {
            self.error_banner =
                Some("Load a source take before exporting Locked Two-Take A/B WAV.".to_owned());
            cx.notify();
            return;
        };
        let gap_frames = (eq_res.sample_rate as usize) / 4;
        let wav_bytes = build_locked_two_take_ab_wav_24bit(raw_wav, eq_res, None, gap_frames);
        match atomic_write_bytes(dest_path, &wav_bytes) {
            Ok(()) => {
                let note = format!(
                    "Exported Locked 2-Take 24-Bit A/B WAV (Take 1 Raw -> Take 2 Re-Record @ n0={}, {} bytes) -> {}",
                    eq_res.receipt.playable_onset_frame,
                    wav_bytes.len(),
                    dest_path.display()
                );
                self.hub.last_two_take_export_note = Some(note.clone());
                self.status_line = note;
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Two-Take A/B WAV write failed: {err}"));
            }
        }
        cx.notify();
    }

    pub fn trigger_locked_two_take_ab_export_dialog(&mut self, cx: &mut Context<Self>) {
        let stem = self
            .session
            .source_name
            .as_deref()
            .unwrap_or("spectracraft_take")
            .trim_end_matches(".wav");
        let default_name = format!("{stem}_take1_raw_vs_take2_equal_depth_24bit.wav");
        if let Some(dest) = platform::dialogs::save_wav_file(&default_name) {
            self.export_locked_two_take_ab_to_path(&dest, cx);
        }
    }

    /// Exports the active take to `dest_path` using the chosen 5-Container Dual-Codec carrier
    /// (`.wav`, `.bw64`, `.flac`, `.aiff`, `.m4a`, `.vcpack`) and 3-Tier DRM-Free `ExportTier`.
    pub fn export_dual_codec_to_path(&mut self, dest_path: &Path, cx: &mut Context<Self>) {
        let Some(art) = self
            .session
            .capture
            .clone()
            .filter(|_| !self.session.capture_stale)
            .or_else(|| self.session.dry.clone())
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load or synthesize a take before running Dual-Codec Export.".to_owned());
            cx.notify();
            return;
        };
        let (layers, dur_ticks) = if self.hub.flatten_layers.is_empty() {
            build_live_canvas_layers(self)
        } else {
            (self.hub.flatten_layers.clone(), MASTER_TICKS_PER_SEC)
        };
        let rosetta_id = self.session.resolved_book_prior().id;
        match build_dual_codec_or_tier_bytes(
            &art.samples,
            art.sample_rate,
            &layers,
            dur_ticks,
            self.hub.export_container,
            self.hub.default_export_tier,
            rosetta_id,
        ) {
            Ok((bytes, desc)) => match atomic_write_bytes(dest_path, &bytes) {
                Ok(()) => {
                    let msg = format!(
                        "Exported {} ({} bytes) -> {}",
                        desc,
                        bytes.len(),
                        dest_path.display()
                    );
                    self.hub.last_export_summary = Some(msg.clone());
                    self.status_line = msg;
                    self.error_banner = None;
                }
                Err(err) => {
                    self.error_banner = Some(format!("Atomic export write failed: {err}"));
                }
            },
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        cx.notify();
    }

    pub fn trigger_dual_codec_export_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            let ext = self.hub.export_container.extension();
            let stem = self
                .session
                .source_name
                .as_deref()
                .unwrap_or("spectracraft_take")
                .trim_end_matches(".wav");
            let out_path = dir.join(format!("{stem}_dual.{ext}"));
            self.export_dual_codec_to_path(&out_path, cx);
        }
    }

    /// Adds a timeline `SessionMarker` (`Onset`, `SurgicalRegion`, `UncertainFrame`, or `CuePoint`)
    /// at the current selection span or playhead position for DAW interchange export.
    pub fn add_timeline_marker_at_focus(&mut self, cx: &mut Context<Self>) {
        let (start_s, duration_s) = match self.session.selection {
            Some([a, b]) if b >= a => (a, (b - a).max(0.0)),
            _ => (self.transport.cursor_secs(), 0.0),
        };
        let idx = self.hub.custom_markers.len() + 1;
        let kind = self.hub.draft_marker_kind;
        let marker = SessionMarker {
            name: format!("{} #{idx}", kind.label()),
            start_s,
            duration_s,
            kind,
            comment: "User timeline flag".to_owned(),
        };
        self.hub.custom_markers.push(marker);
        self.mark_workstation_dirty("Add Timeline Marker");
        self.status_line = format!(
            "Added {} marker at {start_s:.3}s ({} user marker(s) queued for DAW export).",
            kind.label(),
            self.hub.custom_markers.len()
        );
        cx.notify();
    }

    pub fn cycle_draft_marker_kind(&mut self, cx: &mut Context<Self>) {
        self.hub.draft_marker_kind = match self.hub.draft_marker_kind {
            MarkerKind::CuePoint => MarkerKind::Onset,
            MarkerKind::Onset => MarkerKind::SurgicalRegion,
            MarkerKind::SurgicalRegion => MarkerKind::UncertainFrame,
            MarkerKind::UncertainFrame => MarkerKind::CuePoint,
        };
        cx.notify();
    }

    pub(crate) fn stage_volume_v_preview_samples(
        &mut self,
        sample_rate: u32,
        left_f32: &[f32],
        right_f32: &[f32],
        digest: String,
    ) {
        let n = left_f32.len().min(right_f32.len());
        if n == 0 {
            return;
        }
        let mono_f32: Vec<f32> = left_f32[..n]
            .iter()
            .zip(right_f32[..n].iter())
            .map(|(&l, &r)| {
                let v = 0.5 * (l + r);
                if v.is_finite() { v } else { 0.0 }
            })
            .collect();
        let parent_id = self.session.source.as_ref().map(|a| a.id);
        let next_id = self.session.allocate_artifact_id();
        if let Ok(art) = AudioArtifact::new_mono(
            next_id,
            AudioOrigin::PostDryCapture,
            sample_rate.max(8_000),
            mono_f32,
            parent_id,
            digest,
        ) {
            let _ = self.session.stage_equal_depth_candidate_preview(art);
        }
    }

    pub(crate) fn active_stereo_f32(&self) -> Option<(u32, Vec<f32>, Vec<f32>)> {
        let art = self
            .session
            .capture
            .as_ref()
            .filter(|_| !self.session.capture_stale)
            .or(self.session.dry.as_ref())
            .or(self.session.source.as_ref())?;
        let ch: Vec<f32> = art
            .samples
            .iter()
            .map(|&s| if s.is_finite() { s } else { 0.0 })
            .collect();
        if ch.is_empty() {
            return None;
        }
        Some((art.sample_rate.max(8_000), ch.clone(), ch))
    }

    // --- Subsystem 11: Engineer Import Intent & Noise-Decoupled Upward Body Lift ---

    pub fn cycle_engineer_import_intent(&mut self, cx: &mut Context<Self>) {
        self.hub.import_intent = match self.hub.import_intent {
            UserImportIntent::CatalogSampleZone => UserImportIntent::SoloMicrophoneTake,
            UserImportIntent::SoloMicrophoneTake => UserImportIntent::PolyphonicFullTrack,
            UserImportIntent::PolyphonicFullTrack => UserImportIntent::CatalogSampleZone,
        };
        cx.notify();
    }

    pub fn set_import_body_lift_amount(&mut self, amount_0_to_1: f64, cx: &mut Context<Self>) {
        self.hub.import_body_lift_amount = if amount_0_to_1.is_finite() {
            amount_0_to_1.clamp(0.0, 1.0)
        } else {
            0.0
        };
        cx.notify();
    }

    pub fn run_engineer_intent_body_lift_import(&mut self, cx: &mut Context<Self>) {
        let Some(wav) = self.build_active_universal_wav() else {
            self.error_banner =
                Some("Load an audio take before running Engineer Intent Import.".to_owned());
            cx.notify();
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
        self.select_take(DisplayTake::CandidatePreview, cx);
        self.mark_workstation_dirty("Engineer Import Intent & Upward Body Lift");
        self.status_line = self.hub.volume_v_status_note.clone();
        self.error_banner = None;
        cx.notify();
    }

    // --- Subsystem 12: Multi-Signal VCS1MSB1 0..100% Body-Lift Dial & Source Recovery ---

    pub fn build_and_probe_active_multi_signal_bundle(&mut self, cx: &mut Context<Self>) {
        let Some(wav) = self.build_active_universal_wav() else {
            self.error_banner = Some(
                "Load an audio take before packaging a VCS1MSB1 Multi-Signal Bundle.".to_owned(),
            );
            cx.notify();
            return;
        };
        let sr = wav.sample_rate;
        let (carr_l, carr_r, _lufs) = self.hub.execute_intent_import_and_build_bundle(&wav);
        let Some(bundle) = self.hub.active_multi_signal_bundle.as_ref() else {
            cx.notify();
            return;
        };
        let pocket = bundle.to_vcs1_bytes();
        let pcm16: Vec<i16> = carr_l
            .iter()
            .take((sr as usize).saturating_mul(4))
            .map(|&s| (s.clamp(-0.999, 0.999) * 32_767.0).round() as i16)
            .collect();
        let container_bytes = match self.hub.export_container {
            ExportContainerChoice::Id3v24Mp3 => {
                let mp3 = build_minimal_mp3_with_xing_vbr_frame0(3);
                embed_vcs1_in_mp3_id3v24(&mp3, &pocket).unwrap_or(pocket.clone())
            }
            _ => {
                let riff = build_minimal_riff_wav_16bit(&pcm16, sr, 1);
                embed_vcs1_in_riff_wav(&riff, &pocket).unwrap_or(pocket.clone())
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
        cx.notify();
    }

    pub fn set_multi_signal_carrier_body_dial(&mut self, dial_0_to_1: f32, cx: &mut Context<Self>) {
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
            self.select_take(DisplayTake::CandidatePreview, cx);
            self.status_line = self.hub.volume_v_status_note.clone();
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn recover_pre_heal_original_from_bundle(&mut self, cx: &mut Context<Self>) {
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
            self.select_take(DisplayTake::CandidatePreview, cx);
            self.status_line = self.hub.volume_v_status_note.clone();
            self.error_banner = None;
        } else {
            self.error_banner =
                Some("Load an audio take before recovering pre-heal source baseline.".to_owned());
        }
        cx.notify();
    }

    // --- Subsystem 13: Rosetta 204 RSB2 Signature Match & 3-Stage 4-Band Stereo Healer ---

    pub fn run_rosetta_204_signature_match(&mut self, cx: &mut Context<Self>) {
        let Some((sr, left, _right)) = self.active_stereo_f32() else {
            self.error_banner =
                Some("Load an audio take before matching Rosetta 204 signatures.".to_owned());
            cx.notify();
            return;
        };
        let mono_f64: Vec<f64> = left.iter().map(|&x| f64::from(x)).collect();
        let _top = self.hub.match_rosetta_204_top3(&mono_f64, sr);
        self.status_line = self.hub.volume_v_status_note.clone();
        self.error_banner = None;
        cx.notify();
    }

    pub fn run_rosetta_204_four_band_stereo_heal(&mut self, cx: &mut Context<Self>) {
        let Some((sr, left, right)) = self.active_stereo_f32() else {
            self.error_banner = Some(
                "Load an audio take before running Rosetta 204 4-Band Stereo Healer.".to_owned(),
            );
            cx.notify();
            return;
        };
        let left_f64: Vec<f64> = left.iter().map(|&x| f64::from(x)).collect();
        let right_f64: Vec<f64> = right.iter().map(|&x| f64::from(x)).collect();
        let preferred_id = self.hub.top3_rosetta_204_matches.first().map(|m| m.id);
        let rep = self
            .hub
            .heal_stereo_rosetta_204(sr, &left_f64, &right_f64, preferred_id);
        let healed_l: Vec<f32> = rep.healed_left.iter().map(|&v| v as f32).collect();
        let healed_r: Vec<f32> = rep.healed_right.iter().map(|&v| v as f32).collect();
        self.stage_volume_v_preview_samples(
            sr,
            &healed_l,
            &healed_r,
            format!("rsb2-healed-{}", rep.matched_rosetta_id),
        );
        self.select_take(DisplayTake::CandidatePreview, cx);
        self.mark_workstation_dirty("Rosetta 204 4-Band Stereo Heal");
        self.status_line = self.hub.volume_v_status_note.clone();
        self.error_banner = None;
        cx.notify();
    }

    // --- Subsystem 14: 4-Band Transducer Audition Strip & 5-Layer .dspreset/.sfz Export ---

    pub fn select_transducer_band_audition(
        &mut self,
        band: Option<TransducerBand>,
        transient_only: bool,
        cx: &mut Context<Self>,
    ) {
        let Some((sr, left, right)) = self.active_stereo_f32() else {
            self.error_banner =
                Some("Load an audio take before auditioning 4-Band Transducer streams.".to_owned());
            cx.notify();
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
        self.select_take(DisplayTake::CandidatePreview, cx);
        self.status_line = format!("Transducer Audition: {tag} · Archival Null {null_db:.1} dBFS.");
        self.error_banner = None;
        cx.notify();
    }

    pub fn generate_5layer_dspreset_and_sfz_preview(&mut self, cx: &mut Context<Self>) {
        let (sr, left, right) = self.active_stereo_f32().unwrap_or_else(|| {
            let synth: Vec<f32> = (0..4_096)
                .map(|i| {
                    (0.3 * (std::f64::consts::TAU * 220.0 * (i as f64) / 48_000.0).sin()) as f32
                })
                .collect();
            (48_000, synth.clone(), synth)
        });
        let stem = self
            .session
            .source_name
            .as_deref()
            .unwrap_or("SpectraCraft_Zone")
            .trim_end_matches(".wav");
        let (ds_xml, sfz_txt) = self
            .hub
            .build_5layer_sampler_definitions(sr, &left, &right, stem, 60);
        self.status_line = format!(
            "Generated 5-Layer .dspreset ({} B) + .sfz ({} B, CC70..CC74) for {stem}.",
            ds_xml.len(),
            sfz_txt.len()
        );
        self.error_banner = None;
        cx.notify();
    }

    pub fn trigger_export_5layer_dspreset_and_sfz_to_folder(&mut self, cx: &mut Context<Self>) {
        self.generate_5layer_dspreset_and_sfz_preview(cx);
        let Some((ds_xml, sfz_txt)) = self.hub.last_5layer_export_preview.clone() else {
            return;
        };
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            let stem = self
                .session
                .source_name
                .as_deref()
                .unwrap_or("SpectraCraft_Zone")
                .trim_end_matches(".wav");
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
                (Err(e), _) | (_, Err(e)) => {
                    self.error_banner = Some(format!("5-Layer sampler export failed: {e}"));
                }
            }
            cx.notify();
        }
    }
}

fn small_btn(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    active: bool,
    disabled: bool,
    cx: &mut Context<SpectraCraftGpuiApp>,
    on_click: impl Fn(&mut SpectraCraftGpuiApp, &mut Context<SpectraCraftGpuiApp>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let bg = if disabled {
        theme::bg()
    } else if active {
        theme::accent()
    } else {
        theme::controls()
    };
    let fg = if disabled {
        theme::faint()
    } else if active {
        theme::ink_strong()
    } else {
        theme::ink()
    };
    let mut el = div()
        .id(id)
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_PX))
        .bg(bg)
        .border_1()
        .border_color(theme::line())
        .text_size(px(11.0))
        .text_color(fg)
        .child(label.into());
    if !disabled {
        el = el
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _win, cx| {
                on_click(this, cx);
            }));
    }
    el
}

fn modal_shell(
    id: &'static str,
    title: &'static str,
    body: gpui::Div,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x0000_0099))
        .child(
            div()
                .w(px(760.0))
                .max_h(px(620.0))
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .bg(theme::panel())
                .border_1()
                .border_color(theme::line())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb(px(8.0))
                        .border_b_1()
                        .border_color(theme::line())
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme::ink_strong())
                                .child(title),
                        )
                        .child(small_btn(
                            "close-workstation-modal",
                            "CLOSE (ESC)",
                            false,
                            false,
                            cx,
                            |this, cx| this.close_workstation_modal(cx),
                        )),
                )
                .child(
                    div()
                        .id("workstation-modal-scroll")
                        .overflow_y_scroll()
                        .flex_1()
                        .child(body),
                ),
        )
}

/// Renders the Top-Toolbar live status pill showing `Mounted Zones`, `LRU RAM (MB / Budget MB)`,
/// and `Open FDs: 0` (`Laws 45–47`).
pub fn render_zero_copy_toolbar_pill(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let zones = app.hub.virtual_mount.zones.len();
    let lru_mb = (app.hub.wave_image_lru.current_ram_bytes as f64) / (1024.0 * 1024.0);
    let cap_mb = (app.hub.wave_image_lru.max_ram_bytes as f64) / (1024.0 * 1024.0);
    let open_fds = app.hub.retained_mount_open_fds;
    small_btn(
        "toolbar-zero-copy-mount-pill",
        format!("Zones: {zones} · LRU: {lru_mb:.1}/{cap_mb:.0} MB · Open FDs: {open_fds}"),
        app.hub.active_modal == Some(ActiveWorkstationModal::SamplerImport),
        false,
        cx,
        |this, cx| this.open_workstation_modal(ActiveWorkstationModal::SamplerImport, cx),
    )
}

/// Renders the Left-Pane `Navigator & Zero-Handle Library Browser` card (`Laws 45–47` +
/// `Subsystem 10` 24-family codec inventory & `PendingUserOptIn` sample-library controls).
pub fn render_left_zero_handle_library_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let zone_count = app.hub.virtual_mount.zones.len();
    let idx_kb = (app.hub.virtual_mount.descriptor_index_ram_bytes() as f64) / 1024.0;
    let lru_mb = (app.hub.wave_image_lru.current_ram_bytes as f64) / (1024.0 * 1024.0);
    let cap_mb = (app.hub.wave_image_lru.max_ram_bytes as f64) / (1024.0 * 1024.0);
    let native_codecs = app.hub.codec_inventory.native_codecs.len();
    let active_zone_label = app
        .hub
        .virtual_mount
        .zones
        .get(app.hub.active_mounted_zone_idx)
        .map(|z: &VirtualZoneDescriptor| {
            format!(
                "#{} {} ({}b · {} Hz)",
                z.zone_id, z.label, z.bits_per_sample, z.sample_rate
            )
        })
        .unwrap_or_else(|| "No external zones mounted yet.".to_owned());

    div()
        .p(px(8.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::ink())
                .child(format!("Zero-Copy Library & {native_codecs}-Codec Browser")),
        )
        .child(app.render_left_autodiscovery_library_browser_section(cx))
        .child(small_btn(
            "nav-mount-folder-zc",
            "Mount External Library (Folder)",
            false,
            false,
            cx,
            |this, cx| this.trigger_mount_loose_folder_zero_copy(cx),
        ))
        .child(small_btn(
            "nav-mount-dslibrary-zc",
            "Mount .dslibrary (Zero-Copy)",
            false,
            false,
            cx,
            |this, cx| this.trigger_mount_dslibrary_zero_copy(cx),
        ))
        .child(small_btn(
            "nav-audition-microburst",
            "Stream 1024-Frame Micro-Burst",
            app.hub.last_microburst_receipt.is_some(),
            zone_count == 0,
            cx,
            |this, cx| {
                let next_idx = if this.hub.virtual_mount.zones.is_empty() {
                    0
                } else {
                    (this.hub.active_mounted_zone_idx + 1) % this.hub.virtual_mount.zones.len()
                };
                this.audition_mounted_zone_cold_microburst(next_idx, cx);
            },
        ))
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::accent_ink())
                .child(format!(
                    "Mounted Zones: {zone_count} ({idx_kb:.1} KB) · Open FDs: {} (base {})",
                    app.hub.retained_mount_open_fds, app.hub.baseline_open_fds
                )),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::muted())
                .child(format!(
                    "LRU RAM: {lru_mb:.2} / {cap_mb:.0} MB (evict {}) · Ingested Catalogs: {}",
                    app.hub.wave_image_lru.eviction_count,
                    app.hub.opted_in_catalog.entries.len()
                )),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(theme::dim())
                .child(active_zone_label),
        )
}

/// Renders the Center-Pane `Wave-Image Canvas, Engineer Import Intent & 4-Band Transducer Audition`
/// strip (`Laws 48–49` + `Subsystems 11 & 14`).
pub fn render_center_two_take_ab_strip(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_src = app.session.source.is_some();
    let has_eq = app.hub.equal_depth_result.is_some();
    let take1_active = has_src
        && (!app.hub.equal_depth_take_two_active
            || app.session.display.take == DisplayTake::Original);
    let take2_active = has_eq
        && app.hub.equal_depth_take_two_active
        && app.session.display.take == DisplayTake::CandidatePreview;

    let status_readout = if let Some(lufs) = app.hub.last_engineer_import_lufs {
        format!(
            "{} · Lift {:.0}% -> {:.1} LUFS",
            app.hub.import_intent.badge_label(),
            app.hub.import_body_lift_amount * 100.0,
            lufs
        )
    } else if let Some(res) = &app.hub.equal_depth_result {
        let r = &res.receipt;
        format!(
            "Aligned @ n0={} ({:.1} ms trim) · {}b -> {:.2} true bits · {:.1} -> {:.1} LUFS · Floor Adv {:+.1} dB",
            r.playable_onset_frame,
            r.onset_trim_ms,
            r.container_bits,
            r.detected_true_bits,
            r.raw_lufs_active,
            r.out_lufs_active,
            r.floor_advantage_over_fader_db
        )
    } else if let Some(note) = &app.hub.last_two_take_export_note {
        note.clone()
    } else {
        "Locked A/B Contract: Take 1 = Untouched Raw · Take 2 = Equal-Depth 24-Bit Re-Record (-16.0 LUFS)."
            .to_owned()
    };

    let intent_short = match app.hub.import_intent {
        UserImportIntent::CatalogSampleZone => "Intent: Sample Zone",
        UserImportIntent::SoloMicrophoneTake => "Intent: Solo Mic",
        UserImportIntent::PolyphonicFullTrack => "Intent: Full Track",
    };

    let band_filter = app.hub.active_transducer_band_filter;
    let tr_solo = app.hub.transient_solo_active;

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.0))
                        .child(small_btn(
                            "ab-take1-raw",
                            "Take 1 (Untouched Raw)",
                            take1_active,
                            !has_src,
                            cx,
                            |this, cx| this.select_locked_equal_depth_ab_take(false, cx),
                        ))
                        .child(small_btn(
                            "ab-take2-equal-depth",
                            "Take 2 (Equal-Depth 24-Bit Re-Record)",
                            take2_active,
                            !has_src,
                            cx,
                            |this, cx| this.select_locked_equal_depth_ab_take(true, cx),
                        ))
                        .child(small_btn(
                            "ab-run-equal-depth",
                            "Re-Record 24-Bit Canvas",
                            has_eq,
                            !has_src,
                            cx,
                            |this, cx| this.run_equal_depth_studio_rerecord(cx),
                        ))
                        .child(small_btn(
                            "ab-export-two-take-wav",
                            "Export 2-Take A/B .wav",
                            false,
                            !has_src,
                            cx,
                            |this, cx| this.trigger_locked_two_take_ab_export_dialog(cx),
                        )),
                )
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_size(px(10.5))
                        .text_color(theme::muted())
                        .child(status_readout),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.0))
                        .child(small_btn(
                            "center-cycle-import-intent",
                            intent_short,
                            false,
                            false,
                            cx,
                            |this, cx| this.cycle_engineer_import_intent(cx),
                        ))
                        .child(small_btn(
                            "center-lift-0",
                            "Lift 0% (Archival)",
                            app.hub.import_body_lift_amount.abs() < 1.0e-3,
                            false,
                            cx,
                            |this, cx| this.set_import_body_lift_amount(0.0, cx),
                        ))
                        .child(small_btn(
                            "center-lift-50",
                            "Lift 50%",
                            (app.hub.import_body_lift_amount - 0.5).abs() < 0.05,
                            false,
                            cx,
                            |this, cx| this.set_import_body_lift_amount(0.5, cx),
                        ))
                        .child(small_btn(
                            "center-lift-100",
                            "Lift 100%",
                            (app.hub.import_body_lift_amount - 1.0).abs() < 0.05,
                            false,
                            cx,
                            |this, cx| this.set_import_body_lift_amount(1.0, cx),
                        ))
                        .child(small_btn(
                            "center-apply-body-lift",
                            "Apply Intent Import",
                            app.hub.last_engineer_import_lufs.is_some(),
                            !has_src,
                            cx,
                            |this, cx| this.run_engineer_intent_body_lift_import(cx),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.0))
                        .child(small_btn(
                            "band-aud-all",
                            "All Bands",
                            band_filter.is_none() && !tr_solo,
                            !has_src,
                            cx,
                            |this, cx| this.select_transducer_band_audition(None, false, cx),
                        ))
                        .child(small_btn(
                            "band-aud-sub",
                            "Sub 18-90",
                            band_filter == Some(TransducerBand::SubBassDriver) && !tr_solo,
                            !has_src,
                            cx,
                            |this, cx| {
                                this.select_transducer_band_audition(
                                    Some(TransducerBand::SubBassDriver),
                                    false,
                                    cx,
                                );
                            },
                        ))
                        .child(small_btn(
                            "band-aud-lowmid",
                            "LowMid 90-320",
                            band_filter == Some(TransducerBand::LowMidWoofer) && !tr_solo,
                            !has_src,
                            cx,
                            |this, cx| {
                                this.select_transducer_band_audition(
                                    Some(TransducerBand::LowMidWoofer),
                                    false,
                                    cx,
                                );
                            },
                        ))
                        .child(small_btn(
                            "band-aud-presence",
                            "Presence 320-3.2k",
                            band_filter == Some(TransducerBand::VocalPresenceMid) && !tr_solo,
                            !has_src,
                            cx,
                            |this, cx| {
                                this.select_transducer_band_audition(
                                    Some(TransducerBand::VocalPresenceMid),
                                    false,
                                    cx,
                                );
                            },
                        ))
                        .child(small_btn(
                            "band-aud-air",
                            "Air 3.2k+",
                            band_filter == Some(TransducerBand::TrebleRibbonAir) && !tr_solo,
                            !has_src,
                            cx,
                            |this, cx| {
                                this.select_transducer_band_audition(
                                    Some(TransducerBand::TrebleRibbonAir),
                                    false,
                                    cx,
                                );
                            },
                        ))
                        .child(small_btn(
                            "band-aud-transient",
                            "Transient",
                            tr_solo,
                            !has_src,
                            cx,
                            |this, cx| this.select_transducer_band_audition(None, true, cx),
                        )),
                ),
        )
}

fn render_equal_depth_studio_inspector_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_src = app.session.source.is_some();
    let mode_badge = if let Some(route) = &app.hub.ingest_route_receipt {
        let border = match route.mode {
            IngestMode::ForensicHeal => theme::bad(),
            IngestMode::EqualDepthStudioReRecord => theme::accent_400(),
            IngestMode::ZeroJudgmentWaveImageStream => theme::line(),
        };
        div()
            .px(px(6.0))
            .py(px(3.0))
            .bg(theme::bg())
            .border_1()
            .border_color(border)
            .text_size(px(10.5))
            .text_color(theme::ink_strong())
            .child(format!("{} — {}", route.mode.badge_label(), route.reason))
    } else {
        div()
            .text_xs()
            .text_color(theme::muted())
            .child("Router Ready: Auto-classifies Forensic Heal vs Equal-Depth 24-Bit Re-Record vs Zero-Copy Wave-Image Stream.")
    };

    let receipt_block = if let Some(res) = &app.hub.equal_depth_result {
        let r = &res.receipt;
        let imposter_flagged = r.is_prenormalized_imposter || r.detected_quantum_lsb > 2.0;
        let bits_border = if imposter_flagged {
            theme::bad()
        } else {
            theme::accent_400()
        };
        let imposter_tag = if imposter_flagged {
            " [PRE-NORMALIZED IMPOSTER]"
        } else {
            " [GENUINE BIT DEPTH]"
        };
        let soft_line = if let Some(soft) = &app.hub.soft_track_result {
            let d = &soft.diagnostics;
            format!(
                "Law 48 Soft-Track: Hiss Adv {:+.1} dB · Birdies {} · Tilt Δ {:.2} dB",
                d.hiss_advantage_over_fader_db,
                d.midband_birdie_count,
                d.harmonic_tilt_deviation_db
            )
        } else {
            "Law 48 Soft-Track standby.".to_owned()
        };
        let arena_line = if let Some(arena) = &app.hub.last_flat_arena {
            format!(
                "Law 47 Stereo Arena: {} slabs ({:.1} KB) · Corr r={:.3} · B={:.5}",
                arena.slab_buffer_count(),
                (arena.arena_ram_bytes() as f64) / 1024.0,
                arena.forensics.interchannel_corr,
                arena.forensics.stiff_inharmonicity_b
            )
        } else {
            "Law 47 4-Buffer Stereo Arena standby.".to_owned()
        };

        div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .bg(theme::bg())
                    .border_1()
                    .border_color(bits_border)
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::ink_strong())
                    .child(format!(
                        "Container {}b vs True {:.2}b (Quantum Step {:.1} LSBs){imposter_tag}",
                        r.container_bits, r.detected_true_bits, r.detected_quantum_lsb
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::ink())
                    .child(format!(
                        "Raw {:.1} LUFS -> Studio {:.1} LUFS (-16.0 target) | Lift {:+.2} dB | Auto Peel {:.1}%",
                        r.raw_lufs_active, r.out_lufs_active, r.applied_lift_db, r.peel_strength_pct
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::muted())
                    .child(format!(
                        "Onset Trim {:.2} ms (n0={}) | DC Offset Removed {:.2} LSBs | Offset {:+.2} dB",
                        r.onset_trim_ms,
                        r.playable_onset_frame,
                        r.dc_offset_removed_lsbs,
                        r.original_capture_gain_offset_db
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.0))
                    .text_color(theme::dim())
                    .child(soft_line),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.0))
                    .text_color(theme::dim())
                    .child(arena_line),
            )
    } else {
        div()
            .text_xs()
            .text_color(theme::muted())
            .child("Click Re-Record 24-Bit Studio Canvas to inspect quantum step depth, un-gated analog floor, active K-weighted LUFS lift, and onset/DC forensics.")
    };

    div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::ink_strong())
                        .child("EQUAL-DEPTH STUDIO INSPECTOR (LAWS 45–49)"),
                )
                .child(small_btn(
                    "insp-run-equal-depth",
                    "Re-Record 24-Bit",
                    app.hub.equal_depth_result.is_some(),
                    !has_src,
                    cx,
                    |this, cx| this.run_equal_depth_studio_rerecord(cx),
                )),
        )
        .child(mode_badge)
        .child(receipt_block)
        .child(artcraft_slider_row(
            "eq-depth-velocity-blend",
            "Dynamic Velocity Blend (0% Studio <-> 100% Spread)",
            app.hub.velocity_offset_blend,
            0.0,
            cx,
            |this, val, cx| this.set_equal_depth_velocity_blend(val, cx),
        ))
}

/// Renders the Equal-Depth Studio Inspector (`Laws 45–49`), Four-Layer Triangulation, Top-3
/// Rosetta Swatch, Bedroom Conditioning, Timeline `MarkerKind`, and Reversible Layer Flatten
/// cards inside the right-hand GPUI Inspector.
pub fn render_phase4_inspector_cards(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_audio = app.session.source.is_some() || app.session.dry.is_some();
    let equal_depth_card = render_equal_depth_studio_inspector_card(app, cx);

    // 1. Four-Layer Triangulation & Top-3 Rosetta Swatch Inspector (`Laws 39, 41–44`)
    let mut layer_tabs = div().flex().flex_wrap().gap(px(4.0));
    for (idx, tab) in TriangulationLayerFocus::ALL.iter().copied().enumerate() {
        let btn_id = match idx {
            0 => "tri-tab-l1",
            1 => "tri-tab-l2",
            2 => "tri-tab-l3",
            _ => "tri-tab-l4",
        };
        layer_tabs = layer_tabs.child(small_btn(
            btn_id,
            tab.short_label(),
            app.hub.triangulation_focus == tab,
            false,
            cx,
            move |this, cx| {
                this.hub.triangulation_focus = tab;
                match tab {
                    TriangulationLayerFocus::OriginalTake => {
                        this.select_take(DisplayTake::Original, cx);
                    }
                    TriangulationLayerFocus::PureVectorTwin => {
                        this.select_take(DisplayTake::Dry, cx);
                    }
                    TriangulationLayerFocus::WorkingTriangulatedTake => {
                        let target =
                            if this.session.capture.is_some() && !this.session.capture_stale {
                                DisplayTake::Capture
                            } else {
                                DisplayTake::Dry
                            };
                        this.select_take(target, cx);
                    }
                    TriangulationLayerFocus::RosettaTop3Swatches => cx.notify(),
                }
            },
        ));
    }

    let tri_detail = if let Some(sum) = &app.hub.triangulation_summary {
        let verdict = sum.over_edit_audit.verdict;
        let pill_border = if verdict.is_healthy() {
            theme::accent_400()
        } else {
            theme::bad()
        };
        let guardrail_txt = match sum.guardrail_status {
            GuardrailStatus::LockedAndCompetitive => "Locked & Competitive",
            GuardrailStatus::AutoBackedOffToProtectVibe => "Auto-Backed Off (Protected Vibe)",
        };
        let mut swatch_rows = div().flex().flex_col().gap(px(2.0));
        for (rank, sw) in sum.top3_swatches.iter().enumerate() {
            swatch_rows = swatch_rows.child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::ink())
                    .child(format!(
                        "#{} {} — {:.1}% (d={:.3})",
                        rank + 1,
                        sw.display_name,
                        sw.similarity_pct,
                        sw.distance
                    )),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .border_1()
                    .border_color(pill_border)
                    .bg(theme::bg())
                    .text_size(px(11.0))
                    .text_color(theme::ink_strong())
                    .child(format!(
                        "OverEditVerdict: {} · {guardrail_txt}",
                        verdict.label()
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::muted())
                    .child(format!(
                        "L1/L2 r={:.3} | Swatch #{} | Spine {:.1}% | Match {:.1}%->{:.1}% | Body {:+.1} dB | HF Frost -{:.1} dB | Pothole {:+.1} dB",
                        sum.layer1_to_layer2_corr,
                        sum.selected_swatch_idx + 1,
                        sum.tonal_spine_fidelity * 100.0,
                        sum.match_before_pct,
                        sum.match_after_pct,
                        sum.low_body_restored_db,
                        sum.hf_frost_reduction_db,
                        sum.pothole_recovery_db
                    )),
            )
            .child(swatch_rows)
    } else {
        div()
            .text_xs()
            .text_color(theme::muted())
            .child("Click Solve 4-Layer + Top-3 Rosetta to classify SonicSignatureV1 & audit OverEditVerdict.")
    };

    let tri_card = div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::ink_strong())
                        .child("FOUR-LAYER TRIANGULATION & ROSETTA SWATCHES"),
                )
                .child(small_btn(
                    "run-triangulation-btn",
                    "Solve 4-Layer + Top-3",
                    false,
                    !has_audio,
                    cx,
                    |this, cx| this.run_four_layer_triangulation_audit(cx),
                )),
        )
        .child(layer_tabs)
        .child(tri_detail);

    // 2. Reversible Vector Layer Flatten (`Laws 35–36`) & Bedroom Conditioning (`translation_layer`)
    let can_unflatten = app.hub.flatten_receipt.is_some();
    let bedroom_txt = match (
        &app.hub.last_bedroom_profile,
        app.hub.last_bedroom_note_count,
    ) {
        (Some(p), Some(n)) => format!(
            "Bedroom SNR {:+.1} dB (gain {:+.1} dB) · {n} cues (0% raw PCM)",
            p.estimated_snr_db, p.conditioned_snr_gain_db
        ),
        _ => {
            "Pre-analysis Wiener + WPE dereverb cue extraction (0% raw PCM passthrough).".to_owned()
        }
    };
    let flatten_and_bedroom_card = div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .text_xs()
                .text_color(theme::ink_strong())
                .child("WKB LAYER FLATTEN & BEDROOM CONDITIONING"),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(small_btn(
                    "btn-flatten-layers",
                    "Flatten Layers (Law 36)",
                    can_unflatten,
                    false,
                    cx,
                    |this, cx| this.flatten_active_vector_layers(cx),
                ))
                .child(small_btn(
                    "btn-unflatten-layers",
                    "Unflatten Receipt",
                    false,
                    !can_unflatten,
                    cx,
                    |this, cx| this.unflatten_active_vector_layers(cx),
                ))
                .child(small_btn(
                    "btn-bedroom-cond",
                    "Bedroom Condition",
                    app.hub.bedroom_enabled,
                    app.session.source.is_none(),
                    cx,
                    |this, cx| this.run_bedroom_conditioning_analysis(cx),
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child(bedroom_txt),
        );

    // 3. Timeline `MarkerKind` Flags (`daw_bridge::SessionMarker`)
    let marker_card = div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .text_xs()
                .text_color(theme::ink_strong())
                .child(format!(
                    "TIMELINE MARKERS ({} Custom + Auto Cues)",
                    app.hub.custom_markers.len()
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(small_btn(
                    "btn-cycle-marker-kind",
                    format!("Kind: {}", app.hub.draft_marker_kind.label()),
                    false,
                    false,
                    cx,
                    |this, cx| this.cycle_draft_marker_kind(cx),
                ))
                .child(small_btn(
                    "btn-add-marker",
                    "+ Flag Span / Playhead",
                    false,
                    false,
                    cx,
                    |this, cx| this.add_timeline_marker_at_focus(cx),
                ))
                .child(small_btn(
                    "btn-clear-markers",
                    "Clear Flags",
                    false,
                    app.hub.custom_markers.is_empty(),
                    cx,
                    |this, cx| {
                        this.hub.custom_markers.clear();
                        cx.notify();
                    },
                )),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(equal_depth_card)
        .child(tri_card)
        .child(flatten_and_bedroom_card)
        .child(marker_card)
}

/// Renders the Right-Inspector Volume V Multi-Signal `VCS1MSB1` `0%..100%` Body-Lift Dial,
/// Pre-Heal Source Recovery, and `Rosetta 204` (`RSB2`) Top-3 Match & 3-Stage 4-Band Stereo Healer
/// (`Subsystems 12 & 13`).
pub fn render_right_volume_v_inspector_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_audio =
        app.session.source.is_some() || app.session.dry.is_some() || app.session.capture.is_some();
    let has_bundle = app.hub.active_multi_signal_bundle.is_some();
    let dial_val = f64::from(app.hub.carrier_body_dial_0_to_1);

    let mut match_rows = div().flex().flex_col().gap(px(2.0));
    for (idx, m) in app.hub.top3_rosetta_204_matches.iter().enumerate() {
        match_rows = match_rows.child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.0))
                .text_color(theme::ink())
                .child(format!(
                    "RSB2 #{}: {} ({}) — {:.1}%",
                    idx + 1,
                    m.display_name,
                    m.id,
                    m.similarity_pct
                )),
        );
    }

    let heal_line = if let Some(rep) = &app.hub.last_rosetta_204_heal {
        format!(
            "Healed via {} (Sub share {:.1}%) · Dropouts {} · Declip {} · Plosives {}",
            rep.matched_rosetta_id,
            rep.matched_sub_bass_share * 100.0,
            rep.heal_summary.repaired_dropout_spans,
            rep.heal_summary.declipped_plateaus,
            rep.heal_summary.attenuated_sub_plosive_frames
        )
    } else {
        format!(
            "RSB2 Bank: {} priors (CRC 0x{:08X}) · Ready for 4-Band stereo fault repair.",
            app.hub.rosetta_204_bank.entries.len(),
            app.hub.rosetta_204_bank.crc32
        )
    };

    div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::ink_strong())
                        .child("VOLUME V VCS1MSB1 DIAL & ROSETTA 204 (RSB2)"),
                )
                .child(small_btn(
                    "vol-v-build-bundle",
                    "Package VCS1MSB1",
                    has_bundle,
                    !has_audio,
                    cx,
                    |this, cx| this.build_and_probe_active_multi_signal_bundle(cx),
                )),
        )
        .child(artcraft_slider_row(
            "vol-v-carrier-body-dial",
            "Carrier Body Dial (0% Source <-> 100% Lifted)",
            dial_val,
            1.0,
            cx,
            |this, val, cx| this.set_multi_signal_carrier_body_dial(val as f32, cx),
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(small_btn(
                    "vol-v-dial-0",
                    "0% Source",
                    app.hub.carrier_body_dial_0_to_1 < 0.05,
                    !has_audio,
                    cx,
                    |this, cx| this.set_multi_signal_carrier_body_dial(0.0, cx),
                ))
                .child(small_btn(
                    "vol-v-dial-50",
                    "50% Blend",
                    (app.hub.carrier_body_dial_0_to_1 - 0.5).abs() < 0.05,
                    !has_audio,
                    cx,
                    |this, cx| this.set_multi_signal_carrier_body_dial(0.5, cx),
                ))
                .child(small_btn(
                    "vol-v-dial-100",
                    "100% Lifted",
                    app.hub.carrier_body_dial_0_to_1 > 0.95,
                    !has_audio,
                    cx,
                    |this, cx| this.set_multi_signal_carrier_body_dial(1.0, cx),
                ))
                .child(small_btn(
                    "vol-v-recover-preheal",
                    "Recover Pre-Heal Original",
                    false,
                    !has_audio,
                    cx,
                    |this, cx| this.recover_pre_heal_original_from_bundle(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(small_btn(
                    "vol-v-match-rsb2",
                    "Match Rosetta 204 (RSB2)",
                    !app.hub.top3_rosetta_204_matches.is_empty(),
                    !has_audio,
                    cx,
                    |this, cx| this.run_rosetta_204_signature_match(cx),
                ))
                .child(small_btn(
                    "vol-v-heal-rsb2",
                    "Heal 4-Band Stereo (RSB2)",
                    app.hub.last_rosetta_204_heal.is_some(),
                    !has_audio,
                    cx,
                    |this, cx| this.run_rosetta_204_four_band_stereo_heal(cx),
                )),
        )
        .child(match_rows)
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.0))
                .text_color(theme::muted())
                .child(heal_line),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.0))
                .text_color(theme::dim())
                .child(app.hub.volume_v_status_note.clone()),
        )
}

/// Renders whichever Phase-4 workstation modal is currently open.
pub fn render_active_workstation_modal(
    app: &SpectraCraftGpuiApp,
    modal: ActiveWorkstationModal,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> impl IntoElement {
    match modal {
        ActiveWorkstationModal::Preferences => render_preferences_modal(app, cx),
        ActiveWorkstationModal::UpdateManager => render_update_modal(app, cx),
        ActiveWorkstationModal::BatchQueue => render_batch_queue_modal(app, cx),
        ActiveWorkstationModal::SamplerImport => render_sampler_import_modal(app, cx),
        ActiveWorkstationModal::DualCodecExport => render_dual_codec_export_modal(app, cx),
        ActiveWorkstationModal::MicPicker => render_mic_picker_modal(app, cx),
        ActiveWorkstationModal::ShortcutOverlay => render_shortcut_overlay_modal(cx),
        ActiveWorkstationModal::DirtyCloseConfirm => render_dirty_close_modal(app, cx),
    }
}

fn render_preferences_modal(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let draft = &app.hub.prefs_draft;
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child("1. AUDIO ENGINE & SAMPLE RATE / RECONSTRUCT SEED"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(small_btn(
                            "pref-sr-44k",
                            "44.1 kHz",
                            app.hub.preferred_sample_rate_hz == 44_100,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.preferred_sample_rate_hz = 44_100;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-sr-48k",
                            "48.0 kHz",
                            app.hub.preferred_sample_rate_hz == 48_000,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.preferred_sample_rate_hz = 48_000;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-sr-96k",
                            "96.0 kHz",
                            app.hub.preferred_sample_rate_hz == 96_000,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.preferred_sample_rate_hz = 96_000;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-seed-step",
                            format!("Default Seed: {}", draft.reconstruct.default_seed.max(1)),
                            false,
                            false,
                            cx,
                            |this, cx| {
                                let next =
                                    (this.hub.prefs_draft.reconstruct.default_seed.max(1) % 8) + 1;
                                this.hub.prefs_draft.reconstruct.default_seed = next;
                                cx.notify();
                            },
                        )),
                ),
        )
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child("2. DEFAULT DRM-FREE EXPORT TIER & REPORT FORMAT"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(small_btn(
                            "pref-tier-1",
                            "Tier 1: Rosetta RMS1",
                            app.hub.default_export_tier == ExportTier::RosettaMasterCatalog,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.default_export_tier = ExportTier::RosettaMasterCatalog;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-tier-2",
                            "Tier 2: Consumer 16-bit",
                            app.hub.default_export_tier == ExportTier::ConsumerPlayOnly,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.default_export_tier = ExportTier::ConsumerPlayOnly;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-tier-3",
                            "Tier 3: DAW Dual-Codec",
                            app.hub.default_export_tier == ExportTier::DawDualCodec,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.default_export_tier = ExportTier::DawDualCodec;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-report-fmt",
                            format!(
                                "Report: {}",
                                draft.report.default_export_format.to_uppercase()
                            ),
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.report.default_export_format = match this
                                    .hub
                                    .prefs_draft
                                    .report
                                    .default_export_format
                                    .as_str()
                                {
                                    "pdf" => "markdown".to_owned(),
                                    "markdown" => "docx".to_owned(),
                                    _ => "pdf".to_owned(),
                                };
                                cx.notify();
                            },
                        )),
                ),
        )
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child("3. ROSETTA RSB1 SWATCH PATH, UI THEME & LAUNCH UPDATE CHECK"),
                )
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::ink())
                        .child(format!(
                            "Rosetta RSB1 Path: {}",
                            app.hub.rosetta_rsb1_path.display()
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(small_btn(
                            "pref-theme-toggle",
                            format!("Theme: {}", draft.artcraft.theme),
                            draft.artcraft.theme == "dark",
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.artcraft.theme =
                                    if this.hub.prefs_draft.artcraft.theme == "dark" {
                                        "light".to_owned()
                                    } else {
                                        "dark".to_owned()
                                    };
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-freq-scale",
                            format!("Scale: {}", draft.workspace.frequency_scale),
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.workspace.frequency_scale =
                                    match this.hub.prefs_draft.workspace.frequency_scale.as_str() {
                                        "linear" => "log".to_owned(),
                                        "log" => "mel".to_owned(),
                                        _ => "linear".to_owned(),
                                    };
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-upd-launch",
                            format!(
                                "Check Updates on Launch: {}",
                                if draft.updates.check_on_launch {
                                    "ON"
                                } else {
                                    "OFF"
                                }
                            ),
                            draft.updates.check_on_launch,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.updates.check_on_launch =
                                    !this.hub.prefs_draft.updates.check_on_launch;
                                cx.notify();
                            },
                        )),
                )
                .child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(theme::PANEL_GAP_PX))
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::invert_bg())
                                .text_color(theme::invert_fg())
                                .text_size(px(10.0))
                                .child("ARTCRAFT INVERT"),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::wash_selected())
                                .hover(|s| s.bg(theme::wash_hover()))
                                .border_1()
                                .border_color(theme::line_strong())
                                .text_color(theme::sidebar_ink())
                                .text_size(px(10.0))
                                .child(format!(
                                    "HUD {:.2}em · Bar {:.0}/{:.0}/{:.0}px · Wave {:.1}/{:.1}px",
                                    theme::HUD_TRACKING_EM,
                                    theme::TITLEBAR_HEIGHT_PX,
                                    theme::HEADER_HEIGHT_PX,
                                    theme::SIDEBAR_WIDTH_PX,
                                    theme::WAVE_BAR_WIDTH_PX,
                                    theme::WAVE_BAR_STEP_PX,
                                )),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::danger_wash())
                                .border_1()
                                .border_color(theme::badge_beta())
                                .text_color(theme::badge_beta())
                                .text_size(px(10.0))
                                .child("NO-DRM VERIFIED"),
                        ),
                ),
        )
        .child(app.render_autodiscovery_preferences_card(cx))
        .child(
            div()
                .flex()
                .justify_between()
                .child(small_btn(
                    "pref-reset-defaults",
                    "Reset Factory Defaults",
                    false,
                    false,
                    cx,
                    |this, cx| this.reset_preferences_to_defaults(cx),
                ))
                .child(small_btn(
                    "pref-save-apply",
                    "Save & Apply Atomically",
                    true,
                    false,
                    cx,
                    |this, cx| this.apply_and_save_preferences(cx),
                )),
        );

    modal_shell(
        "preferences-modal",
        "SPECTRACRAFT PREFERENCES (CRAFT-SETTINGS TOML)",
        body,
        cx,
    )
}

fn render_update_modal(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let mut dep_list = div().flex().flex_col().gap(px(4.0));
    if let Some(rep) = &app.hub.update_report {
        for pin in &rep.craft_libs {
            dep_list = dep_list.child(
                div()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(theme::ink())
                    .child(format!(
                        "{} · {}={} ({})",
                        pin.crate_name,
                        pin.current_pin_kind,
                        pin.current_pin.chars().take(10).collect::<String>(),
                        if pin.update_available {
                            "update available"
                        } else {
                            "pinned"
                        }
                    )),
            );
        }
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .text_xs()
                .text_color(theme::ink())
                .child(app.hub.update_status_note.clone()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(small_btn(
                    "upd-check-offline",
                    "Audit Pins Offline (Zero Telemetry)",
                    !app.hub.update_online_opt_in,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.trigger_update_check(false, cx),
                ))
                .child(small_btn(
                    "upd-check-online",
                    "Query Releases Online (Opt-In)",
                    app.hub.update_online_opt_in,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.trigger_update_check(true, cx),
                ))
                .child(small_btn(
                    "upd-not-now",
                    "Not Now",
                    false,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.dismiss_update_not_now(cx),
                ))
                .child(small_btn(
                    "upd-stage-later",
                    "Stage Download in Isolated Workspace",
                    false,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.stage_update_download_later(cx),
                )),
        )
        .child(dep_list);

    modal_shell(
        "update-manager-modal",
        "CONTROLLED RELEASE & DEPENDENCY UPDATE CHECK",
        body,
        cx,
    )
}

fn render_batch_queue_modal(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let mut rows = div().flex().flex_col().gap(px(6.0));
    if app.hub.batch_queue.is_empty() {
        rows = rows.child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child("No batch items processed yet. Click Run Active Stem in Batch Queue to execute Laws 31–34 off-thread."),
        );
    } else {
        for (i, item) in app.hub.batch_queue.iter().enumerate() {
            rows = rows.child(
                div()
                    .p(px(8.0))
                    .bg(theme::bg())
                    .border_1()
                    .border_color(if item.passed_perceptual_gate {
                        theme::accent_400()
                    } else {
                        theme::bad()
                    })
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .font_family("Geist Mono")
                            .text_xs()
                            .text_color(theme::ink_strong())
                            .child(format!(
                                "#{}: {} ({} Hz) · micro-dropouts {}/{} healed",
                                i + 1,
                                item.path.display(),
                                item.sample_rate,
                                item.micro_dropouts_healed,
                                item.micro_dropouts_detected
                            )),
                    )
                    .child(
                        div()
                            .font_family("Geist Mono")
                            .text_xs()
                            .text_color(theme::ink())
                            .child(match &item.receipt {
                                Some(r) => format!(
                                    "{} · {:.1} dBFS",
                                    item.verdict_badge, r.integrated_rms_dbfs
                                ),
                                None => item.verdict_badge.clone(),
                            }),
                    ),
            );
        }
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(app.render_shadow_mirror_batch_card(cx))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .child(small_btn(
                    "batch-enqueue-active",
                    if app.hub.batch_running {
                        "Running Off-Thread..."
                    } else {
                        "Run Active Stem in Batch Queue"
                    },
                    true,
                    app.hub.batch_running
                        || (app.session.source.is_none() && app.session.dry.is_none()),
                    cx,
                    |this, cx| this.enqueue_current_take_and_run_batch(cx),
                ))
                .child(small_btn(
                    "batch-clear-rows",
                    "Clear Completed",
                    false,
                    app.hub.batch_queue.is_empty(),
                    cx,
                    |this, cx| {
                        this.hub.batch_queue.clear();
                        cx.notify();
                    },
                )),
        )
        .child(rows);

    modal_shell(
        "batch-queue-modal",
        "LAWS 31–34 BATCH QUEUE & NON-DESTRUCTIVE SHADOW-MIRROR / VAULT",
        body,
        cx,
    )
}

fn render_sampler_import_modal(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let summary_box = if let Some(sum) = &app.hub.last_sampler_import {
        div()
            .p(px(10.0))
            .bg(theme::bg())
            .border_1()
            .border_color(if sum.drm_refused {
                theme::danger()
            } else {
                theme::accent_400()
            })
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_xs()
                    .text_color(theme::ink_strong())
                    .child(format!(
                        "{} — {} ({} zones, {} healed)",
                        sum.source_name, sum.format_label, sum.zone_count, sum.healed_binding_count
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::ink())
                    .child(sum.detail.clone()),
            )
    } else {
        div()
            .p(px(10.0))
            .bg(theme::wash())
            .border_1()
            .border_color(theme::line())
            .text_xs()
            .text_color(theme::muted())
            .child("Clean-room open sampler importer supports .dslibrary, .dspreset, .sfz, .sf2 (RIFF sfbk), and Apple Logic .exs. DRM-locked .dsproduct archives are refused by policy.")
    };

    let five_layer_note = match (
        &app.hub.last_4band_layer_set,
        &app.hub.last_5layer_export_preview,
    ) {
        (Some(split), Some((ds_xml, sfz_txt))) => format!(
            "5-Layer Split Ready ({} frames @ {} Hz, Null {:.1} dBFS) · .dspreset {} B + .sfz {} B (CC70..CC74)",
            split.frames,
            split.sample_rate,
            split.archival_null_residual_dbfs,
            ds_xml.len(),
            sfz_txt.len()
        ),
        _ => "5-Layer Transducer + Transient Export ready (.dspreset <groups> XML + .sfz CC70..CC74 regions)."
            .to_owned(),
    };

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(small_btn(
                    "sampler-pick-file",
                    "Browse Sampler File...",
                    true,
                    false,
                    cx,
                    |this, cx| this.trigger_sampler_file_picker(cx),
                ))
                .child(small_btn(
                    "sampler-demo-sfz",
                    "Verify Clean-Room SFZ Self-Test",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        let sfz = b"<control>\ndefault_path=Samples/\n<region> sample=guitar_e2.wav pitch_keycenter=e2\n";
                        this.import_sampler_bytes("clean_room_guitar.sfz", sfz, cx);
                    },
                ))
                .child(small_btn(
                    "sampler-test-drm-guard",
                    "Verify .dsproduct DRM Refusal Guard",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.import_sampler_bytes("EncryptedCommercial.dsproduct", b"locked", cx);
                    },
                ))
                .child(small_btn(
                    "sampler-mount-folder-zc",
                    "Mount Loose WAV/SFZ Folder (Zero-Copy)...",
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_mount_loose_folder_zero_copy(cx),
                ))
                .child(small_btn(
                    "sampler-selftest-zero-handle",
                    "Verify Zero-Handle .dslibrary + 1024-Burst Self-Test",
                    false,
                    false,
                    cx,
                    |this, cx| this.run_zero_handle_dslibrary_selftest(cx),
                ))
                .child(small_btn(
                    "sampler-preview-5layer",
                    "Preview 5-Layer .dspreset + .sfz",
                    app.hub.last_5layer_export_preview.is_some(),
                    false,
                    cx,
                    |this, cx| this.generate_5layer_dspreset_and_sfz_preview(cx),
                ))
                .child(small_btn(
                    "sampler-export-5layer-folder",
                    "Export 5-Layer .dspreset + .sfz...",
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_export_5layer_dspreset_and_sfz_to_folder(cx),
                )),
        )
        .child(summary_box)
        .child(
            div()
                .font_family("Geist Mono")
                .text_xs()
                .text_color(theme::muted())
                .child(five_layer_note),
        );

    modal_shell(
        "sampler-import-modal",
        "4-FORMAT CLEAN-ROOM SAMPLER, 5-LAYER EXPORT & ZERO-HANDLE WAVE-IMAGE MOUNT",
        body,
        cx,
    )
}

fn render_dual_codec_export_modal(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let mut container_row = div().flex().flex_wrap().gap(px(6.0));
    for (idx, c) in ExportContainerChoice::ALL.iter().copied().enumerate() {
        let cid = match idx {
            0 => "exp-cont-wav",
            1 => "exp-cont-bw64",
            2 => "exp-cont-flac",
            3 => "exp-cont-aiff",
            4 => "exp-cont-m4a",
            5 => "exp-cont-mp3",
            _ => "exp-cont-vcpack",
        };
        container_row = container_row.child(small_btn(
            cid,
            c.label(),
            app.hub.export_container == c,
            false,
            cx,
            move |this, cx| {
                this.hub.export_container = c;
                cx.notify();
            },
        ));
    }

    let tier_row = div()
        .flex()
        .flex_wrap()
        .gap(px(6.0))
        .child(small_btn(
            "exp-tier-rms1",
            ExportTier::RosettaMasterCatalog.label(),
            app.hub.default_export_tier == ExportTier::RosettaMasterCatalog,
            false,
            cx,
            |this, cx| {
                this.hub.default_export_tier = ExportTier::RosettaMasterCatalog;
                cx.notify();
            },
        ))
        .child(small_btn(
            "exp-tier-consumer",
            ExportTier::ConsumerPlayOnly.label(),
            app.hub.default_export_tier == ExportTier::ConsumerPlayOnly,
            false,
            cx,
            |this, cx| {
                this.hub.default_export_tier = ExportTier::ConsumerPlayOnly;
                cx.notify();
            },
        ))
        .child(small_btn(
            "exp-tier-dual",
            ExportTier::DawDualCodec.label(),
            app.hub.default_export_tier == ExportTier::DawDualCodec,
            false,
            cx,
            |this, cx| {
                this.hub.default_export_tier = ExportTier::DawDualCodec;
                cx.notify();
            },
        ));

    let has_take = app.session.source.is_some() || app.session.dry.is_some();
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_xs()
                .text_color(theme::accent_ink())
                .child("1. SELECT 6-CONTAINER CARRIER OR PURE .VCPACK (LAW 38 — IEEE CRC-32 VERIFIED)"),
        )
        .child(container_row)
        .child(
            div()
                .text_xs()
                .text_color(theme::accent_ink())
                .child("2. SELECT 3-TIER DRM-FREE EXPORT CONTRACT (LAW 42)"),
        )
        .child(tier_row)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(small_btn(
                    "exp-dual-choose-folder",
                    "Export Atomically to Folder...",
                    true,
                    !has_take,
                    cx,
                    |this, cx| this.trigger_dual_codec_export_dialog(cx),
                ))
                .child(small_btn(
                    "exp-probe-vcs1msb1",
                    "Package & Probe Multi-Signal VCS1MSB1",
                    app.hub.active_multi_signal_bundle.is_some(),
                    !has_take,
                    cx,
                    |this, cx| this.build_and_probe_active_multi_signal_bundle(cx),
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child(
                    app.hub
                        .last_export_summary
                        .clone()
                        .unwrap_or_else(|| "Every Dual-Codec file self-verifies the embedded VCS1 pocket via probe_any_dual_codec_container before commit.".to_owned()),
                ),
        );

    modal_shell(
        "dual-codec-export-modal",
        "6-CONTAINER DUAL-CODEC & 3-TIER DRM-FREE EXPORT",
        body,
        cx,
    )
}

fn render_mic_picker_modal(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let matches = app.hub.filtered_mics();
    let total = matches.len();
    let page_size = 12_usize;
    let start = app.hub.mic_page_offset.min(total.saturating_sub(1));
    let end = (start + page_size).min(total);

    let quick_filters = [
        ("mic-q-all", "All (972)", ""),
        ("mic-q-neumann", "Neumann", "neumann"),
        ("mic-q-shure", "Shure", "shure"),
        ("mic-q-senn", "Sennheiser", "sennheiser"),
        ("mic-q-akg", "AKG", "akg"),
        ("mic-q-royer", "Ribbon / Royer", "royer"),
        ("mic-q-omni", "Omni", "omni"),
        ("mic-q-fig8", "Figure-8", "figure"),
    ];
    let mut filter_row = div().flex().flex_wrap().gap(px(4.0));
    for (fid, flabel, fval) in quick_filters {
        filter_row = filter_row.child(small_btn(
            fid,
            flabel,
            app.hub.mic_filter_query == fval,
            false,
            cx,
            move |this, cx| {
                this.hub.mic_filter_query = fval.to_owned();
                this.hub.mic_page_offset = 0;
                cx.notify();
            },
        ));
    }

    let active_cat_idx = app
        .session
        .rig
        .mics
        .get(app.session.rig.selected_mic)
        .map(|m| m.catalog_index)
        .unwrap_or(0);

    let mut list = div().flex().flex_col().gap(px(4.0));
    for (row_i, &(cat_idx, mic)) in matches[start..end].iter().enumerate() {
        let row_id = match row_i {
            0 => "mic-pick-0",
            1 => "mic-pick-1",
            2 => "mic-pick-2",
            3 => "mic-pick-3",
            4 => "mic-pick-4",
            5 => "mic-pick-5",
            6 => "mic-pick-6",
            7 => "mic-pick-7",
            8 => "mic-pick-8",
            9 => "mic-pick-9",
            10 => "mic-pick-10",
            _ => "mic-pick-11",
        };
        list = list.child(small_btn(
            row_id,
            format!(
                "#{:03} · {} — {}",
                cat_idx + 1,
                mic.display_name(),
                mic.renderer_profile.id()
            ),
            cat_idx == active_cat_idx,
            false,
            cx,
            move |this, cx| {
                this.session.set_mic_catalog_index(cat_idx);
                this.mark_workstation_dirty("Select Microphone");
                this.status_line = format!("Selected catalog microphone #{}.", cat_idx + 1);
                cx.notify();
            },
        ));
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(filter_row)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::muted())
                        .child(format!(
                            "Showing {}..{} of {} catalog microphones",
                            if total == 0 { 0 } else { start + 1 },
                            end,
                            total
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(small_btn(
                            "mic-page-prev",
                            "Prev Page",
                            false,
                            start == 0,
                            cx,
                            move |this, cx| {
                                this.hub.mic_page_offset =
                                    this.hub.mic_page_offset.saturating_sub(page_size);
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "mic-page-next",
                            "Next Page",
                            false,
                            end >= total,
                            cx,
                            move |this, cx| {
                                if end < total {
                                    this.hub.mic_page_offset += page_size;
                                }
                                cx.notify();
                            },
                        )),
                ),
        )
        .child(list);

    modal_shell(
        "mic-picker-modal",
        "SEARCHABLE 972-MICROPHONE STUDIO CATALOG PICKER",
        body,
        cx,
    )
}

fn render_shortcut_overlay_modal(
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let rows: [(&'static str, &'static str); 12] = [
        ("Space", "Play / Pause gapless native audio transport"),
        (
            "B",
            "Loudness-Matched A/B Instant Bypass (Original vs Active Take)",
        ),
        ("? or Cmd/Ctrl + K", "Toggle Keyboard Shortcut Overlay"),
        (
            "Cmd/Ctrl + ,",
            "Open Persistent Preferences Modal (craft-settings)",
        ),
        (
            "1 / 2 / 3 / 4",
            "Switch Display Take (Original / Dry / Capture / Preview)",
        ),
        ("Cmd/Ctrl + Z", "64-Step Non-Destructive Undo"),
        ("Cmd/Ctrl + Shift + Z", "64-Step Non-Destructive Redo"),
        ("= / - / 0", "Zoom In / Zoom Out / Fit Full Timeline"),
        ("Drag Canvas", "Select Stage-2 Time Region"),
        (
            "Shift + Drag Canvas",
            "Draw 2-D Harmonic Thread Isolation Box",
        ),
        ("F1", "Open Studio Guide, Codec Manifesto & White Paper"),
        ("Escape", "Dismiss Modal / Close Menu / Stop Transport"),
    ];
    let mut table = div().flex().flex_col().gap(px(4.0));
    for (key, desc) in rows {
        table = table.child(
            div()
                .p(px(6.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child(key),
                )
                .child(div().text_xs().text_color(theme::ink()).child(desc)),
        );
    }
    modal_shell(
        "shortcut-overlay-modal",
        "RFC-0029 KEYBOARD & CANVAS SHORTCUT OVERLAY",
        table,
        cx,
    )
}

fn render_dirty_close_modal(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let action_desc = match app.hub.pending_dirty_close {
        Some(PendingDirtyCloseTarget::QuitApplication) => "quitting SpectraCraft",
        _ => "closing the active session",
    };
    let body = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .p(px(12.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::bad())
                .text_xs()
                .text_color(theme::ink_strong())
                .child(format!(
                    "Unsaved workstation edits detected ({} recorded ledger revision(s) in '{}'). Save your .scproj bundle before {action_desc}, or discard changes?",
                    app.hub.recorded_revision_count.max(1),
                    app.hub.revision_ledger.label
                )),
        )
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .child(small_btn(
                    "dirty-cancel-btn",
                    "Keep Editing (Cancel)",
                    true,
                    false,
                    cx,
                    |this, cx| this.close_workstation_modal(cx),
                ))
                .child(small_btn(
                    "dirty-save-project-btn",
                    "Save Project Folder...",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.close_workstation_modal(cx);
                        this.trigger_save_project_dialog(cx);
                    },
                ))
                .child(small_btn(
                    "dirty-discard-btn",
                    "Discard Unsaved Changes",
                    false,
                    false,
                    cx,
                    |this, cx| this.confirm_dirty_discard(cx),
                )),
        );

    modal_shell(
        "dirty-close-confirm-modal",
        "UNSAVED SESSION CHANGES — CONFIRM CLOSE",
        body,
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[test]
    fn dual_codec_all_containers_and_drm_free_tiers_roundtrip() {
        let sr = 48_000_u32;
        let samples: Vec<f32> = (0..4_800)
            .map(|i| (0.25 * (std::f64::consts::TAU * 220.0 * (i as f64) / 48_000.0).sin()) as f32)
            .collect();
        let dur_ticks = MASTER_TICKS_PER_SEC / 10;
        let layer = VectorCanvasLayer {
            layer_id: 1,
            role_folder: 1,
            optional_brush_hint: None,
            live_filters: Vec::new(),
            live_filter_ref_sr: sr,
            tonal_tubes: Vec::new(),
            resonators: Vec::new(),
            transients: Vec::new(),
        };
        for container in ExportContainerChoice::ALL {
            let (bytes, summary) = build_dual_codec_or_tier_bytes(
                &samples,
                sr,
                std::slice::from_ref(&layer),
                dur_ticks,
                container,
                ExportTier::DawDualCodec,
                "martin_d28_rosewood_dreadnought",
            )
            .unwrap();
            assert!(!bytes.is_empty());
            assert!(summary.contains("CRC-32 verified"));
            assert!(summary.contains("4-Band Splice"));
            assert!(probe_any_dual_codec_container(&bytes).is_some());
        }

        for tier in [
            ExportTier::RosettaMasterCatalog,
            ExportTier::ConsumerPlayOnly,
        ] {
            let (tier_bytes, tier_desc) = build_dual_codec_or_tier_bytes(
                &samples,
                sr,
                std::slice::from_ref(&layer),
                dur_ticks,
                ExportContainerChoice::RiffWav,
                tier,
                "martin_d28_rosewood_dreadnought",
            )
            .unwrap();
            assert!(!tier_bytes.is_empty());
            assert!(tier_desc.contains("DRM-Free"));
        }
    }

    #[gpui::test]
    async fn phase4_workstation_hub_wires_prefs_flatten_bypass_drm_and_dirty_guard(
        cx: &mut TestAppContext,
    ) {
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            assert_eq!(app.hub.mic_catalog_entries.len(), 972);
            app.load_builtin_reference(cx);

            // 1. Preferences roundtrip
            app.open_workstation_modal(ActiveWorkstationModal::Preferences, cx);
            app.hub.prefs_draft.report.default_export_format = "markdown".to_owned();
            app.hub.preferred_sample_rate_hz = 96_000;
            app.apply_and_save_preferences(cx);
            assert_eq!(app.settings.report.default_export_format, "markdown");
            assert_eq!(app.hub.active_modal, None);

            // 2. Reversible Flatten / Unflatten (`Laws 35–36`)
            app.flatten_active_vector_layers(cx);
            assert_eq!(app.hub.flatten_layers.len(), 1);
            assert!(app.hub.flatten_receipt.is_some());
            assert!(app.hub.is_dirty);
            app.unflatten_active_vector_layers(cx);
            assert_eq!(app.hub.flatten_layers.len(), 2);
            assert!(app.hub.flatten_receipt.is_none());

            // 3. 3-axis MicAim::roll_y_deg & timeline SessionMarker
            app.step_active_mic_roll(15.0, cx);
            assert!((app.session.rig.mics[0].aim.roll_y_deg - 15.0).abs() < 1.0e-4);
            app.cycle_draft_marker_kind(cx);
            app.add_timeline_marker_at_focus(cx);
            assert_eq!(app.hub.custom_markers.len(), 1);

            // 4. Clean-room sampler SFZ import + mandatory .dsproduct DRM refusal
            app.import_sampler_bytes(
                "clean.sfz",
                b"<region> sample=tone.wav pitch_keycenter=c4\n",
                cx,
            );
            assert!(!app.hub.last_sampler_import.as_ref().unwrap().drm_refused);
            app.import_sampler_bytes("Locked.dsproduct", b"drm", cx);
            assert!(app.hub.last_sampler_import.as_ref().unwrap().drm_refused);
            assert!(
                app.error_banner
                    .as_deref()
                    .unwrap_or("")
                    .contains(".dsproduct")
            );

            // 5. Loudness-matched A/B Bypass toggle
            app.toggle_loudness_matched_bypass(cx);
            assert!(app.hub.bypass.active);
            assert_eq!(app.session.display.take, DisplayTake::Original);
            app.toggle_loudness_matched_bypass(cx);
            assert!(!app.hub.bypass.active);

            // 6. Dirty-close guard modal intercepts session close until confirmed
            app.request_close_session_guarded(cx);
            assert_eq!(
                app.hub.active_modal,
                Some(ActiveWorkstationModal::DirtyCloseConfirm)
            );
            assert!(app.session.source.is_some());
            app.confirm_dirty_discard(cx);
            assert!(app.session.source.is_none());
            assert!(!app.hub.is_dirty);

            // 7. Volume V & Shadow-Mirror doorknobs dispatch cleanly through GPUI state
            app.load_builtin_reference(cx);
            app.cycle_engineer_import_intent(cx);
            app.set_import_body_lift_amount(0.55, cx);
            app.run_engineer_intent_body_lift_import(cx);
            assert!(app.hub.last_engineer_import_lufs.is_some());
            assert!(app.hub.active_multi_signal_bundle.is_some());

            app.set_multi_signal_carrier_body_dial(0.25, cx);
            assert!((app.hub.carrier_body_dial_0_to_1 - 0.25).abs() < 1.0e-4);
            app.recover_pre_heal_original_from_bundle(cx);
            assert!(app.hub.carrier_body_dial_0_to_1.abs() < 1.0e-4);

            app.run_rosetta_204_signature_match(cx);
            assert_eq!(app.hub.top3_rosetta_204_matches.len(), 3);
            app.run_rosetta_204_four_band_stereo_heal(cx);
            assert!(app.hub.last_rosetta_204_heal.is_some());

            app.select_transducer_band_audition(Some(TransducerBand::VocalPresenceMid), false, cx);
            assert_eq!(
                app.hub.active_transducer_band_filter,
                Some(TransducerBand::VocalPresenceMid)
            );
            app.select_transducer_band_audition(None, true, cx);
            assert!(app.hub.transient_solo_active);
            app.generate_5layer_dspreset_and_sfz_preview(cx);
            assert!(app.hub.last_5layer_export_preview.is_some());

            let _right_card = render_right_volume_v_inspector_card(app, cx);
            let _left_card = render_left_zero_handle_library_card(app, cx);
            let _center_strip = render_center_two_take_ab_strip(app, cx);
            app.open_workstation_modal(ActiveWorkstationModal::BatchQueue, cx);
            app.set_batch_shadow_mirror_mode(1, cx);
            assert!(matches!(
                app.hub.shadow_mirror_mode,
                BatchOutputMode::ConsolidatedVcpackVault { .. }
            ));
            app.close_workstation_modal(cx);
        });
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
            let s = env
                * (0.65 * (std::f64::consts::TAU * 220.0 * t).sin()
                    + 0.25 * (std::f64::consts::TAU * 660.0 * t).sin());
            left_f64.push(s);
            right_f64.push(s * 0.97);
        }

        let mut hub = WorkstationHubState::new(&SpectraCraftSettings::default());
        assert_eq!(hub.codec_inventory.native_codecs.len(), 24);
        assert_eq!(hub.rosetta_204_bank.entries.len(), 204);

        // 1. Archival 0% vs Upward Body-Lift Import, Multi-Signal VCS1MSB1 Dial & Pre-Heal Recovery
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

        // 4. Rosetta 204 RSB2 Top-3 Match & 3-Stage 4-Band Stereo Healer
        let top3 = hub.match_rosetta_204_top3(&left_f64, sr);
        assert_eq!(top3.len(), 3);
        let heal_rep = hub.heal_stereo_rosetta_204(sr, &dropout_l, &dropout_r, Some(top3[0].id));
        assert!(heal_rep.heal_summary.repaired_dropout_spans >= 1);

        // 5. 4-Band Transducer Audition & 5-Layer .dspreset + .sfz Export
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
