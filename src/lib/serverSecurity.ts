/**
 * Server security, storage ownership locking, artifact leasing, disk quota accounting,
 * strict run-selector resolution, Unicode upload filename decoding, and JSON error mapping
 * for the SpectraCraft Express bridge (Audit H5, H9, H10, H11, M6, M8, M14).
 *
 * Kept pure/modular so every security invariant can be tested directly under Node's test runner.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { sanitizeClientErrorMessage } from './workbench.ts';

export const LOOPBACK_HOSTS = new Set(['127.0.0.1', 'localhost', '::1']);

/**
 * Detect managed Google Cloud Run runtime (`K_SERVICE` / `K_REVISION`), which
 * requires binding `0.0.0.0` on `$PORT` for TCP startup probes and terminates TLS
 * at the managed Cloud Run front-end proxy.
 */
export function isCloudRunEnvironment(env: NodeJS.ProcessEnv = process.env): boolean {
  return Boolean(env.K_SERVICE?.trim() || env.K_REVISION?.trim());
}

/**
 * Resolve Express bind host:
 * - Honors explicit `--host <addr>` CLI arg or `SPECTRACRAFT_HOST` env var.
 * - Binds `0.0.0.0` automatically on Google Cloud Run (`K_SERVICE` / `K_REVISION`)
 *   so container TCP startup probes on `$PORT` succeed.
 * - Defaults to loopback `127.0.0.1` everywhere else (Audit H9).
 */
export function resolveBindHost(
  argv: readonly string[] = process.argv.slice(2),
  env: NodeJS.ProcessEnv = process.env,
): string {
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--host' && typeof argv[i + 1] === 'string' && argv[i + 1].trim()) {
      return argv[i + 1].trim();
    }
    if (arg.startsWith('--host=')) {
      const val = arg.slice('--host='.length).trim();
      if (val) return val;
    }
  }
  const envHost = env.SPECTRACRAFT_HOST?.trim();
  if (envHost) return envHost;
  if (isCloudRunEnvironment(env)) return '0.0.0.0';
  return '127.0.0.1';
}

export function isLoopbackHost(host: string): boolean {
  const cleaned = host.trim().toLowerCase().replace(/^\[|\]$/g, '');
  return LOOPBACK_HOSTS.has(cleaned);
}

/**
 * Constant-time token comparison to avoid timing leaks on Bearer tokens (Audit H9).
 */
export function timingSafeTokenEqual(provided: string, expected: string): boolean {
  const a = Buffer.from(provided, 'utf8');
  const b = Buffer.from(expected, 'utf8');
  if (a.length !== b.length || a.length === 0) return false;
  return crypto.timingSafeEqual(a, b);
}

export function extractBearerToken(authHeader: string | undefined): string {
  if (!authHeader) return '';
  const match = /^Bearer\s+(.+)$/i.exec(authHeader.trim());
  return match ? match[1].trim() : '';
}

export interface AuthDecision {
  allowed: boolean;
  status: number;
  code?: string;
  error?: string;
}

export function isLoopbackAddress(addr: string | undefined): boolean {
  if (!addr) return false;
  const cleaned = addr.trim().toLowerCase().replace(/^::ffff:/, '');
  return cleaned === '127.0.0.1' || cleaned === '::1' || cleaned === 'localhost';
}

/**
 * Enforce Bearer authentication when:
 * - `SPECTRACRAFT_REMOTE_MODE=1`, OR
 * - `SPECTRACRAFT_AUTH_TOKEN` is configured, OR
 * - Bound to a non-loopback interface in production (`NODE_ENV=production`), OR
 * - Bound to a non-loopback interface in development and the client socket is non-loopback
 *   (Audit H9).
 * Loopback-only local usage and local dev proxies on `127.0.0.1` remain frictionless unless
 * a token or remote mode is enabled.
 */
