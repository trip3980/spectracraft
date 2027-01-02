#!/usr/bin/env node
/**
 * Repository-native governance, Zero-Python policy, STATE.json, MATH_SPEC.md, and VCSAL-1.0 verifier.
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
 *  - VCSAL-1.0 (LicenseRef-VectraCraft-Source-Available-1.0) and canonical https://github.com/trip3980/vectracraft-vx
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
  '100% PURE NATIVE RUST POLICY: Zero Python (.py or .ipynb) scripts, wrappers, or python3 CI commands anywhere in this repository; all physics proofs, corpus audits, CLI subcommands, and public examples must be written in compiled Rust under VCSAL-1.0.';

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
  const skipDirs = new Set(['.git', 'node_modules', 'target', '.aistudio', '.playwright-cli']);
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const rel = relPrefix ? `${relPrefix}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      if (skipDirs.has(entry.name) || rel === 'public/assets/aistudio') continue;
      scanZeroPythonFiles(path.join(dir, entry.name), rel);
    } else if (entry.name.endsWith('.py') || entry.name.endsWith('.ipynb')) {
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
  'VECTRACRAFT_BIBLE.md',
  'VECTRACRAFT_SPEC.md',
  'GOOGLE_AI_STUDIO_PROMPT.md',
  'APPLY_INSTRUCTIONS.md',
  'GEMINI_AUDIO_INTEGRATION_SNIPPET.md',
  'AUDIT_PROGRESS.md',
  'docs/audio-integration/STATUS.json',
  'docs/audio-integration/RECALL.md',
  'docs/audio-integration/LIVING_ROADMAP.md',
  '.agents/skills',
  'skills-lock.json',
  'docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md',
  'docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md',
  'docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md',
  'docs/CARBON_HANDOFF_BRIEF.md',
  'craft-rig/VX_PREFIX_MIGRATION.json',
  'docs/checkpoints/checkpoint6',
  'docs/checkpoints/checkpoint7',
  'docs/checkpoints/checkpoint8',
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
    if (entry.startsWith('recovery-rev') || /^checkpoint[678][a-z]?-/.test(entry)) {
      errors.push(`Superseded checkpoint6..8/recovery stub must remain swept: checkpoints/${entry}`);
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
  if (!agents.includes('VCSAL-1.0')) {
    errors.push('.agents/AGENTS.md missing canonical VCSAL-1.0 license rule');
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
    '/tmp/vectracraft-target',
    'CARGO_BUILD_JOBS=2',
  ]) {
    if (geminiMd.includes(staleRef)) {
      errors.push(`GEMINI.md contains stale reference: ${staleRef}`);
    }
  }
}

if (licenseText) {
  if (!licenseText.includes('VectraCraft & VectraCraft VX (Vector Exchange) Source-Available & Creator License (VCSAL-1.0)')) {
    errors.push('LICENSE missing VectraCraft & VectraCraft VX (Vector Exchange) Source-Available & Creator License (VCSAL-1.0) title');
  }
  if (!licenseText.includes('SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0')) {
    errors.push('LICENSE missing SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0');
  }
}

if (citationText) {
  if (!citationText.includes('LicenseRef-VectraCraft-Source-Available-1.0')) {
    errors.push('CITATION.cff must declare license: "LicenseRef-VectraCraft-Source-Available-1.0"');
  }
  if (!citationText.includes('https://github.com/trip3980/vectracraft-vx')) {
    errors.push('CITATION.cff missing canonical https://github.com/trip3980/vectracraft-vx URL');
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

// 7. Zero Legacy Pre-Rebrand Identifiers & Complete VCSAL-1.0 + Polar + Export Governance
const FORBIDDEN_LEGACY_BRAND = 'spectra' + 'craft';
function scanZeroLegacyIdentifiers(dir, relPrefix = '') {
  const skipDirs = new Set(['.git', 'node_modules', 'target', '.aistudio', '.playwright-cli']);
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const rel = relPrefix ? `${relPrefix}/${entry.name}` : entry.name;
    if (rel === 'public/assets/aistudio') continue;
    if (entry.name.toLowerCase().includes(FORBIDDEN_LEGACY_BRAND)) {
      errors.push(`Zero-legacy brand violation in path name: ${rel}`);
    }
    if (entry.isDirectory()) {
      if (skipDirs.has(entry.name)) continue;
      scanZeroLegacyIdentifiers(path.join(dir, entry.name), rel);
    } else {
      const buf = fs.readFileSync(path.join(dir, entry.name));
      if (buf.includes(0)) continue;
      const txt = buf.toString('utf8');
      if (txt.toLowerCase().includes(FORBIDDEN_LEGACY_BRAND)) {
        errors.push(`Zero-legacy brand violation inside file: ${rel}`);
      }
    }
  }
}
scanZeroLegacyIdentifiers(root);

const commercialDoc = readText('LICENSE-COMMERCIAL.md');
const priorArtDoc = readText('PRIOR_ART_AND_INNOVATION_LEDGER.md');
const contributingDoc = readText('CONTRIBUTING.md');
const whitepaperText = readText('WHITEPAPER.md');

if (licenseText) {
  for (const requiredClause of [
    'SCOPE OF THE WORK',
    'FREE HUMAN CREATOR',
    'CREATOR OUTPUT ROYALTY-FREE SOVEREIGNTY',
    'MP3-GRADE OPEN FILE FREEDOM',
    'ALWAYS-GREEN INTENTIONAL FRICTION',
    'PEACE-TREATY COVENANT',
    'DOWNSTREAM COMMERCIAL INFRASTRUCTURE, CLOUD PIPELINE, AND OEM SDK BOUNDARY',
    'Derivative Work',
    'cross-language translation or port',
    "ARM'S-LENGTH INDEPENDENCE AND NO JOINT OWNERSHIP",
    '17 U.S.C. Section 103(b)',
    'competing audio\n       codec',
    'polyphonic stem-separation model',
    'NO CLAUDE EXCLUSION AND RESERVATION OF RIGHTS',
    'U.S. EXPORT, SANCTIONS, AND DEFENSE END-USE COMPLIANCE',
    '15 CFR 744.21',
    'DEFEND, INDEMNIFY, AND HOLD HARMLESS',
    'PERMANENTLY BARRED',
    'National Arbitration and Mediation',
  ]) {
    if (!licenseText.includes(requiredClause)) {
      errors.push(`LICENSE missing mandatory VCSAL-1.0 clause: ${requiredClause}`);
    }
  }
}
if (commercialDoc) {
  for (const needle of [
    'polar.sh',
    'VX1-INDIE',
    'VX1-PIPE',
    'VX1-ENTERPRISE',
    'VECTRACRAFT_VX_LICENSE_KEY',
    '17 U.S.C.',
    '--accept-eula',
    'No Rebranding or Competing SDK Redistribution',
  ]) {
    if (!commercialDoc.includes(needle)) {
      errors.push(`LICENSE-COMMERCIAL.md missing required token: ${needle}`);
    }
  }
}
if (priorArtDoc) {
  for (const needle of [
    'Volume I',
    'Volume II',
    'Volume III',
    'Volume IV',
    'Volume V',
    'vx_license_and_provenance.rs',
    'vx_stem_attribution_foundation.rs',
    'PassthroughObservationalFoundation',
    '17 U.S.C.',
  ]) {
    if (!priorArtDoc.includes(needle)) {
      errors.push(`PRIOR_ART_AND_INNOVATION_LEDGER.md missing required section/token: ${needle}`);
    }
  }
}
if (contributingDoc && !contributingDoc.includes('Closed External Pull Requests')) {
  errors.push('CONTRIBUTING.md missing open-inspection / closed-contribution copyright policy');
}
if (whitepaperText && whitepaperText.includes('MIT OR Apache-2.0')) {
  errors.push('WHITEPAPER.md still advertises MIT OR Apache-2.0 on first-party crates');
}
if (mathSpec && mathSpec.includes('MIT OR Apache-2.0')) {
  errors.push('docs/MATH_SPEC.md still advertises MIT OR Apache-2.0 on first-party crates');
}

if (errors.length > 0) {
  console.error('Research, governance & Zero-Python verification FAILED:');
  for (const e of errors) {
    console.error(`  - ${e}`);
  }
  process.exit(1);
}

console.log(
  `OK: verified Zero-Python policy (0 .py/.ipynb files, 0 python CI steps), .agents/AGENTS.md, GEMINI.md (<=12 lines), STATE.json, docs/MATH_SPEC.md (Laws 1-24 + 7 Gates), VCSAL-1.0 LICENSE, charter, and EXPERIMENT_REGISTRY.json (${registryCount} entries).`
);
