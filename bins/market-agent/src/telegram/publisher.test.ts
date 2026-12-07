import { expect, test } from "bun:test";
import { Api } from "grammy";
import { screenshotHtmlViaBrowserless } from "../charts/capture.ts";
import type { RecordedDecision } from "../decisions/contracts.ts";
import {
  formatDecisionMessage,
  formatIchingSummaryBlock,
  formatParagraphsHtml,
  formatSnapshotSection,
  splitTelegramText,
  visibleHtmlLength,
} from "./format.ts";
import { publishDecisions } from "./publisher.ts";

function makeDecision(
  symbol: string,
  action: "LONG" | "WAIT",
): RecordedDecision {
  return {
    counter: 1,
    recorded_at_utc: "2026-12-06T00:00:00.000Z",
    arguments: {
      symbol,
      market_type: "futures",
      action,
      confidence: action === "LONG" ? 80 : 40,
      summary: `${symbol} ${action} primary thesis.\n\nSecond paragraph on invalidation.`,
      iching_reasoning:
        action === "LONG"
          ? "Original Fu with Ti/Yong support favors nascent upside expansion."
          : "Original Jian warns of obstruction; patience preserves capital.",
      should_notify: action === "LONG",
      notify_reason:
        action === "LONG" ? "New breakout." : "No directional setup.",
      trade_plans: [
        action === "LONG"
          ? {
              label: "Primary",
              action: "LONG",
              timeframe: "4h",
              entry: 100,
              target: 110,
              stop: 96,
              leverage: 5,
              rationale: "Trend breakout",
            }
          : {
              label: "Wait",
              action: "WAIT",
              timeframe: "4h",
              entry: null,
              target: null,
              stop: null,
              leverage: null,
              rationale: "No edge",
            },
      ],
    },
  };
}

test("splits long text cleanly at line boundaries", () => {
  const text = `${"line-a ".repeat(10)}\n${"line-b ".repeat(10)}`;
  const chunks = splitTelegramText(text, 80);
  expect(chunks.length).toBeGreaterThan(1);
  for (const chunk of chunks) {
    expect(chunk.length).toBeLessThanOrEqual(80);
  }
});

test("sends Browserless screenshot payload with readiness check", async () => {
  let screenshotReq: Record<string, unknown> | undefined;
  const mockFetch = (async (
    _url: string | URL | Request,
    init?: RequestInit,
  ) => {
    screenshotReq = JSON.parse(String(init?.body)) as Record<string, unknown>;
    return new Response(new Uint8Array([137, 80, 78, 71]), {
      status: 200,
      headers: { "Content-Type": "image/png" },
    });
  }) as typeof fetch;

  const png = await screenshotHtmlViaBrowserless(
    "http://browserless:3000",
    "<html></html>",
    mockFetch,
  );
  expect(png.byteLength).toBe(4);
  expect(screenshotReq?.viewport).toEqual({ width: 1080, height: 1080 });
  expect(typeof (screenshotReq?.waitForFunction as { fn?: string })?.fn).toBe(
    "string",
  );
});

test("formats Telegram HTML safely with multi-paragraph quotes, rich Snapshot cards, and I-Ching reasoning", () => {
  const decision = makeDecision("BTC-USDT", "LONG");
  decision.arguments.current_price = 92_000;
  decision.arguments.summary =
    "RSSI 49.4 > MA 44.0 & close < EMA200.\n\nSecond paragraph waits for clean acceptance.";
  decision.arguments.iching_reasoning = undefined;
  decision.arguments.trade_plans[0].rationale = "Wait for a & b > c breakout";
  const snapshots = [
    {
      timeframe: "4h",
      open_utc: "2026-12-06T12:00:00Z",
      bars: 999,
      close: 46_394.1,
      ema200: 62_736.1,
      atr_percent: 0.0385,
      rssi: 49.44,
      structure_power: -112.34,
    },
    {
      timeframe: "1d",
      open_utc: "2026-12-05T00:00:00Z",
      bars: 999,
      close: 43_061.1,
      ema200: 72_883.2,
      atr_percent: 0.0649,
      rssi: 30.26,
      structure_power: -4257.3,
    },
  ];
  const section = formatSnapshotSection(snapshots);
  expect(section).toContain("<b>📊 Market Snapshot</b>");
  expect(section).toContain("• <b>4h</b> — Close <code>46,394</code>");
  expect(section).toContain("<i>(-26.0%)</i>");
  expect(section).toContain("• <b>1d</b> — Close <code>43,061</code>");
  expect(section).not.toContain("<pre>");
  expect(section).not.toContain("<table>");

  const html = formatDecisionMessage(decision, snapshots);
  expect(html).toContain("🟢 <b>BTC-USDT — LONG</b>");
  expect(html).toContain(
    "<blockquote>RSSI 49.4 &gt; MA 44.0 &amp; close &lt; EMA200.\n\nSecond paragraph waits for clean acceptance.</blockquote>",
  );
  expect(html).toContain("<b>📊 Market Snapshot</b>\n• <b>4h</b>");
  expect(html).not.toContain("Macro Cycle (I-Ching)");
  expect(html).toContain("<i>Wait for a &amp; b &gt; c breakout</i>");
  expect(visibleHtmlLength("<b>hi &amp; bye</b>")).toBe(8);
  expect(formatParagraphsHtml("First line.\n\n\nSecond <line> & more.")).toBe(
    "First line.\n\nSecond &lt;line&gt; &amp; more.",
  );
});

