#!/usr/bin/env node
/**
 * 50-ms Pre-Flight GPUI Desktop Lint, Root-Clutter Sweep, and Twin-File Mirror Drift Watchdog.
 * Zero external dependencies (`node:fs`, `node:path`, `node:crypto`).
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const root = path.resolve(__dirname, '..');

const errors = [];
const driftNotes = [];

function sha256Text(text) {
  return crypto.createHash('sha256').update(text, 'utf8').digest('hex');
}

// 1. Root-directory stray artifact check (`./{`, `.wav`, `.tar.gz`, `.py`, `target`)
for (const entry of fs.readdirSync(root, { withFileTypes: true })) {
  const name = entry.name;
  if (
    name === '{' ||
    name === '}' ||
    name.endsWith('.py') ||
    name.endsWith('.ipynb') ||
    name.endsWith('.wav') ||
    name.endsWith('.tar.gz')
  ) {
    errors.push(`Stray or forbidden root artifact detected: ./${name}`);
  }
}

// 2. Byte-for-byte WHITEPAPER parity + GPUI embedded whitepaper test invariants
const wpRootPath = path.join(root, 'WHITEPAPER.md');
const wpDocsPath = path.join(root, 'docs', 'WHITEPAPER.md');
if (fs.existsSync(wpRootPath) && fs.existsSync(wpDocsPath)) {
  const wpRoot = fs.readFileSync(wpRootPath, 'utf8');
  const wpDocs = fs.readFileSync(wpDocsPath, 'utf8');
  if (wpRoot !== wpDocs) {
    errors.push('WHITEPAPER.md and docs/WHITEPAPER.md are not byte-identical');
  }
  if (!wpRoot.includes('10.5281/zenodo.25549024') || !wpRoot.includes('Laws 1–30')) {
    errors.push(
      'WHITEPAPER.md missing "10.5281/zenodo.25549024" or "Laws 1–30" required by help_about.rs unit tests'
    );
  }
}

// 3. desktop-ci.yml Clippy flag alignment check (core line 46 vs GPUI line 120)
const desktopCiPath = path.join(root, '.github', 'workflows', 'desktop-ci.yml');
let gpuiAllowsComplexArgs = false;
if (fs.existsSync(desktopCiPath)) {
  const ciText = fs.readFileSync(desktopCiPath, 'utf8');
  const gpuiClippyLine =
    ciText
      .split('\n')
      .find((l) => l.includes('cargo clippy') && l.includes('apps/spectracraft-gpui/Cargo.toml')) ||
    '';
  const requiredAllows = [
    '-A clippy::needless_range_loop',
    '-A clippy::too_many_arguments',
    '-A clippy::type_complexity',
    '-A clippy::if_same_then_else',
  ];
  const missingAllows = requiredAllows.filter((flag) => !gpuiClippyLine.includes(flag));
  if (missingAllows.length === 0) {
    gpuiAllowsComplexArgs = true;
  } else {
    driftNotes.push(
      `desktop-ci.yml GPUI clippy line omits core allowances: ${missingAllows.join(' ')}`
    );
  }
}

// 4. Static scan of apps/spectracraft-gpui/src/*.rs for non-test unwrap/expect & Clippy traps
const gpuiSrcDir = path.join(root, 'apps', 'spectracraft-gpui', 'src');
if (fs.existsSync(gpuiSrcDir)) {
  for (const fn of fs.readdirSync(gpuiSrcDir).filter((f) => f.endsWith('.rs')).sort()) {
    const full = path.join(gpuiSrcDir, fn);
    const raw = fs.readFileSync(full, 'utf8');
    const [prodPart, testPart = ''] = raw.split('#[cfg(test)]');
    const prodLines = prodPart.split('\n');
    prodLines.forEach((line, idx) => {
      const trimmed = line.trimStart();
      if (trimmed.startsWith('//')) return;
      if (trimmed.includes('.unwrap(') || trimmed.includes('.expect(')) {
        errors.push(`Production unwrap/expect in apps/spectracraft-gpui/src/${fn}:${idx + 1}`);
      }
    });

    if (!gpuiAllowsComplexArgs) {
      // Multi-line balanced-paren check for >7 function args without #[allow(clippy::too_many_arguments)]
      for (let i = 0; i < prodLines.length; i++) {
        if (/\bfn\s+[a-zA-Z0-9_]+/.test(prodLines[i]) && !prodLines[i].trimStart().startsWith('//')) {
          const chunk = prodLines.slice(i, Math.min(i + 50, prodLines.length)).join('\n');
          const p0 = chunk.indexOf('(');
          if (p0 === -1) continue;
          let depth = 0;
          let p1 = -1;
          for (let k = p0; k < chunk.length; k++) {
            if (chunk[k] === '(') depth++;
            else if (chunk[k] === ')') {
              depth--;
              if (depth === 0) {
                p1 = k;
                break;
              }
            }
          }
          if (p1 !== -1) {
            const argStr = chunk.slice(p0 + 1, p1);
            let d2 = 0;
            const args = [];
            let cur = '';
            for (const ch of argStr) {
              if ('(<[{'.includes(ch)) d2++;
              else if (')>]}'.includes(ch)) d2--;
              if (ch === ',' && d2 === 0) {
                if (cur.trim()) args.push(cur.trim());
                cur = '';
              } else {
                cur += ch;
              }
            }
            if (cur.trim()) args.push(cur.trim());
            const prev = prodLines.slice(Math.max(0, i - 6), i + 1).join('\n');
            if (args.length > 7 && !prev.includes('too_many_arguments')) {
              errors.push(
                `Un-allowed >7 args (${args.length}) in apps/spectracraft-gpui/src/${fn}:${i + 1}`
              );
            }
          }
        }
      }
    }

    if (/\blet\s+(knots|handles)\s*=\s*vec!\[/.test(testPart)) {
      errors.push(`clippy::useless_vec test literal in apps/spectracraft-gpui/src/${fn}`);
    }
  }
}

// 5. Twin-file mirror drift report (advisory notes for docs/CARBON_WORKSPACE_MAP.md)
const twinPairs = [
  ['llms.txt', 'docs/llms.txt'],
  ['llms-full.txt', 'docs/llms-full.txt'],
  [
    'crates/sc-reperform/src/scvec_v2_engine.rs',
    'research/spectracraft-causal-lab/src/scvec_v2_engine.rs',
  ],
  [
    'crates/sc-reperform/src/rosetta_v2_contract.rs',
    'research/spectracraft-causal-lab/src/rosetta_v2_contract.rs',
  ],
  [
    'crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs',
    'research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs',
  ],
  [
    'crates/sc-reperform/src/rosetta_swatches.rs',
    'research/spectracraft-causal-lab/src/rosetta_swatches.rs',
  ],
  [
    'crates/sc-reperform/src/four_layer_triangulation.rs',
    'research/spectracraft-causal-lab/src/four_layer_triangulation.rs',
  ],
  [
    'crates/sc-reperform/src/equal_depth_canvas.rs',
    'research/spectracraft-causal-lab/src/equal_depth_canvas.rs',
  ],
  [
    'crates/sc-reperform/src/soft_track_rerecorder.rs',
    'research/spectracraft-causal-lab/src/soft_track_rerecorder.rs',
  ],
  [
    'crates/sc-reperform/src/ingest_router.rs',
    'research/spectracraft-causal-lab/src/ingest_router.rs',
  ],
];

function normalizeDocsPrefix(rel, text) {
  if (!rel.endsWith('.txt')) return text;
  // Normalize intentional root vs docs/ relative link prefix differences in llms*.txt pairs.
  return text
    .replace(/\]\(\.\.\//g, '](')
    .replace(/\]\(docs\//g, '](')
    .replace(/`\.\.\/LICENSE`/g, '`LICENSE`');
}

for (const [aRel, bRel] of twinPairs) {
  const aFull = path.join(root, aRel);
  const bFull = path.join(root, bRel);
  if (fs.existsSync(aFull) && fs.existsSync(bFull)) {
    const aRaw = fs.readFileSync(aFull, 'utf8');
    const bRaw = fs.readFileSync(bFull, 'utf8');
    const aNorm = aRel.startsWith('llms') ? normalizeDocsPrefix(aRel, aRaw) : aRaw;
    const bNorm = bRel.startsWith('docs/llms') ? normalizeDocsPrefix(bRel, bRaw) : bRaw;
    if (sha256Text(aNorm) !== sha256Text(bNorm)) {
      const aLines = aRaw.split('\n').length;
      const bLines = bRaw.split('\n').length;
      driftNotes.push(`Twin divergence: ${aRel} (${aLines}L) != ${bRel} (${bLines}L)`);
    }
  }
}

// 6. Fast Track B (`research/spectracraft-causal-lab/src`) zero-unsafe/unwrap/expect guard
function scanTrackBSrc(dir, relPrefix = 'research/spectracraft-causal-lab/src') {
  if (!fs.existsSync(dir)) return;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    const rel = `${relPrefix}/${entry.name}`;
    if (entry.isDirectory()) {
      scanTrackBSrc(full, rel);
    } else if (entry.name.endsWith('.rs')) {
      const raw = fs.readFileSync(full, 'utf8');
      const [prodPart] = raw.split('#[cfg(test)]');
      prodPart.split('\n').forEach((line, idx) => {
        const trimmed = line.trimStart();
        if (trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*')) return;
        if (/\bunsafe\b/.test(trimmed) && !trimmed.includes('forbid(unsafe_code)')) {
          errors.push(`Forbidden unsafe token in ${rel}:${idx + 1}`);
        }
        if (trimmed.includes('.unwrap(') || trimmed.includes('.expect(')) {
          errors.push(`Production unwrap/expect in ${rel}:${idx + 1}`);
        }
      });
    }
  }
}
scanTrackBSrc(path.join(root, 'research', 'spectracraft-causal-lab', 'src'));

if (errors.length > 0) {
  console.error('GPUI & workspace hygiene pre-flight FAILED:');
  for (const e of errors) console.error(`  - ${e}`);
  process.exit(1);
}

console.log(
  `OK: GPUI pre-flight, root-clutter sweep, and WHITEPAPER parity verified (${driftNotes.length} advisory twin-drift notes).`
);
for (const note of driftNotes) {
  console.log(`  [twin-note] ${note}`);
}
