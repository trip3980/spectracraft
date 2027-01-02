// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Phase 4 Native egui 0.36 Workstation Modals, Inspector Cards & Off-Thread Controllers.
//!
//! Wires previously headless `vectracraft-mono`, `vx-reperform`, `vx-instruments`, and `vx-codec`
//! modules into the native egui 0.36 desktop surface without touching audio/canvas thread seams:
//! 1. Persistent Preferences Modal (`settings_store::{load_settings, save_settings, reset_settings}`).
//! 2. Non-blocking Release / Dependency Update Badge & Modal (`update_manager`).
//! 3. Disk-backed `RevisionLedger`, Reversible `Flatten`/`Unflatten` (`vx_codec`), and Dirty-Close Modal.
//! 4. Off-thread Multi-File Batch Queue (`Laws 31–34`: `MirrorReceiptV2` + `RealRecordingWassersteinHealer`).
//! 5. Bedroom Conditioning (`translation_layer`), 4-Format Clean-Room Sampler Import (`vx_codec::sampler_bridge`
//!    with `.dsproduct` DRM refusal), and 5-Container Dual-Codec / 3-Tier DRM-Free Export (`Laws 38 & 42`).
//! 6. Searchable 972-Microphone Picker (`studio_catalog::mic_catalog`), Timeline `MarkerKind` Flags
//!    (`daw_bridge::SessionMarker`), and Four-Layer Triangulation + Top-3 Rosetta Swatch Inspector (`Laws 39–44`).
//! 7. `RFC-0029` Keyboard Shortcut Overlay (`?` / `Cmd+K`) and Loudness-Matched A/B Instant `Bypass` (`B`).

#![forbid(unsafe_code)]

use crate::app::VectraCraftGpuiApp;
use std::path::PathBuf;
use vectracraft_mono::app_session::DisplayTake;
use vectracraft_mono::book_priors::{
    DEFAULT_RSB1_RELATIVE_PATH, InstrumentFamily, PhysicalDispersionLaw,
    load_rosetta_204_catalog_with_optional_rsb1,
};
use vectracraft_mono::codec_and_library_autodiscovery::{
    AutoDiscoveryScanConfig, DiscoveryPassSummary, DiscoveryStateLedger,
    OptInIngestedSamplerCatalog, UniversalCodecInventory, default_platform_host_codec_roots,
    discover_universal_codec_inventory,
};
use vectracraft_mono::daw_bridge::{MarkerKind, SessionMarker};
use vectracraft_mono::equal_depth_canvas::{EqualDepthWaveImageResult, UniversalWav};
use vectracraft_mono::four_layer_triangulation::GuardrailStatus;
use vectracraft_mono::ingest_intent_body_lift::UserImportIntent;
use vectracraft_mono::ingest_router::IngestRouteReceipt;
use vectracraft_mono::non_destructive_batch_mirror::{
    BatchMirrorRunReport, BatchOutputMode, StandaloneVectorExtension,
};
use vectracraft_mono::real_recording_acoustic_guard_and_healer::RealRecordingWassersteinHealer;
use vectracraft_mono::rosetta_204_signature_bank::{
    Rosetta204CatalogMatch, Rosetta204HealReport, Rosetta204SignatureBank,
    materialize_rosetta_204_signature_bank,
};
use vectracraft_mono::rosetta_swatches::{
    ExportTier, OverEditAuditReport, SwatchMatchEntry, encode_vcs1_with_optional_room_floor,
    export_by_tier, extract_sonic_signature,
};
use vectracraft_mono::rosetta_v2_contract::{
    PhysicalDispersionKind, RosettaFamily, RosettaPriorView,
};
use vectracraft_mono::scvec_v2_engine::{
    MirrorReceiptV2, RosettaMirrorVerdict, audit_outgest_with_rosetta_receipt,
    ingest_with_rosetta_prior, outgest_with_rosetta_prior,
};
use vectracraft_mono::session_ledger::RevisionLedger;
use vectracraft_mono::settings_store::VectraCraftSettings;
use vectracraft_mono::soft_track_rerecorder::SoftTrackReRecordResult;
use vectracraft_mono::studio_catalog::{MicEntry, mic_catalog};
use vectracraft_mono::translation_layer::BedroomProfile;
use vectracraft_mono::update_manager::UpdateCheckReport;
use vectracraft_mono::vx_codec::{
    BiquadTransfer, BoundedWaveImageLruCache, ColdMicroBurstReceipt, CompoundFlattenReceipt,
    DualCodecContainerKind, FULL_SONG_STREAM_CHUNK_FRAMES, FlatStereoZoneArena,
    MASTER_TICKS_PER_SEC, MultiSignalCodecBundle, PartialStroke, ResonatorStroke,
    SamplerSplitLayerSet, SteffenSpline, TonalTubePrimitive, TransducerBand, TransientStrokeAtom,
    VectorCanvasLayer, VectorCodecSceneV1, ZeroHandleVirtualMount, build_minimal_m4a_header,
    build_minimal_mp3_with_xing_vbr_frame0, build_minimal_riff_wav_16bit,
    count_open_file_descriptors, embed_vcs1_in_mp3_id3v24, embed_vcs1_in_riff_wav,
    encode_flac_chained_vcs1_blocks, hz_to_cents, inject_m4a_uuid_vcs1_pocket,
    probe_any_dual_codec_container, stream_splice_full_song_transducer_bands,
    write_dual_codec_aiff, write_dual_codec_bw64,
};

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
    VxVoiceFoundationLab,
    VxUnifiedHardwareAndKitsHub,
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
    PureVxpack,
}

