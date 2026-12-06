import { expect, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { PublishArguments } from "./contracts.ts";
import { createDecisionHistory } from "./history.ts";
import { createDecisionTools } from "./tools.ts";

function longArgs(): PublishArguments {
  return {
    symbol: "BTC-USDT",
    market_type: "futures",
    action: "LONG",
    confidence: 78,
    summary: "4h EMA200 reclaim with positive structure power.",
    current_price: 92000,
    trade_plans: [
      {
        label: "Primary",
        action: "LONG",
        timeframe: "4h",
        entry: 91800,
        target: 96000,
        stop: 90000,
        leverage: 5,
        rationale: "4h trend alignment",
      },
    ],
  };
}

function waitArgs(): PublishArguments {
  return {
    symbol: "ETH-USDT",
    market_type: "futures",
    action: "WAIT",
    confidence: 45,
    summary: "4h close inside ATR noise band; no directional edge.",
    trade_plans: [
      {
        label: "Standby",
        action: "WAIT",
        timeframe: "4h",
        entry: null,
        target: null,
        stop: null,
        leverage: null,
        rationale: "Wait for breakout",
      },
    ],
  };
}

test("buffers decisions in memory until commit() and exposes them via recent_decisions", async () => {
  const dir = await mkdtemp(join(tmpdir(), "ma-hist-"));
  try {
    const history = createDecisionHistory(join(dir, "history.json"), 50);
    const { tools, freeze, commit } = createDecisionTools(history);
    const [publish, recent] = tools;

    await publish.execute(
      "call-1",
      longArgs(),
      undefined,
      undefined,
      {} as never,
    );
    await publish.execute(
      "call-2",
      waitArgs(),
      undefined,
      undefined,
      {} as never,
    );

    expect(await history.readRecent()).toEqual([]);
    const readRes = await recent.execute(
      "call-3",
      {},
      undefined,
      undefined,
      {} as never,
    );
    expect((readRes.details as unknown[]).length).toBe(2);

    const committed = await commit();
    expect(committed.map((d) => d.arguments.action)).toEqual(["LONG", "WAIT"]);
    expect((await history.readRecent()).length).toBe(2);

    freeze();
    await expect(
      publish.execute("call-4", longArgs(), undefined, undefined, {} as never),
    ).rejects.toThrow("already closed");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
