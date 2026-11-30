import test from 'node:test';
import assert from 'node:assert/strict';

import {
  PROJECT_SCHEMA_VERSION,
  getEffectiveDryRevision,
  initAudioHistoryWithBase,
  parseAndValidateProjectFile,
  pushStage1DryRevision,
  pushStage2DryEditRevision,
  setStage2Bypass,
  undoAudioRevision,
  type DryRevision,
  type ProjectFileV2,
} from './sessionState.ts';
import {
  DiskQuotaReservationManager,
  checkRemoteAccessAuth,
  formatContentDispositionAttachment,
  truncateUnicodeSafe,
} from './serverSecurity.ts';
import {
  HttpTransport,
  clearSessionAuthTokens,
  getSessionAuthTokens,
  onScopedDownloadClick,
  setSessionAuthTokens,
} from './transport.ts';

function makeDryRev(id: string, cuesRunId: string | null, sha: string): Omit<DryRevision, 'parentRevisionId' | 'stage1BaseId' | 'isStage2Edit'> {
  return {
    id,
    drySha256: sha,
    dryWavUrl: `/api/media/${id}.wav`,
    cuesJsonUrl: `/api/media/${id}.json`,
    cuesRunId,
    label: `Rev ${id}`,
    createdAt: '2026-11-30T00:00:00.000Z',
  };
}

function makeValidProjectV2(): ProjectFileV2 {
  const base: DryRevision = {
    id: 'rev-base',
    parentRevisionId: null,
    stage1BaseId: 'rev-base',
    drySha256: 'a'.repeat(64),
    dryWavUrl: '/api/media/base.wav',
    cuesJsonUrl: '/api/media/base.json',
    cuesRunId: null,
    isStage2Edit: false,
    label: 'Initial Stage 1 Dry',
    createdAt: '2026-11-30T00:00:00.000Z',
  };
  return {
    schemaVersion: PROJECT_SCHEMA_VERSION,
    kind: 'spectracraft_project',
    savedAt: '2026-11-30T00:00:00.000Z',
    source: {
      sessionId: 'sess-123',
      label: 'take.wav',
      sourceSha256: 'b'.repeat(64),
      sampleRate: 48000,
      durationS: 3.5,
    },
    cues: {
      cuesSha256: 'c'.repeat(64),
      activeCuesRunId: null,
      patches: {},
    },
    stage1: {
      sourceIndex: 0,
      voicing: {
        characterTarget: 'keep',
        signalPath: 'default',
        sourceVariant: 'standard',
        straightenMode: 'off',
        straightenPreserveBends: true,
        profileGuidanceStrength: 0.4,
      },
      baseDryRevision: base,
    },
    stage2: {
      activeDryRevision: base,
      stage2Bypassed: false,
      regions: [],
      editTransactions: [],
    },
    postDry: {
      rig: {
        preset: 'studio',
        roomMeters: [5, 4, 3],
        surfaceFaces: [],
        temperatureC: 20,
        sourceIndex: 0,
        sourceOffsetM: [0, 0, 1.2],
        sourceLockCenterXY: true,
        sourceLockHeight5ft: false,
        mics: [],
        selectedMic: 0,
      } as unknown as ProjectFileV2['postDry']['rig'],
      pipelineStages: {
        micEnabled: false,
        roomEnabled: false,
        pluginSlot: {
          enabled: false,
          pluginId: 'none',
          eqLowDb: 0,
          eqHighDb: 0,
          amount: 0,
          ceilingDbfs: -1,
        },
      },
      lastPipelineRunId: null,
      lastPipelineSha256: null,
    },
    approval: null,
  };
}

test('H05: undo/redo resolves exact pinned stage1BaseId and never substitutes an unrelated Stage 1 base', () => {
  const base1: DryRevision = {
    ...makeDryRev('base-1', 'run-b1', '1'.repeat(64)),
    parentRevisionId: null,
    stage1BaseId: 'base-1',
    isStage2Edit: false,
  };
  let history = initAudioHistoryWithBase(base1);
  // Push a Stage 2 edit referencing base-1
  history = pushStage2DryEditRevision(history, makeDryRev('s2-from-b1', 'run-s2-1', '2'.repeat(64)));
  // Push a new Stage 1 base (base-2) and another Stage 2 edit
  history = pushStage1DryRevision(history, makeDryRev('base-2', 'run-b2', '3'.repeat(64)));
  history = pushStage2DryEditRevision(history, makeDryRev('s2-from-b2', 'run-s2-2', '4'.repeat(64)));

  // Undo back to base-2, then back to s2-from-b1 -> must resolve base-1 (NOT base-2)
  history = undoAudioRevision(history);
  assert.equal(history.present?.id, 'base-2');
  assert.equal(history.stage1Base?.id, 'base-2');

  history = undoAudioRevision(history);
  assert.equal(history.present?.id, 's2-from-b1');
  assert.equal(history.stage1Base?.id, 'base-1');

  const bypassed = setStage2Bypass(history, true);
  assert.equal(getEffectiveDryRevision(bypassed)?.id, 'base-1');

  // Even if base-1 is stripped from past & stage1BasesById, undo must return stage1Base = null
  // instead of substituting unrelated base-2.
  const corrupted = {
    ...history,
    past: [],
    future: [
      {
        ...makeDryRev('base-2', 'run-b2', '3'.repeat(64)),
        parentRevisionId: 's2-from-b1',
        stage1BaseId: 'base-2',
        isStage2Edit: false,
      },
    ],
    stage1Base: null,
    stage1BasesById: {},
    present: {
      ...makeDryRev('s2-from-b2', 'run-s2-2', '4'.repeat(64)),
      parentRevisionId: 's2-from-b1',
      stage1BaseId: 'base-2',
      isStage2Edit: true,
    },
  };
  const withOrphanPast = {
    ...corrupted,
    past: [
      {
        ...makeDryRev('s2-from-b1', 'run-s2-1', '2'.repeat(64)),
        parentRevisionId: 'base-1',
        stage1BaseId: 'base-1',
        isStage2Edit: true,
      },
    ],
  };
  const undoneOrphan = undoAudioRevision(withOrphanPast);
  assert.equal(undoneOrphan.present?.id, 's2-from-b1');
  assert.equal(undoneOrphan.stage1Base, null, 'must never substitute unrelated base-2 for base-1');
});

