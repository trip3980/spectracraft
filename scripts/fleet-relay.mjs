#!/usr/bin/env node
/**
 * SpectraCraft Four-Rung Graduation Referee & Dual 400-Line Proof-of-Reading Patrol Engine (v3)
 *
 * Graduation Order:
 *   Rung 1 : GEMINI HYDROGEN — Initial 100% 400-line patrol across all .rs files (DONE).
 *   Rung 2 : GEMINI HELIUM   — Initial 100% compiled Tier-1 Peon sweep + mutation kills (DONE).
 *   Rung 3A: GEMINI NEON     — Initial Tier-2 Structural waves (crates/sc-qa, seam_09, twin sync).
 *   Rung 3B: GEMINI NEON     — Mandatory 100% 131,000-line Second-Check Read-Only Patrol (4 blocks/ticket,
 *                              strict concrete breaking_input filter) BEFORE handing off to Carbon.
 *   Rung 3C: GEMINI NEON     — Fix & compile-test 100% of any newly found Tier-1 / Tier-2 cards so Carbon
 *                              receives ONLY Tier-3 Kingpin acoustic physics work.
 *   Rung 4 : GEMINI CARBON   — Enters LAST strictly for TIER_3_KINGPIN Laws 1-34 physics & breakthroughs.
 *   Rung 5A: GEMINI HYDROGEN — Post-Kingpin modified-block resurvey.
 *   Rung 5B: GEMINI HELIUM   — 3x consecutive zero-bug full-codebase verification sweeps.
 *   Rung 6 : GEMINI CARBON   — 3x consecutive breakthrough-plateau rounds (<1.15x speed & <0.5 dB audible).
 *   Rung 7 : PROJECT ENDPOINT REACHED — HALT ALL MODELS FOR ROBERT'S EARS.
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

function isActiveCard(card) {
  return card && (card.status === 'open' || card.status === 'patched_awaiting_cargo_test');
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

function buildBlocksForFile(lineCount, prevBlocks = [], resetNeon = false) {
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
      neon_patrolled: !resetNeon && sameRange ? Boolean(prev.neon_patrolled) : false,
      neon_anchors: !resetNeon && sameRange && Array.isArray(prev.neon_anchors) ? prev.neon_anchors : [],
      neon_note: !resetNeon && sameRange && typeof prev.neon_note === 'string' ? prev.neon_note : '',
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

function computePatrolStats(territoryMap) {
  let totalFiles = 0;
  let totalLines = 0;
  let totalBlocks = 0;
  let patrolledBlocks = 0;
  let neonPatrolledBlocks = 0;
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
      if (blk.neon_patrolled) neonPatrolledBlocks++;
    }
  }
  return {
    totalFiles,
    totalLines,
    totalBlocks,
    patrolledBlocks,
    unpatrolledBlocks: totalBlocks - patrolledBlocks,
    neonPatrolledBlocks,
    unpatrolledNeonBlocks: totalBlocks - neonPatrolledBlocks,
    prodModules,
    prodProbedInSweep,
  };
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

  if (!baton.initial_full_patrol_complete && stats.unpatrolledBlocks > 0) {
    const pct = stats.totalBlocks > 0 ? ((100 * stats.patrolledBlocks) / stats.totalBlocks).toFixed(1) : '0.0';
    return {
      rung: '1',
      active_baton_model: 'GEMINI HYDROGEN',
      reason: `Initial Hydrogen patrol at ${stats.patrolledBlocks}/${stats.totalBlocks} blocks (${pct}%)`,
      stop_when: 'Patrol 100% of 400-line blocks via issue-ticket and checkin before handing off to Helium.',
    };
  }

  if (!baton.neon_second_patrol_started && (openPeons.length > 0 || !baton.helium_crate_crash_harvest_complete)) {
    return {
      rung: '2',
      active_baton_model: 'GEMINI HELIUM',
      reason: `${openPeons.length} active TIER_1_PEON cards + crate crash harvest (${baton.helium_crate_crash_harvest_complete ? 'done' : 'pending'})`,
      stop_when: 'Fix and compile-test all open TIER_1_PEON cards before handing off to Neon.',
    };
  }

  if (!baton.neon_second_patrol_started && openStruct.length > 0) {
    return {
      rung: '3A',
      active_baton_model: 'GEMINI NEON',
      reason: `${openStruct.length} initial TIER_2_STRUCTURAL wave(s) open before starting Neon's 131k-line second check`,
      stop_when: 'Seal STRUCT-01..03 and run `node scripts/fleet-relay.mjs init-neon-patrol` to begin Rung 3B.',
    };
  }

  if (!baton.neon_second_patrol_complete || (baton.neon_second_patrol_started && !baton.carbon_stage4_entered && stats.unpatrolledNeonBlocks > 0)) {
    const pct = stats.totalBlocks > 0 ? ((100 * stats.neonPatrolledBlocks) / stats.totalBlocks).toFixed(1) : '0.0';
    return {
      rung: '3B',
      active_baton_model: 'GEMINI NEON',
      reason: `Neon 131k-line Second-Check Patrol at ${stats.neonPatrolledBlocks}/${stats.totalBlocks} 400-line blocks (${pct}%) across ${stats.totalFiles} files (${stats.unpatrolledNeonBlocks} blocks remaining)`,
      stop_when:
        'KEEP PATROLLING (0 .rs edits while unpatrolledNeonBlocks > 0!) via `node scripts/fleet-relay.mjs issue-ticket --model neon` -> `read_file` -> `write_to_file(docs/PATROL_TICKET_SUBMISSION.json)` -> `node scripts/fleet-relay.mjs checkin --model neon` (persisting FLEET_BATON.json every 2 tickets) until unpatrolledNeonBlocks == 0 (100.0%).',
    };
  }

  if (!baton.carbon_stage4_entered && (openPeons.length > 0 || openStruct.length > 0)) {
    return {
      rung: '3C',
      active_baton_model: 'GEMINI NEON',
      reason: `Neon 131k-line patrol 100% read; ${openPeons.length} newly spotted TIER_1_PEON and ${openStruct.length} TIER_2_STRUCTURAL card(s) must be fixed by Neon before Carbon enters`,
      stop_when:
        'Fix and compile-test all open TIER_1_PEON and TIER_2_STRUCTURAL cards via CARGO_TARGET_DIR=/tmp/sc-target (<45s per crate), refresh SOURCE-SHA256.json, re-patrol any modified Neon blocks so unpatrolledNeonBlocks == 0, and mark cards fixed.',
    };
  }

  if (openKingpin.length > 0 || ratchetMismatches.length > 0) {
    return {
      rung: '4',
      active_baton_model: 'GEMINI CARBON',
      reason: `100% patrolled by BOTH Hydrogen and Neon with 0 Tier-1/Tier-2 bugs; ${openKingpin.length} TIER_3_KINGPIN deep physics card(s) and ${ratchetMismatches.length} ratchet seal(s) ready for Carbon`,
      stop_when:
        'Set carbon_stage4_entered: true, solve all open TIER_3_KINGPIN physics cards with anti-ghosting mutation-kill proofs (<45s per-crate CARGO_TARGET_DIR=/tmp/sc-target), seal all v1_audit_ratchet hashes, and set needs_hydrogen_resurvey: true.',
    };
  }

  if (stats.unpatrolledBlocks > 0 || staleHashFiles.length > 0 || baton.needs_hydrogen_resurvey) {
    return {
      rung: '5A',
      active_baton_model: 'GEMINI HYDROGEN',
      reason: `All Tier 1/2/3 queues at 0; ${stats.unpatrolledBlocks} modified 400-line block(s) awaiting post-Kingpin Hydrogen resurvey`,
      stop_when:
        'Patrol all modified blocks via `issue-ticket --model hydrogen` and `checkin --model hydrogen` until unpatrolledBlocks == 0.',
    };
  }

  if (zeroSweeps < reqSweeps) {
    return {
      rung: '5B',
      active_baton_model: 'GEMINI HELIUM',
      reason: `Running post-Kingpin full-codebase zero-bug verification sweep (${zeroSweeps}/${reqSweeps} consecutive zero-bug sweeps)`,
      stop_when:
        'Verify 100% of production modules under fresh adversarial seeds until consecutive_zero_bug_full_sweeps reaches 3/3.',
    };
  }

  if (plateau < reqPlateau) {
    return {
      rung: '6',
      active_baton_model: 'GEMINI CARBON',
      reason: `3/3 zero-bug sweeps complete; running breakthrough plateau check (${plateau}/${reqPlateau} consecutive sub-threshold rounds)`,
      stop_when:
        'Execute bounded Lane-2 evolve_gate challenger rounds until consecutive_sub_threshold_rounds reaches 3/3.',
    };
  }

  return {
    rung: '7',
    active_baton_model: 'PROJECT_ENDPOINT_REACHED',
    reason: `100% dual Hydrogen+Neon patrol, 0 Tier-1/2/3 defects, ${zeroSweeps}/${reqSweeps} zero-bug sweeps, and ${plateau}/${reqPlateau} breakthrough plateau rounds verified`,
    stop_when: "HALT ALL MODELS FOR ROBERT'S EARS.",
  };
}

function loadOrMigrateBaton(liveFiles, resetNeonPatrol = false) {
  if (!fs.existsSync(batonPath)) {
    throw new Error('Missing docs/FLEET_BATON.json — expected existing Stage 2/3 baton file on disk.');
  }
  const existing = JSON.parse(fs.readFileSync(batonPath, 'utf8'));
  const baton = {
    ...existing,
    schema_version: 3,
    initial_full_patrol_complete: existing.initial_full_patrol_complete ?? true,
    helium_crate_crash_harvest_complete: existing.helium_crate_crash_harvest_complete ?? true,
    neon_second_patrol_started: resetNeonPatrol ? true : Boolean(existing.neon_second_patrol_started),
    neon_second_patrol_complete: resetNeonPatrol ? false : Boolean(existing.neon_second_patrol_complete),
    carbon_stage4_entered: Boolean(existing.carbon_stage4_entered),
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
      blocks: buildBlocksForFile(f.lineCount, hashChanged ? [] : prev?.blocks || [], resetNeonPatrol),
    };
  }
  baton.territory_map = nextMap;
  const postStats = computePatrolStats(baton.territory_map);
  if (baton.neon_second_patrol_started && postStats.unpatrolledNeonBlocks === 0 && postStats.totalBlocks > 0) {
    baton.neon_second_patrol_complete = true;
  }
  return { baton, staleHashFiles };
}

const cmd = process.argv[2] || 'status';
const expectIdx = process.argv.indexOf('--expect-model');
const expectedModelArg = expectIdx !== -1 ? (process.argv[expectIdx + 1] || '').toUpperCase() : null;
const modelFlagIdx = process.argv.indexOf('--model');
const explicitPatrolModel = modelFlagIdx !== -1 ? (process.argv[modelFlagIdx + 1] || '').toLowerCase() : null;

const liveFiles = [];
for (const d of SCAN_ROOTS) walkProjectRustFiles(path.join(root, d), liveFiles);
liveFiles.sort((a, b) => a.path.localeCompare(b.path));
const ratchetMismatches = readRatchetMismatches();
const { baton, staleHashFiles } = loadOrMigrateBaton(liveFiles, cmd === 'init-neon-patrol');

if (cmd === 'init-neon-patrol' || cmd === 'sync-hashes') {
  if (cmd === 'init-neon-patrol') baton.active_ticket = null;
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
}

const preDecision = decideActiveModel(baton, staleHashFiles, ratchetMismatches);
const defaultTarget = preDecision.active_baton_model === 'GEMINI NEON' ? 'neon' : 'hydrogen';
const patrolTarget = explicitPatrolModel === 'neon' || explicitPatrolModel === 'hydrogen' ? explicitPatrolModel : defaultTarget;

if (cmd === 'issue-ticket') {
  const field = patrolTarget === 'neon' ? 'neon_patrolled' : 'patrolled';
  if (patrolTarget === 'neon') baton.neon_second_patrol_started = true;
  const pending = [];
  for (const [relPath, entry] of Object.entries(baton.territory_map)) {
    for (const blk of entry.blocks) {
      if (!blk[field]) {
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
    if (patrolTarget === 'neon') baton.neon_second_patrol_complete = true;
    else baton.needs_hydrogen_resurvey = false;
    baton.updated_at = new Date().toISOString();
    fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
    console.log(`ALL_BLOCKS_PATROLLED (${patrolTarget.toUpperCase()}): 0 unpatrolled blocks remain! Run \`node scripts/fleet-relay.mjs status\`.`);
    process.exit(0);
  }
  const nonce = crypto.randomBytes(8).toString('hex');
  baton.active_ticket = {
    patrol_target: patrolTarget,
    nonce,
    issued_at: new Date().toISOString(),
    blocks: pending,
  };
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  console.log(`ISSUED_TICKET target=${patrolTarget.toUpperCase()} nonce=${nonce} (${pending.length} blocks — read EVERY line via read_file):`);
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
  const ticketTarget = baton.active_ticket.patrol_target || patrolTarget;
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
        `CHECKIN_REJECTED: ${reqBlk.file} block ${reqBlk.block_index} must list >= ${requiredAnchors} real Rust identifier anchors from lines ${reqBlk.start_line}..${reqBlk.end_line}.`
      );
      process.exit(1);
    }
    const fileLines = readLines(path.join(root, reqBlk.file));
    const windowText = fileLines.slice(reqBlk.start_line - 1, reqBlk.end_line).join('\n');
    for (const anc of anchors) {
      const token = String(anc).trim();
      if (token.length < 3 || !windowText.includes(token)) {
        console.error(
          `CHECKIN_REJECTED (PROOF-OF-READING FAILED): Anchor "${token}" does NOT appear in ${reqBlk.file} lines ${reqBlk.start_line}..${reqBlk.end_line}!`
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
      const breakingInput = String(finding.breaking_input || '').trim();
      const summaryText = String(finding.summary || '').trim();
      if (!summaryText) continue;
      if (breakingInput.length < 12) {
        console.error(
          `CHECKIN_REJECTED (LEAVE-WORKING-CODE-ALONE GATE): Finding at ${reqBlk.file}:${lineNum} must include a concrete "breaking_input" (>= 12 chars naming exact input/state that fails). Do not log cosmetic style tweaks!`
        );
        process.exit(1);
      }
      const prefix = ticketTarget === 'neon' ? 'N' : 'H';
      const cardId = `${prefix}-${tier.replace('TIER_', 'T')}-${path.basename(reqBlk.file, '.rs').toUpperCase()}-L${lineNum}`;
      const card = {
        id: cardId,
        status: 'open',
        files: [reqBlk.file],
        line: lineNum,
        breaking_input: breakingInput,
        summary: `${summaryText} [Breaking input: ${breakingInput}]`,
      };
      if (tier === 'TIER_1_PEON') {
        card.owner = ticketTarget === 'neon' ? 'GEMINI NEON' : 'GEMINI HELIUM';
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
    if (ticketTarget === 'neon') {
      targetBlk.neon_patrolled = true;
      targetBlk.neon_anchors = anchors;
      targetBlk.neon_note = note;
    } else {
      targetBlk.patrolled = true;
      targetBlk.anchors = anchors;
      targetBlk.note = note;
    }
  }

  baton.active_ticket = null;
  const postStats = computePatrolStats(baton.territory_map);
  if (ticketTarget === 'neon' && postStats.unpatrolledNeonBlocks === 0) {
    baton.neon_second_patrol_complete = true;
  }
  if (ticketTarget === 'hydrogen' && postStats.unpatrolledBlocks === 0) {
    baton.needs_hydrogen_resurvey = false;
  }
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  const doneCount = ticketTarget === 'neon' ? postStats.neonPatrolledBlocks : postStats.patrolledBlocks;
  const remCount = ticketTarget === 'neon' ? postStats.unpatrolledNeonBlocks : postStats.unpatrolledBlocks;
  console.log(
    `CHECKIN_ACCEPTED (${ticketTarget.toUpperCase()}): ${doneCount}/${postStats.totalBlocks} 400-line blocks patrolled (${remCount} remaining).`
  );
  process.exit(0);
}

const stats = computePatrolStats(baton.territory_map);
const decision = decideActiveModel(baton, staleHashFiles, ratchetMismatches);
const t1 = (baton.tier1_peon_queue || []).filter(isActiveCard).length;
const t2 = (baton.tier2_structural_queue || []).filter(isActiveCard).length;
const t3 = (baton.tier3_kingpin_queue || []).filter(isActiveCard).length;

console.log('========================================================================');
console.log(
  `HYDROGEN PATROL : ${stats.patrolledBlocks}/${stats.totalBlocks} 400-line blocks across ${stats.totalFiles} .rs files (${stats.totalLines} lines)`
);
console.log(
  `NEON 2ND PATROL : ${stats.neonPatrolledBlocks}/${stats.totalBlocks} 400-line blocks (${stats.unpatrolledNeonBlocks} remaining before Carbon)`
);
console.log(`ACTIVE QUEUES   : Tier-1 Peons=${t1} | Tier-2 Structural=${t2} | Tier-3 Kingpin (Carbon)=${t3}`);
console.log(
  `ENDPOINT GAUGE  : ${baton.depletion_scoreboard.consecutive_zero_bug_full_sweeps}/3 zero-bug sweeps | ${baton.breakthrough_plateau_scoreboard.consecutive_sub_threshold_rounds}/3 breakthrough plateau`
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
