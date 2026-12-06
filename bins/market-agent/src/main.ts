import { runAnalysisSession } from "./agent/session.ts";
import { captureDecisionCharts } from "./charts/capture.ts";
import {
  type AppConfig,
  extractUrlSecrets,
  loadConfig,
  redactSecrets,
} from "./config.ts";
import { publishDecisions } from "./telegram/publisher.ts";

async function runCycle(config: AppConfig): Promise<void> {
  const { decisions } = await runAnalysisSession(config);
  const deliveries = [];
  let totalCharts = 0;

  for (const decision of decisions) {
    const shouldNotify =
      decision.arguments.action !== "WAIT" || config.notifyWait;
    const visuals = shouldNotify
      ? await captureDecisionCharts(config, decision)
      : { charts: [], snapshots: [] };
    totalCharts += visuals.charts.length;
    deliveries.push({
      decision,
      charts: visuals.charts,
      snapshots: visuals.snapshots,
    });
  }

  const report = await publishDecisions(
    config.telegramBotToken,
    config.telegramChatId,
    config.notifyWait,
    deliveries,
  );
  console.log(
    `Scan complete: recorded=${decisions.length}, notified=${report.sent}, charts=${totalCharts}, skipped_wait=${report.skippedWait}`,
  );
}

async function main(): Promise<void> {
  const once = process.argv.includes("--once");
  const config = loadConfig();
  const secrets = [
    config.llmApiKey,
    config.telegramBotToken,
    ...extractUrlSecrets(config.browserlessUrl),
  ];

  if (once) {
    try {
      await runCycle(config);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      console.error(`Scan failed: ${redactSecrets(msg, secrets)}`);
      process.exit(1);
    }
    return;
  }

  let running = true;
  const stop = () => {
    running = false;
  };
  process.on("SIGINT", stop);
  process.on("SIGTERM", stop);

  while (running) {
    try {
      await runCycle(config);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      console.error(`Scheduled scan failed: ${redactSecrets(msg, secrets)}`);
    }
    if (!running) break;
    await sleepInterruptible(config.scanIntervalSecs * 1_000, () => !running);
  }
}

async function sleepInterruptible(
  ms: number,
  isStopped: () => boolean,
): Promise<void> {
  const step = 1_000;
  let remaining = ms;
  while (remaining > 0 && !isStopped()) {
    await Bun.sleep(Math.min(step, remaining));
    remaining -= step;
  }
}

if (import.meta.main) {
  await main();
}
