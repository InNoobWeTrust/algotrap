import { expect, test } from "bun:test";
import type { RecordedDecision } from "./contracts.ts";
import {
  evaluateNotificationPolicy,
  timeframeDurationMs,
  wasDecisionNotified,
} from "./dedup.ts";

function makeEntry(
  overrides: {
    symbol?: string;
    action?: "LONG" | "SHORT" | "WAIT";
    timeframe?: "4h" | "1d";
    entry?: number;
    target?: number;
    stop?: number;
    recorded_at_utc?: string;
    notified?: boolean;
    should_notify?: boolean;
  } = {},
): RecordedDecision {
  const action = overrides.action ?? "LONG";
  const tf = overrides.timeframe ?? "4h";
  return {
    counter: 1,
    recorded_at_utc: overrides.recorded_at_utc ?? "2026-12-07T16:15:00.000Z",
    ...(overrides.notified !== undefined
      ? { notified: overrides.notified }
      : {}),
    arguments: {
      symbol: overrides.symbol ?? "BTC-USDT",
      market_type: "futures",
      action,
      confidence: 80,
      summary: "Primary thesis.\n\nInvalidation level.",
      iching_reasoning: "Macro cycle reading.",
      ...(overrides.should_notify !== undefined
        ? { should_notify: overrides.should_notify }
        : {}),
      notify_reason: "Signal evaluation.",
      trade_plans: [
        action === "WAIT"
          ? {
              label: "Wait",
              action: "WAIT",
              timeframe: tf,
              entry: null,
              target: null,
              stop: null,
              leverage: null,
              rationale: "Stand aside",
            }
          : {
              label: "Primary",
              action,
              timeframe: tf,
              entry: overrides.entry ?? 46_000,
              target: overrides.target ?? 49_000,
              stop: overrides.stop ?? 44_500,
              leverage: 5,
              rationale: "Setup",
            },
      ],
    },
  };
}

test("allows first directional call and respects WAIT suppression flag", () => {
  const first = makeEntry({ should_notify: true });
  expect(evaluateNotificationPolicy(first, [], false)).toEqual({
    notify: true,
  });

  const wait = makeEntry({ action: "WAIT" });
  expect(evaluateNotificationPolicy(wait, [], false)).toEqual({
    notify: false,
    reason: "wait_suppressed",
  });
  expect(evaluateNotificationPolicy(wait, [], true)).toEqual({
    notify: true,
  });
});

test("suppresses model-flagged duplicates and same-candle duplicates even if model forgets", () => {
  const prior = makeEntry({
    recorded_at_utc: "2026-12-07T16:05:00.000Z",
    notified: true,
  });

  const modelSuppressed = makeEntry({
    recorded_at_utc: "2026-12-07T16:20:00.000Z",
    should_notify: false,
  });
  expect(evaluateNotificationPolicy(modelSuppressed, [prior], false)).toEqual({
    notify: false,
    reason: "model_dedup",
  });

  const sameBarDuplicate = makeEntry({
    recorded_at_utc: "2026-12-07T16:35:00.000Z",
    should_notify: true,
    entry: 46_100,
    target: 49_100,
    stop: 44_550,
  });
  expect(evaluateNotificationPolicy(sameBarDuplicate, [prior], false)).toEqual({
    notify: false,
    reason: "same_candle_duplicate",
  });
});

test("suppresses cross-boundary cooldown duplicate and allows material level shift or flip", () => {
  const prior = makeEntry({
    recorded_at_utc: "2026-12-07T19:50:00.000Z",
    notified: true,
  });

  const cooldownDup = makeEntry({
    recorded_at_utc: "2026-12-07T20:15:00.000Z",
    should_notify: true,
  });
  expect(evaluateNotificationPolicy(cooldownDup, [prior], false)).toEqual({
    notify: false,
    reason: "cooldown_duplicate",
  });

  const revised = makeEntry({
    recorded_at_utc: "2026-12-07T20:15:00.000Z",
    should_notify: true,
    entry: 47_500,
  });
  expect(evaluateNotificationPolicy(revised, [prior], false)).toEqual({
    notify: true,
  });

  const flipped = makeEntry({
    recorded_at_utc: "2026-12-07T20:05:00.000Z",
    action: "SHORT",
    should_notify: true,
  });
  expect(evaluateNotificationPolicy(flipped, [prior], false)).toEqual({
    notify: true,
  });

  const tfChanged = makeEntry({
    recorded_at_utc: "2026-12-07T20:05:00.000Z",
    timeframe: "1d",
    should_notify: true,
  });
  expect(evaluateNotificationPolicy(tfChanged, [prior], false)).toEqual({
    notify: true,
  });
});

test("infers legacy notified flag cleanly and resolves timeframe durations", () => {
  expect(wasDecisionNotified(makeEntry({ action: "LONG" }))).toBe(true);
  expect(wasDecisionNotified(makeEntry({ action: "WAIT" }))).toBe(false);
  expect(
    wasDecisionNotified(makeEntry({ action: "LONG", notified: false })),
  ).toBe(false);
  expect(timeframeDurationMs("4h")).toBe(4 * 3_600_000);
  expect(timeframeDurationMs("1d")).toBe(86_400_000);
});
