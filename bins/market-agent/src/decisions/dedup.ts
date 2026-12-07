import type { RecordedDecision } from "./contracts.ts";

export type SuppressionReason =
  | "wait_suppressed"
  | "model_dedup"
  | "same_candle_duplicate"
  | "cooldown_duplicate";

export interface NotificationVerdict {
  notify: boolean;
  reason?: SuppressionReason;
}

const MINUTE_MS = 60_000;
const DAY_MS = 86_400_000;
const LEVEL_TOLERANCE = 0.01;

const TIMEFRAME_MS: Readonly<Record<string, number>> = {
  "1m": MINUTE_MS,
  "5m": 5 * MINUTE_MS,
  "15m": 15 * MINUTE_MS,
  "30m": 30 * MINUTE_MS,
  "1h": 60 * MINUTE_MS,
  "2h": 120 * MINUTE_MS,
  "4h": 240 * MINUTE_MS,
  "6h": 360 * MINUTE_MS,
  "8h": 480 * MINUTE_MS,
  "12h": 720 * MINUTE_MS,
  "1d": DAY_MS,
  "3d": 3 * DAY_MS,
  "1w": 7 * DAY_MS,
  "1M": 30 * DAY_MS,
};

export function timeframeDurationMs(tf: string): number {
  return TIMEFRAME_MS[tf] ?? 4 * 60 * MINUTE_MS;
}

export function wasDecisionNotified(entry: RecordedDecision): boolean {
  return entry.notified ?? entry.arguments.action !== "WAIT";
}

function findLastNotifiedForSymbol(
  priorHistory: readonly RecordedDecision[],
  symbol: string,
): RecordedDecision | undefined {
  const target = symbol.trim().toLowerCase();
  for (let i = priorHistory.length - 1; i >= 0; i -= 1) {
    const entry = priorHistory[i];
    if (
      entry &&
      entry.arguments.symbol.trim().toLowerCase() === target &&
      wasDecisionNotified(entry)
    ) {
      return entry;
    }
  }
  return undefined;
}

function primaryDirectionalPlan(decision: RecordedDecision) {
  const action = decision.arguments.action;
  if (action === "WAIT") return undefined;
  return decision.arguments.trade_plans.find((p) => p.action === action);
}

function relativeDiffWithin(a: number, b: number, tolerance: number): boolean {
  const denom = Math.max(Math.abs(a), Math.abs(b), 1e-9);
  return Math.abs(a - b) / denom <= tolerance;
}

function levelsWithinTolerance(
  prevPlan: { entry: number; target: number; stop: number },
  curPlan: { entry: number; target: number; stop: number },
  tolerance: number,
): boolean {
  return (
    relativeDiffWithin(prevPlan.entry, curPlan.entry, tolerance) &&
    relativeDiffWithin(prevPlan.target, curPlan.target, tolerance) &&
    relativeDiffWithin(prevPlan.stop, curPlan.stop, tolerance)
  );
}

export function evaluateNotificationPolicy(
  decision: RecordedDecision,
  priorHistory: readonly RecordedDecision[],
  notifyWait: boolean,
): NotificationVerdict {
  const args = decision.arguments;
  if (args.action === "WAIT") {
    return notifyWait
      ? { notify: true }
      : { notify: false, reason: "wait_suppressed" };
  }
  if (args.should_notify === false) {
    return { notify: false, reason: "model_dedup" };
  }

  const prev = findLastNotifiedForSymbol(priorHistory, args.symbol);
  if (!prev || prev.arguments.action !== args.action) {
    return { notify: true };
  }

  const prevPlan = primaryDirectionalPlan(prev);
  const curPlan = primaryDirectionalPlan(decision);
  if (
    !prevPlan ||
    !curPlan ||
    prevPlan.action === "WAIT" ||
    curPlan.action === "WAIT" ||
    prevPlan.timeframe !== curPlan.timeframe
  ) {
    return { notify: true };
  }

  if (!levelsWithinTolerance(prevPlan, curPlan, LEVEL_TOLERANCE)) {
    return { notify: true };
  }

  const prevMs = Date.parse(prev.recorded_at_utc);
  const curMs = Date.parse(decision.recorded_at_utc);
  if (!Number.isFinite(prevMs) || !Number.isFinite(curMs) || curMs < prevMs) {
    return { notify: true };
  }

  const tfMs = timeframeDurationMs(curPlan.timeframe);
  if (Math.floor(prevMs / tfMs) === Math.floor(curMs / tfMs)) {
    return { notify: false, reason: "same_candle_duplicate" };
  }
  if (curMs - prevMs < tfMs) {
    return { notify: false, reason: "cooldown_duplicate" };
  }
  return { notify: true };
}
