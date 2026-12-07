import { expect, test } from "bun:test";
import { loadConfig } from "../config.ts";
import type {
  CANONICAL_TIMEFRAMES,
  RecordedDecision,
} from "../decisions/contracts.ts";
import {
  buildBrowserlessScreenshotUrl,
  captureDecisionCharts,
  resolveDecisionTimeframes,
  type TimeframeSnapshot,
} from "./capture.ts";

function makeDecision(
  timeframes: Array<string | null>,
  displayTimeframes?: string[],
): RecordedDecision {
  return {
    counter: 1,
    recorded_at_utc: "2026-12-06T00:00:00.000Z",
    arguments: {
      symbol: "BTC-USDT",
      market_type: "futures",
      action: "LONG",
      confidence: 80,
      summary: "4h breakout summary",
      iching_reasoning: "Supportive macro cycle inflection.",
      should_notify: true,
      notify_reason: "Fresh 4h breakout.",
      ...(displayTimeframes
        ? {
            display_timeframes:
              displayTimeframes as (typeof CANONICAL_TIMEFRAMES)[number][],
          }
        : {}),
      trade_plans: timeframes.map((tf, i) => ({
        label: `Plan ${i + 1}`,
        action: "LONG",
        timeframe: (tf ?? "4h") as (typeof CANONICAL_TIMEFRAMES)[number],
        entry: 100,
        target: 110,
        stop: 95,
        leverage: 5,
        rationale: "Trend",
      })),
    },
  };
}

function sampleSnapshot(tf: string): TimeframeSnapshot {
  return {
    timeframe: tf,
    open_utc: "2026-12-06T12:00:00Z",
    bars: 999,
    close: 46_394.1,
    ema200: 62_736.1,
    atr_percent: 0.0385,
    rssi: 49.44,
    structure_power: -112.34,
  };
}

test("buildBrowserlessScreenshotUrl preserves auth token query and base path", () => {
  expect(buildBrowserlessScreenshotUrl("http://browserless:3000/")).toBe(
    "http://browserless:3000/screenshot",
  );
  expect(
    buildBrowserlessScreenshotUrl(
      "https://chrome.browserless.io/chromium?token=secret123",
    ),
  ).toBe("https://chrome.browserless.io/chromium/screenshot?token=secret123");
});

test("resolveDecisionTimeframes merges display_timeframes ahead of trade_plans and falls back cleanly", () => {
  const withDisplay = makeDecision(["1d"], ["4h", "1d", "1W"]);
  expect(resolveDecisionTimeframes(withDisplay, undefined, ["15m"])).toEqual([
    "4h",
    "1d",
    "1w",
  ]);

  const decision = makeDecision(["4H", "Daily", "1M"]);
  expect(resolveDecisionTimeframes(decision, undefined, ["1d"])).toEqual([
    "4h",
    "1M",
  ]);

  const badDecision = makeDecision(["Daily"]);
  const profile = { symbol: "BTC-USDT", default_tf: "1D", timeframes: ["4h"] };
  expect(resolveDecisionTimeframes(badDecision, profile, ["1h"])).toEqual([
    "1d",
  ]);
});

test("captureDecisionCharts returns charts and ordered snapshots and keeps snapshots on screenshot error", async () => {
  const cfg = loadConfig({
    TICKERS: '[{"symbol":"BTC-USDT","sl_percent":0.02,"tol_percent":0.01}]',
    LLM_API_BASE: "https://api.example.com/v1",
    LLM_API_KEY: "sk-secret",
    LLM_MODEL: "test-model",
    TELEGRAM_BOT_TOKEN: "123456:tg-token",
    TELEGRAM_CHAT_ID: "-1001",
    BROWSERLESS_URL: "https://chrome.browserless.io?token=bl-secret-token",
  });
  const png = new Uint8Array([137, 80, 78, 71]);
  const snap4h = sampleSnapshot("4h");
  const snap1d = sampleSnapshot("1d");
  const visuals = await captureDecisionCharts(
    cfg,
    makeDecision(["4h"], ["4h", "1d"]),
    {
      renderCharts: async () => ({
        charts: { "4h": "<html>4h</html>", "1d": "<html>1d</html>" },
        snapshots: { "1d": snap1d, "4h": snap4h },
      }),
      screenshot: async () => png,
    },
  );
  expect(visuals).toEqual({
    charts: [
      { timeframe: "4h", png },
      { timeframe: "1d", png },
    ],
    snapshots: [snap4h, snap1d],
  });

  const logged: string[] = [];
  const origErr = console.error;
  console.error = (...args: unknown[]) =>
    logged.push(args.map(String).join(" "));
  try {
    const partial = await captureDecisionCharts(cfg, makeDecision(["4h"]), {
      renderCharts: async () => ({
        charts: { "4h": "<html>4h</html>" },
        snapshots: { "4h": snap4h },
      }),
      screenshot: async () => {
        throw new Error(
          "POST https://chrome.browserless.io?token=bl-secret-token/screenshot failed",
        );
      },
    });
    expect(partial).toEqual({ charts: [], snapshots: [snap4h] });
    expect(logged[0]).not.toContain("bl-secret-token");
    expect(logged[0]).toContain("[REDACTED]");
  } finally {
    console.error = origErr;
  }
});