test("includes escaped I-Ching macro-cycle readings and model reasoning blockquote", () => {
  const decision = makeDecision("BTC-USDT", "LONG");
  decision.arguments.iching_reasoning =
    "Cycle shifts from Waiting to The Well (<inflection>).\n\nConfidence remains measured until supply breaks.";
  const snapshots = [
    {
      timeframe: "4h",
      open_utc: "2026-12-06T12:00:00Z",
      bars: 999,
      close: 92_000,
      iching_summary: "䷗ 復 Fu (+0.5) → ䷁ 坤 Kun · L1 用生體 & <next>",
    },
  ];
  const block = formatIchingSummaryBlock(
    snapshots,
    decision.arguments.iching_reasoning,
  );
  expect(block).toContain("<b>☯️ Macro Cycle (I-Ching)</b>");
  expect(block).toContain("• <b>4h:</b>");
  expect(block).toContain("&amp; &lt;next&gt;");
  expect(block).toContain(
    "<blockquote>Cycle shifts from Waiting to The Well (&lt;inflection&gt;).\n\nConfidence remains measured until supply breaks.</blockquote>",
  );
  const msg = formatDecisionMessage(decision, snapshots);
  expect(msg).toContain("<b>☯️ Macro Cycle (I-Ching)</b>");
});

function makeCapturingApi(failPhoto = false) {
  const calls: Array<{ method: string; payload: Record<string, unknown> }> = [];
  const api = new Api("test-token");
  api.config.use(async (_prev, method, payload) => {
    calls.push({ method, payload: payload as Record<string, unknown> });
    if (failPhoto && method === "sendPhoto") {
      return { ok: false, error_code: 400, description: "Bad photo" } as never;
    }
    return {
      ok: true,
      result: {
        message_id: 1,
        date: 0,
        chat: { id: 1, type: "private" },
      } as never,
    };
  });
  return { api, calls };
}

test("sends LONG chart via grammy with HTML parse_mode and skips WAIT when notifyWait=false", async () => {
  const { api, calls } = makeCapturingApi();

  const png = new Uint8Array([137, 80, 78, 71]);
  const longItem = {
    decision: makeDecision("BTC-USDT", "LONG"),
    charts: [{ timeframe: "4h", png }],
  };
  const waitItem = { decision: makeDecision("ETH-USDT", "WAIT"), charts: [] };

  const suppressed = await publishDecisions(
    "test-token",
    "1",
    false,
    [longItem, waitItem],
    { api },
  );
  expect(suppressed).toEqual({ sent: 1, skippedWait: 1, skippedDuplicate: 0 });
  expect(calls.map((c) => c.method)).toEqual(["sendPhoto"]);
  expect(calls[0]?.payload.parse_mode).toBe("HTML");
  expect(String(calls[0]?.payload.caption)).toContain(
    "🟢 <b>BTC-USDT — LONG</b>",
  );

  const dupItem = {
    decision: makeDecision("BTC-USDT", "LONG"),
    charts: [],
    suppressedReason: "same_candle_duplicate" as const,
  };
  const dupReport = await publishDecisions(
    "test-token",
    "1",
    false,
    [dupItem],
    {
      api,
    },
  );
  expect(dupReport).toEqual({ sent: 0, skippedWait: 0, skippedDuplicate: 1 });

  const withWait = await publishDecisions("test-token", "1", true, [waitItem], {
    api,
  });
  expect(withWait).toEqual({ sent: 1, skippedWait: 0, skippedDuplicate: 0 });
  expect(calls.map((c) => c.method)).toEqual(["sendPhoto", "sendMessage"]);
  expect(calls[1]?.payload.parse_mode).toBe("HTML");
});

test("sends media group for multi-chart alerts and splits captions over 1024 chars", async () => {
  const { api, calls } = makeCapturingApi();

  const base = makeDecision("BTC-USDT", "LONG");
  base.arguments.summary = "x".repeat(1_200);
  const png = new Uint8Array([137, 80, 78, 71]);
  await publishDecisions(
    "test-token",
    "1",
    false,
    [
      {
        decision: base,
        charts: [
          { timeframe: "4h", png },
          { timeframe: "1d", png },
        ],
      },
    ],
    { api },
  );
  expect(calls[0]?.method).toBe("sendMediaGroup");
  const media = calls[0]?.payload.media as Array<{
    caption?: string;
    parse_mode?: string;
  }>;
  expect(media[0]?.parse_mode).toBe("HTML");
  expect(media[0]?.caption?.length ?? 0).toBeLessThanOrEqual(1024);
  expect(
    calls
      .slice(1)
      .every(
        (c) => c.method === "sendMessage" && c.payload.parse_mode === "HTML",
      ),
  ).toBe(true);
});

test("falls back to HTML text message when sendPhoto fails", async () => {
  const { api, calls } = makeCapturingApi(true);

  const origErr = console.error;
  console.error = () => {};
  try {
    const report = await publishDecisions(
      "test-token",
      "1",
      false,
      [
        {
          decision: makeDecision("BTC-USDT", "LONG"),
          charts: [{ timeframe: "4h", png: new Uint8Array([1]) }],
        },
      ],
      { api },
    );
    expect(report).toEqual({ sent: 1, skippedWait: 0, skippedDuplicate: 0 });
    expect(calls.map((c) => c.method)).toEqual(["sendPhoto", "sendMessage"]);
    expect(calls[1]?.payload.parse_mode).toBe("HTML");
  } finally {
    console.error = origErr;
  }
});