test('H07: parseAndValidateProjectFile validates nested schema and returns unresolved when currentSourceSha256 is absent', () => {
  const valid = makeValidProjectV2();

  // Without an open session SHA-256 -> must be 'unresolved', NEVER 'exact'
  const unresolved = parseAndValidateProjectFile(JSON.stringify(valid), null);
  assert.equal(unresolved.ok, true);
  if (unresolved.ok && unresolved.kind === 'project_v2') {
    assert.equal(unresolved.assetMatch, 'unresolved');
    assert.ok(unresolved.warnings.length > 0);
  }

  // With matching SHA-256 -> 'exact'
  const exact = parseAndValidateProjectFile(JSON.stringify(valid), valid.source.sourceSha256);
  assert.equal(exact.ok, true);
  if (exact.ok && exact.kind === 'project_v2') {
    assert.equal(exact.assetMatch, 'exact');
  }

  // With mismatched SHA-256 -> 'source_mismatch'
  const mismatch = parseAndValidateProjectFile(JSON.stringify(valid), 'f'.repeat(64));
  assert.equal(mismatch.ok, true);
  if (mismatch.ok && mismatch.kind === 'project_v2') {
    assert.equal(mismatch.assetMatch, 'source_mismatch');
  }

  // Malformed nested region (endS <= startS) -> CORRUPT_PROJECT
  const badRegion = makeValidProjectV2();
  badRegion.stage2.regions = [
    {
      id: 'r1',
      startS: 2.0,
      endS: 1.0,
      action: 'smooth',
    } as unknown as ProjectFileV2['stage2']['regions'][number],
  ];
  const badRegionRes = parseAndValidateProjectFile(JSON.stringify(badRegion), valid.source.sourceSha256);
  assert.equal(badRegionRes.ok, false);
  if (!badRegionRes.ok) {
    assert.equal(badRegionRes.code, 'CORRUPT_PROJECT');
  }

  // Malformed voicing (missing required field) -> CORRUPT_PROJECT
  const badVoicing = JSON.parse(JSON.stringify(valid)) as Record<string, unknown>;
  (badVoicing.stage1 as Record<string, unknown>).voicing = { pickAttack: 0.5 };
  const badVoicingRes = parseAndValidateProjectFile(JSON.stringify(badVoicing), valid.source.sourceSha256);
  assert.equal(badVoicingRes.ok, false);
  if (!badVoicingRes.ok) {
    assert.equal(badVoicingRes.code, 'CORRUPT_PROJECT');
  }
});

test('H12: checkRemoteAccessAuth fails closed on Cloud Run unless Bearer token or explicit IAM opt-in is configured', () => {
  const cloudRunUnconfigured: NodeJS.ProcessEnv = {
    NODE_ENV: 'production',
    K_SERVICE: 'spectracraft-svc',
  };
  const blocked = checkRemoteAccessAuth(undefined, '0.0.0.0', cloudRunUnconfigured, '10.0.0.5');
  assert.equal(blocked.allowed, false);
  assert.equal(blocked.status, 503);
  assert.equal(blocked.code, 'AUTH_MISCONFIGURED');

  // With Bearer token configured -> rejects missing/wrong token (401), accepts valid token (200)
  const cloudRunToken: NodeJS.ProcessEnv = {
    NODE_ENV: 'production',
    K_SERVICE: 'spectracraft-svc',
    SPECTRACRAFT_AUTH_TOKEN: 's3cr3t-token',
  };
  const unauthorized = checkRemoteAccessAuth(undefined, '0.0.0.0', cloudRunToken, '10.0.0.5');
  assert.equal(unauthorized.allowed, false);
  assert.equal(unauthorized.status, 401);

  const authorized = checkRemoteAccessAuth('Bearer s3cr3t-token', '0.0.0.0', cloudRunToken, '10.0.0.5');
  assert.equal(authorized.allowed, true);
  assert.equal(authorized.status, 200);

  // With explicit IAM verification opt-in -> allowed without app Bearer token
  const cloudRunIam: NodeJS.ProcessEnv = {
    NODE_ENV: 'production',
    K_SERVICE: 'spectracraft-svc',
    SPECTRACRAFT_CLOUD_RUN_IAM_VERIFIED: '1',
  };
  const iamAllowed = checkRemoteAccessAuth(undefined, '0.0.0.0', cloudRunIam, '10.0.0.5');
  assert.equal(iamAllowed.allowed, true);
  assert.equal(iamAllowed.status, 200);
});

