#!/usr/bin/env node
/**
 * VectraCraft Post-Volume-IV Full-Codebase Clean-Sweep & 4GB-Drop-Proof Checkpoint Engine (v4.1)
 *
 * Zero-File-Loss Architecture Against 4,096 MB Container Drops:
 *   - Every Hydrogen patrol ticket is persisted directly via AI Studio `write_to_file` to a dedicated small
 *     (~800-byte) host-VFS file: `docs/patrol_checkpoints/ticket_NNNN.json`.
 *   - Every Helium/Neon/Carbon card closure is persisted directly via `write_to_file` to:
 *     `docs/patrol_checkpoints/fix_<CARD_ID>.json`.
 *   - On EVERY invocation (`status`, `recover-after-drop`, `issue-ticket`, `checkin`), this referee
 *     automatically replays all `docs/patrol_checkpoints/*.json` files matching `campaign_epoch` and
 *     re-verifies anchors against live `.rs` lines on disk—guaranteeing ZERO lost blocks and ZERO lost
 *     bug cards even if a 4 GB container OOM/drop resets volatile container state mid-session!
 *
 * Commands:
 *   node scripts/fleet-relay.mjs init-post-v4-rescan             # Reset 100% of .rs blocks to unpatrolled under new campaign_epoch
 *   node scripts/fleet-relay.mjs recover-after-drop              # Replay all host-persisted docs/patrol_checkpoints/*.json & rebuild baton
 *   node scripts/fleet-relay.mjs status [--expect-model X]       # Replay checkpoints, show live progress, queues, and active rung
 *   node scripts/fleet-relay.mjs issue-ticket [--model hydrogen] # Lock next <=4 unpatrolled 400-line blocks & assign ticket_NNNN.json path
 *   node scripts/fleet-relay.mjs checkin [--model hydrogen]      # Validate latest host-persisted docs/patrol_checkpoints/ticket_NNNN.json
 *   node scripts/fleet-relay.mjs sync-hashes                     # Re-sync file SHA-256 hashes after Helium/Neon/Carbon .rs fixes
 *   node scripts/fleet-relay.mjs mark-clean-baseline-verified    # Seal final post-fix baseline once all single-crate & verify gates pass
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const root = path.resolve(__dirname, '..');
const batonPath = path.join(root, 'docs', 'FLEET_BATON.json');
const checkpointDir = path.join(root, 'docs', 'patrol_checkpoints');
const statePath = path.join(root, 'STATE.json');

const BLOCK_SIZE = 400;
const MAX_BLOCKS_PER_TICKET = 4;
const DEFAULT_CAMPAIGN_EPOCH = 'POST_V4_LAWS_1_TO_49_CLEAN_SWEEP_V41';
const SCAN_ROOTS = ['crates', 'vectracraft-mono', 'apps', 'research'];
const SKIP_DIRS = new Set(['.git', 'target', 'node_modules', '.aistudio']);

function sha256File(absPath) {
  return crypto.createHash('sha256').update(fs.readFileSync(absPath)).digest('hex');
}

function readLines(absPath) {
  const raw = fs.readFileSync(absPath, 'utf8');
  if (raw.length === 0) return [];
  return raw.replace(/\n$/, '').split('\n');
}

function isRetiredShellCard(card) {
  const files = Array.isArray(card?.files) ? card.files : [];
  return files.length > 0 && files.every((f) => String(f).startsWith('src-tauri/'));
}

function isActiveCard(card) {
  return (
    card &&
    !isRetiredShellCard(card) &&
    (card.status === 'open' || card.status === 'patched_awaiting_cargo_test')
  );
}

function walkProjectRustFiles(absDir, out) {
  if (!fs.existsSync(absDir)) return;
  for (const entry of fs.readdirSync(absDir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(entry.name)) continue;
    const full = path.join(absDir, entry.name);
    if (entry.isDirectory()) {
      walkProjectRustFiles(full, out);
    } else if (entry.isFile() && entry.name.endsWith('.rs')) {
      if (fs.statSync(full).size === 0) {
        console.warn(`WARNING: 0-byte .rs file detected on disk: ${full}`);
      }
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

function buildBlocksForFile(lineCount, prevBlocks = [], forceReset = false) {
  const total = Math.max(1, lineCount);
  const blocks = [];
  let idx = 0;
  for (let start = 1; start <= total; start += BLOCK_SIZE) {
    const end = Math.min(total, start + BLOCK_SIZE - 1);
    const prev = prevBlocks[idx];
    const sameRange = !forceReset && prev && prev.start_line === start && prev.end_line === end;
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
  try {
    const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
    const ratchet = state.v1_audit_ratchet || {};
    const mismatches = [];
    for (const [seamId, seam] of Object.entries(ratchet)) {
      if (!seam || typeof seam !== 'object' || !seam.verified_sha256_map) continue;
      for (const [relFile, expectedSha] of Object.entries(ratchet[seamId].verified_sha256_map)) {
        const abs = path.join(root, relFile);
        const actualSha = fs.existsSync(abs) ? sha256File(abs) : 'MISSING';
        if (actualSha !== expectedSha) {
          mismatches.push({ seam_id: seamId, file: relFile, expected: expectedSha, actual: actualSha });
        }
      }
    }
    return mismatches;
  } catch {
    return [{ seam_id: 'STATE_JSON_PARSE_ERROR', file: 'STATE.json', expected: 'valid JSON', actual: 'malformed JSON' }];
  }
}

function computePatrolStats(territoryMap) {
  let totalFiles = 0;
  let totalLines = 0;
  let totalBlocks = 0;
  let patrolledBlocks = 0;

  for (const fileEntry of Object.values(territoryMap || {})) {
    totalFiles++;
    totalLines += fileEntry.lines || 0;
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
  };
}

function ingestFindingIntoQueues(baton, relFile, finding) {
  const tier = String(finding.tier || '').toUpperCase();
  const lineNum = Number(finding.line || 1);
  const breakingInput = String(finding.breaking_input || '').trim();
  const summaryText = String(finding.summary || '').trim();
  if (!summaryText || breakingInput.length < 12) return;
  const cardId = `V4-${tier.replace('TIER_', 'T')}-${path.basename(relFile, '.rs').toUpperCase()}-L${lineNum}`;
  const card = {
    id: cardId,
    status: 'open',
    files: [relFile],
    line: lineNum,
    breaking_input: breakingInput,
    summary: `${summaryText} [Breaking input: ${breakingInput}]`,
  };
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

/**
 * Replays every host-persisted `docs/patrol_checkpoints/ticket_*.json` and `fix_*.json` file on disk
 * so a 4 GB container drop NEVER loses patrolled blocks or closed bug cards!
 */
