import { Cron } from "croner";

const MIN_VIABLE_RUN_MS = 120_000;
const HORIZON_72H_MS = 72 * 3_600_000;
const MAX_SAMPLED_RUNS = 300;
const FALLBACK_FLOOR_MS = 1_000;

export interface ScheduleConfig {
  scanCron: string;
  scanTimezone: string;
  scanHeadroomSecs: number;
  dreamEnabled: boolean;
  timeoutMs: number;
}

export interface ScheduleValidation {
  effectiveDreamEnabled: boolean;
  minGapMs: number;
  minAvailableMs: number;
  effectiveMaxBudgetMs: number;
  nextRun: Date;
  warnings: string[];
}

export interface TickPlan {
  mode: "scan" | "dream";
  deadlineMs: number;
  availableMs: number;
  nextTick: Date | null;
  dreamSuppressedForSlot: boolean;
}

export interface SchedulerHandlers {
  onScan: (deadlineMs: number) => Promise<void>;
  onDream: (deadlineMs: number) => Promise<void>;
  onError: (mode: "scan" | "dream", err: unknown) => void;
}

function calendarDayKey(date: Date, timeZone: string): string {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).formatToParts(date);
  const pick = (type: string) =>
    parts.find((p) => p.type === type)?.value ?? "";
  return `${pick("year")}-${pick("month")}-${pick("day")}`;
}

function assertValidTimezone(timeZone: string): void {
  try {
    new Intl.DateTimeFormat("en-US", { timeZone });
  } catch {
    throw new Error(`Invalid SCAN_TIMEZONE: ${timeZone}`);
  }
}

function createProbe(config: ScheduleConfig): Cron {
  assertValidTimezone(config.scanTimezone);
  return new Cron(config.scanCron, {
    timezone: config.scanTimezone,
    paused: true,
  });
}

function sampleUpcomingRuns(probe: Cron, from: Date): Date[] {
  const horizonEnd = from.getTime() + HORIZON_72H_MS;
  const runs = probe.nextRuns(MAX_SAMPLED_RUNS, from);
  if (runs.length < 2) {
    throw new Error("SCAN_CRON must produce at least two upcoming runs");
  }
  const withinHorizon = runs.filter((d) => d.getTime() <= horizonEnd);
  return withinHorizon.length >= 4
    ? withinHorizon
    : runs.slice(0, Math.min(runs.length, 4));
}

function computeMinGapMs(runs: readonly Date[]): number {
  let minGapMs = Number.POSITIVE_INFINITY;
  for (let i = 1; i < runs.length; i += 1) {
    const prev = runs[i - 1];
    const curr = runs[i];
    if (prev && curr) {
      minGapMs = Math.min(minGapMs, curr.getTime() - prev.getTime());
    }
  }
  return minGapMs;
}

function hasSparseDay(runs: readonly Date[], timeZone: string): boolean {
  const counts = new Map<string, number>();
  for (const run of runs) {
    const day = calendarDayKey(run, timeZone);
    counts.set(day, (counts.get(day) ?? 0) + 1);
  }
  const days = [...counts.values()];
  return days.length >= 3
    ? days.slice(1, -1).some((count) => count < 2)
    : days.every((count) => count < 2);
}

export function validateSchedule(
  config: ScheduleConfig,
  now: Date = new Date(),
): ScheduleValidation {
  const probe = createProbe(config);
  const runs = sampleUpcomingRuns(probe, now);
  const firstRun = runs[0];
  if (!firstRun) {
    throw new Error("SCAN_CRON produced no upcoming runs");
  }
  const minGapMs = computeMinGapMs(runs);
  const headroomMs = config.scanHeadroomSecs * 1_000;
  const minAvailableMs = minGapMs - headroomMs;
  if (minAvailableMs <= 0) {
    throw new Error(
      `SCAN_HEADROOM_SECS (${config.scanHeadroomSecs}s) leaves no runtime before shortest SCAN_CRON interval (${Math.round(minGapMs / 1_000)}s)`,
    );
  }

  const warnings: string[] = [];
  let effectiveDreamEnabled = config.dreamEnabled;
  if (minAvailableMs < MIN_VIABLE_RUN_MS) {
    effectiveDreamEnabled = false;
    warnings.push(
      `Shortest available runtime (${Math.round(minAvailableMs / 1_000)}s) is below ${MIN_VIABLE_RUN_MS / 1_000}s floor; suppressing dream cycle`,
    );
  } else if (config.dreamEnabled && hasSparseDay(runs, config.scanTimezone)) {
    effectiveDreamEnabled = false;
    warnings.push(
      `SCAN_CRON "${config.scanCron}" has fewer than 2 slots on a full day; suppressing dream cycle`,
    );
  }

  return {
    effectiveDreamEnabled,
    minGapMs,
    minAvailableMs,
    effectiveMaxBudgetMs: Math.min(config.timeoutMs, minAvailableMs),
    nextRun: firstRun,
    warnings,
  };
}

