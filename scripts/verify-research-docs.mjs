#!/usr/bin/env node
/**
 * Repository-native governance, Zero-Python policy, STATE.json, MATH_SPEC.md, and MITNC-1.0 verifier.
 *
 * Verifies:
 *  - Canonical files (.agents/AGENTS.md, GEMINI.md <= 12 lines, STATE.json,
 *    docs/MATH_SPEC.md, LICENSE, CITATION.cff, .zenodo.json,
 *    ACOUSTIC_RESEARCH_CHARTER.md, EXPERIMENT_REGISTRY.json) exist and parse cleanly.
 *  - 100% PURE NATIVE RUST POLICY: Zero .py or .ipynb files anywhere in the repository
 *    (excluding .git, node_modules, target, and .aistudio platform logs) and zero
 *    python/python3 invocations in .github/workflows/*.yml.
 *  - Purged duplicate/context-rot files remain absent, and checkpoints/*.tar.gz remain shed.
 *  - Laws 1..24 + 7-Gate inequalities + Sherman-Morrison are present in docs/MATH_SPEC.md.
 *  - MITNC-1.0 (LicenseRef-MITNC-1.0) and canonical https://github.com/trip3980/spectracraft
 *    are enforced consistently.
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

const PURE_RUST_POLICY_RULE =
  '100% PURE NATIVE RUST POLICY: Zero Python (.py or .ipynb) scripts, wrappers, or python3 CI commands anywhere in this repository; all physics proofs, corpus audits, CLI subcommands, and public examples must be written in compiled Rust under MITNC-1.0.';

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

function scanZeroPythonFiles(dir, relPrefix = '') {
  const skipDirs = new Set(['.git', 'node_modules', 'target', '.aistudio']);
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (skipDirs.has(entry.name)) continue;
      scanZeroPythonFiles(
        path.join(dir, entry.name),
        relPrefix ? `${relPrefix}/${entry.name}` : entry.name
      );
    } else if (entry.name.endsWith('.py') || entry.name.endsWith('.ipynb')) {
      const rel = relPrefix ? `${relPrefix}/${entry.name}` : entry.name;
      errors.push(`Zero-Python policy violation (forbidden Python file): ${rel}`);
    }
  }
}

scanZeroPythonFiles(root);

const workflowsDir = path.join(root, '.github', 'workflows');
if (fs.existsSync(workflowsDir)) {
  for (const wf of fs.readdirSync(workflowsDir)) {
    if (!wf.endsWith('.yml') && !wf.endsWith('.yaml')) continue;
    const wfText = fs.readFileSync(path.join(workflowsDir, wf), 'utf8');
    if (/\bpython3?\b|\.py\b|\.ipynb\b/.test(wfText)) {
      errors.push(`Zero-Python CI violation in .github/workflows/${wf}: references python or .py`);
    }
  }
}

for (const purged of [
  'SPECTRACRAFT_BIBLE.md',
  'SPECTRACRAFT_SPEC.md',
  'GOOGLE_AI_STUDIO_PROMPT.md',
  'APPLY_INSTRUCTIONS.md',
  'GEMINI_AUDIO_INTEGRATION_SNIPPET.md',
  'AUDIT_PROGRESS.md',
  'docs/audio-integration/STATUS.json',
  'docs/audio-integration/RECALL.md',
  'docs/audio-integration/LIVING_ROADMAP.md',
]) {
  if (fs.existsSync(path.join(root, purged))) {
    errors.push(`Purged legacy/context-rot file must remain absent: ${purged}`);
  }
}

const checkpointsDir = path.join(root, 'checkpoints');
if (fs.existsSync(checkpointsDir)) {
  for (const entry of fs.readdirSync(checkpointsDir)) {
    if (entry.endsWith('.tar.gz')) {
      errors.push(`Heavy archive bundle in checkpoints/ must remain shed: checkpoints/${entry}`);
    }
  }
}

const agents = readText('.agents/AGENTS.md');
const geminiMd = readText('GEMINI.md');
const stateRaw = readText('STATE.json');
const mathSpec = readText('docs/MATH_SPEC.md');
const licenseText = readText('LICENSE');
const citationText = readText('CITATION.cff');
const zenodoRaw = readText('.zenodo.json');
const charter = readText('docs/research/ACOUSTIC_RESEARCH_CHARTER.md');
const registryRaw = readText('docs/research/EXPERIMENT_REGISTRY.json');

if (agents) {
  if (!agents.includes('TRUTH PRECEDENCE')) {
    errors.push('.agents/AGENTS.md missing TRUTH PRECEDENCE rule');
  }
  if (!agents.includes(PURE_RUST_POLICY_RULE)) {
    errors.push('.agents/AGENTS.md missing verbatim 100% PURE NATIVE RUST POLICY rule');
  }
  if (agents.includes('/root/.bun/install/cache')) {
    errors.push('.agents/AGENTS.md must use non-root "$HOME/.bun/install/cache"');
  }
  if (!agents.includes('MITNC-1.0')) {
    errors.push('.agents/AGENTS.md missing canonical MITNC-1.0 license rule');
  }
}

if (geminiMd) {
  const lineCount = geminiMd.replace(/\n$/, '').split('\n').length;
  if (lineCount > 12) {
    errors.push(`GEMINI.md must remain <= 12 lines (found ${lineCount})`);
  }
  if (!geminiMd.includes(PURE_RUST_POLICY_RULE)) {
    errors.push('GEMINI.md missing verbatim 100% PURE NATIVE RUST POLICY rule');
  }
  for (const requiredPtr of ['.agents/AGENTS.md', 'STATE.json', 'docs/MATH_SPEC.md']) {
    if (!geminiMd.includes(requiredPtr)) {
      errors.push(`GEMINI.md missing canonical pointer to ${requiredPtr}`);
    }
  }
  for (const staleRef of [
    'AUDIT_PROGRESS.md',
    'RECALL.md',
    'STATUS.json',
    'LIVING_ROADMAP.md',
    'docs/bible',
    '/tmp/spectracraft-target',
    'CARGO_BUILD_JOBS=2',
  ]) {
    if (geminiMd.includes(staleRef)) {
      errors.push(`GEMINI.md contains stale reference: ${staleRef}`);
    }
  }
}

if (licenseText) {
  if (!licenseText.includes('MIT + NO CLAUDE License (MITNC-1.0)')) {
    errors.push('LICENSE missing MIT + NO CLAUDE License (MITNC-1.0) title');
  }
  if (!licenseText.includes('SPDX-License-Identifier: LicenseRef-MITNC-1.0')) {
    errors.push('LICENSE missing SPDX-License-Identifier: LicenseRef-MITNC-1.0');
  }
}

if (citationText) {
  if (!citationText.includes('LicenseRef-MITNC-1.0')) {
    errors.push('CITATION.cff must declare license: "LicenseRef-MITNC-1.0"');
  }
  if (!citationText.includes('https://github.com/trip3980/spectracraft')) {
    errors.push('CITATION.cff missing canonical https://github.com/trip3980/spectracraft URL');
  }
}

if (zenodoRaw) {
  try {
    const zen = JSON.parse(zenodoRaw);
    if (zen.license === 'Apache-2.0') {
      errors.push('.zenodo.json still lists Apache-2.0');
    }
  } catch (err) {
    errors.push(`.zenodo.json invalid JSON: ${err.message}`);
  }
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
  console.error('Research, governance & Zero-Python verification FAILED:');
  for (const e of errors) {
    console.error(`  - ${e}`);
  }
  process.exit(1);
}

console.log(
  `OK: verified Zero-Python policy (0 .py/.ipynb files, 0 python CI steps), .agents/AGENTS.md, GEMINI.md (<=12 lines), STATE.json, docs/MATH_SPEC.md (Laws 1-24 + 7 Gates), MITNC-1.0 LICENSE, charter, and EXPERIMENT_REGISTRY.json (${registryCount} entries).`
);