function replayDurableCheckpoints(baton, skipRelPath = null) {
  fs.mkdirSync(checkpointDir, { recursive: true });
  const files = fs.readdirSync(checkpointDir).sort();
  let replayedTickets = 0;
  let maxTicketSeq = Number(baton.last_ticket_seq || 0);

  for (const fn of files) {
    if (!fn.endsWith('.json')) continue;
    if (skipRelPath && `docs/patrol_checkpoints/${fn}` === skipRelPath) continue;
    const full = path.join(checkpointDir, fn);
    let doc;
    try {
      doc = JSON.parse(fs.readFileSync(full, 'utf8'));
    } catch {
      continue;
    }
    if (doc.campaign_epoch && doc.campaign_epoch !== baton.campaign_epoch) continue;

    if (fn.startsWith('ticket_') && Array.isArray(doc.block_reports)) {
      const m = /^ticket_(\d+)\.json$/.exec(fn);
      if (m) maxTicketSeq = Math.max(maxTicketSeq, Number(m[1]));

      for (const rep of doc.block_reports) {
        const entry = baton.territory_map[rep.file];
        if (!entry) continue;
        const blk = entry.blocks[Number(rep.block_index)];
        if (!blk) continue;
        // Re-verify anchors against live .rs file on disk (ensures modified files must be re-patrolled!)
        const absRs = path.join(root, rep.file);
        if (!fs.existsSync(absRs)) continue;
        if (rep.file_sha256 && rep.file_sha256 !== entry.sha256) continue;
        const anchors = Array.isArray(rep.verified_anchors) ? rep.verified_anchors : [];
        const reqAnchors = blk.end_line - blk.start_line >= 15 ? 2 : 1;
        if (anchors.length < reqAnchors) continue;
        const windowText = readLines(absRs).slice(blk.start_line - 1, blk.end_line).join('\n');
        const allPresent = anchors.every((a) => String(a).trim().length >= 3 && windowText.includes(String(a).trim()));
        const note = String(rep.audit_note || '').trim();
        if (!allPresent || note.length < 40) continue;

        blk.patrolled = true;
        blk.anchors = anchors;
        blk.note = note;
        for (const finding of Array.isArray(rep.findings) ? rep.findings : []) {
          ingestFindingIntoQueues(baton, rep.file, finding);
        }
      }
      if (baton.active_ticket && doc.nonce && baton.active_ticket.nonce === doc.nonce) {
        baton.active_ticket = null;
      }
      replayedTickets++;
    }
  }

  // Replay durable card-fix receipts (`fix_<CARD_ID>.json` or `fix_batch_*.json`) AFTER ticket findings are loaded
  for (const fn of files) {
    if (!fn.startsWith('fix_') || !fn.endsWith('.json')) continue;
    let fixDoc;
    try {
      fixDoc = JSON.parse(fs.readFileSync(path.join(checkpointDir, fn), 'utf8'));
    } catch {
      continue;
    }
    if (fixDoc.campaign_epoch && fixDoc.campaign_epoch !== baton.campaign_epoch) continue;
    const targetIds = new Set();
    if (typeof fixDoc.card_id === 'string' && fixDoc.card_id.trim().length > 0) {
      targetIds.add(fixDoc.card_id.trim());
    }
    if (Array.isArray(fixDoc.card_ids)) {
      for (const rawId of fixDoc.card_ids) {
        const trimmed = String(rawId || '').trim();
        if (trimmed.length > 0) targetIds.add(trimmed);
      }
    }
    if (targetIds.size === 0) continue;
    const newStatus = String(fixDoc.status || 'fixed').trim();
    for (const q of [baton.tier1_peon_queue, baton.tier2_structural_queue, baton.tier3_kingpin_queue]) {
      for (const c of q || []) {
        if (targetIds.has(c.id)) {
          c.status = newStatus;
          if (fixDoc.resolution_note) c.resolution_note = String(fixDoc.resolution_note);
        }
      }
    }
  }

  baton.last_ticket_seq = maxTicketSeq;
  const stats = computePatrolStats(baton.territory_map);
  if (stats.totalBlocks > 0 && stats.unpatrolledBlocks === 0) {
    baton.post_v4_initial_patrol_complete = true;
  }
  return replayedTickets;
}

