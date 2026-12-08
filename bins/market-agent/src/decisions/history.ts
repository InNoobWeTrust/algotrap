import { randomUUID } from "node:crypto";
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import {
  type DecisionHistory,
  type DeliveryUpdate,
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
    async updateDelivery(updates) {
      await applyDeliveryUpdates(historyFile, updates);
    },
  };
}

async function writeHistoryAtomic(
  historyFile: string,
  entries: readonly RecordedDecision[],
): Promise<void> {
  for (const decision of entries) {
    validateRecordedDecision(decision);
  }
  await mkdir(dirname(historyFile), { recursive: true, mode: 0o700 });
  const tmpFile = join(dirname(historyFile), `.${randomUUID()}.history.tmp`);
  try {
    await writeFile(tmpFile, JSON.stringify(entries, null, 2), "utf8");
    await rename(tmpFile, historyFile);
  } catch (err) {
    await rm(tmpFile, { force: true }).catch(() => {});
    throw err;
  }
}

function collapsePriorUnnotifiedWait(
  entries: RecordedDecision[],
  decision: RecordedDecision,
): void {
  if (decision.arguments.action !== "WAIT" || decision.notified === true) {
    return;
  }
  const sym = decision.arguments.symbol.trim().toLowerCase();
  const lastIdx = entries.findLastIndex(
    (entry) => entry.arguments.symbol.trim().toLowerCase() === sym,
  );
  const prior = lastIdx >= 0 ? entries[lastIdx] : undefined;
  if (prior && prior.arguments.action === "WAIT" && prior.notified !== true) {
    entries.splice(lastIdx, 1);
  }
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
  const entries = await readHistory(historyFile);
  for (const decision of decisions) {
    collapsePriorUnnotifiedWait(entries, decision);
    entries.push(decision);
  }
  await writeHistoryAtomic(historyFile, entries.slice(-maxEntries));
}

async function applyDeliveryUpdates(
  historyFile: string,
  updates: readonly DeliveryUpdate[],
): Promise<void> {
  if (updates.length === 0) return;
  const entries = await readHistory(historyFile);
  const byKey = new Map(
    updates.map((u) => [`${u.counter}:${u.recorded_at_utc}`, u]),
  );
  let changed = false;
  const next = entries.map((entry) => {
    const upd = byKey.get(`${entry.counter}:${entry.recorded_at_utc}`);
    if (!upd) return entry;
    changed = true;
    const updated: RecordedDecision = { ...entry, notified: upd.notified };
    if (upd.suppression_reason) {
      updated.suppression_reason = upd.suppression_reason;
    } else {
      delete updated.suppression_reason;
    }
    return updated;
  });
  if (changed) {
    await writeHistoryAtomic(historyFile, next);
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
