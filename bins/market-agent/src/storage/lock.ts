import { mkdir, open, readFile, rm, stat } from "node:fs/promises";
import { join } from "node:path";

export interface StateLockOptions {
  waitMs?: number;
  pollMs?: number;
  staleMs?: number;
}

const DEFAULT_WAIT_MS = 10 * 60_000;
const DEFAULT_POLL_MS = 2_000;
const DEFAULT_STALE_MS = 15 * 60_000;

async function tryBreakStaleLock(
  lockPath: string,
  staleMs: number,
): Promise<boolean> {
  try {
    const info = await stat(lockPath);
    let startedMs = info.mtimeMs;
    try {
      const parsed = JSON.parse(await readFile(lockPath, "utf8")) as {
        startedAt?: string;
      };
      const parsedMs = parsed.startedAt ? Date.parse(parsed.startedAt) : NaN;
      if (Number.isFinite(parsedMs)) startedMs = parsedMs;
    } catch {
      // Fall back to filesystem mtime if lock file is partially written.
    }
    if (Date.now() - startedMs >= staleMs) {
      await rm(lockPath, { force: true });
      return true;
    }
  } catch {
    return true;
  }
  return false;
}

async function writeLockFile(lockPath: string, owner: string): Promise<void> {
  const handle = await open(lockPath, "wx");
  try {
    await handle.writeFile(
      JSON.stringify({
        pid: process.pid,
        owner,
        startedAt: new Date().toISOString(),
      }),
      "utf8",
    );
  } finally {
    await handle.close();
  }
}

function isEexistError(err: unknown): boolean {
  return (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    err.code === "EEXIST"
  );
}

async function acquireLock(
  lockPath: string,
  owner: string,
  options: StateLockOptions,
): Promise<void> {
  const waitMs = options.waitMs ?? DEFAULT_WAIT_MS;
  const pollMs = options.pollMs ?? DEFAULT_POLL_MS;
  const staleMs = options.staleMs ?? DEFAULT_STALE_MS;
  const deadline = Date.now() + waitMs;

  while (true) {
    try {
      await writeLockFile(lockPath, owner);
      return;
    } catch (err) {
      if (!isEexistError(err)) throw err;
      if (await tryBreakStaleLock(lockPath, staleMs)) continue;
      if (Date.now() >= deadline) {
        throw new Error(`Timed out waiting for state lock (${lockPath})`);
      }
      await Bun.sleep(pollMs);
    }
  }
}

export async function withStateLock<T>(
  stateDir: string,
  owner: string,
  fn: () => Promise<T>,
  options: StateLockOptions = {},
): Promise<T> {
  const lockPath = join(stateDir, ".state.lock");
  await mkdir(stateDir, { recursive: true, mode: 0o700 });
  await acquireLock(lockPath, owner, options);
  try {
    return await fn();
  } finally {
    await rm(lockPath, { force: true }).catch(() => {});
  }
}