function decideActiveModel(baton, staleHashFiles, ratchetMismatches) {
  const stats = computePatrolStats(baton.territory_map);
  const openPeons = (baton.tier1_peon_queue || []).filter(isActiveCard);
  const openStruct = (baton.tier2_structural_queue || []).filter(isActiveCard);
  const openKingpin = (baton.tier3_kingpin_queue || []).filter(isActiveCard);

  if (!baton.post_v4_initial_patrol_complete && stats.unpatrolledBlocks > 0) {
    const pct = stats.totalBlocks > 0 ? ((100 * stats.patrolledBlocks) / stats.totalBlocks).toFixed(1) : '0.0';
    return {
      rung: '1',
      active_baton_model: 'GEMINI HYDROGEN',
      reason: `Post-Volume-IV full-codebase Hydrogen patrol at ${stats.patrolledBlocks}/${stats.totalBlocks} 400-line blocks (${pct}%) across ${stats.totalFiles} .rs files (${stats.unpatrolledBlocks} blocks remaining)`,
      stop_when:
        'KEEP PATROLLING (0 Cargo/rustup RAM load, 0 .rs edits!) via `issue-ticket` -> `read_file` -> `write_to_file(docs/patrol_checkpoints/ticket_NNNN.json)` -> `checkin` until unpatrolledBlocks == 0.',
    };
  }

  if (openPeons.length > 0) {
    return {
      rung: '2',
      active_baton_model: 'GEMINI HELIUM',
      reason: `${openPeons.length} active TIER_1_PEON card(s) open after 100% Hydrogen line-by-line scan`,
      stop_when:
        'Persist each .rs fix via replace_file_content/write_to_file BEFORE compiling, test single crate (<45s, CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 + immediate rm -rf /tmp/sc-target), and write docs/patrol_checkpoints/fix_<CARD_ID>.json via write_to_file.',
    };
  }

  if (openStruct.length > 0 || ratchetMismatches.length > 0) {
    return {
      rung: '3',
      active_baton_model: 'GEMINI NEON',
      reason: `${openStruct.length} active TIER_2_STRUCTURAL card(s) and ${ratchetMismatches.length} STATE.json ratchet hash mismatch(es) open`,
      stop_when:
        'Persist each structural/native-desktop/lockfile/twin fix via replace_file_content/write_to_file BEFORE running checks (using --no-default-features on apps/vectracraft-native in 4 GB sandboxes), seal STATE.json & SOURCE-SHA256.json via write_to_file, and write fix_<CARD_ID>.json.',
    };
  }

  if (openKingpin.length > 0) {
    return {
      rung: '4',
      active_baton_model: 'GEMINI CARBON',
      reason: `0 Tier-1 and 0 Tier-2 bugs remain; ${openKingpin.length} TIER_3_KINGPIN Laws 1-49 physics card(s) ready for Carbon`,
      stop_when:
        'Persist each Laws 1-49 physics fix via replace_file_content/write_to_file BEFORE single-crate low-RAM tests (with immediate rm -rf /tmp/sc-target), seal STATE.json & SOURCE-SHA256.json via write_to_file, and write fix_<CARD_ID>.json.',
    };
  }

  if (stats.unpatrolledBlocks > 0 || staleHashFiles.length > 0) {
    return {
      rung: '5A',
      active_baton_model: 'GEMINI HYDROGEN',
      reason: `All Tier 1/2/3 queues at 0; ${stats.unpatrolledBlocks} newly modified 400-line block(s) awaiting post-fix verification read`,
      stop_when:
        'Re-read all modified 400-line blocks via `issue-ticket`, `write_to_file(docs/patrol_checkpoints/ticket_NNNN.json)`, and `checkin` until unpatrolledBlocks == 0.',
    };
  }

  if (!baton.clean_baseline_green_gate_verified) {
    return {
      rung: '5B',
      active_baton_model: 'GEMINI CARBON',
      reason: '100% of blocks patrolled with 0 open Tier 1/2/3 cards; awaiting final low-RAM per-crate test & verify-*.mjs green seal',
      stop_when:
        'Run single-crate low-RAM checks (with immediate rm -rf /tmp/sc-target and --no-default-features on apps/vectracraft-native/Cargo.toml) + all verify-*.mjs scripts, run `mark-clean-baseline-verified`, and persist docs/FLEET_BATON.json via write_to_file.',
    };
  }

  return {
    rung: '6',
    active_baton_model: 'CLEAN_ENGINE_BASELINE_RESTORED',
    reason: `100% of ${stats.totalLines} lines across ${stats.totalFiles} .rs files patrolled, 0 Tier-1/2/3 defects, 0 ratchet mismatches, and 100% green verification gates sealed`,
    stop_when: 'CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT.',
  };
}