export function checkRemoteAccessAuth(
  authHeader: string | undefined,
  bindHost: string,
  env: NodeJS.ProcessEnv = process.env,
  remoteAddress?: string,
): AuthDecision {
  const remoteMode = env.SPECTRACRAFT_REMOTE_MODE === '1' || env.SPECTRACRAFT_REMOTE_MODE === 'true';
  const nonLoopbackBind = !isLoopbackHost(bindHost);
  const isProd = env.NODE_ENV === 'production';
  const isManagedCloudRun = isCloudRunEnvironment(env);
  const cloudRunIamVerified =
    env.SPECTRACRAFT_CLOUD_RUN_IAM_VERIFIED === '1' ||
    env.SPECTRACRAFT_CLOUD_RUN_IAM_VERIFIED === 'true';
  const configuredToken = (env.SPECTRACRAFT_AUTH_TOKEN ?? '').trim();
  const isLocalClient = remoteAddress ? isLoopbackAddress(remoteAddress) : false;

  // Fail closed on non-loopback binds (including Cloud Run) unless explicit IAM opt-in is declared (Audit H12)
  const requiresAuth =
    remoteMode ||
    Boolean(configuredToken) ||
    (nonLoopbackBind && !(isManagedCloudRun && cloudRunIamVerified) && (isProd || !isLocalClient));

  if (!requiresAuth) {
    return { allowed: true, status: 200 };
  }
  if (!configuredToken) {
    return {
      allowed: false,
      status: 503,
      code: 'AUTH_MISCONFIGURED',
      error:
        'Remote or non-loopback server mode requires SPECTRACRAFT_AUTH_TOKEN (or explicit SPECTRACRAFT_CLOUD_RUN_IAM_VERIFIED=1 behind IAM).',
    };
  }
  const provided = extractBearerToken(authHeader);
  if (!provided || !timingSafeTokenEqual(provided, configuredToken)) {
    return {
      allowed: false,
      status: 401,
      code: 'UNAUTHORIZED',
      error: 'Valid Bearer authorization token is required.',
    };
  }
  return { allowed: true, status: 200 };
}

/**
 * Enforce optional admin token on privileged maintenance routes (`/api/audit/run`,
 * `/api/studio/reload-catalogs`, `/api/updates/action`, `/api/settings/reset`) and disable
 * source-tree update actions in production unless explicitly opted in (Audit H9).
 */
export function checkMaintenanceAuth(
  routePath: string,
  authHeader: string | undefined,
  env: NodeJS.ProcessEnv = process.env,
  adminTokenHeader?: string | string[] | undefined,
): AuthDecision {
  const isProd = env.NODE_ENV === 'production';
  const devUpdatesEnabled =
    env.SPECTRACRAFT_ENABLE_DEV_UPDATES === '1' || env.SPECTRACRAFT_ENABLE_DEV_UPDATES === 'true';
  if (routePath === '/api/updates/action' && isProd && !devUpdatesEnabled) {
    return {
      allowed: false,
      status: 403,
      code: 'UPDATES_DISABLED_IN_PRODUCTION',
      error:
        'In-place dependency update actions are disabled in production. Set SPECTRACRAFT_ENABLE_DEV_UPDATES=1 only in trusted development environments.',
    };
  }
  const adminToken = (env.SPECTRACRAFT_ADMIN_TOKEN ?? '').trim();
  if (!adminToken) {
    return { allowed: true, status: 200 };
  }
  const rawAdminHeader = Array.isArray(adminTokenHeader)
    ? String(adminTokenHeader[0] ?? '').trim()
    : typeof adminTokenHeader === 'string'
      ? adminTokenHeader.trim()
      : '';
  const providedAdmin = rawAdminHeader
    ? rawAdminHeader.replace(/^Bearer\s+/i, '').trim()
    : extractBearerToken(authHeader);
  if (!providedAdmin || !timingSafeTokenEqual(providedAdmin, adminToken)) {
    return {
      allowed: false,
      status: 403,
      code: 'ADMIN_TOKEN_REQUIRED',
      error:
        'Valid administrator token (X-SpectraCraft-Admin-Token or Bearer) is required for this maintenance endpoint.',
    };
  }
  return { allowed: true, status: 200 };
}

