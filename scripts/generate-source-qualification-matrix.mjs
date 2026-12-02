#!/usr/bin/env node
/**
 * Generates `spectracraft-mono/source-qualification/coverage-matrix.json`
 * directly from the authoritative `spectracraft-mono/capture-reference/source-profiles-138.json`.
 *
 * Never maintain a second handwritten source list: every row maps 1:1 to a catalog entry,
 * keeping catalog presence, renderer availability, synthetic controls, real-recording
 * acceptance, human review, and application-surface checks strictly separate.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');
const catalogPath = path.join(repoRoot, 'spectracraft-mono', 'capture-reference', 'source-profiles-138.json');
const outPath = path.join(repoRoot, 'spectracraft-mono', 'source-qualification', 'coverage-matrix.json');

const catalog = JSON.parse(fs.readFileSync(catalogPath, 'utf8'));
if (!Array.isArray(catalog.sources) || catalog.sources.length !== 138) {
  throw new Error(`Expected 138 sources in source-profiles-138.json, got ${catalog.sources?.length}`);
}

function classifyCapabilities(src) {
  const family = src.family || 'Unknown';
  const nameLower = (src.name || '').toLowerCase();
  const kind = src.regen_model?.family_kind || 'neutral';
  const minHz = Array.isArray(src.published_fundamental_range_hz)
    ? src.published_fundamental_range_hz[0]
    : null;
  const maxHz = Array.isArray(src.published_fundamental_range_hz)
    ? src.published_fundamental_range_hz[1]
    : null;

  const isSoloOtherVoice =
    src.id === 'other___ensemble_child___treble_voice' ||
    src.id === 'other___ensemble_non_binary___androgynous_voice';
  const isTrueEnsemble = src.symbol === 'ensemble' && !isSoloOtherVoice;

  const limitations = [];
  let analyzerCapability = 'pitched_guitar_analyzer_75_1400hz_hp65hz';
  let analyzerFloorHz = 75;
  let analyzerCeilingHz = 1400;
  let scopeStatus = 'single_source_supported_target';
  let requiredBehavior = [];

  if (isTrueEnsemble) {
    analyzerCapability = 'unsupported_source_capability';
    analyzerFloorHz = null;
    analyzerCeilingHz = null;
    scopeStatus = 'explicit_scope_limited_no_full_mix_separation';
    limitations.push(
      'Multi-voice and multi-instrument ensembles are outside Stage 1 single-source scope; source regeneration explicitly declines ensemble entries.',
    );
    requiredBehavior = ['explicit_scope_disclosure', 'single_source_boundary_rejection'];
  } else if (kind === 'voice_male' || kind === 'voice_female' || isSoloOtherVoice) {
    analyzerCapability = 'solo_voice_60_1100hz_harmonic_stochastic';
    analyzerFloorHz = 60;
    analyzerCeilingHz = 1100;
    limitations.push(
      'Gender-agnostic solo-voice harmonic+stochastic reconstruction (60-1100 Hz YIN + 24-band spectral envelope + 4-band aperiodicity) requires real-recording singing/speech/whisper qualification and human listening review before recording-qualified claims.',
    );
    if (
      nameLower.includes('spoken') ||
      nameLower.includes('narrat') ||
      nameLower.includes('rap') ||
      nameLower.includes('whisper') ||
      nameLower.includes('podcast')
    ) {
      requiredBehavior = [
        'complete_words',
        'sibilants',
        'plosives',
        'pauses',
        'fast_syllables',
        'voiced_unvoiced_transitions',
        'whisper_passages',
      ];
    } else {
      requiredBehavior = [
        'low_and_high_registers',
        'register_transitions',
        'sustained_and_changing_vowels',
        'lyrics_consonants',
        'breath',
        'vibrato',
        'slides',
        'soft_entrances_dynamics',
      ];
    }
  } else if (kind === 'plucked_bass') {
    analyzerCapability = 'low_register_bass_28_420hz_hp22hz';
    analyzerFloorHz = 28;
    analyzerCeilingHz = 420;
    requiredBehavior = [
      'repeated_plucks',
      'slides',
      'bends',
      'quiet_attacks',
      'chords',
      'overlapping_decay',
    ];
  } else if (kind === 'bowed_low') {
    analyzerCapability = 'bowed_low_wide_50_1600hz_hp40hz';
    analyzerFloorHz = 50;
    analyzerCeilingHz = 1600;
    requiredBehavior = [
      'sustained_bowing',
      'bow_changes',
      'legato',
      'vibrato',
      'glissandi',
      'dynamics',
      'double_stops',
    ];
  } else if (kind === 'percussion') {
    analyzerCapability = 'unpitched_percussion_transient_hits';
    analyzerFloorHz = null;
    analyzerCeilingHz = null;
    if (nameLower.includes('kit')) {
      scopeStatus = 'explicit_scope_limited_no_full_mix_separation';
      limitations.push(
        'Single-source invariant: multi-piece kit label cannot authorize stem separation; transient extractor models combined envelope hits only.',
      );
    }
    if (
      nameLower.includes('timpani') ||
      nameLower.includes('marimba') ||
      nameLower.includes('vibraphone') ||
      nameLower.includes('xylophone') ||
      nameLower.includes('glockenspiel') ||
      nameLower.includes('chime') ||
      nameLower.includes('steel')
    ) {
      limitations.push(
        'Currently routed to unpitched percussion transient extractor; pitched mallet/timpani F0 contour tracking is not yet split out.',
      );
      requiredBehavior = [
        'repeated_strikes',
        'overlapping_decays',
        'rolls',
        'harmonic_inharmonic_resonances',
      ];
    } else {
      requiredBehavior = [
        'rhythm',
        'ghost_notes',
        'rolls',
        'attack_shape',
        'spectral_evolution',
        'decay',
      ];
    }
  } else if (family.includes('Plucked') || src.symbol === 'guitar') {
    requiredBehavior = [
      'repeated_plucks',
      'slides',
      'bends',
      'quiet_attacks',
      'chords',
      'overlapping_decay',
    ];
  } else if (family.includes('Bowed') || src.symbol === 'bowed') {
    requiredBehavior = [
      'sustained_bowing',
      'bow_changes',
      'legato',
      'vibrato',
      'glissandi',
      'dynamics',
      'double_stops',
    ];
  } else if (
    nameLower.includes('flute') ||
    nameLower.includes('piccolo') ||
    nameLower.includes('recorder') ||
    nameLower.includes('whistle')
  ) {
    requiredBehavior = [
      'breath_rich_attacks',
      'tonguing',
      'slurs',
      'quiet_sustain',
      'low_and_high_registers',
    ];
  } else if (src.symbol === 'wind') {
    requiredBehavior = ['register_changes', 'tonguing', 'sustained_tones', 'low_fundamentals'];
  } else if (src.symbol === 'brass') {
    requiredBehavior = [
      'soft_and_strong_attacks',
      'lip_slurs',
      'dynamic_brightness',
      'glissandi',
      'low_fundamentals',
    ];
  } else if (
    nameLower.includes('organ') ||
    nameLower.includes('accordion') ||
    nameLower.includes('harmonica') ||
    nameLower.includes('melodica')
  ) {
    requiredBehavior = [
      'sustained_chords',
      'legato',
      'staccato',
      'release_behavior',
      'level_swells',
    ];
  } else if (src.symbol === 'keyboard') {
    requiredBehavior = [
      'low_and_high_notes',
      'repeated_notes',
      'chords',
      'arpeggios',
      'pedal_sustain_overlap',
      'independent_releases',
    ];
  } else if (src.symbol === 'amp') {
    requiredBehavior = [
      'documented_source_and_chain_conditions',
      'preserved_performed_gestures',
      'disclosed_cabinet_approximation',
    ];
    limitations.push(
      'Cabinet/amplifier entries represent modeled recording-chain conditions, not independent acoustic instruments.',
    );
  } else {
    scopeStatus = 'unspecified_or_auxiliary_scope';
    requiredBehavior = ['explicit_scope_disclosure', 'honest_uncertainty'];
  }

  if (analyzerFloorHz !== null && minHz !== null && minHz < analyzerFloorHz) {
    limitations.push(
      `Published fundamental (${minHz} Hz) extends below active analyzer ${analyzerFloorHz} Hz floor.`,
    );
  }
  if (analyzerCeilingHz !== null && maxHz !== null && maxHz > analyzerCeilingHz) {
    limitations.push(
      `Published fundamental (${maxHz} Hz) extends above active analyzer ${analyzerCeilingHz} Hz ceiling.`,
    );
  }

  return { analyzerCapability, scopeStatus, requiredBehavior, limitations };
}

const manifestPath = path.join(repoRoot, 'spectracraft-mono', 'source-qualification', 'manifest.json');
const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
const validIds = new Set(catalog.sources.map((s) => s.id));
const realCasesBySourceId = new Map();
const synthCasesBySourceId = new Map();

for (const c of manifest.cases || []) {
  if (!validIds.has(c.source_catalog_id)) {
    throw new Error(
      `manifest.json case '${c.case_id}' references unknown source_catalog_id '${c.source_catalog_id}'`,
    );
  }
  const bucket = c.provenance_class === 'real_recording' ? realCasesBySourceId : synthCasesBySourceId;
  const list = bucket.get(c.source_catalog_id) || [];
  list.push(c.case_id);
  bucket.set(c.source_catalog_id, list);
}

const families = new Set();
const regenKinds = new Set();

const rows = catalog.sources.map((src) => {
  families.add(src.family);
  regenKinds.add(src.regen_model?.family_kind || 'neutral');
  const cap = classifyCapabilities(src);
  return {
    catalog_index: src.index,
    catalog_id: src.id,
    name: src.name,
    category: src.category,
    display_family: src.family,
    symbol: src.symbol,
    renderer_model_id: src.regen_model?.model_id || 'neutral_cue_modal',
    renderer_class: src.regen_model?.family_kind || 'neutral',
    analyzer_capability: cap.analyzerCapability,
    scope_status: cap.scopeStatus,
    claimed_behavior: cap.requiredBehavior,
    real_recording_cases: realCasesBySourceId.get(src.id) || [],
    synthetic_control_cases: synthCasesBySourceId.get(src.id) || [],
    automated_technical_status: 'NOT RUN',
    automated_musical_status: 'NOT RUN',
    synthetic_control_status: 'NOT RUN',
    real_recording_acceptance: 'NOT RUN',
    human_review_status: 'NOT RUN',
    application_surfaces: {
      cli: 'NOT RUN',
      desktop_gpui: 'NOT RUN',
      tauri_packaged: 'NOT RUN',
    },
    limitations: cap.limitations,
  };
});

const matrix = {
  schema_version: '1.0.0',
  generated_from: 'spectracraft-mono/capture-reference/source-profiles-138.json',
  baseline_commit: '9fbd775800b039f77cb6c9a901a458a0dadb715a',
  source_count: rows.length,
  display_family_count: families.size,
  renderer_class_count: regenKinds.size,
  policy: 'Catalog presence, renderer availability, synthetic-control success, real-recording acceptance, application-surface checks, and human listening review are tracked as strictly separate fields. No row is marked recording-qualified without real-recording evidence, passing technical/musical gates, and explicit human review.',
  rows,
};

fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, `${JSON.stringify(matrix, null, 2)}\n`, 'utf8');
console.log(
  `Generated ${path.relative(repoRoot, outPath)}: ${rows.length} sources, ${families.size} families, ${regenKinds.size} renderer classes.`,
);