function loadOrInitBaton(liveFiles, forceFullRescan = false, isCheckinCmd = false) {
  fs.mkdirSync(path.dirname(batonPath), { recursive: true });
  fs.mkdirSync(checkpointDir, { recursive: true });
  let existing = {};
  if (fs.existsSync(batonPath)) {
    try {
      existing = JSON.parse(fs.readFileSync(batonPath, 'utf8'));
    } catch {
      existing = {};
    }
  }

  const archivedHistory = Array.isArray(existing.archived_pre_v4_history)
    ? [...existing.archived_pre_v4_history]
    : [];

  if (forceFullRescan && existing.schema_version) {
    archivedHistory.push({
      archived_at: new Date().toISOString(),
      prior_schema_version: existing.schema_version,
      prior_tier1_count: (existing.tier1_peon_queue || []).length,
      prior_tier2_count: (existing.tier2_structural_queue || []).length,
      prior_tier3_count: (existing.tier3_kingpin_queue || []).length,
    });
  }

  const baton = {
    schema_version: 4,
    campaign_epoch: forceFullRescan
      ? `${DEFAULT_CAMPAIGN_EPOCH}_${Date.now()}`
      : existing.campaign_epoch || DEFAULT_CAMPAIGN_EPOCH,
    updated_at: new Date().toISOString(),
    last_ticket_seq: forceFullRescan ? 0 : Number(existing.last_ticket_seq || 0),
    post_v4_initial_patrol_complete: forceFullRescan ? false : Boolean(existing.post_v4_initial_patrol_complete),
    clean_baseline_green_gate_verified: forceFullRescan ? false : Boolean(existing.clean_baseline_green_gate_verified),
    active_ticket: forceFullRescan ? null : existing.active_ticket || null,
    tier1_peon_queue: forceFullRescan
      ? []
      : Array.isArray(existing.tier1_peon_queue)
        ? existing.tier1_peon_queue.filter((c) => !isRetiredShellCard(c))
        : [],
    tier2_structural_queue: forceFullRescan
      ? []
      : Array.isArray(existing.tier2_structural_queue)
        ? existing.tier2_structural_queue.filter((c) => !isRetiredShellCard(c))
        : [],
    tier3_kingpin_queue: forceFullRescan
      ? []
      : Array.isArray(existing.tier3_kingpin_queue)
        ? existing.tier3_kingpin_queue.filter((c) => !isRetiredShellCard(c))
        : [],
    archived_pre_v4_history: archivedHistory,
    territory_map: {},
  };

  const prevMap = forceFullRescan ? {} : existing.territory_map || {};
  const nextMap = {};
  const staleHashFiles = [];

  for (const f of liveFiles) {
    const prev = prevMap[f.path];
    const hashChanged = !prev || prev.sha256 !== f.sha256;
    if (prev && prev.sha256 !== f.sha256) {
      staleHashFiles.push(f.path);
      baton.clean_baseline_green_gate_verified = false;
    }
    nextMap[f.path] = {
      role: f.role,
      lines: f.lineCount,
      sha256: f.sha256,
      blocks: buildBlocksForFile(f.lineCount, hashChanged ? [] : prev?.blocks || [], forceFullRescan),
    };
  }
  baton.territory_map = nextMap;
  if (!forceFullRescan) {
    const skipRel = isCheckinCmd && baton.active_ticket ? baton.active_ticket.ticket_path : null;
    replayDurableCheckpoints(baton, skipRel);
  }
  return { baton, staleHashFiles };
}

