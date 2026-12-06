import { randomUUID } from "node:crypto";
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import {
  type DecisionHistory,
  type RecordedDecision,
  validateRecordedDecision,
} from "./contracts.ts";

export function createDecisionHistory(
  historyFile: string,
  maxEntries: number,
): DecisionHistory {
  return {
    async readRecent() {
      const entries = await readHistory(historyFile);
      return entries.slice(-maxEntries);
    },
    async recordBatch(decisions) {
      await appendDecisions(historyFile, maxEntries, decisions);
    },
  };
}

async function appendDecisions(
  historyFile: string,
  maxEntries: number,
  decisions: readonly RecordedDecision[],
): Promise<void> {
  if (decisions.length === 0) return;
  for (const decision of decisions) {
    validateRecordedDecision(decision);
  }
  await mkdir(dirname(historyFile), { recursive: true, mode: 0o700 });
  const entries = await readHistory(historyFile);
  entries.push(...decisions);
  const retained = entries.slice(-maxEntries);
  const tmpFile = join(dirname(historyFile), `.${randomUUID()}.history.tmp`);
  try {
    await writeFile(tmpFile, JSON.stringify(retained, null, 2), "utf8");
    await rename(tmpFile, historyFile);
  } catch (err) {
    await rm(tmpFile, { force: true }).catch(() => {});
    throw err;
  }
}

async function readHistory(file: string): Promise<RecordedDecision[]> {
  let raw: string;
  try {
    raw = await readFile(file, "utf8");
  } catch (err) {
    if (isEnoent(err)) return [];
    throw err;
  }
  const parsed: unknown = JSON.parse(raw);
  if (!Array.isArray(parsed)) {
    throw new TypeError("Decision history JSON must be an array");
  }
  return parsed.map((entry) => {
    validateRecordedDecision(entry);
    return entry;
  });
}

function isEnoent(err: unknown): boolean {
  return (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    err.code === "ENOENT"
  );
}
