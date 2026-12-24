#!/usr/bin/env node
/**
 * SpectraCraft Four-Model Relay Baton & Defect-Depletion Endpoint Referee (`Hydrogen -> Neon -> Helium -> Carbon`).
 *
 * Deterministically computes:
 *  1. 100% live `.rs` territory inventory across `crates/`, `spectracraft-mono/`, `apps/`, `src-tauri/`, and `research/`.
 *  2. Live disk SHA-256 verification against every seam in `STATE.json -> v1_audit_ratchet`.
 *  3. Exact active baton holder (`HYDROGEN`, `CARBON`, `NEON`, `HELIUM`, or `PROJECT_ENDPOINT_REACHED`)
 *     and each model's hard stop-and-handoff trigger.
 *  4. Defect-yield depletion streak (`3` consecutive zero-bug 100%-territory adversarial sweeps) +
 *     breakthrough diminishing-returns plateau (`3` consecutive rounds below `1.15x` speed and `< 0.5 dB` audible gain).
 *
 * Usage:
 *   node scripts/fleet-relay.mjs status                     # Read-only status & handoff banner
 *   node scripts/fleet-relay.mjs status --expect-model neon # Verify active model owns the baton
 *   node scripts/fleet-relay.mjs sync                       # Refresh territory_map SHA-256/line counts & write docs/FLEET_BATON.json
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const root = path.resolve(__dirname, '..');
const batonPath = path.join(root, 'docs', 'FLEET_BATON.json');
const statePath = path.join(root, 'STATE.json');

const SCAN_ROOTS = ['crates', 'spectracraft-mono', 'apps', 'src-tauri', 'research'];
const SKIP_DIRS = new Set(['.git', 'target', 'node_modules', '.aistudio']);

function sha256File(absPath) {
  return crypto.createHash('sha256').update(fs.readFileSync(absPath)).digest('hex');
}

function countLines(absPath) {
  const raw = fs.readFileSync(absPath, 'utf8');
  return raw.length === 0 ? 0 : raw.replace(/\n$/, '').split('\n').length;
}

function walkRustFiles(absDir, out) {
  if (!fs.existsSync(absDir)) return;
  for (const entry of fs.readdirSync(absDir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(entry.name)) continue;
    const full = path.join(absDir, entry.name);
    if (entry.isDirectory()) {
      walkRustFiles(full, out);
    } else if (entry.isFile() && entry.name.endsWith('.rs')) {
      const rel = path.relative(root, full).split(path.sep).join('/');
      const isDedicatedTestOrExample =
        rel.includes('/tests/') || rel.includes('/examples/') || rel.endsWith('_test.rs');
      out.push({
        path: rel,
        lines: countLines(full),
        sha256: sha256File(full),
        role: isDedicatedTestOrExample ? 'test_or_example' : 'production_module',
      });
    }
  }
}

function readRatchetMap() {
  const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
  const ratchet = state.v1_audit_ratchet || {};
  const fileToSeam = new Map();
  const mismatches = [];
  for (const [seamId, seam] of Object.entries(ratchet)) {
    if (!seam || typeof seam !== 'object' || !seam.verified_sha256_map) continue;
    for (const [relFile, expectedSha] of Object.entries(seam.verified_sha256_map)) {
      fileToSeam.set(relFile, seamId);
      const abs = path.join(root, relFile);
      if (!fs.existsSync(abs)) {
        mismatches.push({ seam_id: seamId, file: relFile, expected: expectedSha, actual: 'MISSING' });
      } else {
        const actualSha = sha256File(abs);
        if (actualSha !== expectedSha) {
          mismatches.push({ seam_id: seamId, file: relFile, expected: expectedSha, actual: actualSha });
        }
      }
    }
  }
  return { fileToSeam, mismatches };
}

const INITIAL_HELIUM_BUG_CARDS = [
  {
    id: 'HANDOFF-11-15-NAN-BETA-PANIC',
    severity: 'P0_PANIC',
    status: 'open',
    source: 'docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md (#11 & #15)',
    files: [
      'research/spectracraft-causal-lab/src/lib.rs',
      'research/spectracraft-causal-lab/src/inpainting.rs',
      'research/spectracraft-causal-lab/src/pipeline.rs',
    ],
    summary: 'partial_shrinkage_beta and pipeline::apply_safe_pipeline_repair panic on beta_max = f64::NAN via f64::clamp(0.0, NaN).',
  },
  {
    id: 'HANDOFF-12-13-14-17-NAN-LEAKS',
    severity: 'P0_SOUNDNESS',
    status: 'open',
    source: 'docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md (#12, #13, #14, #17)',
    files: [
      'research/spectracraft-causal-lab/src/passivity.rs',
      'research/spectracraft-causal-lab/src/auditor.rs',
      'research/spectracraft-causal-lab/src/frontier.rs',
      'research/spectracraft-causal-lab/src/study7.rs',
      'research/spectracraft-causal-lab/src/study9.rs',
    ],
    summary: 'Fix poisoned-head false-pass in audit_coupled_energy_passivity, sparse NaN/Inf leak in extract_auditor_features, asymmetric inst_phase_rad NaN leak at frontier.rs:458, lorentzian_admittance(NaN), and study9 phase_locking_value finite-count denominator.',
  },
  {
    id: 'HANDOFF-16-LAW8-AR3-6FRAME-DROPOUT',
    severity: 'P1_DETECTION',
    status: 'open',
    source: 'docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md (#16)',
    files: ['research/spectracraft-causal-lab/src/frontier.rs'],
    summary: 'audit_complex_phasor misses sharp 6-frame -34 dB digital dropout hole inside 128-frame decaying phasor (ar3_resid=0.13 < 0.14).',
  },
  {
    id: 'HANDOFF-01-TO-08-SCVEC-V2-LOW-F0-VALLEY-AND-NAN-DECODE',
    severity: 'P1_ACOUSTIC_PARITY',
    status: 'open',
    source: 'docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md (#1–#8)',
    files: [
      'crates/sc-reperform/src/scvec_v2_engine.rs',
      'research/spectracraft-causal-lab/src/scvec_v2_engine.rs',
    ],
    summary: 'Eliminate +2.5..+6.78 dB low-f0/sub-octave/percussion outgest RMS drift, 96 kHz valley-PSD sample-rate scaling excess, percussion inharmonic/membrane mirror false-rejects, and ScvecDocumentV2::decode_binary f64::NAN acceptance across mirrored Track-A and Track-B scvec_v2_engine.rs.',
  },
  {
    id: 'HANDOFF-09-WASSERSTEIN-96KHZ-WINDOW-SCALING',
    severity: 'P1_ACOUSTIC_PARITY',
    status: 'open',
    source: 'docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md (#9)',
    files: [
      'crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs',
      'research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs',
    ],
    summary: 'Scale Wasserstein healer analysis window / collar smoothing with sample rate at >= 88.2/96 kHz so noisy chirped mid-bend heals eliminate 2–4x interior spectral-centroid swings and reconcile Track-A/Track-B twin parity.',
  },
  {
    id: 'HANDOFF-10-VECTOR-ENGINE-LOW-F0-GATE6-HUM',
    severity: 'P2_MAINS_REJECTION',
    status: 'open',
    source: 'docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md (#10)',
    files: ['research/spectracraft-causal-lab/src/vector_engine.rs'],
    summary: 'Deepen Gate-6 residual mains-hum rejection below -90 dBFS when low-f0 string fundamentals (82.4 Hz, 146.8 Hz) sit adjacent to 50/60 Hz harmonics.',
  },
];

const INITIAL_NEON_SPLITS = [
  {
    id: 'WAVE-4A-SC-QA-LEAF-CRATE',
    status: 'open',
    target_crate: 'crates/sc-qa',
    summary: 'Create crates/sc-qa (MITNC-1.0, #![forbid(unsafe_code)]) and extract leaf modules research_diagnostics.rs, metrics.rs, and baseline_repeatability.rs with passing unit tests.',
  },
  {
    id: 'WAVE-4B-SC-QA-QUALIFICATION-AND-AUDIT',
    status: 'open',
    target_crate: 'crates/sc-qa',
    summary: 'Extract source_qualification.rs, vector_audit.rs, and qa.rs (via clean trait seams) into crates/sc-qa with 0 Clippy -D warnings.',
  },
  {
    id: 'WAVE-4C-SPECTRACRAFT-MONO-FACADE-REEXPORT',
    status: 'open',
    target_crate: 'spectracraft-mono',
    summary: 'Switch spectracraft-mono QA modules to thin sc-qa re-exports and refresh spectracraft-mono/SOURCE-SHA256.json cleanly.',
  },
];

function computeNextRelayDecision(baton, unmappedOrStale, ratchetMismatches) {
  const openBugs = (baton.open_carbon_bug_cards || []).filter((c) => c.status === 'open');
  const openSplits = (baton.open_neon_structural_splits || []).filter((s) => s.status === 'open');
  const prodEntries = Object.values(baton.territory_map || {}).filter(
    (e) => e.role === 'production_module'
  );
  const unprobedInSweep = prodEntries.filter((e) => !e.probed_in_active_sweep);
  const zeroSweeps = baton.depletion_scoreboard?.consecutive_zero_bug_full_sweeps ?? 0;
  const reqSweeps = baton.depletion_scoreboard?.required_zero_bug_full_sweeps ?? 3;
  const plateauRounds =
    baton.breakthrough_plateau_scoreboard?.consecutive_sub_threshold_rounds ?? 0;
  const reqPlateau = baton.breakthrough_plateau_scoreboard?.required_plateau_rounds ?? 3;

  if (unmappedOrStale.length > 0 || baton.needs_hydrogen_resurvey) {
    return {
      active_baton_model: 'GEMINI HYDROGEN',
      reason: `${unmappedOrStale.length} unmapped/changed .rs file(s) or post-wave resurvey flag active`,
      stop_when:
        'All .rs files match territory_map, all 3 verify-*.mjs scripts pass, and needs_hydrogen_resurvey is set to false via `node scripts/fleet-relay.mjs sync`.',
    };
  }
  if (openBugs.length > 0 || ratchetMismatches.length > 0) {
    return {
      active_baton_model: 'GEMINI CARBON',
      reason: `${openBugs.length} open deep-bug card(s) and ${ratchetMismatches.length} unsealed v1_audit_ratchet file hash mismatch(es)`,
      stop_when:
        'All open_carbon_bug_cards are repaired with mutation-kill tests and marked "closed", all v1_audit_ratchet hashes match live files, and needs_hydrogen_resurvey is set to true.',
    };
  }
  if (openSplits.length > 0) {
    return {
      active_baton_model: 'GEMINI NEON',
      reason: `${openSplits.length} open structural crate/monolith split wave(s) queued`,
      stop_when:
        'All open_neon_structural_splits compile with 0 Clippy -D warnings (or any physics blocker is escalated to open_carbon_bug_cards), SOURCE-SHA256.json is synced, and needs_hydrogen_resurvey is set to true.',
    };
  }
  if (zeroSweeps < reqSweeps) {
    return {
      active_baton_model: 'GEMINI HELIUM',
      reason: `Defect-depletion streak at ${zeroSweeps}/${reqSweeps} consecutive zero-bug 100%-territory sweeps (${unprobedInSweep.length}/${prodEntries.length} production modules remaining in active sweep)`,
      stop_when:
        '100% of production modules in territory_map are probed in the active sweep: if >= 1 bug found, append to open_carbon_bug_cards, reset consecutive_zero_bug_full_sweeps to 0, and hand off to GEMINI CARBON; if 0 bugs found across all modules, increment consecutive_zero_bug_full_sweeps (+1).',
    };
  }
  if (plateauRounds < reqPlateau) {
    return {
      active_baton_model: 'GEMINI CARBON',
      reason: `3/3 zero-bug sweeps complete; breakthrough plateau at ${plateauRounds}/${reqPlateau} consecutive sub-threshold rounds (<1.15x speed & <0.5 dB audible gain)`,
      stop_when:
        'Execute 1 bounded Lane-2 evolve_gate challenger round across hot paths: if promoted/audible, set needs_hydrogen_resurvey=true and reset plateau counter; if sub-threshold, increment consecutive_sub_threshold_rounds (+1).',
    };
  }
  return {
    active_baton_model: 'PROJECT_ENDPOINT_REACHED',
    reason: `${zeroSweeps}/${reqSweeps} consecutive 100%-territory zero-bug sweeps AND ${plateauRounds}/${reqPlateau} breakthrough plateau rounds verified`,
    stop_when: 'HALT ALL AUTONOMOUS CODE EDITS — READY FOR HUMAN LISTENING SIGN-OFF.',
  };
}

const mode = process.argv[2] || 'status';
const expectIdx = process.argv.indexOf('--expect-model');
const expectedModelArg = expectIdx !== -1 ? (process.argv[expectIdx + 1] || '').toUpperCase() : null;

const liveFiles = [];
for (const dir of SCAN_ROOTS) walkRustFiles(path.join(root, dir), liveFiles);
liveFiles.sort((a, b) => a.path.localeCompare(b.path));
const { fileToSeam, mismatches: ratchetMismatches } = readRatchetMap();

let baton = fs.existsSync(batonPath)
  ? JSON.parse(fs.readFileSync(batonPath, 'utf8'))
  : {
      schema_version: 1,
      updated_at: new Date().toISOString(),
      needs_hydrogen_resurvey: false,
      depletion_scoreboard: {
        current_sweep_number: 1,
        consecutive_zero_bug_full_sweeps: 0,
        required_zero_bug_full_sweeps: 3,
        sweep_history: [
          {
            sweep_id: 'sweep_00_helium_c3244a6960_track_b_204_soak',
            modules_probed: 19,
            bugs_found: 17,
            ledger: 'docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md',
          },
        ],
      },
      breakthrough_plateau_scoreboard: {
        consecutive_sub_threshold_rounds: 0,
        required_plateau_rounds: 3,
        min_speedup_ratio: 1.15,
        min_audible_margin_db: 0.5,
        round_history: [],
      },
      open_carbon_bug_cards: INITIAL_HELIUM_BUG_CARDS,
      open_neon_structural_splits: INITIAL_NEON_SPLITS,
      territory_map: {},
    };

const prevMap = baton.territory_map || {};
const unmappedOrStale = [];
const nextMap = {};

for (const f of liveFiles) {
  const prev = prevMap[f.path];
  const seamId = fileToSeam.get(f.path) || null;
  const changed = !prev || prev.sha256 !== f.sha256;
  if (changed) unmappedOrStale.push(f.path);
  nextMap[f.path] = {
    role: f.role,
    lines: f.lines,
    sha256: f.sha256,
    ratchet_seam: seamId,
    // Changing a production file automatically requires a fresh adversarial probe in the active sweep!
    probed_in_active_sweep: changed ? false : Boolean(prev.probed_in_active_sweep),
    total_adversarial_probes: prev?.total_adversarial_probes ?? (f.path.startsWith('research/') ? 1 : 0),
  };
}

if (mode === 'sync') {
  baton.territory_map = nextMap;
  baton.needs_hydrogen_resurvey = false;
  baton.updated_at = new Date().toISOString();
  const syncDecision = computeNextRelayDecision(baton, [], ratchetMismatches);
  baton.active_baton_model = syncDecision.active_baton_model;
  baton.active_baton_reason = syncDecision.reason;
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
}

const effectiveUnmapped = mode === 'sync' ? [] : unmappedOrStale;
const decision = computeNextRelayDecision(baton, effectiveUnmapped, ratchetMismatches);
const prodCount = liveFiles.filter((f) => f.role === 'production_module').length;
const ratchetedCount = liveFiles.filter((f) => fileToSeam.has(f.path)).length;

console.log('========================================================================');
console.log(
  `FLEET TERRITORY: ${liveFiles.length} .rs files (${prodCount} production, ${ratchetedCount} in v1_audit_ratchet, ${effectiveUnmapped.length} unmapped/changed)`
);
console.log(
  `RATCHET HASH DRIFT: ${ratchetMismatches.length === 0 ? '0 mismatches' : ratchetMismatches.map((m) => `${m.seam_id}:${m.file}`).join(', ')}`
);
console.log(
  `DEPLETION GAUGE: ${baton.depletion_scoreboard.consecutive_zero_bug_full_sweeps}/${baton.depletion_scoreboard.required_zero_bug_full_sweeps} zero-bug full sweeps | BREAKTHROUGH PLATEAU: ${baton.breakthrough_plateau_scoreboard.consecutive_sub_threshold_rounds}/${baton.breakthrough_plateau_scoreboard.required_plateau_rounds}`
);
if (decision.active_baton_model === 'PROJECT_ENDPOINT_REACHED') {
  console.log('PROJECT ENDPOINT REACHED — HALT ALL MODELS FOR ROBERT\'S EARS');
} else {
  console.log(`ACTIVE BATON HOLDER: ${decision.active_baton_model}`);
  console.log(`WHY: ${decision.reason}`);
  console.log(`STOP CONDITION: ${decision.stop_when}`);
  console.log(`CLOSING BANNER WHEN DONE: SHIFT COMPLETE — HAND OFF TO ${decision.active_baton_model}`);
}
console.log('========================================================================');

if (
  expectedModelArg &&
  !decision.active_baton_model.includes(expectedModelArg) &&
  decision.active_baton_model !== 'PROJECT_ENDPOINT_REACHED'
) {
  console.error(
    `LANE MISMATCH: Active baton belongs to ${decision.active_baton_model}, not ${expectedModelArg}. Stop without editing files and hand off.`
  );
  process.exit(2);
}