const cmd = process.argv[2] || 'status';
const expectIdx = process.argv.indexOf('--expect-model');
const expectedModelArg = expectIdx !== -1 ? (process.argv[expectIdx + 1] || '').toUpperCase() : null;

const liveFiles = [];
for (const d of SCAN_ROOTS) walkProjectRustFiles(path.join(root, d), liveFiles);
liveFiles.sort((a, b) => a.path.localeCompare(b.path));
const ratchetMismatches = readRatchetMismatches();
const { baton, staleHashFiles } = loadOrInitBaton(liveFiles, cmd === 'init-post-v4-rescan', cmd === 'checkin');

if (cmd === 'init-post-v4-rescan' || cmd === 'sync-hashes' || cmd === 'recover-after-drop') {
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  if (cmd === 'recover-after-drop') {
    const s = computePatrolStats(baton.territory_map);
    console.log(
      `DROP_RECOVERY_COMPLETE: Replayed docs/patrol_checkpoints/*.json -> ${s.patrolledBlocks}/${s.totalBlocks} blocks intact (${s.unpatrolledBlocks} remaining).`
    );
    process.exit(0);
  }
}

if (cmd === 'mark-clean-baseline-verified') {
  const stats = computePatrolStats(baton.territory_map);
  const openCount =
    (baton.tier1_peon_queue || []).filter(isActiveCard).length +
    (baton.tier2_structural_queue || []).filter(isActiveCard).length +
    (baton.tier3_kingpin_queue || []).filter(isActiveCard).length;
  if (stats.unpatrolledBlocks > 0 || openCount > 0 || ratchetMismatches.length > 0) {
    console.error(
      `CANNOT_SEAL_BASELINE: unpatrolledBlocks=${stats.unpatrolledBlocks}, openCards=${openCount}, ratchetMismatches=${ratchetMismatches.length}.`
    );
    process.exit(1);
  }
  baton.clean_baseline_green_gate_verified = true;
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  console.log('CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT');
  process.exit(0);
}

