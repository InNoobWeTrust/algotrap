import { describe, expect, test } from "bun:test";
import { Cron } from "croner";
import {
  resolveTickPlan,
  type ScheduleConfig,
  validateSchedule,
} from "./scheduler.ts";

function makeScheduleConfig(
  overrides: Partial<ScheduleConfig> = {},
): ScheduleConfig {
  return {
    scanCron: "1,31 * * * *",
    scanTimezone: "UTC",
    scanHeadroomSecs: 300,
    dreamEnabled: true,
    timeoutMs: 600_000,
    ...overrides,
  };
}

describe("validateSchedule", () => {
  test("accepts default 30m UTC schedule with 300s headroom", () => {
    const cfg = makeScheduleConfig();
    const res = validateSchedule(cfg, new Date("2026-12-09T00:00:00Z"));
    expect(res.minGapMs).toBe(1_800_000);
    expect(res.minAvailableMs).toBe(1_500_000);
    expect(res.effectiveMaxBudgetMs).toBe(600_000);
    expect(res.effectiveDreamEnabled).toBe(true);
    expect(res.warnings).toEqual([]);
    expect(res.nextRun.toISOString()).toBe("2026-12-09T00:01:00.000Z");
  });

  test("warns and suppresses dream on sparse once-daily schedule", () => {
    const cfg = makeScheduleConfig({ scanCron: "0 12 * * *" });
    const res = validateSchedule(cfg, new Date("2026-12-09T00:00:00Z"));
    expect(res.effectiveDreamEnabled).toBe(false);
    expect(res.warnings.length).toBe(1);
    expect(res.warnings[0]).toContain("fewer than 2 slots");
  });

  test("warns and suppresses dream when remaining runtime is under 120s floor", () => {
    const cfg = makeScheduleConfig({
      scanCron: "*/5 * * * *",
      scanHeadroomSecs: 240,
    });
    const res = validateSchedule(cfg, new Date("2026-12-09T00:00:00Z"));
    expect(res.minGapMs).toBe(300_000);
    expect(res.minAvailableMs).toBe(60_000);
    expect(res.effectiveDreamEnabled).toBe(false);
    expect(res.warnings.length).toBe(1);
    expect(res.warnings[0]).toContain("suppressing dream cycle");
  });

  test("fails fast when headroom equals or exceeds shortest cron interval", () => {
    expect(() =>
      validateSchedule(
        makeScheduleConfig({
          scanCron: "*/5 * * * *",
          scanHeadroomSecs: 300,
        }),
        new Date("2026-12-09T00:00:00Z"),
      ),
    ).toThrow("SCAN_HEADROOM_SECS");

    expect(() =>
      validateSchedule(
        makeScheduleConfig({
          scanCron: "*/5 * * * *",
          scanHeadroomSecs: 360,
        }),
        new Date("2026-12-09T00:00:00Z"),
      ),
    ).toThrow("SCAN_HEADROOM_SECS");
  });

  test("rejects invalid cron expression and invalid timezone", () => {
    expect(() =>
      validateSchedule(makeScheduleConfig({ scanCron: "invalid cron" })),
    ).toThrow();
    expect(() =>
      validateSchedule(makeScheduleConfig({ scanTimezone: "Mars/Olympus" })),
    ).toThrow("SCAN_TIMEZONE");
  });
});

function planAt(isoUtc: string, overrides: Partial<ScheduleConfig> = {}) {
  const cfg = makeScheduleConfig(overrides);
  const probe = new Cron(cfg.scanCron, {
    timezone: cfg.scanTimezone,
    paused: true,
  });
  return resolveTickPlan(probe, new Date(isoUtc), cfg, cfg.dreamEnabled);
}

describe("resolveTickPlan dream swap", () => {
  test("swaps only the last UTC slot of the day into dream mode", () => {
    const beforeLast = planAt("2026-12-09T23:01:00Z");
    expect(beforeLast.mode).toBe("scan");
    expect(beforeLast.dreamSuppressedForSlot).toBe(false);

    const lastOfDay = planAt("2026-12-09T23:31:00Z");
    expect(lastOfDay.mode).toBe("dream");
    expect(lastOfDay.nextTick?.toISOString()).toBe("2026-12-10T00:01:00.000Z");

    const firstOfNextDay = planAt("2026-12-10T00:01:00Z");
    expect(firstOfNextDay.mode).toBe("scan");
  });

  test("respects non-UTC SCAN_TIMEZONE day boundary", () => {
    // 16:31Z == 23:31+07:00 (last slot of day in Asia/Ho_Chi_Minh)
    expect(
      planAt("2026-12-09T16:31:00Z", { scanTimezone: "Asia/Ho_Chi_Minh" }).mode,
    ).toBe("dream");

    // 23:31Z == 06:31+07:00 (morning in Asia/Ho_Chi_Minh -> regular scan)
    expect(
      planAt("2026-12-09T23:31:00Z", { scanTimezone: "Asia/Ho_Chi_Minh" }).mode,
    ).toBe("scan");
  });

  test("keeps last slot as scan when DREAM_ENABLED is false", () => {
    const plan = planAt("2026-12-09T23:31:00Z", { dreamEnabled: false });
    expect(plan.mode).toBe("scan");
    expect(plan.dreamSuppressedForSlot).toBe(false);
  });
});

describe("resolveTickPlan deadlines", () => {
  test("clamps deadlineMs to availableMs when timeoutMs exceeds gap minus headroom", () => {
    const clamped = planAt("2026-12-09T23:01:00Z", { timeoutMs: 1_800_000 });
    expect(clamped.availableMs).toBe(1_500_000);
    expect(clamped.deadlineMs).toBe(1_500_000);

    const capped = planAt("2026-12-09T23:01:00Z", { timeoutMs: 600_000 });
    expect(capped.deadlineMs).toBe(600_000);
  });

  test("suppresses dream on an irregular last-of-day slot below 120s floor", () => {
    // Runs at :00 and :58 each hour -> 23:58 to 00:00 is 120s; with 90s headroom only 30s remains
    const plan = planAt("2026-12-09T23:58:00Z", {
      scanCron: "0,58 * * * *",
      scanHeadroomSecs: 90,
      timeoutMs: 600_000,
    });
    expect(plan.availableMs).toBe(30_000);
    expect(plan.deadlineMs).toBe(30_000);
    expect(plan.mode).toBe("scan");
    expect(plan.dreamSuppressedForSlot).toBe(true);
  });
});
