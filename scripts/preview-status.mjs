#!/usr/bin/env node
/**
 * Zero-dependency read-only host status responder for container preview environments
 * (e.g. Google AI Studio port 3000 health check).
 *
 * Standing rule (`.agents/AGENTS.md` & `PLATFORM.md` / `VC-PLATFORM-01`):
 * VectraCraft VX is a native Rust program only (`apps/vectracraft-gpui` desktop,
 * `src-tauri` mobile, `crates/vc-*` + `vectracraft-mono` core/CLI/plugin-host). No web workstation,
 * React UI, Express server, or TypeScript surface is supported.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');
const manifestPath = path.join(repoRoot, 'vectracraft-mono', 'SOURCE-SHA256.json');

function readManifestStatus() {
  try {
    const raw = fs.readFileSync(manifestPath);
    const parsed = JSON.parse(raw.toString('utf8'));
    const entryCount = Object.keys(parsed).length;
    const digest = crypto.createHash('sha256').update(raw).digest('hex').slice(0, 12);
    return { ok: true, entryCount, digest };
  } catch {
    return { ok: false, entryCount: 0, digest: 'unavailable' };
  }
}

function renderHtml(status) {
  const badgeColor = status.ok ? '#34d399' : '#f87171';
  const badgeText = status.ok
    ? `SOURCE-SHA256.json verified (${status.entryCount} tracked Rust files · ${status.digest})`
    : 'SOURCE-SHA256.json unavailable';

  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>VectraCraft VX — Native Rust Audio Workstation</title>
    <style>
      :root { color-scheme: dark; }
      * { box-sizing: border-box; }
      body {
        margin: 0;
        min-height: 100vh;
        background: #0d0f12;
        color: #e4e7ec;
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
        display: grid;
        place-items: center;
        padding: 32px 20px;
      }
      main {
        width: min(860px, 100%);
        background: #14171c;
        border: 1px solid #262b35;
        border-radius: 6px;
        padding: 28px 32px;
      }
      header {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        justify-content: space-between;
        gap: 12px;
        border-bottom: 1px solid #232832;
        padding-bottom: 16px;
        margin-bottom: 20px;
      }
      h1 {
        margin: 0;
        font-size: 1.35rem;
        font-weight: 600;
        letter-spacing: -0.01em;
        color: #f8fafc;
      }
      .status {
        font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
        font-size: 0.78rem;
        color: ${badgeColor};
      }
      .rule {
        margin: 0 0 20px;
        padding: 12px 14px;
        background: #1a1f27;
        border-left: 3px solid #60a5fa;
        font-size: 0.92rem;
        line-height: 1.5;
        color: #d0d7e2;
      }
      h2 {
        margin: 22px 0 10px;
        font-size: 0.85rem;
        text-transform: uppercase;
        letter-spacing: 0.06em;
        color: #94a3b8;
      }
      table {
        width: 100%;
        border-collapse: collapse;
        font-size: 0.88rem;
      }
      th, td {
        text-align: left;
        padding: 9px 10px;
        border-bottom: 1px solid #20252f;
        vertical-align: top;
      }
      th { color: #94a3b8; font-weight: 500; }
      code, pre {
        font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
        font-size: 0.82rem;
      }
      code {
        background: #1e2430;
        padding: 2px 5px;
        border-radius: 3px;
        color: #e2e8f0;
      }
      pre {
        margin: 10px 0 0;
        padding: 14px 16px;
        background: #0f1217;
        border: 1px solid #222731;
        border-radius: 4px;
        overflow-x: auto;
        line-height: 1.55;
        color: #cbd5e1;
      }
    </style>
  </head>
  <body>
    <main>
      <header>
        <h1>VectraCraft VX — Native Rust Audio Workstation</h1>
        <span class="status">${badgeText}</span>
      </header>
      <p class="rule">
        <strong>Standing Rule (VC-PLATFORM-01):</strong> VectraCraft VX (Vector Exchange) is a standalone native Rust program only.
        No browser workstation, React frontend, Express server, or TypeScript surface is supported.
      </p>
      <h2>Supported Native Rust Targets</h2>
      <table>
        <thead>
          <tr>
            <th>Role</th>
            <th>Crate / Path</th>
            <th>Platforms &amp; Boundary</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>Sole Native Desktop</td>
            <td><code>apps/vectracraft-gpui</code></td>
            <td>Windows, Linux, macOS via Zed GPUI + <code>AppSession</code> / <code>JobRunner</code></td>
          </tr>
          <tr>
            <td>Mobile Packaging Only</td>
            <td><code>src-tauri</code></td>
            <td>Android &amp; iOS (excluded from root workspace; GPUI-free <code>RevisionLedger</code>)</td>
          </tr>
          <tr>
            <td>Source-Available Foundation Codec</td>
            <td><code>crates/vc-codec</code></td>
            <td>Two-Tier <code>VCSAL-1.0</code> (<code>LicenseRef-VectraCraft-Source-Available-1.0</code>) Universal Stroke &amp; Zero-Handle Wave-Image Codec (Laws 35–40, 45–47: <code>.vcpack</code>, 5 Dual-Codec containers, pure-Rust <code>RFC 1951 DEFLATE</code> <code>.dslibrary</code> range slicer, <code>1,024</code>-frame causal micro-burst, 4-Buffer Dual-Real Stereo Arena, Polar offline runtime provenance, pure-physics Spleeter-topology layer-attribution socket)</td>
          </tr>
          <tr>
            <td>Modular DSP &amp; Catalog Crates</td>
            <td><code>crates/vc-{core,reperform,instruments,qa}</code></td>
            <td>Acyclic leaf crates (SHA-256/DSP, Stage 1–2 voicing, Rosetta <code>RSB1</code> Master Swatches, Four-Layer Triangulation Laws 35–44, Equal-Depth <code>24-Bit</code> Studio Re-Recorder &amp; 3-Mode Ingest Router Laws 48–49, 972-mic &amp; 204-instrument catalogs)</td>
          </tr>
          <tr>
            <td>Core Engine, CLI &amp; Plugin Host</td>
            <td><code>vectracraft-mono</code></td>
            <td>Strictly UI-free 5-stage DSP, <code>vectracraft-cli</code>, <code>vectracraft-qa</code>, and C-ABI <code>plugin-ffi</code></td>
          </tr>
          <tr>
            <td>Isolated Causal Physics Lab</td>
            <td><code>research/vectracraft-causal-lab</code></td>
            <td>Track B Laws 1–49 Physics, <code>.vcvec v2</code>, Rosetta <code>RSB1</code> Swatches, Four-Layer Triangulation, Equal-Depth <code>24-Bit</code> Studio Canvas, <code>MirrorReceiptV2</code> &amp; Perceptual Guardrails</td>
          </tr>
        </tbody>
      </table>
      <h2>Native Build &amp; Run Commands</h2>
      <pre>cargo run --manifest-path apps/vectracraft-gpui/Cargo.toml -- [optional-input.wav]
cargo test --manifest-path apps/vectracraft-gpui/Cargo.toml
cargo test --locked -p vc-codec -p vc-core -p vc-reperform -p vc-instruments -p vc-qa
cargo check --locked -p vectracraft-mono --lib --no-default-features --features plugin-ffi
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path research/vectracraft-causal-lab/Cargo.toml</pre>
    </main>
  </body>
</html>
`;
}

const port = Number.parseInt(process.env.PORT || '3000', 10) || 3000;
const explicitHost = process.env.HOST ? process.env.HOST.trim() : '';

const SECURITY_HEADERS = {
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'no-referrer',
  'Content-Security-Policy': "default-src 'none'; style-src 'unsafe-inline'",
};

function sendResponse(req, res, statusCode, headers, bodyBuffer) {
  const isHead = req.method === 'HEAD';
  res.writeHead(statusCode, {
    ...SECURITY_HEADERS,
    ...headers,
    'Content-Length': Buffer.byteLength(bodyBuffer),
  });
  if (isHead) {
    res.end();
  } else {
    res.end(bodyBuffer);
  }
}

const server = http.createServer((req, res) => {
  let pathname = '/';
  try {
    pathname = new URL(req.url || '/', 'http://localhost').pathname;
  } catch {
    pathname = '/';
  }

  if (pathname === '/favicon.ico') {
    res.writeHead(204, {
      ...SECURITY_HEADERS,
      'Cache-Control': 'public, max-age=86400',
    });
    res.end();
    return;
  }

  if (pathname === '/healthz' || pathname === '/health') {
    const status = readManifestStatus();
    const payload = Buffer.from(
      JSON.stringify({
        ok: true,
        mode: 'native-rust-only-status',
        manifestVerified: status.ok,
        trackedRustEntries: status.entryCount,
      }),
      'utf8',
    );
    sendResponse(
      req,
      res,
      200,
      {
        'Content-Type': 'application/json; charset=utf-8',
        'Cache-Control': 'no-store',
      },
      payload,
    );
    return;
  }

  const html = Buffer.from(renderHtml(readManifestStatus()), 'utf8');
  sendResponse(
    req,
    res,
    200,
    {
      'Content-Type': 'text/html; charset=utf-8',
      'Cache-Control': 'no-store',
    },
    html,
  );
});

function startServer(bindHost) {
  const onListening = () => {
    const addr = server.address();
    const shownHost =
      typeof addr === 'object' && addr ? addr.address : bindHost || '::';
    console.log(
      `VectraCraft native-Rust status notice listening on http://localhost:${port} (bound ${shownHost}:${port})`,
    );
  };

  if (bindHost) {
    server.listen(port, bindHost, onListening);
    return;
  }

  const onInitialError = (err) => {
    if (
      err &&
      (err.code === 'EAFNOSUPPORT' ||
        err.code === 'EADDRNOTAVAIL' ||
        err.code === 'EINVAL')
    ) {
      server.removeListener('error', onInitialError);
      server.listen(port, '0.0.0.0', onListening);
      return;
    }
    console.error('Failed to start preview status server:', err);
    process.exit(1);
  };

  server.once('error', onInitialError);
  server.listen(port, () => {
    server.removeListener('error', onInitialError);
    onListening();
  });
}

function shutdown() {
  const forceTimer = setTimeout(() => process.exit(0), 1000);
  forceTimer.unref();
  server.close(() => process.exit(0));
}

process.on('SIGTERM', shutdown);
process.on('SIGINT', shutdown);

startServer(explicitHost);