if (cmd === 'issue-ticket') {
  const pending = [];
  for (const [relPath, entry] of Object.entries(baton.territory_map)) {
    for (const blk of entry.blocks) {
      if (!blk.patrolled) {
        pending.push({
          file: relPath,
          file_sha256: entry.sha256,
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
    baton.post_v4_initial_patrol_complete = true;
    baton.updated_at = new Date().toISOString();
    fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
    console.log('ALL_BLOCKS_PATROLLED: 0 unpatrolled blocks remain! Run `node scripts/fleet-relay.mjs status`.');
    process.exit(0);
  }
  const nextSeq = Number(baton.last_ticket_seq || 0) + 1;
  const paddedSeq = String(nextSeq).padStart(4, '0');
  const ticketRelPath = `docs/patrol_checkpoints/ticket_${paddedSeq}.json`;
  const nonce = crypto.randomBytes(8).toString('hex');
  baton.active_ticket = {
    ticket_seq: nextSeq,
    ticket_path: ticketRelPath,
    campaign_epoch: baton.campaign_epoch,
    nonce,
    issued_at: new Date().toISOString(),
    blocks: pending,
  };
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  console.log(
    `ISSUED_TICKET seq=${paddedSeq} nonce=${nonce} campaign_epoch=${baton.campaign_epoch}\n` +
      `WRITE CHECKPOINT VIA write_to_file TO: ${ticketRelPath}`
  );
  for (const b of pending) {
    console.log(`  - ${b.file} lines ${b.start_line}..${b.end_line} (block_index=${b.block_index}, sha256=${b.file_sha256})`);
  }
  process.exit(0);
}

if (cmd === 'checkin') {
  if (!baton.active_ticket || !baton.active_ticket.nonce) {
    console.error('CHECKIN_REJECTED: No active_ticket. Run `issue-ticket` first.');
    process.exit(1);
  }
  const expectedRel = baton.active_ticket.ticket_path;
  const expectedAbs = path.join(root, expectedRel);
  if (!fs.existsSync(expectedAbs)) {
    console.error(`CHECKIN_REJECTED: Missing durable checkpoint ${expectedRel} — write via write_to_file first!`);
    process.exit(1);
  }
  const sub = JSON.parse(fs.readFileSync(expectedAbs, 'utf8'));
  if (sub.nonce !== baton.active_ticket.nonce) {
    console.error(`CHECKIN_REJECTED: Nonce mismatch (expected ${baton.active_ticket.nonce}, got ${sub.nonce}).`);
    process.exit(1);
  }
  if (sub.campaign_epoch !== baton.campaign_epoch) {
    console.error(`CHECKIN_REJECTED: campaign_epoch mismatch (expected ${baton.campaign_epoch}, got ${sub.campaign_epoch}).`);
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
      const breakingInput = String(finding.breaking_input || '').trim();
      const summaryText = String(finding.summary || '').trim();
      if (!summaryText) continue;
      if (breakingInput.length < 12) {
        console.error(
          `CHECKIN_REJECTED (LEAVE-WORKING-CODE-ALONE GATE): Finding at ${reqBlk.file}:${finding.line} must include a concrete "breaking_input" (>= 12 chars).`
        );
        process.exit(1);
      }
      ingestFindingIntoQueues(baton, reqBlk.file, finding);
    }

    const targetBlk = baton.territory_map[reqBlk.file].blocks[reqBlk.block_index];
    targetBlk.patrolled = true;
    targetBlk.anchors = anchors;
    targetBlk.note = note;
  }

  baton.last_ticket_seq = baton.active_ticket.ticket_seq;
  baton.active_ticket = null;
  const postStats = computePatrolStats(baton.territory_map);
  if (postStats.unpatrolledBlocks === 0 && postStats.totalBlocks > 0) {
    baton.post_v4_initial_patrol_complete = true;
  }
  baton.updated_at = new Date().toISOString();
  fs.writeFileSync(batonPath, `${JSON.stringify(baton, null, 2)}\n`, 'utf8');
  console.log(
    `CHECKIN_ACCEPTED (DURABLE HOST CHECKPOINT ${expectedRel}): ${postStats.patrolledBlocks}/${postStats.totalBlocks} 400-line blocks patrolled (${postStats.unpatrolledBlocks} remaining).`
  );
  process.exit(0);
}

const stats = computePatrolStats(baton.territory_map);
const decision = decideActiveModel(baton, staleHashFiles, ratchetMismatches);
const t1 = (baton.tier1_peon_queue || []).filter(isActiveCard).length;
const t2 = (baton.tier2_structural_queue || []).filter(isActiveCard).length;
const t3 = (baton.tier3_kingpin_queue || []).filter(isActiveCard).length;

console.log('========================================================================');
console.log(`CAMPAIGN EPOCH  : ${baton.campaign_epoch} (tickets persisted=${baton.last_ticket_seq})`);
console.log(
  `POST-V4 PATROL  : ${stats.patrolledBlocks}/${stats.totalBlocks} 400-line blocks across ${stats.totalFiles} .rs files (${stats.totalLines} lines)`
);
console.log(
  `ACTIVE QUEUES   : Tier-1 Peons=${t1} | Tier-2 Structural=${t2} | Tier-3 Kingpin=${t3} | Ratchet Mismatches=${ratchetMismatches.length}`
);
if (decision.active_baton_model === 'CLEAN_ENGINE_BASELINE_RESTORED') {
  console.log('CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT');
} else {
  console.log(`ACTIVE RUNG ${decision.rung} HOLDER: ${decision.active_baton_model}`);
  console.log(`WHY: ${decision.reason}`);
  console.log(`INSTRUCTION: ${decision.stop_when}`);
  console.log(`HANDOFF BANNER WHEN THIS RUNG CLEARS: SHIFT COMPLETE — HAND OFF TO ${decision.active_baton_model}`);
}
console.log('========================================================================');

if (
  expectedModelArg &&
  !decision.active_baton_model.includes(expectedModelArg) &&
  decision.active_baton_model !== 'CLEAN_ENGINE_BASELINE_RESTORED'
) {
  console.error(
    `LANE MISMATCH: Active rung belongs to ${decision.active_baton_model}, not ${expectedModelArg}. Stop and hand off.`
  );
  process.exit(2);
}