export function resolveTickPlan(
  probe: Cron,
  now: Date,
  config: ScheduleConfig,
  dreamEnabled: boolean,
): TickPlan {
  const nextTick = probe.nextRun(now);
  const headroomMs = config.scanHeadroomSecs * 1_000;
  const gapMs = nextTick
    ? nextTick.getTime() - now.getTime()
    : config.timeoutMs + headroomMs;
  const availableMs = Math.max(FALLBACK_FLOOR_MS, gapMs - headroomMs);
  const deadlineMs = Math.min(config.timeoutMs, availableMs);
  const isLastOfDay =
    nextTick !== null &&
    calendarDayKey(nextTick, config.scanTimezone) !==
      calendarDayKey(now, config.scanTimezone);

  if (!dreamEnabled || !isLastOfDay) {
    return {
      mode: "scan",
      deadlineMs,
      availableMs,
      nextTick,
      dreamSuppressedForSlot: false,
    };
  }
  if (availableMs < MIN_VIABLE_RUN_MS) {
    return {
      mode: "scan",
      deadlineMs,
      availableMs,
      nextTick,
      dreamSuppressedForSlot: true,
    };
  }
  return {
    mode: "dream",
    deadlineMs,
    availableMs,
    nextTick,
    dreamSuppressedForSlot: false,
  };
}

async function executeScheduledTick(
  probe: Cron,
  tickAt: Date,
  config: ScheduleConfig,
  validation: ScheduleValidation,
  handlers: SchedulerHandlers,
): Promise<void> {
  const plan = resolveTickPlan(
    probe,
    tickAt,
    config,
    validation.effectiveDreamEnabled,
  );
  if (plan.dreamSuppressedForSlot) {
    console.warn(
      `Dream cycle suppressed for slot (${Math.round(plan.availableMs / 1_000)}s available < ${MIN_VIABLE_RUN_MS / 1_000}s floor); running scan instead`,
    );
  }
  const nextIso = plan.nextTick?.toISOString() ?? "none";
  console.log(
    `Starting scheduled ${plan.mode} (budget=${Math.round(plan.deadlineMs / 1_000)}s, headroom=${config.scanHeadroomSecs}s, next=${nextIso})`,
  );
  try {
    if (plan.mode === "dream") {
      await handlers.onDream(plan.deadlineMs);
    } else {
      await handlers.onScan(plan.deadlineMs);
    }
  } catch (err) {
    handlers.onError(plan.mode, err);
  }
}

export async function startScheduler(
  config: ScheduleConfig,
  handlers: SchedulerHandlers,
): Promise<void> {
  const validation = validateSchedule(config);
  for (const warning of validation.warnings) {
    console.warn(`Scheduler warning: ${warning}`);
  }
  const dreamStatus = validation.effectiveDreamEnabled
    ? "enabled (last slot/day)"
    : config.dreamEnabled
      ? "suppressed"
      : "disabled";
  console.log(
    `Scheduler ready: cron="${config.scanCron}" tz=${config.scanTimezone} headroom=${config.scanHeadroomSecs}s max_budget=${Math.round(validation.effectiveMaxBudgetMs / 1_000)}s dream=${dreamStatus} next=${validation.nextRun.toISOString()}`,
  );

  const probe = createProbe(config);
  let inFlight: Promise<void> | undefined;
  let stopping = false;

  const job = new Cron(
    config.scanCron,
    { timezone: config.scanTimezone, protect: true },
    async (self) => {
      if (stopping) return;
      const tickAt = self.currentRun() ?? new Date();
      inFlight = executeScheduledTick(
        probe,
        tickAt,
        config,
        validation,
        handlers,
      );
      try {
        await inFlight;
      } finally {
        inFlight = undefined;
      }
    },
  );

  await waitForStopSignal(async () => {
    stopping = true;
    job.stop();
    await inFlight;
  });
}

function waitForStopSignal(onStop: () => Promise<void>): Promise<void> {
  return new Promise((resolveStop) => {
    let handled = false;
    const shutdown = () => {
      if (handled) return;
      handled = true;
      process.off("SIGINT", shutdown);
      process.off("SIGTERM", shutdown);
      void onStop().finally(resolveStop);
    };
    process.on("SIGINT", shutdown);
    process.on("SIGTERM", shutdown);
  });
}
