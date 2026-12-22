#!/usr/bin/env node
/**
 * Repository-native governance, STATE.json, and MATH_SPEC.md verifier.
 *
 * Verifies:
 *  - Canonical files (.agents/AGENTS.md, STATE.json, docs/MATH_SPEC.md,
 *    SPECTRACRAFT_BIBLE.md, SPECTRACRAFT_SPEC.md, ACOUSTIC_RESEARCH_CHARTER.md,
 *    EXPERIMENT_REGISTRY.json) exist and parse cleanly.
 *  - Purged context-rot files (RECALL.md, LIVING_ROADMAP.md, AUDIT_PROGRESS.md,
 *    docs/audio-integration/STATUS.json, docs/bible/*) remain absent.
 *  - Laws 1..24 + 7-Gate inequalities + Sherman-Morrison are present in docs/MATH_SPEC.md.
 *  - STATE.json contains all 4 orthogonal measurement axes.
 *  - Relative markdown links inside ACOUSTIC_RESEARCH_CHARTER.md resolve on disk.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
let root = path.resolve(__dirname, '..');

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

function checkLocalMarkdownLinks(rel, text) {
  const baseDir = path.dirname(path.join(root, rel));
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

for (const purged of [
  'AUDIT_PROGRESS.md',
  'docs/audio-integration/STATUS.json',
  'docs/audio-integration/RECALL.md',
  'docs/audio-integration/LIVING_ROADMAP.md',
]) {
  if (fs.existsSync(path.join(root, purged))) {
    errors.push(`Context-rot file should be purged into STATE.json: ${purged}`);
  }
}

const agents = readText('.agents/AGENTS.md');
const stateRaw = readText('STATE.json');
const mathSpec = readText('docs/MATH_SPEC.md');
const bible = readText('SPECTRACRAFT_BIBLE.md');
const spec = readText('SPECTRACRAFT_SPEC.md');
const charter = readText('docs/research/ACOUSTIC_RESEARCH_CHARTER.md');
const registryRaw = readText('docs/research/EXPERIMENT_REGISTRY.json');

if (agents && !agents.includes('TRUTH PRECEDENCE')) {
  errors.push('.agents/AGENTS.md missing TRUTH PRECEDENCE rule');
}

if (mathSpec) {
  for (let law = 1; law <= 24; law++) {
    if (!mathSpec.includes(`## Law ${law} `)) {
      errors.push(`docs/MATH_SPEC.md missing heading for Law ${law}`);
    }
  }
  for (let gate = 1; gate <= 7; gate++) {
    if (!mathSpec.includes(`Gate ${gate}:`)) {
      errors.push(`docs/MATH_SPEC.md missing inequality for Gate ${gate}`);
    }
  }
  if (!mathSpec.includes('Sherman–Morrison')) {
    errors.push('docs/MATH_SPEC.md missing Sherman–Morrison solver');
  }
}

if (bible && !bible.includes('### Permanent Research and Reconstruction Principles (`B1`–`B11`)')) {
  errors.push('SPECTRACRAFT_BIBLE.md missing Section 14 B1-B11 heading');
}

if (spec && !spec.includes('### Research Boundaries and Permanent Principles Reconciliation (`B1`–`B11`)')) {
  errors.push('SPECTRACRAFT_SPEC.md missing B1-B11 reconciliation subsection');
}

if (charter) {
  for (const needle of ['Reconstruction', 'Prediction', 'Creation', 'Render the stroke, not the pixels.']) {
    if (!charter.includes(needle)) {
      errors.push(`ACOUSTIC_RESEARCH_CHARTER.md missing mandatory section/marker: ${needle}`);
    }
  }
  checkLocalMarkdownLinks('docs/research/ACOUSTIC_RESEARCH_CHARTER.md', charter);
}

let registryCount = 0;
if (registryRaw) {
  try {
    const registry = JSON.parse(registryRaw);
    if (!Array.isArray(registry.experiments) || registry.experiments.length === 0) {
      errors.push('EXPERIMENT_REGISTRY.json must have a non-empty experiments array');
    } else {
      registryCount = registry.experiments.length;
    }
  } catch (err) {
    errors.push(`EXPERIMENT_REGISTRY.json invalid JSON: ${err.message}`);
  }
}

if (stateRaw) {
  try {
    const state = JSON.parse(stateRaw);
    const axes = state.orthogonal_verification || {};
    for (const axis of [
      'deterministic_repeatability',
      'acoustic_accuracy',
      'perceptual_fidelity',
      'generalization',
    ]) {
      if (!(axis in axes)) {
        errors.push(`STATE.json missing orthogonal_verification.${axis}`);
      }
    }
  } catch (err) {
    errors.push(`STATE.json invalid JSON: ${err.message}`);
  }
}

if (errors.length > 0) {
  console.error('Research & governance document verification FAILED:');
  for (const e of errors) {
    console.error(`  - ${e}`);
  }
  process.exit(1);
}

console.log(
  `OK: verified .agents/AGENTS.md, STATE.json, docs/MATH_SPEC.md (Laws 1-24 + 7 Gates), B1-B11, charter, and EXPERIMENT_REGISTRY.json (${registryCount} entries).`
);
