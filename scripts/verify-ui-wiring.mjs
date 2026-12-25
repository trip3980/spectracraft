#!/usr/bin/env node
/**
 * Zero-dependency Phase 4 GPUI Wiring & Open-Foundation Codec Hygiene Gate.
 *
 * Verifies that `apps/spectracraft-gpui/src/` contains genuine non-test call sites
 * (before `#[cfg(test)]`) for every Phase 4 workstation subsystem and contains
 * zero `#[allow(dead_code)]` shims.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');
const gpuiSrcDir = path.join(repoRoot, 'apps', 'spectracraft-gpui', 'src');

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
  console.error('verify-ui-wiring FAILED: no .rs files found in apps/spectracraft-gpui/src');
  process.exit(1);
}

let combinedProd = '';
const errors = [];

for (const file of rsFiles) {
  const fullPath = path.join(gpuiSrcDir, file);
  const raw = fs.readFileSync(fullPath, 'utf8');
  if (raw.includes('allow(dead_code)')) {
    errors.push(`apps/spectracraft-gpui/src/${file} contains forbidden #[allow(dead_code)] shim`);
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
    subsystem: '7. RFC-0029 Shortcut Overlay (? / Cmd+K), Loudness-Matched A/B Bypass (B), and Open-Foundation Codec Manifesto',
    tokens: [
      'OpenShortcutOverlay',
      'ToggleLoudnessBypass',
      'OPEN-FOUNDATION CODEC MANIFESTO',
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
];

for (const check of requiredNonTestWiring) {
  for (const token of check.tokens) {
    if (!combinedProd.includes(token)) {
      errors.push(`Missing live non-test GPUI wiring token "${token}" for [${check.subsystem}]`);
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
  `verify-ui-wiring OK (${rsFiles.length} GPUI modules verified, ${requiredNonTestWiring.length} Phase-4 workstation subsystems wired live, 0 dead_code shims).`,
);