impl ExportContainerChoice {
    pub const ALL: [Self; 7] = [
        Self::RiffWav,
        Self::BroadcastBw64,
        Self::Rfc9639Flac,
        Self::AppleAiff,
        Self::IsoBmffM4a,
        Self::Id3v24Mp3,
        Self::PureVxpack,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::RiffWav => ".wav (RIFF + vcs1/vcrc)",
            Self::BroadcastBw64 => ".bw64 (ITU-R BS.2088 64-bit)",
            Self::Rfc9639Flac => ".flac (RFC 9639 Shards)",
            Self::AppleAiff => ".aiff (80-bit IEEE + VCS1)",
            Self::IsoBmffM4a => ".m4a (ISO-BMFF uuid Pocket)",
            Self::Id3v24Mp3 => ".mp3 (ID3v2.4 Unsync PRIV)",
            Self::PureVxpack => ".vxpack (Pure VCS1 Stream)",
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
            Self::PureVxpack => "vxpack",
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

/// Consolidated Phase-4 egui 0.36 state attached to `VectraCraftGpuiApp`.
pub struct WorkstationHubState {
    pub active_modal: Option<ActiveWorkstationModal>,
    pub pending_dirty_close: Option<PendingDirtyCloseTarget>,
    pub is_dirty: bool,
    pub revision_ledger: RevisionLedger,
    pub recorded_revision_count: u64,
    pub prefs_draft: VectraCraftSettings,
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
    pub last_mic_filter_query: String,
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
    pub command_palette_query: String,
    pub command_palette_selected_idx: usize,
    pub toasts: crate::app::ShellToastStack,
    pub vx_voice_lab: crate::app::VxVoiceFoundationUiState,
    pub vx_system_spine_hub: crate::app::VxSystemSpineUiState,
}

impl WorkstationHubState {
    pub fn new(initial_settings: &VectraCraftSettings) -> Self {
        let ledger_root =
            std::env::temp_dir().join(format!("vectracraft-native-ledger-{}", std::process::id()));
        let ledger = RevisionLedger::new(
            "native-live-session".to_owned(),
            "egui 0.36 Live Workstation Session".to_owned(),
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
            last_mic_filter_query: String::new(),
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
            command_palette_query: String::new(),
            command_palette_selected_idx: 0,
            toasts: crate::app::ShellToastStack::new(),
            vx_voice_lab: crate::app::VxVoiceFoundationUiState::new(),
            vx_system_spine_hub: crate::app::VxSystemSpineUiState::new(),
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

    /// Resets `mic_page_offset` whenever `mic_filter_query` changes and clamps pagination to the
    /// highest valid page start for the active filtered microphone count.
    pub fn sync_and_clamp_mic_pagination(&mut self, page_size: usize) -> usize {
        let ps = page_size.max(1);
        if self.last_mic_filter_query != self.mic_filter_query {
            self.mic_page_offset = 0;
            self.last_mic_filter_query = self.mic_filter_query.clone();
        }
        let total = self.filtered_mics().len();
        let max_offset = if total == 0 {
            0
        } else {
            ((total - 1) / ps) * ps
        };
        self.mic_page_offset = (self.mic_page_offset / ps * ps).min(max_offset);
        total
    }

    /// Advances microphone pagination by one page without exceeding the filtered match count.
    pub fn advance_mic_page(&mut self, page_size: usize) {
        let ps = page_size.max(1);
        let total = self.sync_and_clamp_mic_pagination(ps);
        if self.mic_page_offset.saturating_add(ps) < total {
            self.mic_page_offset += ps;
        }
    }
}

pub(crate) fn resolve_vector_layers_duration_ticks(
    layers: &[VectorCanvasLayer],
    fallback_duration_secs: Option<f64>,
) -> u64 {
    let mut max_tick = 0_u64;
    for layer in layers {
        for tube in &layer.tonal_tubes {
            max_tick = max_tick.max(tube.end_tick);
        }
        for res in &layer.resonators {
            max_tick = max_tick.max(res.end_tick);
        }
        for tr in &layer.transients {
            max_tick = max_tick.max(tr.start_tick.saturating_add(tr.duration_ticks));
        }
    }
    let fallback_ticks = fallback_duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(|d| ((d.clamp(0.25, 600.0) * (MASTER_TICKS_PER_SEC as f64)).round()) as u64)
        .unwrap_or(0);
    max_tick.max(fallback_ticks).max(MASTER_TICKS_PER_SEC / 4)
}

pub(crate) fn sanitize_export_filename_stem(raw_name: Option<&str>, fallback: &str) -> String {
    let raw = raw_name.unwrap_or(fallback).trim();
    let lower = raw.to_ascii_lowercase();
    let without_ext = [".wav", ".flac", ".mp3", ".aiff", ".bw64", ".m4a", ".vxs"]
        .iter()
        .find_map(|ext| lower.strip_suffix(ext).map(|prefix| &raw[..prefix.len()]))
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
    let trimmed = cleaned.trim_matches(|ch: char| ch == '.' || ch == '_' || ch.is_whitespace());
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn map_prior_to_rosetta_view(
    book: &'static vectracraft_mono::book_priors::InstrumentBookPrior,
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
            let b = vectracraft_mono::book_priors::PianoScaleParameters::for_model(preset)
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

pub(super) fn rms_dbfs_f32(samples: &[f32]) -> f64 {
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
pub fn build_live_canvas_layers(app: &VectraCraftGpuiApp) -> (Vec<VectorCanvasLayer>, u64) {
    let sr = app
        .session
        .dry
        .as_ref()
        .map(|d| d.sample_rate)
        .unwrap_or(app.hub.preferred_sample_rate_hz)
        .clamp(8_000, 384_000);
    let dur_s = app
        .session
        .dry
        .as_ref()
        .map(|d| d.duration_s())
        .filter(|d| d.is_finite() && *d > 0.0)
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

/// Encodes the active take into any of the 5 Dual-Codec containers or pure `.vxpack` (`Law 38`)
/// and verifies roundtrip CRC-32 pocket integrity via `probe_any_dual_codec_container`, or emits one of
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
                swatch_n,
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
        ExportContainerChoice::PureVxpack => {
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

impl WorkstationHubState {
    /// Clears derived audio bundles, Equal-Depth canvases, and session-specific analyses
    /// whenever a new source WAV, native project, or built-in reference replaces the session clip.
    pub fn clear_source_derived_audio_caches(&mut self) {
        self.equal_depth_raw_wav = None;
        self.equal_depth_result = None;
        self.soft_track_result = None;
        self.ingest_route_receipt = None;
        self.equal_depth_take_two_active = false;
        self.last_two_take_export_note = None;
        self.active_multi_signal_bundle = None;
        self.active_carrier_stereo = None;
        self.carrier_body_dial_0_to_1 = 1.0;
        self.last_engineer_import_lufs = None;
        self.last_flat_arena = None;
        self.last_microburst_receipt = None;
        self.top3_rosetta_204_matches.clear();
        self.last_rosetta_204_heal = None;
        self.last_4band_layer_set = None;
        self.last_5layer_export_preview = None;
        self.triangulation_summary = None;
        self.last_bedroom_profile = None;
        self.last_bedroom_note_count = None;
        self.custom_markers.clear();
        self.bypass.active = false;
        self.flatten_layers.clear();
        self.flatten_receipt = None;
        self.vx_voice_lab.rescue_undo_past.clear();
        self.vx_voice_lab.rescue_undo_future.clear();
        self.vx_voice_lab.last_rescue_status = None;
    }
}

#[path = "workstation_panels_actions_core.rs"]
mod workstation_panels_actions_core;

#[path = "workstation_panels_actions_mount.rs"]
mod workstation_panels_actions_mount;

#[path = "workstation_cards.rs"]
mod workstation_cards;

#[path = "workstation_modals_vx_labs.rs"]
mod workstation_modals_vx_labs;

#[path = "workstation_modals_core.rs"]
mod workstation_modals_core;

pub use workstation_cards::{
    render_center_two_take_ab_strip, render_left_zero_handle_library_card,
    render_right_volume_v_inspector_card, render_triangulation_layers_card,
    render_vx_system_spine_card, render_vx_voice_declip_card, render_zero_copy_toolbar_pill,
};
pub use workstation_modals_core::render_active_workstation_modal;
pub(crate) use workstation_modals_vx_labs::{
    render_vx_unified_hardware_and_kits_hub_modal_body, render_vx_voice_foundation_lab_modal_body,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn mic_pagination_resets_and_clamps_and_flatten_duration_and_export_stem_sanitize() {
        let mut hub = WorkstationHubState::new(&VectraCraftSettings::default());
        hub.mic_page_offset = 120;
        hub.mic_filter_query = "Cardioid".to_owned();
        let cardioid_total = hub.sync_and_clamp_mic_pagination(24);
        assert!(cardioid_total > 0);
        assert_eq!(hub.mic_page_offset, 0);

        for _ in 0..32 {
            hub.advance_mic_page(24);
        }
        assert!(hub.mic_page_offset < cardioid_total);

        let four_sec_ticks = 4 * MASTER_TICKS_PER_SEC;
        let pan = SteffenSpline::constant(four_sec_ticks, 0.0);
        let spine = SteffenSpline::constant(four_sec_ticks, 5700.0);
        let multi_sec_layer = VectorCanvasLayer {
            layer_id: 1,
            role_folder: 1,
            optional_brush_hint: Some(1),
            live_filters: Vec::new(),
            live_filter_ref_sr: 48_000,
            tonal_tubes: vec![TonalTubePrimitive {
                spine_id: 101,
                start_tick: 0,
                end_tick: four_sec_ticks,
                pan_azimuth: pan,
                spine_cents: spine,
                partials: Vec::new(),
            }],
            resonators: Vec::new(),
            transients: Vec::new(),
        };
        assert_eq!(
            resolve_vector_layers_duration_ticks(&[multi_sec_layer], Some(1.0)),
            four_sec_ticks
        );
        assert_eq!(
            resolve_vector_layers_duration_ticks(&[], Some(4.0)),
            four_sec_ticks
        );

        let stem = sanitize_export_filename_stem(
            Some("Guitar [XLR/Hi-Z] ../../escape.wav"),
            "vectracraft_take",
        );
        assert!(!stem.contains('/'));
        assert!(!stem.contains('\\'));
        assert!(!stem.contains(".."));
        let dir = Path::new("/tmp/vx_dual_export");
        assert_eq!(dir.join(format!("{stem}_dual.wav")).parent(), Some(dir));
    }
}
