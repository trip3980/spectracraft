#!/usr/bin/env node
/**
 * Zero-dependency Phase 4 Native egui 0.36 Studio Wiring & Open-Foundation Codec Hygiene Gate.
 *
 * Verifies that `apps/vectracraft-native/src/` contains genuine non-test call sites
 * (before `#[cfg(test)]`) for every Phase 4 workstation subsystem and contains
 * zero `#[allow(dead_code)]` shims.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');
const gpuiSrcDir = path.join(repoRoot, 'apps', 'vectracraft-native', 'src');

function stripTestsAndComments(source) {
  const testIdx = source.indexOf('#[cfg(test)]');
  const prodOnly = testIdx >= 0 ? source.slice(0, testIdx) : source;
  return prodOnly
    .split('\n')
    .filter((line) => !line.trimStart().startsWith('//'))
    .join('\n');
}

const rsFiles = fs
  .readdirSync(gpuiSrcDir)
  .filter((name) => name.endsWith('.rs'))
  .sort();

if (rsFiles.length === 0) {
  console.error('verify-ui-wiring FAILED: no .rs files found in apps/vectracraft-native/src');
  process.exit(1);
}

let combinedProd = '';
const errors = [];

for (const file of rsFiles) {
  const fullPath = path.join(gpuiSrcDir, file);
  const raw = fs.readFileSync(fullPath, 'utf8');
  if (raw.includes('allow(dead_code)')) {
    errors.push(`apps/vectracraft-native/src/${file} contains forbidden #[allow(dead_code)] shim`);
  }
  combinedProd += `\n// --- ${file} ---\n` + stripTestsAndComments(raw);
}

const requiredNonTestWiring = [
  {
    subsystem: '1. settings_store persistent Preferences modal',
    tokens: ['load_settings(', 'save_settings(', 'reset_settings('],
  },
  {
    subsystem: '2. update_manager non-blocking release/pin check & actions',
    tokens: ['run_update_check(', 'apply_not_now(', 'apply_download_later('],
  },
  {
    subsystem: '3. session_ledger + Reversible Flatten/Unflatten + Dirty-Close guard',
    tokens: [
      'RevisionLedger::new(',
      'DryRevisionMeta',
      'flatten_layers_to_compound_vector(',
      'unflatten_compound_layer(',
      'DirtyCloseConfirm',
    ],
  },
  {
    subsystem: '4. Laws 31-34 Batch Queue (scvec_v2_engine + MirrorReceiptV2 + Wasserstein healer)',
    tokens: [
      'ingest_with_rosetta_prior(',
      'outgest_with_rosetta_prior(',
      'audit_outgest_with_rosetta_receipt(',
      'detect_sub6frame_micro_dropouts(',
      'heal_mid_bend_dropout(',
    ],
  },
  {
    subsystem: '5. translation_layer Bedroom Conditioning + 4-Format Sampler Import (.dsproduct guard) + 5-Container/3-Tier Export',
    tokens: [
      'condition_bedroom_for_analysis(',
      'analyze_from_bedroom_recording(',
      'dispatch_clean_room_sampler_import(',
      'EncryptedDsProductUnsupported',
      'embed_vcs1_in_riff_wav(',
      'write_dual_codec_bw64(',
      'encode_flac_chained_vcs1_blocks(',
      'write_dual_codec_aiff(',
      'inject_m4a_uuid_vcs1_pocket(',
      'embed_vcs1_in_mp3_id3v24(',
      'probe_any_dual_codec_container(',
      'export_by_tier(',
    ],
  },
  {
    subsystem: '6. RegionFixAction::NoteOnly, 3-axis MicAim::roll_y_deg, 972-Mic Picker, SessionMarker/MarkerKind, and Four-Layer Triangulation + Top-3 Rosetta Swatches',
    tokens: [
      'RegionFixAction::NoteOnly',
      'roll_y_deg',
      'mic_catalog(',
      'MarkerKind::',
      'SessionMarker',
      'match_top3_rosetta_swatches(',
      'solve_four_layer_triangulation(',
      'audit_working_take_over_edit(',
    ],
  },
  {
    subsystem: '7. RFC-0029 Shortcut Overlay (? / Cmd+K), Loudness-Matched A/B Bypass (B), and Creator-Free & Vector Exchange Licensing',
    tokens: [
      'OpenShortcutOverlay',
      'ToggleLoudnessBypass',
      'CREATOR-FREE & VECTOR EXCHANGE LICENSING',
    ],
  },
  {
    subsystem: '8. Laws 45-49 Zero-Handle Wave-Image Mount, Locked Two-Take A/B & Equal-Depth Studio Inspector',
    tokens: [
      'mount_loose_wav_folder_zero_handle(',
      'mount_pkzip_dslibrary_zero_handle(',
      'BoundedWaveImageLruCache::new(',
      'stream_cold_note_on_first_block(',
      'warm_zone_from_onset_into_lru(',
      'lift_stereo_zone_to_flat_arena(',
      'count_open_file_descriptors(',
      'route_incoming_audio_asset(',
      'rerecord_to_equal_depth_studio_canvas(',
      'rerecord_soft_track_to_24bit_headroom(',
      'apply_dynamic_velocity_blend(',
      'build_locked_two_take_ab_wav_24bit(',
      'render_zero_copy_toolbar_pill(',
      'render_left_zero_handle_library_card(',
      'render_center_two_take_ab_strip(',
    ],
  },
  {
    subsystem: '9. Non-Destructive Batch Shadow-Mirror, .vxpack Vault & Hybrid Strip',
    tokens: [
      'BatchOutputMode::MirroredVectorFolder',
      'BatchOutputMode::ConsolidatedVxpackVault',
      'BatchOutputMode::AtomicHybridContainerAttach',
      'run_non_destructive_batch_mirror(',
      'lookup_mirrored_vector_for_source_file(',
      'lookup_vector_in_consolidated_vxpack_vault(',
      'strip_hybrid_pockets_from_tree(',
    ],
  },
  {
    subsystem: '10. 24-Family Codec Auto-Discovery & PendingUserOptIn Sample-Library Browser',
    tokens: [
      'discover_universal_codec_inventory(',
      'scan_codecs_and_sample_libraries_fast(',
      'set_library_opt_in_decision(',
      'approve_all_pending_libraries(',
      'ingest_opted_in_libraries_into_catalog(',
      'save_discovery_state_ledger_atomic(',
    ],
  },
  {
    subsystem: '11. Engineer Import Intent & Noise-Decoupled Upward Body Lift',
    tokens: [
      'EngineerImportOptions::with_upward_body_lift(',
      'execute_idempotent_engineer_audio_import(',
      'measure_stereo_k_weighted_lufs(',
    ],
  },
  {
    subsystem: '12. Multi-Signal VCS1MSB1 0..100% Body-Lift Dial & Source Recovery',
    tokens: [
      'build_multi_signal_codec_bundle(',
      'dial_carrier_between_source_and_lifted_body(',
      'reconstruct_pre_heal_source_from_patches(',
      'plan_idempotent_reimport(',
      'probe_and_decode_any_dual_codec_container(',
      'render_right_volume_v_inspector_card(',
    ],
  },
  {
    subsystem: '13. Rosetta 204 RSB2 Signature Match & 3-Stage 4-Band Stereo Healer',
    tokens: [
      'materialize_rosetta_204_signature_bank(',
      'match_top3_rosetta_204_signatures(',
      'heal_stereo_with_rosetta_204_catalog(',
    ],
  },
  {
    subsystem: '14. 4-Band Transducer Streaming Audition & 5-Layer .dspreset/.sfz Export',
    tokens: [
      'stream_splice_full_song_transducer_bands(',
      'split_stereo_zone_into_4band_and_transient_layers(',
      'emit_decent_sampler_5layer_groups_xml(',
      'emit_sfz_5layer_regions(',
    ],
  },
  {
    subsystem: '15. VX-Voice v3.2 Foundation Lab, Stage-0 Acoustic Routing Firewall & Universal C1 Crest De-Clipper',
    tokens: [
      'analyze_audio_clip_for_engine_routing(',
      'count_clipped_plateaus(',
      'declip_mono_latency_aligned(',
      'declip_stereo_interleaved_latency_aligned(',
      'process_mono_voice_clip_latency_aligned(',
      'verify_vocal_stroke_rescue_stage(',
      'evaluate_foundation_download_gate(',
      'build_deterministic_pkzip(',
      'CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP',
      'CMD_TOGGLE_VOCAL_STROKE_RESCUE',
    ],
  },
  {
    subsystem:
      '16. VX-System-Spine Unified Drivers, 80.71 dB XLR/Hi-Z Hum Canceler, VXD1 Smart-WAV Recorder & Living 4-Kit Hub',
    tokens: [
      'condition_imported_engine_clip_latency_aligned(',
      'preview_speaker_driver_clip_latency_aligned(',
      'decode_vxd1_smart_wav(',
      'lookup_take_vxd1_vocal_weight_at_frame(',
      'verify_living_system_abi_and_kit_sync(',
      'export_living_foundation_kit_zip(',
      'CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE',
      'CMD_OPEN_VX_UNIFIED_HARDWARE_HUB',
    ],
  },
];

for (const check of requiredNonTestWiring) {
  for (const token of check.tokens) {
    if (!combinedProd.includes(token)) {
      errors.push(`Missing live non-test egui 0.36 wiring token "${token}" for [${check.subsystem}]`);
    }
  }
}

if (errors.length > 0) {
  console.error('verify-ui-wiring FAILED:');
  for (const err of errors) {
    console.error(`  - ${err}`);
  }
  process.exit(1);
}

console.log(
  `verify-ui-wiring OK (${rsFiles.length} egui 0.36 modules verified, ${requiredNonTestWiring.length} Phase-4 workstation subsystems wired live, 0 dead_code shims).`,
);
