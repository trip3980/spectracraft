#!/usr/bin/env node
/**
 * Thin CLI wrapper around the authoritative Rust coverage-matrix generator:
 * `vectracraft-qa generate-coverage-matrix <manifest.json> <coverage-matrix.json>`
 *
 * Zero capability mapping, pitch-range bounds, or acoustic-bandwidth rules live in JS:
 * every field is produced directly from `vectracraft_mono::reperform::describe_source_capability`
 * and `vectracraft_mono::studio_catalog`.
 */

import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');
const manifestPath = path.join(
  repoRoot,
  'vectracraft-mono',
  'source-qualification',
  'manifest.json',
);
const outPath = path.join(
  repoRoot,
  'vectracraft-mono',
  'source-qualification',
  'coverage-matrix.json',
);

const cargoBin = process.env.CARGO || 'cargo';
const stdout = execFileSync(
  cargoBin,
  [
    'run',
    '--locked',
    '-p',
    'vectracraft-mono',
    '--bin',
    'vectracraft-qa',
    '--',
    'generate-coverage-matrix',
    manifestPath,
    outPath,
  ],
  {
    cwd: repoRoot,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  },
);

const summary = JSON.parse(stdout.trim());
console.log(
  `Generated ${path.relative(repoRoot, outPath)} via Rust vectracraft-qa: ` +
    `${summary.source_count} sources, ${summary.display_family_count} families, ` +
    `${summary.renderer_class_count} renderer classes, ${summary.capability_class_count} capability classes ` +
    `(sha256=${summary.sha256}).`,
);
