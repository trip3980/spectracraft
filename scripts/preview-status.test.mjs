import assert from 'node:assert/strict';
import test from 'node:test';
import {
  createPreviewServer,
  injectMetadataTags,
  parseRuntimeBindConfig,
  readAppMetadata,
  readManifestStatus,
} from './preview-status.mjs';

test('parseRuntimeBindConfig defaults to 0.0.0.0:3000 and honors CLI overrides', () => {
  const defCfg = parseRuntimeBindConfig([], {});
  assert.equal(defCfg.port, 3000);
  assert.equal(defCfg.host, '0.0.0.0');

  const cliCfg = parseRuntimeBindConfig(['--port', '4123', '--host=127.0.0.1'], {
    PORT: '3000',
    HOST: '0.0.0.0',
  });
  assert.equal(cliCfg.port, 4123);
  assert.equal(cliCfg.host, '127.0.0.1');
});

test('injectMetadataTags synchronizes title, description, and OpenGraph meta tags', () => {
  const meta = readAppMetadata();
  assert.equal(meta.name, 'VectraCraft');
  const sample = '<!doctype html><html><head><title>Old</title></head><body>ok</body></html>';
  const synced = injectMetadataTags(sample, meta);
  assert.ok(synced.includes('<title>VectraCraft</title>'));
  assert.ok(synced.includes('name="description"'));
  assert.ok(synced.includes('property="og:title" content="VectraCraft"'));
  assert.ok(synced.includes('property="og:description"'));
});

test('createPreviewServer serves HTML scoreboard, healthz JSON, HEAD, and 204 favicon', async () => {
  const manifest = readManifestStatus();
  assert.equal(manifest.ok, true);
  assert.ok(manifest.entryCount >= 130);

  const server = createPreviewServer();
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const addr = server.address();
    const baseUrl = `http://127.0.0.1:${addr.port}`;

    const rootRes = await fetch(`${baseUrl}/`);
    assert.equal(rootRes.status, 200);
    const html = await rootRes.text();
    assert.ok(html.includes('<title>VectraCraft</title>'));
    assert.ok(html.includes('CLOUD BUILD SCOREBOARD'));
    assert.ok(html.includes('property="og:title"'));

    const headRes = await fetch(`${baseUrl}/`, { method: 'HEAD' });
    assert.equal(headRes.status, 200);

    const healthRes = await fetch(`${baseUrl}/healthz`);
    assert.equal(healthRes.status, 200);
    const healthJson = await healthRes.json();
    assert.equal(healthJson.ok, true);
    assert.equal(healthJson.manifestVerified, true);

    const favRes = await fetch(`${baseUrl}/favicon.ico`);
    assert.equal(favRes.status, 204);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});