test('M03: DiskQuotaReservationManager prevents concurrent quota overrun and tracks active session pins', () => {
  const mgr = new DiskQuotaReservationManager();
  const r1 = mgr.reserve({
    sessionId: 'sess-a',
    estimatedBytes: 600,
    currentGlobalBytes: 100,
    maxGlobalBytes: 1000,
    currentSessionBytes: 100,
    maxSessionBytes: 800,
  });
  assert.equal(r1.ok, true);
  assert.equal(mgr.getGlobalReservedBytes(), 600);
  assert.equal(mgr.getSessionReservedBytes('sess-a'), 600);

  // Second concurrent reservation on same session exceeds session quota (100 + 600 + 200 > 800)
  const r2 = mgr.reserve({
    sessionId: 'sess-a',
    estimatedBytes: 200,
    currentGlobalBytes: 100,
    maxGlobalBytes: 1000,
    currentSessionBytes: 100,
    maxSessionBytes: 800,
  });
  assert.equal(r2.ok, false);
  if (!r2.ok) {
    assert.equal(r2.status, 507);
    assert.equal(r2.code, 'DISK_QUOTA_EXCEEDED');
  }

  // Concurrent reservation on another session exceeds global quota (100 + 600 + 400 > 1000)
  const r3 = mgr.reserve({
    sessionId: 'sess-b',
    estimatedBytes: 400,
    currentGlobalBytes: 100,
    maxGlobalBytes: 1000,
    currentSessionBytes: 0,
    maxSessionBytes: 800,
  });
  assert.equal(r3.ok, false);

  // Releasing r1 frees both global and session reservations idempotently
  if (r1.ok) {
    r1.release();
    r1.release();
  }
  assert.equal(mgr.getGlobalReservedBytes(), 0);
  assert.equal(mgr.getSessionReservedBytes('sess-a'), 0);

  // Ref-counted session pinning
  const unpin1 = mgr.pinSession('sess-a');
  const unpin2 = mgr.pinSession('sess-a');
  assert.equal(mgr.isSessionPinned('sess-a'), true);
  unpin1();
  assert.equal(mgr.isSessionPinned('sess-a'), true);
  unpin2();
  assert.equal(mgr.isSessionPinned('sess-a'), false);
});

test('L01: truncateUnicodeSafe and formatContentDispositionAttachment handle astral emojis and unpaired surrogates without URIError', () => {
  // 119 ASCII chars + 1 astral emoji (surrogate pair = 2 UTF-16 code units, 1 code point)
  const astralName = `${'a'.repeat(119)}\u{1F3B8}extra.wav`;
  const truncated = truncateUnicodeSafe(astralName, 120);
  assert.equal(truncated, `${'a'.repeat(119)}\u{1F3B8}`);
  assert.doesNotThrow(() => encodeURIComponent(truncated));

  // Unpaired high & low surrogates must be replaced safely, never throwing URIError
  const loneHigh = `bad_${String.fromCharCode(0xd83d)}_name.wav`;
  const loneLow = `bad_${String.fromCharCode(0xdc00)}_name.wav`;
  const cd1 = formatContentDispositionAttachment(astralName);
  const cd2 = formatContentDispositionAttachment(loneHigh);
  const cd3 = formatContentDispositionAttachment(loneLow);
  assert.ok(cd1.startsWith('attachment; filename="'));
  assert.ok(cd1.includes("filename*=UTF-8''"));
  assert.ok(cd2.includes('bad___name.wav'));
  assert.ok(cd3.includes('bad___name.wav'));
});

test('M04: session auth tokens stay in-memory only and route /api/media downloads through authenticated transport', () => {
  clearSessionAuthTokens();
  assert.deepEqual(getSessionAuthTokens(), { authToken: '', adminToken: '' });

  setSessionAuthTokens({ authToken: '  tok-user  ', adminToken: '  tok-admin  ' });
  assert.deepEqual(getSessionAuthTokens(), { authToken: 'tok-user', adminToken: 'tok-admin' });

  // Scoped media URLs return an intercepting click handler so Bearer headers are attached
  const clickHandler = onScopedDownloadClick('/api/media/abc-123', 'export.wav');
  assert.equal(typeof clickHandler, 'function');

  // Verify HttpTransport instance is constructible without reading localStorage
  const transport = new HttpTransport('');
  assert.equal(transport.mode, 'http');

  clearSessionAuthTokens();
  assert.deepEqual(getSessionAuthTokens(), { authToken: '', adminToken: '' });
});
