import {
  runAnalysisSession,
  runConsolidationSession,
} from "./agent/session.ts";
import { captureDecisionCharts } from "./charts/capture.ts";
import {
  type AppConfig,
  extractUrlSecrets,
  loadConfig,
  redactSecrets,
} from "./config.ts";
import type {
  DeliveryUpdate,
  RecordedDecision,
} from "./decisions/contracts.ts";
import { evaluateNotificationPolicy } from "./decisions/dedup.ts";
import { startScheduler } from "./scheduler.ts";
import { withStateLock } from "./storage/lock.ts";
import { formatDecisionMessage } from "./telegram/format.ts";
import {
  type DecisionDelivery,
  publishDecisions,
} from "./telegram/publisher.ts";

function decisionKey(d: RecordedDecision): string {
  return `${d.counter}:${d.recorded_at_utc}`;
}

async function prepareDeliveries(
  config: AppConfig,
  decisions: readonly RecordedDecision[],
  priorHistory: readonly RecordedDecision[],
  dryRun: boolean,
): Promise<{ deliveries: DecisionDelivery[]; totalCharts: number }> {
  const seenHistory = [...priorHistory];
  const deliveries: DecisionDelivery[] = [];
  let totalCharts = 0;

  for (const decision of decisions) {
    const verdict = evaluateNotificationPolicy(
      decision,
      seenHistory,
      config.notifyWait,
    );
    const visuals =
      dryRun || verdict.notify
        ? await captureDecisionCharts(config, decision)
        : { charts: [], snapshots: [] };
    totalCharts += visuals.charts.length;
    deliveries.push({
      decision,
      charts: visuals.charts,
      snapshots: visuals.snapshots,
      ...(verdict.notify ? {} : { suppressedReason: verdict.reason }),
    });
    if (verdict.notify) {
      seenHistory.push({ ...decision, notified: true });
    }
  }
  return { deliveries, totalCharts };
}

function logDryRun(
  sessionFile: string | undefined,
  deliveries: readonly DecisionDelivery[],
  totalCharts: number,
): void {
  console.log(`Session transcript: ${sessionFile ?? "none"}`);
  for (const delivery of deliveries) {
    const verdict = delivery.suppressedReason
      ? `SUPPRESSED (${delivery.suppressedReason})`
      : "NOTIFY";
    console.log(`=== DRY-RUN DECISION [${verdict}] ===`);
    console.log(JSON.stringify(delivery.decision, null, 2));
    console.log("=== DRY-RUN TELEGRAM HTML ===");
    console.log(formatDecisionMessage(delivery.decision, delivery.snapshots));
  }
  console.log(
    `Dry-run complete: recorded=${deliveries.length}, charts=${totalCharts}`,
  );
}

async function runCycle(
  config: AppConfig,
  dryRun: boolean,
  timeoutMs?: number,
): Promise<void> {
  const { decisions, priorHistory, sessionFile, updateDelivery } =
    await withStateLock(config.stateDir, "scan", () =>
      runAnalysisSession(config, timeoutMs),
    );
  const { deliveries, totalCharts } = await prepareDeliveries(
    config,
    decisions,
    priorHistory,
    dryRun,
  );

  if (dryRun) {
    logDryRun(sessionFile, deliveries, totalCharts);
    return;
  }

  const deliveredKeys = new Set<string>();
  const report = await publishDecisions(
    config.telegramBotToken,
    config.telegramChatId,
    config.notifyWait,
    deliveries,
    {
      onSent: (sentDecision) => {
        deliveredKeys.add(decisionKey(sentDecision));
      },
    },
  );
  const updates: DeliveryUpdate[] = deliveries.map((d) => {
    const sent = deliveredKeys.has(decisionKey(d.decision));
    return {
      counter: d.decision.counter,
      recorded_at_utc: d.decision.recorded_at_utc,
      notified: sent,
      ...(!sent && d.suppressedReason
        ? { suppression_reason: d.suppressedReason }
        : {}),
    };
  });
  await withStateLock(config.stateDir, "scan-delivery", () =>
    updateDelivery(updates),
  );

  console.log(
    `Scan complete: recorded=${decisions.length}, notified=${report.sent}, charts=${totalCharts}, skipped_wait=${report.skippedWait}, skipped_duplicate=${report.skippedDuplicate}`,
  );
}

async function runDreamCycle(
  config: AppConfig,
  timeoutMs?: number,
): Promise<void> {
  const { sessionFile, kbSummaries } = await withStateLock(
    config.stateDir,
    "dream",
    () => runConsolidationSession(config, timeoutMs),
  );
  const summaryText = kbSummaries
    .map((s) => `${s.topic}:${s.chars}`)
    .join(", ");
  console.log(
    `Dream cycle complete: session=${sessionFile ?? "none"}, kb=[${summaryText}]`,
  );
}

async function runSingleShot(
  config: AppConfig,
  dream: boolean,
  dryRun: boolean,
  secrets: readonly string[],
): Promise<void> {
  try {
    if (dream) {
      await runDreamCycle(config);
    } else {
      await runCycle(config, dryRun);
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    console.error(`Scan failed: ${redactSecrets(msg, secrets)}`);
    process.exit(1);
  }
}

async function main(): Promise<void> {
  const dream =
    process.argv.includes("--dream") || process.argv.includes("--consolidate");
  const dryRun = process.argv.includes("--dry-run");
  const once = process.argv.includes("--once") || dryRun || dream;
  const config = loadConfig(process.env, process.execPath, {
    dryRun: dryRun || dream,
  });
  const secrets = [
    config.llmApiKey,
    config.telegramBotToken,
    ...extractUrlSecrets(config.browserlessUrl),
  ];

  if (once) {
    await runSingleShot(config, dream, dryRun, secrets);
    return;
  }

  await startScheduler(config, {
    onScan: (deadlineMs) => runCycle(config, false, deadlineMs),
    onDream: (deadlineMs) => runDreamCycle(config, deadlineMs),
    onError: (mode, err) => {
      const msg = err instanceof Error ? err.message : String(err);
      console.error(`Scheduled ${mode} failed: ${redactSecrets(msg, secrets)}`);
    },
  });
}

if (import.meta.main) {
  await main();
}
