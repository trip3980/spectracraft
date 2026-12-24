#!/usr/bin/env node
/**
 * SpectraCraft Four-Rung Graduation Referee & 400-Line Proof-of-Reading Patrol Engine (v2)
 *
 * Graduation Order:
 *   Rung 1: GEMINI HYDROGEN — Patrols 100% of ~370 400-line rooms across all 117 .rs files (4 blocks/ticket).
 *   Rung 2: GEMINI HELIUM   — Kills 100% of TIER_1_PEON bugs directly in .rs code + full-crate crash tests.
 *   Rung 3: GEMINI NEON     — Clears 100% of TIER_2_STRUCTURAL crate extractions, monolith splits & GPUI wiring.
 *   Rung 4: GEMINI CARBON   — Enters LAST strictly for TIER_3_KINGPIN Laws 1-34 physics & evolve_gate breakthroughs.
 *   Endpoint: 3x consecutive zero-bug full-codebase sweeps + 3x breakthrough plateau -> HALT FOR ROBERT'S EARS.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const root = path.resolve(__dirname, '..');
const batonPath = path.join(root, 'docs', 'FLEET_BATON.json');
const submissionPath = path.join(root, 'docs', 'PATROL_TICKET_SUBMISSION.json');
const statePath = path.join(root, 'STATE.json');

const BLOCK_SIZE = 400;
const MAX_BLOCKS_PER_TICKET = 4;
const SCAN_ROOTS = ['crates', 'spectracraft-mono', 'apps', 'src-tauri', 'research'];
const SKIP_DIRS = new Set(['.git', 'target', 'node_modules', '.aistudio']);

function sha256File(absPath) {
  return crypto.createHash('sha256').update(fs.readFileSync(absPath)).digest('hex');
}

function readLines(absPath) {
  const raw = fs.readFileSync(absPath, 'utf8');
  if (raw.length === 0) return [];
  return raw.replace(/\n$/, '').split('\n');
}

function walkProjectRustFiles(absDir, out) {
  if (!fs.existsSync(absDir)) return;
  for (const entry of fs.readdirSync(absDir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(entry.name)) continue;
    const full = path.join(absDir, entry.name);
    if (entry.isDirectory()) {
      walkProjectRustFiles(full, out);
    } else if (entry.isFile() && entry.name.endsWith('.rs')) {
      const rel = path.relative(root, full).split(path.sep).join('/');
      const lines = readLines(full);
      const isDedicatedTestOrExample =
        rel.includes('/tests/') || rel.includes('/examples/') || rel.endsWith('_test.rs');
      out.push({
        path: rel,
        lineCount: lines.length,
        sha256: sha256File(full),
        role: isDedicatedTestOrExample ? 'test_or_example' : 'production_module',
      });
    }
  }
}

function buildBlocksForFile(lineCount, prevBlocks = []) {
  const total = Math.max(1, lineCount);
  const blocks = [];
  let idx = 0;
  for (let start = 1; start <= total; start += BLOCK_SIZE) {
    const end = Math.min(total, start + BLOCK_SIZE - 1);
    const prev = prevBlocks[idx];
    const sameRange = prev && prev.start_line === start && prev.end_line === end;
    blocks.push({
      block_index: idx,
      start_line: start,
      end_line: end,
      patrolled: sameRange ? Boolean(prev.patrolled) : false,
      anchors: sameRange && Array.isArray(prev.anchors) ? prev.anchors : [],
      note: sameRange && typeof prev.note === 'string' ? prev.note : '',
    });
    idx++;
  }
  return blocks;
}

function readRatchetMismatches() {
  if (!fs.existsSync(statePath)) return [];
  const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
  const ratchet = state.v1_audit_ratchet || {};
  const mismatches = [];
  for (const [seamId, seam] of Object.entries(ratchet)) {
    if (!seam || typeof seam !== 'object' || !seam.verified_sha256_map) continue;
    for (const [relFile, expectedSha] of Object.entries(seam.verified_sha256_map)) {
      const abs = path.join(root, relFile);
      const actualSha = fs.existsSync(abs) ? sha256File(abs) : 'MISSING';
      if (actualSha !== expectedSha) {
        mismatches.push({ seam_id: seamId, file: relFile, expected: expectedSha, actual: actualSha });
      }
    }
  }
  return mismatches;
}

const INITIAL_TIER1_PEONS = [
  {
    id: 'PEON-01-NAN-BETA-CLAMP-PANIC',
    status: 'open',
    owner: 'GEMINI HELIUM',
    files: [
      'research/spectracraft-causal-lab/src/lib.rs',
      'research/spectracraft-causal-lab/src/inpainting.rs',
      'research/spectracraft-causal-lab/src/pipeline.rs',
    ],
    summary: 'Guard non-finite beta_max before f64::clamp(0.0, bmax) in partial_shrinkage_beta (:109) and apply_safe_pipeline_repair (:191) so beta_max = NaN returns 0.0 instead of panicking.',
  },
  {
    id: 'PEON-02-PASSIVITY-AND-AUDITOR-NAN-GUARDS',
    status: 'open',
    owner: 'GEMINI HELIUM',
    files: [
      'research/spectracraft-causal-lab/src/passivity.rs',
      'research/spectracraft-causal-lab/src/auditor.rs',
    ],
    summary: 'Reject non-finite energy_post_onset samples in max_normalized_energy_jump / audit_coupled_energy_passivity (:101-143) and sanitize sparse NaN/Inf in auditor::extract_auditor_features (:104-120).',
  },
  {
    id: 'PEON-03-FRONTIER-PHASE-RECON-AND-STUDY7-9-GUARDS',
    status: 'open',
    owner: 'GEMINI HELIUM',
    files: [
      'research/spectracraft-causal-lab/src/frontier.rs',
      'research/spectracraft-causal-lab/src/study7.rs',
      'research/spectracraft-causal-lab/src/study9.rs',
    ],
    summary: 'Apply inst_phase_rad[i].is_finite() guard at frontier.rs:458 reconstruction matching :365 demodulation; guard study7::lorentzian_admittance(NaN) (:79); divide study9::phase_locking_value by finite sample count and align :224 doc comment to [0.45, 2.20].',
  },
  {
    id: 'PEON-04-SCV2-BINARY-DECODE-FINITE-F64-CHECK',
    status: 'open',
    owner: 'GEMINI HELIUM',
    files: [
      'crates/sc-reperform/src/scvec_v2_engine.rs',
      'research/spectracraft-causal-lab/src/scvec_v2_engine.rs',
    ],
    summary: 'Reject non-finite f64 header/receipt fields inside ScvecDocumentV2::decode_binary (:351) so NaN-injected 8-byte fields return Err cleanly.',
  },
];

const INITIAL_TIER2_STRUCTURAL = [
  {
    id: 'STRUCT-01-WAVE-4A-SC-QA-LEAVES',
    status: 'open',
    owner: 'GEMINI NEON',
    files: ['Cargo.toml', 'crates/sc-qa/Cargo.toml', 'crates/sc-qa/src/lib.rs'],
    summary: 'Create crates/sc-qa (MITNC-1.0, #![forbid(unsafe_code)]) and extract leaf modules research_diagnostics.rs, metrics.rs, and baseline_repeatability.rs with passing unit tests.',
  },
  {
    id: 'STRUCT-02-WAVE-4B-4C-SC-QA-COMPLETE-FACADE',
    status: 'open',
    owner: 'GEMINI NEON',
    files: ['crates/sc-qa/src/lib.rs', 'spectracraft-mono/src/lib.rs', 'spectracraft-mono/SOURCE-SHA256.json'],
    summary: 'Extract source_qualification.rs, vector_audit.rs, and qa.rs into crates/sc-qa via clean trait seams, switch spectracraft-mono to thin re-exports, and refresh SOURCE-SHA256.json.',
  },
  {
    id: 'STRUCT-03-SEAM09-GPUI-TRANSPORT-AND-TWIN-SYNC',
    status: 'open',
    owner: 'GEMINI NEON',
    files: ['apps/spectracraft-gpui/src/transport.rs', 'STATE.json'],
    summary: 'Verify apps/spectracraft-gpui/src/transport.rs (#[cfg(test)] toggle gate) with unit test check and synchronize seam_09 SHA-256 entry cleanly.',
  },
];

const INITIAL_TIER3_KINGPIN = [
  {
    id: 'KINGPIN-01-SCVEC-V2-SUBBASS-ENERGY-AND-96K-VALLEY-PHYSICS',
    status: 'open',
    owner: 'GEMINI CARBON',
    files: [
      'crates/sc-reperform/src/scvec_v2_engine.rs',
      'research/spectracraft-causal-lab/src/scvec_v2_engine.rs',
    ],
    summary: 'Solve low-f0 (32-65 Hz basses, contrabassoon, tubas, octavist, kick/gran cassa) +2.5..+6.78 dB outgest integrated-loudness drift, 96 kHz valley-PSD bandwidth scaling, and inharmonic membrane/bell MirrorReceiptV2 perceptual calibration.',
  },
  {
    id: 'KINGPIN-02-WASSERSTEIN-96KHZ-MULTIRES-CHIRP-TRANSPORT',
    status: 'open',
    owner: 'GEMINI CARBON',
    files: [
      'crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs',
      'research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs',
    ],
    summary: 'Scale RealRecordingWassersteinHealer STFT window/collar resolution proportionally with sample_rate >= 88.2/96 kHz so noisy chirped mid-bend heals eliminate 2-4x interior centroid swings while keeping 0.0 exterior mutation and full Track-A/Track-B parity.',
  },
  {
    id: 'KINGPIN-03-LAW8-6FRAME-DROPOUT-AND-LOW-F0-GATE6-MAINS-COMB',
    status: 'open',
    owner: 'GEMINI CARBON',
    files: [
      'research/spectracraft-causal-lab/src/frontier.rs',
      'research/spectracraft-causal-lab/src/vector_engine.rs',
    ],
    summary: 'Tighten Law 8 audit_complex_phasor localized peak-residual detector to catch sharp 6-frame -34 dB digital dropouts without false-alarming physical beating, and deepen Gate-6 Faraday mains-comb hum rejection below -90 dBFS when low-f0 strings (82.4 Hz, 146.8 Hz) neighbor 50/60 Hz harmonics.',
  },
];

function computePatrolStats(territoryMap) {
  let totalFiles = 0;
  let totalLines = 0;
  let totalBlocks = 0;
  let patrolledBlocks = 0;
  let prodModules = 0;
  let prodProbedInSweep = 0;

  for (const fileEntry of Object.values(territoryMap || {})) {
    totalFiles++;
    totalLines += fileEntry.lines || 0;
    if (fileEntry.role === 'production_module') {
      prodModules++;
      if (fileEntry.probed_in_post_kingpin_sweep) prodProbedInSweep++;
    }
    for (const blk of fileEntry.blocks || []) {
      totalBlocks++;
      if (blk.patrolled) patrolledBlocks++;
    }
  }
  return {
    totalFiles,
    totalLines,
    totalBlocks,
    patrolledBlocks,
    unpatrolledBlocks: totalBlocks - patrolledBlocks,
    prodModules,
    prodProbedInSweep,
  };
}

function isActiveCard(card) {
  return card && (card.status === 'open' || card.status === 'patched_awaiting_cargo_test');
}

function decideActiveModel(baton, staleHashFiles, ratchetMismatches) {
  const stats = computePatrolStats(baton.territory_map);
  const openPeons = (baton.tier1_peon_queue || []).filter(isActiveCard);
  const openStruct = (baton.tier2_structural_queue || []).filter(isActiveCard);
  const openKingpin = (baton.tier3_kingpin_queue || []).filter(isActiveCard);
  const zeroSweeps = baton.depletion_scoreboard?.consecutive_zero_bug_full_sweeps ?? 0;
  const reqSweeps = baton.depletion_scoreboard?.required_zero_bug_full_sweeps ?? 3;
  const plateau = baton.breakthrough_plateau_scoreboard?.consecutive_sub_threshold_rounds ?? 0;
  const reqPlateau = baton.breakthrough_plateau_scoreboard?.required_plateau_rounds ?? 3;

  if (!baton.initial_full_patrol_complete) {
    const pct = stats.totalBlocks > 0 ? ((100 * stats.patrolledBlocks) / stats.totalBlocks).toFixed(1) : '0.0';
    return {
      rung: 1,
      active_baton_model: 'GEMINI HYDROGEN',
      reason: `Initial patrol at ${stats.patrolledBlocks}/${stats.totalBlocks} 400-line blocks (${pct}%) across ${stats.totalFiles} files (${stats.unpatrolledBlocks} unpatrolled blocks, ${staleHashFiles.length} changed files)`,
      stop_when:
        'KEEP PATROLLING via `issue-ticket` -> `read_file` -> `write_to_file(docs/PATROL_TICKET_SUBMISSION.json)` -> `checkin` -> `write_to_file(docs/FLEET_BATON.json)` until unpatrolledBlocks == 0 (100.0%). Do NOT stop early!',
    };
  }

  if (openPeons.length > 0 || !baton.helium_crate_crash_harvest_complete) {
    return {
      rung: 2,
      active_baton_model: 'GEMINI HELIUM',
      reason: `Initial full patrol complete; ${openPeons.length} active TIER_1_PEON cards (open or patched_awaiting_cargo_test) + full-crate compiled crash harvest (${baton.helium_crate_crash_harvest_complete ? 'done' : 'pending'})`,
      stop_when:
        'Fix and cargo-test all active TIER_1_PEON cards directly in Rust code, complete compiled crash-test probes across uncovered crates, and set helium_crate_crash_harvest_complete=true and needs_hydrogen_resurvey=true.',
    };
  }

  if (openStruct.length > 0) {
    return {
      rung: 3,
      active_baton_model: 'GEMINI NEON',
      reason: `0 active Tier-1 peons remain; ${openStruct.length} active TIER_2_STRUCTURAL crate/monolith/GPUI waves ready for framing`,
      stop_when:
        'Complete all active TIER_2_STRUCTURAL waves with 0 Clippy -D warnings, refresh SOURCE-SHA256.json, and set needs_hydrogen_resurvey=true.',
    };
  }

  if (openKingpin.length > 0 || ratchetMismatches.length > 0) {
    return {
      rung: 4,
      active_baton_model: 'GEMINI CARBON',
      reason: `Initial patrol complete, 0 active Tier-1 peons, 0 active Tier-2 structural tangles; ${openKingpin.length} active TIER_3_KINGPIN deep physics boss fights and ${ratchetMismatches.length} ratchet seal(s) ready for Kingpin resolution`,
      stop_when:
        'Solve all active TIER_3_KINGPIN physics cards with anti-ghosting mutation-kill proofs, seal all v1_audit_ratchet hashes, run 1 bounded evolve_gate breakthrough trial, and set needs_hydrogen_resurvey=true.',
    };
  }

  if (stats.unpatrolledBlocks > 0 || staleHashFiles.length > 0 || baton.needs_hydrogen_resurvey) {
    const pct = stats.totalBlocks > 0 ? ((100 * stats.patrolledBlocks) / stats.totalBlocks).toFixed(1) : '0.0';
    return {
      rung: '5a',
      active_baton_model: 'GEMINI HYDROGEN',
      reason: `Modified-block resurvey pending after Rung 4 (${stats.patrolledBlocks}/${stats.totalBlocks} blocks, ${pct}%, ${stats.unpatrolledBlocks} unpatrolled blocks, ${staleHashFiles.length} changed files)`,
      stop_when:
        'Resurvey modified/unpatrolled 400-line blocks via `issue-ticket` -> `read_file` -> `write_to_file(docs/PATROL_TICKET_SUBMISSION.json)` -> `checkin` until unpatrolledBlocks == 0 and needs_hydrogen_resurvey == false.',
    };
  }

  if (zeroSweeps < reqSweeps) {
    return {
      rung: '5b',
      active_baton_model: 'GEMINI HELIUM',
      reason: `All Tier 1/2/3 queues at 0 and resurvey clean! Running post-Kingpin full-codebase zero-bug verification sweep (${zeroSweeps}/${reqSweeps} consecutive zero-bug sweeps; ${stats.prodProbedInSweep}/${stats.prodModules} modules verified in active sweep)`,
      stop_when:
        'Verify 100% of production modules under fresh adversarial seeds: if any new bug appears, route to Tier 1/2/3 and reset consecutive_zero_bug_full_sweeps=0; if 0 bugs across all modules, increment consecutive_zero_bug_full_sweeps (+1) and reset probed_in_post_kingpin_sweep=false if still < 3.',
    };
  }

  if (plateau < reqPlateau) {
    return {
      rung: 6,
      active_baton_model: 'GEMINI CARBON',
      reason: `3/3 zero-bug sweeps complete; running breakthrough plateau check (${plateau}/${reqPlateau} consecutive sub-threshold rounds <1.15x speed & <0.5 dB audible delta)`,
      stop_when:
        'Execute 1 bounded Lane-2 evolve_gate challenger round across hot paths and increment consecutive_sub_threshold_rounds when gains fall below threshold.',
    };
  }

  return {
    rung: 7,
    active_baton_model: 'PROJECT_ENDPOINT_REACHED',
    reason: `100% of ${stats.totalBlocks} blocks patrolled, 0 Tier-1/2/3 defects, ${zeroSweeps}/${reqSweeps} zero-bug sweeps, and ${plateau}/${reqPlateau} breakthrough plateau rounds verified`,
    stop_when: "HALT ALL MODELS FOR ROBERT'S EARS.",
  };
}

function loadOrInitBaton(liveFiles, forceV2Init = false) {
  let existing = null;
  if (fs.existsSync(batonPath)) {
    existing = JSON.parse(fs.readFileSync(batonPath, 'utf8'));
  }
  const isV2 = existing && existing.schema_version === 2;
  const baton = isV2 && !forceV2Init
    ? existing
    : {
        schema_version: 2,
        initial_full_patrol_complete: false,
        updated_at: new Date().toISOString(),
        needs_hydrogen_resurvey: false,
        helium_crate_crash_harvest_complete: false,
        active_ticket: null,
        depletion_scoreboard: {
          current_sweep_number: 1,
          consecutive_zero_bug_full_sweeps: 0,
          required_zero_bug_full_sweeps: 3,
          sweep_history: [
            {
              sweep_id: 'pre_v2_helium_track_b_seed',
              modules_probed: 19,
              bugs_found: 17,
              note: 'Sorted into 4 Tier-1 Peons (Helium), 3 Tier-2 Structural (Neon), and 3 Tier-3 Kingpin groups (Carbon).',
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
        tier1_peon_queue: INITIAL_TIER1_PEONS,
        tier2_structural_queue: INITIAL_TIER2_STRUCTURAL,
        tier3_kingpin_queue: INITIAL_TIER3_KINGPIN,
        territory_map: {},
      };

  const prevMap = baton.territory_map || {};
  const nextMap = {};
  const staleHashFiles = [];

  for (const f of liveFiles) {
    const prev = prevMap[f.path];
    const hashChanged = !prev || prev.sha256 !== f.sha256;
    if (prev && prev.sha256 !== f.sha256) staleHashFiles.push(f.path);
    nextMap[f.path] = {
      role: f.role,
      lines: f.lineCount,
      sha256: f.sha256,
      probed_in_post_kingpin_sweep: hashChanged ? false : Boolean(prev?.probed_in_post_kingpin_sweep),
      blocks: buildBlocksForFile(f.lineCount, hashChanged ? [] : prev?.blocks || []),
    };
  }
  baton.territory_map = nextMap;
  return { baton, staleHashFiles };
}

const cmd = process.argv[2] || 'status';
const expectIdx = process.argv.indexOf('--expect-model');
const expectedModelArg = expectIdx !== -1 ? (process.argv[expectIdx + 1] || '').toUpperCase() : null;

const liveFiles = [];
for (const d of SCAN_ROOTS) walkProjectRustFiles(path.join(root, d), liveFiles);
liveFiles.sort((a, b) => a.path.localeCompare(b.path));
const ratchetMismatches = readRatchetMismatches();
const { baton, staleHashFiles } = loadOrInitBaton(liveFiles, cmd === 'init-v2');

if (cmd === 'init-v2' || cmd === 'sync-hashes') {
  baton.needs_hydrogen_resurvey = false;
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
}

if (cmd === 'issue-ticket') {
  const pending = [];
  for (const [relPath, entry] of Object.entries(baton.territory_map)) {
    for (const blk of entry.blocks) {
      if (!blk.patrolled) {
        pending.push({
          file: relPath,
          block_index: blk.block_index,
          start_line: blk.start_line,
          end_line: blk.end_line,
        });
        if (pending.length >= MAX_BLOCKS_PER_TICKET) break;
      }
    }
    if (pending.length >= MAX_BLOCKS_PER_TICKET) break;
  }
  if (pending.length === 0) {
    baton.active_ticket = null;
    baton.initial_full_patrol_complete = true;
    baton.needs_hydrogen_resurvey = false;
    fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
    console.log('ALL_BLOCKS_PATROLLED: 0 unpatrolled blocks remain! Run `node scripts/fleet-relay.mjs status` for handoff banner.');
    process.exit(0);
  }
  const nonce = crypto.randomBytes(8).toString('hex');
  baton.active_ticket = {
    nonce,
    issued_at: new Date().toISOString(),
    blocks: pending,
  };
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  console.log(`ISSUED_TICKET nonce=${nonce} (${pending.length} blocks — read EVERY line below via read_file):`);
  for (const b of pending) {
    console.log(`  - ${b.file} lines ${b.start_line}..${b.end_line} (block_index=${b.block_index})`);
  }
  process.exit(0);
}

if (cmd === 'checkin') {
  if (!baton.active_ticket || !baton.active_ticket.nonce) {
    console.error('CHECKIN_REJECTED: No active_ticket in FLEET_BATON.json. Run `issue-ticket` first.');
    process.exit(1);
  }
  if (!fs.existsSync(submissionPath)) {
    console.error('CHECKIN_REJECTED: Missing docs/PATROL_TICKET_SUBMISSION.json.');
    process.exit(1);
  }
  const sub = JSON.parse(fs.readFileSync(submissionPath, 'utf8'));
  if (sub.nonce !== baton.active_ticket.nonce) {
    console.error(`CHECKIN_REJECTED: Nonce mismatch (expected ${baton.active_ticket.nonce}, got ${sub.nonce}).`);
    process.exit(1);
  }
  const reports = Array.isArray(sub.block_reports) ? sub.block_reports : [];
  if (reports.length !== baton.active_ticket.blocks.length) {
    console.error(
      `CHECKIN_REJECTED: Expected exactly ${baton.active_ticket.blocks.length} block_reports, got ${reports.length}.`
    );
    process.exit(1);
  }

  const seenNotes = new Set();
  for (const reqBlk of baton.active_ticket.blocks) {
    const rep = reports.find(
      (r) => r.file === reqBlk.file && Number(r.block_index) === reqBlk.block_index
    );
    if (!rep) {
      console.error(`CHECKIN_REJECTED: Missing report for ${reqBlk.file} block ${reqBlk.block_index}.`);
      process.exit(1);
    }
    const anchors = Array.isArray(rep.verified_anchors) ? rep.verified_anchors : [];
    const requiredAnchors = reqBlk.end_line - reqBlk.start_line >= 15 ? 2 : 1;
    if (anchors.length < requiredAnchors) {
      console.error(
        `CHECKIN_REJECTED: ${reqBlk.file} block ${reqBlk.block_index} must list at least ${requiredAnchors} real Rust identifier anchors from lines ${reqBlk.start_line}..${reqBlk.end_line}.`
      );
      process.exit(1);
    }
    const fileLines = readLines(path.join(root, reqBlk.file));
    const windowText = fileLines.slice(reqBlk.start_line - 1, reqBlk.end_line).join('\n');
    for (const anc of anchors) {
      const token = String(anc).trim();
      if (token.length < 3 || !windowText.includes(token)) {
        console.error(
          `CHECKIN_REJECTED (PROOF-OF-READING FAILED): Anchor "${token}" does NOT appear in ${reqBlk.file} lines ${reqBlk.start_line}..${reqBlk.end_line}! Read the real lines via read_file.`
        );
        process.exit(1);
      }
    }
    const note = String(rep.audit_note || '').trim();
    if (note.length < 40 || seenNotes.has(note)) {
      console.error(
        `CHECKIN_REJECTED: ${reqBlk.file} block ${reqBlk.block_index} audit_note must be unique and >= 40 chars citing specific code logic.`
      );
      process.exit(1);
    }
    seenNotes.add(note);

    for (const finding of Array.isArray(rep.findings) ? rep.findings : []) {
      const tier = String(finding.tier || '').toUpperCase();
      const lineNum = Number(finding.line || reqBlk.start_line);
      const cardId = `${tier.replace('TIER_', 'T')}-${path.basename(reqBlk.file, '.rs').toUpperCase()}-L${lineNum}`;
      const card = {
        id: cardId,
        status: 'open',
        files: [reqBlk.file],
        line: lineNum,
        summary: String(finding.summary || '').trim(),
      };
      if (!card.summary) continue;
      if (tier === 'TIER_1_PEON') {
        card.owner = 'GEMINI HELIUM';
        if (!baton.tier1_peon_queue.some((c) => c.id === card.id)) baton.tier1_peon_queue.push(card);
      } else if (tier === 'TIER_2_STRUCTURAL') {
        card.owner = 'GEMINI NEON';
        if (!baton.tier2_structural_queue.some((c) => c.id === card.id)) baton.tier2_structural_queue.push(card);
      } else if (tier === 'TIER_3_KINGPIN') {
        card.owner = 'GEMINI CARBON';
        if (!baton.tier3_kingpin_queue.some((c) => c.id === card.id)) baton.tier3_kingpin_queue.push(card);
      }
    }

    const targetBlk = baton.territory_map[reqBlk.file].blocks[reqBlk.block_index];
    targetBlk.patrolled = true;
    targetBlk.anchors = anchors;
    targetBlk.note = note;
  }

  baton.active_ticket = null;
  const postStats = computePatrolStats(baton.territory_map);
  if (postStats.unpatrolledBlocks === 0) {
    baton.initial_full_patrol_complete = true;
    baton.needs_hydrogen_resurvey = false;
  }
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  console.log(
    `CHECKIN_ACCEPTED: ${postStats.patrolledBlocks}/${postStats.totalBlocks} 400-line blocks patrolled (${postStats.unpatrolledBlocks} remaining).`
  );
  process.exit(0);
}

const stats = computePatrolStats(baton.territory_map);
const decision = decideActiveModel(baton, cmd === 'init-v2' ? [] : staleHashFiles, ratchetMismatches);
const t1 = (baton.tier1_peon_queue || []).filter(isActiveCard).length;
const t2 = (baton.tier2_structural_queue || []).filter(isActiveCard);
const t2Len = t2.length;
const t3 = (baton.tier3_kingpin_queue || []).filter(isActiveCard).length;

console.log('========================================================================');
console.log(
  `PATROL COVERAGE: ${stats.patrolledBlocks}/${stats.totalBlocks} 400-line blocks across ${stats.totalFiles} .rs files (${stats.totalLines} lines)`
);
console.log(`GRADUATION QUEUES: Tier-1 Peons (Helium)=${t1} | Tier-2 Structural (Neon)=${t2Len} | Tier-3 Kingpin (Carbon)=${t3}`);
console.log(
  `FINAL ENDPOINT GAUGE: ${baton.depletion_scoreboard.consecutive_zero_bug_full_sweeps}/3 zero-bug sweeps | ${baton.breakthrough_plateau_scoreboard.consecutive_sub_threshold_rounds}/3 breakthrough plateau`
);
if (decision.active_baton_model === 'PROJECT_ENDPOINT_REACHED') {
  console.log("PROJECT ENDPOINT REACHED — HALT ALL MODELS FOR ROBERT'S EARS");
} else {
  console.log(`ACTIVE RUNG ${decision.rung} HOLDER: ${decision.active_baton_model}`);
  console.log(`WHY: ${decision.reason}`);
  console.log(`INSTRUCTION: ${decision.stop_when}`);
  console.log(`NEXT HANDOFF BANNER (ONLY WHEN YOUR RUNG CLEARS): SHIFT COMPLETE — HAND OFF TO ${decision.active_baton_model}`);
}
console.log('========================================================================');

if (
  expectedModelArg &&
  !decision.active_baton_model.includes(expectedModelArg) &&
  decision.active_baton_model !== 'PROJECT_ENDPOINT_REACHED'
) {
  console.error(
    `LANE MISMATCH: Active rung belongs to ${decision.active_baton_model}, not ${expectedModelArg}. Stop and hand off.`
  );
  process.exit(2);
}
