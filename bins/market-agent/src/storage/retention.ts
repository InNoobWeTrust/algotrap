import { readdir, stat, unlink } from "node:fs/promises";
import { join } from "node:path";

const DAY_MS = 86_400_000;

export async function pruneOldTranscripts(
  sessionDir: string,
  retentionDays: number,
  softBytes: number = 128_000_000,
  nowMs: number = Date.now(),
): Promise<{ deleted: string[]; remainingBytes: number }> {
  const entries = await readdir(sessionDir, { withFileTypes: true });
  const files: Array<{ path: string; size: number; mtimeMs: number }> = [];
  let totalBytes = 0;

  for (const entry of entries) {
    if (!entry.isFile() || !entry.name.endsWith(".jsonl")) continue;
    const path = join(sessionDir, entry.name);
    const st = await stat(path);
    totalBytes += st.size;
    files.push({ path, size: st.size, mtimeMs: st.mtimeMs });
  }

  if (totalBytes < softBytes) {
    return { deleted: [], remainingBytes: totalBytes };
  }

  const cutoffMs = nowMs - retentionDays * DAY_MS;
  const deleted: string[] = [];
  let remainingBytes = totalBytes;
  for (const file of files) {
    if (file.mtimeMs < cutoffMs) {
      await unlink(file.path);
      deleted.push(file.path);
      remainingBytes -= file.size;
    }
  }
  return { deleted, remainingBytes };
}
