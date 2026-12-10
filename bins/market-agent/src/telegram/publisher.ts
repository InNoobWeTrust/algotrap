import { Api, InputFile } from "grammy";
import type { ChartImage, TimeframeSnapshot } from "../charts/capture.ts";
import { redactSecrets } from "../config.ts";
import type { RecordedDecision } from "../decisions/contracts.ts";
import type { SuppressionReason } from "../decisions/dedup.ts";
import {
  formatDecisionCaption,
  formatDecisionHtmlChunks,
  formatDecisionMessage,
  TELEGRAM_CAPTION_LIMIT,
  visibleHtmlLength,
} from "./format.ts";

export interface DecisionDelivery {
  decision: RecordedDecision;
  charts: ChartImage[];
  snapshots?: readonly TimeframeSnapshot[];
  suppressedReason?: SuppressionReason;
}

export interface PublishReport {
  sent: number;
  skippedWait: number;
  skippedDuplicate: number;
}

export interface PublishOptions {
  api?: Api;
  onSent?: (decision: RecordedDecision) => Promise<void> | void;
}

export async function publishDecisions(
  token: string,
  chatId: string,
  notifyWait: boolean,
  items: readonly DecisionDelivery[],
  options: PublishOptions = {},
): Promise<PublishReport> {
  const api = options.api ?? new Api(token);
  let sent = 0;
  let skippedWait = 0;
  let skippedDuplicate = 0;

  for (const item of items) {
    if (item.suppressedReason) {
      if (item.suppressedReason === "wait_suppressed") {
        skippedWait += 1;
      } else {
        skippedDuplicate += 1;
      }
      continue;
    }
    if (item.decision.arguments.action === "WAIT" && !notifyWait) {
      skippedWait += 1;
      continue;
    }
    await sendSingleDecision(api, chatId, token, item);
    await options.onSent?.(item.decision);
    sent += 1;
  }
  return { sent, skippedWait, skippedDuplicate };
}

async function sendSingleDecision(
  api: Api,
  chatId: string,
  token: string,
  { decision, charts, snapshots = [] }: DecisionDelivery,
): Promise<void> {
  const chunks = formatDecisionHtmlChunks(decision, snapshots);
  if (charts.length === 0) {
    await sendHtmlChunks(api, chatId, chunks);
    return;
  }

  const fullText = formatDecisionMessage(decision, snapshots);
  const symbol = decision.arguments.symbol;
  const fitsCaption = visibleHtmlLength(fullText) <= TELEGRAM_CAPTION_LIMIT;
  const caption = fitsCaption ? fullText : formatDecisionCaption(decision);

  try {
    await sendChartMedia(api, chatId, symbol, caption, charts);
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    console.error(
      `Telegram media upload failed for ${symbol}: ${redactSecrets(msg, [token])}`,
    );
    await sendHtmlChunks(api, chatId, chunks);
    return;
  }

  if (!fitsCaption) {
    await sendHtmlChunks(api, chatId, chunks);
  }
}

async function sendChartMedia(
  api: Api,
  chatId: string,
  symbol: string,
  caption: string,
  charts: readonly ChartImage[],
): Promise<void> {
  if (charts.length === 1) {
    const chart = charts[0];
    await api.sendPhoto(
      chatId,
      new InputFile(chart.png, `${symbol}-${chart.timeframe}.png`),
      { caption, parse_mode: "HTML" },
    );
    return;
  }
  const media = charts.slice(0, 10).map((chart, idx) => ({
    type: "photo" as const,
    media: new InputFile(chart.png, `${symbol}-${chart.timeframe}.png`),
    ...(idx === 0 ? { caption, parse_mode: "HTML" as const } : {}),
  }));
  await api.sendMediaGroup(chatId, media);
}

async function sendHtmlChunks(
  api: Api,
  chatId: string,
  chunks: readonly string[],
): Promise<void> {
  for (const chunk of chunks) {
    await api.sendMessage(chatId, chunk, { parse_mode: "HTML" });
  }
}