/**
 * Full-origin check for mutating API requests (Audit H9, R12):
 * - Validates full scheme + host (never bare hostname only).
 * - When `SPECTRACRAFT_ALLOWED_ORIGINS` is configured, it is AUTHORITATIVE (no Host fallback).
 * - Ignores `X-Forwarded-Host` unless `SPECTRACRAFT_TRUST_PROXY=1` or Cloud Run.
 * - On loopback-only binds without proxy trust, restricts Host fallback to loopback hostnames
 *   so forged matching `Host` + `Origin` pairs cannot bypass.
 */
export function isAllowedMutationOrigin(
  originHeader: string | undefined,
  reqHost: string | undefined,
  forwardedHost: string | undefined,
  protocol: string,
  env: NodeJS.ProcessEnv = process.env,
  bindHost?: string,
): { allowed: boolean; reason?: string } {
  if (!originHeader || originHeader.trim().length === 0) {
    return { allowed: true };
  }
  let parsedOrigin: URL;
  try {
    parsedOrigin = new URL(originHeader.trim());
  } catch {
    return { allowed: false, reason: 'Malformed Origin header.' };
  }
  if (parsedOrigin.protocol !== 'http:' && parsedOrigin.protocol !== 'https:') {
    return { allowed: false, reason: 'Unsupported Origin scheme.' };
  }

  const normalizeOrigin = (u: URL) =>
    `${u.protocol}//${u.host.toLowerCase().replace(/^127\.0\.0\.1(?=:|$)/, 'localhost')}`;
  const originNormalized = normalizeOrigin(parsedOrigin);

  // Explicit full-origin allowlist is authoritative when configured (R12)
  const allowlistRaw = (env.SPECTRACRAFT_ALLOWED_ORIGINS ?? '').trim();
  if (allowlistRaw) {
    const allowedOrigins = new Set<string>();
    for (const part of allowlistRaw.split(',')) {
      const trimmed = part.trim();
      if (!trimmed) continue;
      try {
        allowedOrigins.add(normalizeOrigin(new URL(trimmed)));
      } catch {
        // ignore invalid entries
      }
    }
    if (allowedOrigins.has(originNormalized)) {
      return { allowed: true };
    }
    return { allowed: false, reason: 'Origin is not in SPECTRACRAFT_ALLOWED_ORIGINS.' };
  }

  const trustProxy =
    env.SPECTRACRAFT_TRUST_PROXY === '1' ||
    env.SPECTRACRAFT_TRUST_PROXY === 'true' ||
    isCloudRunEnvironment(env);
  const candidateHosts: string[] = [];
  if (reqHost && reqHost.trim()) {
    const h = reqHost.trim().toLowerCase();
    // On loopback-bound servers without proxy trust, reject forged non-loopback Host headers (R12)
    if (!trustProxy && bindHost && isLoopbackHost(bindHost)) {
      const hostnameOnly = h.startsWith('[')
        ? h.slice(0, h.indexOf(']') + 1)
        : h.split(':')[0];
      if (isLoopbackHost(hostnameOnly)) {
        candidateHosts.push(h);
      }
    } else {
      candidateHosts.push(h);
    }
  }
  if (trustProxy && forwardedHost && forwardedHost.trim()) {
    const firstFwd = forwardedHost.split(',')[0].trim().toLowerCase();
    if (firstFwd) candidateHosts.push(firstFwd);
  }

  const scheme = protocol === 'https' || protocol === 'https:' ? 'https:' : 'http:';
  for (const h of candidateHosts) {
    const normHost = h.replace(/^127\.0\.0\.1(?=:|$)/, 'localhost');
    if (
      originNormalized === `${scheme}//${normHost}` ||
      (trustProxy && originNormalized === `https://${normHost}`)
    ) {
      return { allowed: true };
    }
  }

  return { allowed: false, reason: 'Cross-origin API mutation blocked.' };
}

/**
 * Strip unpaired UTF-16 surrogates and truncate by Unicode code points so
 * `encodeURIComponent` never throws `URIError` on astral/emoji filenames (Audit L01).
 */
