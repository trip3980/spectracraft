#!/usr/bin/env node
/**
 * Lightweight repository-native research & governance document verifier (B10).
 *
 * Checks:
 *  - Mandatory files exist and are non-empty.
 *  - Bible permanent principles B1..B11 are present and unique in SPECTRACRAFT_BIBLE.md.
 *  - No stale fixed "70/70" startup instruction remains in GEMINI.md or Bible SC-CRAFT-02.
 *  - JSON registries parse cleanly and contain unique IDs.
 *  - Relative markdown links inside newly governed research/startup docs resolve on disk.
 *  - Cross-file checkpoint references agree (STATUS.json <-> RECALL.md <-> Charter <-> Registry).
 *  - No duplicate roadmap RD-RESEARCH-* headings in LIVING_ROADMAP.md.
 *
 * Usage:
 *   node scripts/verify-research-docs.mjs [--root <DIR>]
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const defaultRoot = path.resolve(__dirname, '..');

let root = defaultRoot;
const rootIdx = process.argv.indexOf('--root');
if (rootIdx !== -1) {
  const arg = process.argv[rootIdx + 1];
  if (!arg) {
    console.error('Missing directory after --root');
    process.exit(1);
  }
  root = path.resolve(arg);
}

const errors = [];

function readText(rel) {
  const full = path.join(root, rel);
  if (!fs.existsSync(full)) {
    errors.push(`Missing required file: ${rel}`);
    return null;
  }
  return fs.readFileSync(full, 'utf8');
}

function checkUniqueMatches(text, regex, label) {
  const counts = new Map();
  let m;
  while ((m = regex.exec(text)) !== null) {
    const key = m[1];
    counts.set(key, (counts.get(key) || 0) + 1);
  }
  for (const [key, count] of counts.entries()) {
    if (count > 1) {
      errors.push(`Duplicate ${label}: ${key} (${count} occurrences)`);
    }
  }
  return counts;
}

function checkLocalMarkdownLinks(rel, text) {
  const baseDir = path.dirname(path.join(root, rel));
  // Strip fenced code blocks to avoid false matches in shell/JSON examples.
  const stripped = text.replace(/```[\s\S]*?```/g, '');
  const linkRe = /\[[^\]]+\]\(([^)#]+)(?:#[^)]*)?\)/g;
  let m;
  while ((m = linkRe.exec(stripped)) !== null) {
    const target = m[1].trim();
    if (!target || /^(https?:|mailto:|data:)/i.test(target)) continue;
    const resolved = path.resolve(baseDir, target);
    if (!fs.existsSync(resolved)) {
      errors.push(`Broken relative link in ${rel}: ${target}`);
    }
  }
}

const bible = readText('SPECTRACRAFT_BIBLE.md');
const spec = readText('SPECTRACRAFT_SPEC.md');
const gemini = readText('GEMINI.md');
const charter = readText('docs/research/ACOUSTIC_RESEARCH_CHARTER.md');
const registryRaw = readText('docs/research/EXPERIMENT_REGISTRY.json');
const roadmap = readText('docs/audio-integration/LIVING_ROADMAP.md');
const prb = readText('docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md');
const vmat = readText('docs/audio-integration/VERIFICATION_MATRIX.md');
const statusRaw = readText('docs/audio-integration/STATUS.json');
const recall = readText('docs/audio-integration/RECALL.md');
const audit = readText('AUDIT_PROGRESS.md');
const bibleV2 = readText('docs/bible/01_SPECTRACRAFT_BIBLE.md');
const mathV2 = readText('docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md');
const ledgerV2 = readText('docs/bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md');

const requiredBibleV2Refs = [
  '01_SPECTRACRAFT_BIBLE.md',
  '02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md',
  '03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md',
];
if (bibleV2 && !bibleV2.includes('Dual-Track Isolation Law')) {
  errors.push('docs/bible/01_SPECTRACRAFT_BIBLE.md missing Dual-Track Isolation Law heading');
}
if (mathV2 && !mathV2.includes('Sherman–Morrison')) {
  errors.push('docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md missing Sherman–Morrison solver');
}
if (ledgerV2 && !ledgerV2.includes('Milestone M5')) {
  errors.push('docs/bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md missing Milestone M5');
}
for (const [label, txt] of [
  ['SPECTRACRAFT_BIBLE.md', bible],
  ['GEMINI.md', gemini],
  ['RECALL.md', recall],
  ['LIVING_ROADMAP.md', roadmap],
  ['AUDIT_PROGRESS.md', audit],
  ['STATUS.json', statusRaw],
]) {
  if (!txt) continue;
  for (const ref of requiredBibleV2Refs) {
    if (!txt.includes(ref)) {
      errors.push(`${label} missing docs/bible v2.0 cross-reference: ${ref}`);
    }
  }
}

if (bible) {
  if (!bible.includes('### Permanent Research and Reconstruction Principles (`B1`–`B11`)')) {
    errors.push('SPECTRACRAFT_BIBLE.md missing Section 14 B1-B11 heading');
  }
  const bCounts = checkUniqueMatches(bible, /\|\s*\*\*`(B(?:1[01]|[1-9]))`\*\*\s*\|/g, 'Bible principle row');
  for (let i = 1; i <= 11; i++) {
    const id = `B${i}`;
    if (!bCounts.has(id)) {
      errors.push(`SPECTRACRAFT_BIBLE.md missing permanent principle row ${id}`);
    }
  }
  const craft02Line = bible.split('\n').find((l) => l.includes('Permanent 10-Point GitHub Comparison Requirement')) || '';
  if (craft02Line.includes('70/70')) {
    errors.push('SPECTRACRAFT_BIBLE.md SC-CRAFT-02 still contains stale fixed 70/70 wording');
  }
  if (!bible.includes('docs/research/ACOUSTIC_RESEARCH_CHARTER.md')) {
    errors.push('SPECTRACRAFT_BIBLE.md missing link to docs/research/ACOUSTIC_RESEARCH_CHARTER.md');
  }
  if (!bible.includes('docs/research/EXPERIMENT_REGISTRY.json')) {
    errors.push('SPECTRACRAFT_BIBLE.md missing link to docs/research/EXPERIMENT_REGISTRY.json');
  }
}

if (spec) {
  if (!spec.includes('### Research Boundaries and Permanent Principles Reconciliation (`B1`–`B11`)')) {
    errors.push('SPECTRACRAFT_SPEC.md missing B1-B11 reconciliation subsection');
  }
  if (!spec.includes('RD-RESEARCH-004') || !spec.includes('RD-RESEARCH-005')) {
    errors.push('SPECTRACRAFT_SPEC.md missing research requirement markers for Prediction/Creation');
  }
}

if (gemini) {
  const rule7 = gemini.split('\n').find((l) => l.startsWith('7. ')) || '';
  if (rule7.includes('70/70')) {
    errors.push('GEMINI.md Rule 7 still contains stale fixed 70/70 wording');
  }
  for (const needle of [
    'B1',
    'B11',
    'ACOUSTIC_RESEARCH_CHARTER.md',
    'EXPERIMENT_REGISTRY.json',
    'STATUS.json',
    'RECALL.md',
    'verify-research-docs.mjs',
  ]) {
    if (!gemini.includes(needle)) {
      errors.push(`GEMINI.md missing startup/continuity reference: ${needle}`);
    }
  }
}

if (charter) {
  for (const needle of [
    'Reconstruction',
    'Prediction',
    'Creation',
    'Render the stroke, not the pixels.',
    'tinysol_violin_g3_mf',
    'rev23-real-first-attempt-rev22.json',
    'rev23-pamies-vila-kinematics.json',
    'ZulfadhliM/electric-guitar-samples',
    'Deterministic Acoustic Reconstruction Through Adaptive Harmonic Evolution',
  ]) {
    if (!charter.includes(needle)) {
      errors.push(`ACOUSTIC_RESEARCH_CHARTER.md missing mandatory section/marker: ${needle}`);
    }
  }
  checkLocalMarkdownLinks('docs/research/ACOUSTIC_RESEARCH_CHARTER.md', charter);
}

let registry = null;
if (registryRaw) {
  try {
    registry = JSON.parse(registryRaw);
    if (!Array.isArray(registry.experiments) || registry.experiments.length === 0) {
      errors.push('EXPERIMENT_REGISTRY.json must have a non-empty experiments array');
    } else {
      const seen = new Set();
      for (const exp of registry.experiments) {
        if (!exp.id || seen.has(exp.id)) {
          errors.push(`EXPERIMENT_REGISTRY.json duplicate or missing experiment id: ${exp.id}`);
        }
        seen.add(exp.id);
      }
      if (!seen.has('EXP-REV23-BLIND-BUNDLE-REPLAY')) {
        errors.push('EXPERIMENT_REGISTRY.json missing active EXP-REV23-BLIND-BUNDLE-REPLAY entry');
      }
      if (!seen.has('EXP-V18-HUMAN-LISTENING')) {
        errors.push('EXPERIMENT_REGISTRY.json missing EXP-V18-HUMAN-LISTENING entry');
      }
    }
  } catch (err) {
    errors.push(`EXPERIMENT_REGISTRY.json invalid JSON: ${err.message}`);
  }
}

if (roadmap) {
  const rdCounts = checkUniqueMatches(roadmap, /^#### `(RD-RESEARCH-\d{3})`/gm, 'LIVING_ROADMAP research ID');
  for (let i = 1; i <= 6; i++) {
    const id = `RD-RESEARCH-00${i}`;
    if (!rdCounts.has(id)) {
      errors.push(`LIVING_ROADMAP.md missing research task ${id}`);
    }
  }
}

if (prb && !prb.includes('B1') && !prb.includes('B11')) {
  errors.push('PROTECTED_REGRESSION_REGISTRY.md missing B1-B11 linkage');
}
if (vmat && !vmat.includes('B1') && !vmat.includes('B11')) {
  errors.push('VERIFICATION_MATRIX.md missing B1-B11 linkage');
}

let status = null;
if (statusRaw) {
  try {
    status = JSON.parse(statusRaw);
    if (typeof status.record_revision !== 'number') {
      errors.push('STATUS.json missing numeric record_revision');
    }
    if (!status.research_continuity || !status.research_continuity.charter) {
      errors.push('STATUS.json missing research_continuity.charter pointer');
    } else if (!fs.existsSync(path.join(root, status.research_continuity.charter))) {
      errors.push(`STATUS.json research_continuity.charter missing on disk: ${status.research_continuity.charter}`);
    }
    if (!status.research_continuity || !status.research_continuity.experiment_registry) {
      errors.push('STATUS.json missing research_continuity.experiment_registry pointer');
    } else if (!fs.existsSync(path.join(root, status.research_continuity.experiment_registry))) {
      errors.push(`STATUS.json research_continuity.experiment_registry missing on disk: ${status.research_continuity.experiment_registry}`);
    }
    if (status.research_continuity && Array.isArray(status.research_continuity.bible_v2_docs)) {
      for (const rel of status.research_continuity.bible_v2_docs) {
        if (!fs.existsSync(path.join(root, rel))) {
          errors.push(`STATUS.json research_continuity.bible_v2_docs missing on disk: ${rel}`);
        }
      }
    }
  } catch (err) {
    errors.push(`STATUS.json invalid JSON: ${err.message}`);
  }
}

if (recall) {
  for (const needle of ['ACOUSTIC_RESEARCH_CHARTER.md', 'EXPERIMENT_REGISTRY.json', 'B1', 'B11']) {
    if (!recall.includes(needle)) {
      errors.push(`RECALL.md missing research continuity reference: ${needle}`);
    }
  }
  if (status && status.record_revision != null) {
    const revLine = `record_revision: ${status.record_revision}`;
    const revHeader = `Record revision: ${status.record_revision}`;
    if (!recall.includes(revLine) && !recall.includes(revHeader)) {
      errors.push(`RECALL.md does not reference STATUS.json record_revision ${status.record_revision}`);
    }
  }
}

if (audit && !audit.includes('ACOUSTIC_RESEARCH_CHARTER.md')) {
  errors.push('AUDIT_PROGRESS.md missing reference to ACOUSTIC_RESEARCH_CHARTER.md');
}

if (errors.length > 0) {
  console.error('Research & governance document verification FAILED:');
  for (const e of errors) {
    console.error(`  - ${e}`);
  }
  process.exit(1);
}

console.log(
  `OK: verified B1-B11, docs/bible v2.0 (01..03), charter, EXPERIMENT_REGISTRY.json (${registry.experiments.length} entries), RD-RESEARCH-001..006, STATUS/RECALL rev ${status.record_revision}, and local links.`
);
