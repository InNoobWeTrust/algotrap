import { expect, test } from "bun:test";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  type PublishArguments,
  validatePublishArguments,
} from "./contracts.ts";
import { createDecisionHistory } from "./history.ts";
import { createDecisionTools } from "./tools.ts";

function longArgs(): PublishArguments {
  return {
    symbol: "BTC-USDT",
    market_type: "futures",
    action: "LONG",
    confidence: 78,
    summary:
      "4h reclaimed trend support with positive structure power.\n\nWait for pullbacks to hold above the breakout base before invalidating.",
    iching_reasoning:
      "Original Fu (+0.5) transforming toward Lin with Ti/Yong support signals early constructive accumulation, reinforcing the 4h breakout timing.",
    should_notify: true,
    notify_reason: "Fresh 4h breakout setup not previously notified.",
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
    summary:
      "4h close remains inside the ATR noise band with no directional edge.\n\nStanding aside until a clean range break confirms.",
    iching_reasoning:
      "Original Jian (-21.5) with Mutual Wei Ji indicates unsettled friction before completion, favoring patience rather than forcing an early entry.",
    should_notify: false,
    notify_reason: "No directional setup.",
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

    await history.updateDelivery([
      {
        counter: committed[0].counter,
        recorded_at_utc: committed[0].recorded_at_utc,
        notified: true,
      },
      {
        counter: committed[1].counter,
        recorded_at_utc: committed[1].recorded_at_utc,
        notified: false,
        suppression_reason: "wait_suppressed",
      },
    ]);
    const updated = await history.readRecent();
    expect(updated[0]?.notified).toBe(true);
    expect(updated[1]?.notified).toBe(false);
    expect(updated[1]?.suppression_reason).toBe("wait_suppressed");

    freeze();
    await expect(
      publish.execute("call-4", longArgs(), undefined, undefined, {} as never),
    ).rejects.toThrow("already closed");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("requires iching_reasoning for new publications while reading legacy history entries", async () => {
  const { iching_reasoning: _omitted, ...legacyArgs } = waitArgs();
  expect(() => validatePublishArguments(legacyArgs)).toThrow(
    "complete decision arguments",
  );

  const dir = await mkdtemp(join(tmpdir(), "ma-hist-legacy-"));
  try {
    const file = join(dir, "history.json");
    await writeFile(
      file,
      JSON.stringify([
        {
          counter: 1,
          recorded_at_utc: "2026-12-06T00:00:00.000Z",
          arguments: legacyArgs,
        },
      ]),
      "utf8",
    );
    const history = createDecisionHistory(file, 50);
    const loaded = await history.readRecent();
    expect(loaded.length).toBe(1);
    expect(loaded[0]?.arguments.iching_reasoning).toBeUndefined();
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("collapses consecutive unnotified WAIT entries per symbol while keeping directional and notified records", async () => {
  const dir = await mkdtemp(join(tmpdir(), "ma-hist-collapse-"));
  try {
    const file = join(dir, "history.json");
    const history = createDecisionHistory(file, 50);
    await history.recordBatch([
      {
        counter: 1,
        recorded_at_utc: "2026-12-08T00:00:00.000Z",
        notified: true,
        arguments: longArgs(),
      },
      {
        counter: 2,
        recorded_at_utc: "2026-12-08T00:30:00.000Z",
        notified: false,
        arguments: waitArgs(),
      },
    ]);
    await history.recordBatch([
      {
        counter: 1,
        recorded_at_utc: "2026-12-08T01:00:00.000Z",
        notified: false,
        arguments: waitArgs(),
      },
      {
        counter: 2,
        recorded_at_utc: "2026-12-08T01:30:00.000Z",
        notified: false,
        arguments: { ...waitArgs(), symbol: "BTC-USDT" },
      },
    ]);
    const recent = await history.readRecent();
    expect(recent.length).toBe(3);
    expect(
      recent.map((e) => `${e.arguments.symbol}:${e.arguments.action}`),
    ).toEqual(["BTC-USDT:LONG", "ETH-USDT:WAIT", "BTC-USDT:WAIT"]);
    expect(recent[1]?.recorded_at_utc).toBe("2026-12-08T01:00:00.000Z");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