export function truncateUnicodeSafe(input: string, maxCodePoints: number): string {
  const safeCodePoints: string[] = [];
  for (let i = 0; i < input.length && safeCodePoints.length < maxCodePoints; i++) {
    const code = input.charCodeAt(i);
    if (code >= 0xd800 && code <= 0xdbff) {
      const next = i + 1 < input.length ? input.charCodeAt(i + 1) : 0;
      if (next >= 0xdc00 && next <= 0xdfff) {
        safeCodePoints.push(input.slice(i, i + 2));
        i += 1;
      } else {
        safeCodePoints.push('_');
      }
    } else if (code >= 0xdc00 && code <= 0xdfff) {
      safeCodePoints.push('_');
    } else {
      safeCodePoints.push(input[i]);
    }
  }
  return safeCodePoints.join('');
}

/**
 * Format an RFC 6266 / RFC 5987 safe `Content-Disposition: attachment` header value (R19, Audit L01).
 * Prevents Node `ERR_INVALID_CHAR` and surrogate-split `URIError` 500s on Unicode/emoji filenames.
 */
export function formatContentDispositionAttachment(rawFilename: string): string {
  const base = path.basename(rawFilename.replace(/\\/g, '/')).replace(/[\r\n\x00-\x1f\x7f]/g, '_').trim();
  const cleanUtf8 = truncateUnicodeSafe(base, 120) || 'artifact';
  const asciiFallback =
    cleanUtf8
      .replace(/[^\x20-\x7E]/g, '_')
      .replace(/["\\/;:*?<>|]/g, '_')
      .replace(/\s+/g, '_')
      .replace(/_+/g, '_')
      .replace(/^_+|_+$/g, '') || 'artifact';
  const encodedUtf8 = encodeURIComponent(cleanUtf8).replace(
    /[!'()*]/g,
    (ch) => `%${ch.charCodeAt(0).toString(16).toUpperCase()}`,
  );
  return `attachment; filename="${asciiFallback}"; filename*=UTF-8''${encodedUtf8}`;
}

/**
 * Decode Unicode upload filename from `X-Filename-Encoded` (URI-encoded UTF-8) with
 * safe ASCII fallback `X-Filename` (Audit M6). Display name is kept strictly separate
 * from opaque UUID storage paths on disk.
 */
export function decodeUploadDisplayName(
  headers: Record<string, string | string[] | undefined>,
): string {
  const firstHeader = (key: string): string => {
    const val = headers[key];
    if (Array.isArray(val)) return String(val[0] ?? '');
    return typeof val === 'string' ? val : '';
  };

  let decoded = '';
  const encoded = firstHeader('x-filename-encoded').trim();
  if (encoded) {
    try {
      decoded = decodeURIComponent(encoded);
    } catch {
      decoded = '';
    }
  }
  if (!decoded) {
    decoded = firstHeader('x-filename').trim();
  }
  const base = path.basename(decoded.replace(/\\/g, '/'));
  const clean = base
    .replace(/[\x00-\x1f\x7f<>:"/\\|?*]/g, '_')
    .trim()
    .slice(0, 120);
  return clean || 'uploaded-audio.wav';
}

export interface WorkspaceOwnershipLease {
  sessionsRoot: string;
  lockPath: string;
  isolated: boolean;
  canPruneBase: boolean;
  release: () => void;
}

export function defaultIsPidAlive(pid: number): boolean {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (err) {
    const code = (err as NodeJS.ErrnoException)?.code;
    return code === 'EPERM';
  }
}

/**
 * Acquire exclusive ownership of `baseRoot` via an atomic `.server-owner.lock` file (`wx` / `O_CREAT|O_EXCL`).
 * If another LIVE server process owns `baseRoot`, this instance MUST NOT prune `baseRoot` and instead
 * isolates itself in a dedicated per-PID subdirectory (Audit H10).
 */
export function acquireSessionsWorkspace(
  baseRoot: string,
  pid: number = process.pid,
  isPidAlive: (pid: number) => boolean = defaultIsPidAlive,
): WorkspaceOwnershipLease {
  fs.mkdirSync(baseRoot, { recursive: true, mode: 0o700 });
  const baseLock = path.join(baseRoot, '.server-owner.lock');
  const payload = JSON.stringify({ pid, startedAt: new Date().toISOString() });

  const tryCreateLock = (lockFile: string): boolean => {
    try {
      fs.writeFileSync(lockFile, payload, { flag: 'wx', mode: 0o600 });
      return true;
    } catch (err) {
      if ((err as NodeJS.ErrnoException)?.code === 'EEXIST') return false;
      throw err;
    }
  };

  const makeRelease = (lockFile: string) => () => {
    try {
      const raw = fs.readFileSync(lockFile, 'utf8');
      const parsed = JSON.parse(raw) as { pid?: number };
      if (parsed.pid === pid) {
        fs.unlinkSync(lockFile);
      }
    } catch {
      // ignore if already removed
    }
  };

  if (tryCreateLock(baseLock)) {
    return {
      sessionsRoot: baseRoot,
      lockPath: baseLock,
      isolated: false,
      canPruneBase: true,
      release: makeRelease(baseLock),
    };
  }

  // Lock exists — check whether owning PID is still alive
  let ownerAlive = true;
  try {
    const parsed = JSON.parse(fs.readFileSync(baseLock, 'utf8')) as { pid?: number };
    if (typeof parsed.pid === 'number' && parsed.pid !== pid && !isPidAlive(parsed.pid)) {
      ownerAlive = false;
    }
  } catch {
    // Unparseable lock file — treat defensively as live to avoid destroying another server's state
    ownerAlive = true;
  }

  if (!ownerAlive) {
    try {
      fs.unlinkSync(baseLock);
    } catch {
      // another process raced to remove it
    }
    if (tryCreateLock(baseLock)) {
      return {
        sessionsRoot: baseRoot,
        lockPath: baseLock,
        isolated: false,
        canPruneBase: true,
        release: makeRelease(baseLock),
      };
    }
  }

  // Another live server owns baseRoot -> isolate into dedicated per-PID workspace without touching baseRoot
  const isolatedRoot = path.join(baseRoot, `pid-${pid}-${crypto.randomUUID().slice(0, 6)}`);
  fs.mkdirSync(isolatedRoot, { recursive: true, mode: 0o700 });
  const isolatedLock = path.join(isolatedRoot, '.server-owner.lock');
  fs.writeFileSync(isolatedLock, payload, { flag: 'wx', mode: 0o600 });
  return {
    sessionsRoot: isolatedRoot,
    lockPath: isolatedLock,
    isolated: true,
    canPruneBase: false,
    release: makeRelease(isolatedLock),
  };
}

/**
 * Active artifact lease tracker preventing eviction from unlinking files currently being
 * streamed over `/api/media/:key` or consumed by an in-flight Rust job (Audit H11).
 */
export class ArtifactLeaseManager {
  private readonly leases = new Map<string, number>();

  public acquire(filePath: string): () => void {
    const abs = path.resolve(filePath);
    this.leases.set(abs, (this.leases.get(abs) ?? 0) + 1);
    let released = false;
    return () => {
      if (released) return;
      released = true;
      const count = (this.leases.get(abs) ?? 0) - 1;
      if (count <= 0) {
        this.leases.delete(abs);
      } else {
        this.leases.set(abs, count);
      }
    };
  }

  public isLeased(filePath: string): boolean {
    const abs = path.resolve(filePath);
    return (this.leases.get(abs) ?? 0) > 0;
  }

  public hasLeaseUnder(targetPath: string): boolean {
    const absTarget = path.resolve(targetPath);
    for (const [leasedPath, count] of this.leases.entries()) {
      if (count <= 0) continue;
      if (leasedPath === absTarget || leasedPath.startsWith(absTarget + path.sep)) {
        return true;
      }
    }
    return false;
  }
}

export type StrictArtifactResolution =
  | { ok: true; filePath: string; isBaseline: boolean }
  | { ok: false; status: 404 | 410; code: 'ARTIFACT_NOT_FOUND' | 'ARTIFACT_EXPIRED'; error: string };

/**
 * Strict run-ID artifact lookup: NEVER silently falls back to baseline when a non-empty run ID
 * was requested (Audit H5). Returns 410 if the run ID was evicted, or 404 if unknown/missing.
 */
export function resolveStrictRunArtifact(
  runId: string,
  runMap: ReadonlyMap<string, string>,
  evictedRunIds: ReadonlySet<string>,
  baselinePath: string,
  label: string,
): StrictArtifactResolution {
  const cleanId = runId.trim();
  if (!cleanId) {
    if (!fs.existsSync(baselinePath)) {
      return {
        ok: false,
        status: 404,
        code: 'ARTIFACT_NOT_FOUND',
        error: `Baseline ${label} not found for this session.`,
      };
    }
    return { ok: true, filePath: baselinePath, isBaseline: true };
  }

  const found = runMap.get(cleanId);
  if (found && fs.existsSync(found)) {
    return { ok: true, filePath: found, isBaseline: false };
  }
  if (evictedRunIds.has(cleanId)) {
    return {
      ok: false,
      status: 410,
      code: 'ARTIFACT_EXPIRED',
      error: `Requested ${label} revision '${cleanId}' has expired and been evicted. Re-run the stage before exporting.`,
    };
  }
  return {
    ok: false,
    status: 404,
    code: 'ARTIFACT_NOT_FOUND',
    error: `Requested ${label} revision '${cleanId}' was not found in this session.`,
  };
}

/**
 * Recursively measure real byte and file usage inside a directory (Audit M8).
 */
export function measureDirectoryUsage(dirPath: string): { bytes: number; files: number } {
  let bytes = 0;
  let files = 0;
  if (!fs.existsSync(dirPath)) return { bytes: 0, files: 0 };
  const stack = [dirPath];
  while (stack.length > 0) {
    const current = stack.pop()!;
    let entries: fs.Dirent[];
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      if (entry.isSymbolicLink()) continue;
      const full = path.join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
      } else if (entry.isFile()) {
        try {
          const st = fs.statSync(full);
          bytes += st.size;
          files += 1;
        } catch {
          // ignore concurrent unlink
        }
      }
    }
  }
  return { bytes, files };
}

/**
 * Convert Express body-parser or unhandled route errors into structured JSON (Audit M14),
 * ensuring malformed JSON (400), oversized payloads (413), and unexpected errors (500)
 * never emit HTML error pages or stack traces.
 */
export function mapExpressErrorToJson(
  err: unknown,
  sensitiveRoots: readonly string[] = [],
): { status: number; body: { error: string; code: string } } {
  const e = err as { type?: string; status?: number; statusCode?: number; message?: string } | null;
  const isSyntax = err instanceof SyntaxError;
  if (e?.type === 'entity.parse.failed' || (isSyntax && e?.status === 400)) {
    return {
      status: 400,
      body: { error: 'Malformed JSON request body.', code: 'INVALID_JSON' },
    };
  }
  if (e?.type === 'entity.too.large' || e?.status === 413 || e?.statusCode === 413) {
    return {
      status: 413,
      body: { error: 'Request payload exceeds the allowed size limit.', code: 'PAYLOAD_TOO_LARGE' },
    };
  }
  const status =
    typeof e?.status === 'number' && e.status >= 400 && e.status < 600
      ? e.status
      : typeof e?.statusCode === 'number' && e.statusCode >= 400 && e.statusCode < 600
        ? e.statusCode
        : 500;
  const safeMsg = sanitizeClientErrorMessage(
    e?.message ? String(e.message) : '',
    sensitiveRoots,
    status >= 500 ? 'Internal server error.' : 'Request failed.',
  );
  return {
    status,
    body: {
      error: safeMsg,
      code: status >= 500 ? 'INTERNAL_ERROR' : 'BAD_REQUEST',
    },
  };
}

export interface DiskQuotaAdmission {
  allowed: boolean;
  status?: 507;
  code?: 'DISK_QUOTA_EXCEEDED';
  error?: string;
}

/**
 * Enforce hard session/global disk quota admission before writing new audio artifacts (R13).
 */
export function checkDiskQuotaAdmission(
  currentBytes: number,
  incomingBytes: number,
  maxBytes: number,
  scopeLabel = 'Session workspace',
): DiskQuotaAdmission {
  if (!Number.isFinite(maxBytes) || maxBytes <= 0) {
    return { allowed: true };
  }
  const projected = Math.max(0, currentBytes) + Math.max(0, incomingBytes);
  if (projected > maxBytes) {
    const limitMb = (maxBytes / (1024 * 1024)).toFixed(1);
    return {
      allowed: false,
      status: 507,
      code: 'DISK_QUOTA_EXCEEDED',
      error: `${scopeLabel} disk quota (${limitMb} MiB) exceeded. Clear or wait for leased artifacts to finish before writing more data.`,
    };
  }
  return { allowed: true };
}

export type DiskQuotaReservationResult =
  | { ok: true; release: () => void }
  | { ok: false; status: 507; code: 'DISK_QUOTA_EXCEEDED'; error: string };

/**
 * Concurrency-safe disk quota reservation & active-session pin manager (Audit M03).
 *
 * - Reserves estimated bytes synchronously before async DSP/export writes begin so
 *   concurrent requests cannot collectively overrun session or global quotas.
 * - Pins active/publishing sessions so eviction never deletes a session while its
 *   response or artifact publication is still in flight.
 */
export class DiskQuotaReservationManager {
  private globalReservedBytes = 0;
  private readonly sessionReservedBytes = new Map<string, number>();
  private readonly pinnedSessions = new Map<string, number>();

  public pinSession(sessionId: string): () => void {
    const key = sessionId.trim();
    if (!key) return () => {};
    this.pinnedSessions.set(key, (this.pinnedSessions.get(key) ?? 0) + 1);
    let released = false;
    return () => {
      if (released) return;
      released = true;
      const next = (this.pinnedSessions.get(key) ?? 0) - 1;
      if (next <= 0) {
        this.pinnedSessions.delete(key);
      } else {
        this.pinnedSessions.set(key, next);
      }
    };
  }

  public isSessionPinned(sessionId: string): boolean {
    return (this.pinnedSessions.get(sessionId.trim()) ?? 0) > 0;
  }

  public getGlobalReservedBytes(): number {
    return this.globalReservedBytes;
  }

  public getSessionReservedBytes(sessionId: string): number {
    return this.sessionReservedBytes.get(sessionId.trim()) ?? 0;
  }

  public reserve(opts: {
    sessionId?: string;
    estimatedBytes: number;
    currentGlobalBytes: number;
    maxGlobalBytes: number;
    currentSessionBytes?: number;
    maxSessionBytes?: number;
  }): DiskQuotaReservationResult {
    const bytes = Math.max(0, Math.ceil(opts.estimatedBytes));
    const sessionKey = opts.sessionId?.trim() ?? '';

    if (sessionKey && opts.maxSessionBytes !== undefined) {
      const sessionCurrent =
        Math.max(0, opts.currentSessionBytes ?? 0) + this.getSessionReservedBytes(sessionKey);
      const sessionCheck = checkDiskQuotaAdmission(
        sessionCurrent,
        bytes,
        opts.maxSessionBytes,
        'Session workspace',
      );
      if (!sessionCheck.allowed) {
        return {
          ok: false,
          status: 507,
          code: 'DISK_QUOTA_EXCEEDED',
          error: sessionCheck.error ?? 'Session workspace disk quota exceeded.',
        };
      }
    }

    const globalCurrent = Math.max(0, opts.currentGlobalBytes) + this.globalReservedBytes;
    const globalCheck = checkDiskQuotaAdmission(
      globalCurrent,
      bytes,
      opts.maxGlobalBytes,
      'Global workspace',
    );
    if (!globalCheck.allowed) {
      return {
        ok: false,
        status: 507,
        code: 'DISK_QUOTA_EXCEEDED',
        error: globalCheck.error ?? 'Global workspace disk quota exceeded.',
      };
    }

    this.globalReservedBytes += bytes;
    if (sessionKey) {
      this.sessionReservedBytes.set(sessionKey, (this.sessionReservedBytes.get(sessionKey) ?? 0) + bytes);
    }

    let released = false;
    return {
      ok: true,
      release: () => {
        if (released) return;
        released = true;
        this.globalReservedBytes = Math.max(0, this.globalReservedBytes - bytes);
        if (sessionKey) {
          const next = Math.max(0, (this.sessionReservedBytes.get(sessionKey) ?? 0) - bytes);
          if (next <= 0) {
            this.sessionReservedBytes.delete(sessionKey);
          } else {
            this.sessionReservedBytes.set(sessionKey, next);
          }
        }
      },
    };
  }
}


