import type { TimeframeSnapshot } from "../charts/capture.ts";
import type { RecordedDecision } from "../decisions/contracts.ts";

const TELEGRAM_TEXT_LIMIT = 4_096;
export const TELEGRAM_CAPTION_LIMIT = 1_024;

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

export function visibleHtmlLength(html: string): number {
  return html.replace(/<[^>]+>/g, "").replace(/&(lt|gt|amp);/g, "_").length;
}

export function formatParagraphsHtml(text: string): string {
  const paragraphs = text
    .trim()
    .split(/\r?\n\s*\r?\n/)
    .map((p) => p.replace(/\s+/g, " ").trim())
    .filter(Boolean);
  if (paragraphs.length === 0) return "";
  return paragraphs.map(escapeHtml).join("\n\n");
}

function formatUtcMinute(iso: string): string {
  const match = /^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2})/.exec(iso);
  return match ? `${match[1]} ${match[2]} UTC` : escapeHtml(iso);
}

function actionBadge(action: RecordedDecision["arguments"]["action"]): string {
  return action === "LONG" ? "🟢" : action === "SHORT" ? "🔴" : "⏸️";
}

function formatHeaderLine(decision: RecordedDecision): string {
  const { symbol, action, confidence, market_type } = decision.arguments;
  return `${actionBadge(action)} <b>${escapeHtml(symbol)} — ${action}</b>  <code>${confidence.toFixed(0)}%</code>  <i>(${escapeHtml(market_type)})</i>`;
}

function formatMetaLine(decision: RecordedDecision): string {
  const price = decision.arguments.current_price;
  const timePart = `🕐 <code>${formatUtcMinute(decision.recorded_at_utc)}</code>`;
  return price !== undefined
    ? `💰 <b>Price:</b> <code>${price}</code>  •  ${timePart}`
    : timePart;
}

function formatCompactNum(val: number | null | undefined): string {
  if (val === undefined || val === null || !Number.isFinite(val)) return "—";
  const abs = Math.abs(val);
  if (abs >= 10_000) {
    return val.toLocaleString("en-US", { maximumFractionDigits: 0 });
  }
  if (abs >= 100) {
    return val.toLocaleString("en-US", {
      minimumFractionDigits: 1,
      maximumFractionDigits: 1,
    });
  }
  const digits = abs >= 1 ? 2 : abs >= 0.01 ? 3 : 5;
  return val.toFixed(digits);
}

function formatSignedPwr(val: number | null | undefined): string {
  if (val === undefined || val === null || !Number.isFinite(val)) return "—";
  const abs = Math.abs(val);
  const sign = val > 0 ? "+" : val < 0 ? "-" : "";
  const formatted =
    abs >= 1_000
      ? Math.round(abs).toLocaleString("en-US")
      : abs >= 10
        ? abs.toFixed(1)
        : abs.toFixed(2);
  return `${sign}${formatted}`;
}

function formatEmaDistance(
  close: number,
  ema200: number | null | undefined,
): string {
  if (
    ema200 === undefined ||
    ema200 === null ||
    !Number.isFinite(ema200) ||
    !Number.isFinite(close) ||
    ema200 === 0
  ) {
    return "";
  }
  const pct = ((close - ema200) / ema200) * 100;
  const sign = pct >= 0 ? "+" : "";
  return ` <i>(${sign}${pct.toFixed(1)}%)</i>`;
}

function formatSnapshotCard(s: TimeframeSnapshot): string {
  const atr =
    s.atr_percent != null && Number.isFinite(s.atr_percent)
      ? `${(s.atr_percent * 100).toFixed(1)}%`
      : "—";
  const rssi =
    s.rssi != null && Number.isFinite(s.rssi) ? s.rssi.toFixed(1) : "—";
  const dist = formatEmaDistance(s.close, s.ema200);
  const line1 = `• <b>${escapeHtml(s.timeframe)}</b> — Close <code>${escapeHtml(formatCompactNum(s.close))}</code> · EMA200 <code>${escapeHtml(formatCompactNum(s.ema200))}</code>${dist}`;
  const line2 = `  ATR <code>${atr}</code> · RSSI <code>${rssi}</code> · Pwr <code>${escapeHtml(formatSignedPwr(s.structure_power))}</code>`;
  return `${line1}\n${line2}`;
}

export function formatSnapshotSection(
  snapshots: readonly TimeframeSnapshot[],
): string {
  return `<b>📊 Market Snapshot</b>\n${snapshots.map(formatSnapshotCard).join("\n")}`;
}

export function formatIchingSummaryBlock(
  snapshots: readonly TimeframeSnapshot[],
  ichingReasoning?: string,
): string | null {
  const lines = snapshots
    .filter(
      (s) =>
        typeof s.iching_summary === "string" &&
        s.iching_summary.trim().length > 0,
    )
    .map(
      (s) =>
        `• <b>${escapeHtml(s.timeframe)}:</b> ${escapeHtml((s.iching_summary ?? "").trim())}`,
    );
  const reasoningHtml = ichingReasoning
    ? formatParagraphsHtml(ichingReasoning)
    : "";
  if (lines.length === 0 && !reasoningHtml) return null;
  const parts = ["<b>☯️ Macro Cycle (I-Ching)</b>"];
  if (lines.length > 0) parts.push(lines.join("\n"));
  if (reasoningHtml) parts.push(`<blockquote>${reasoningHtml}</blockquote>`);
  return parts.join("\n");
}

function formatPlanBlock(
  plan: RecordedDecision["arguments"]["trade_plans"][number],
): string {
  const label = escapeHtml(plan.label);
  const rationale = escapeHtml(plan.rationale.trim());
  if (plan.action === "WAIT") {
    const tf = plan.timeframe
      ? ` <code>${escapeHtml(plan.timeframe)}</code>`
      : "";
    return `• <b>${label}</b> — <b>WAIT</b>${tf}\n  <i>${rationale}</i>`;
  }
  const lev = plan.leverage !== null ? ` | <code>${plan.leverage}x</code>` : "";
  return [
    `• <b>${label}</b> — <b>${plan.action}</b> <code>${escapeHtml(plan.timeframe)}</code>`,
    `  Entry <code>${plan.entry}</code> | TP <code>${plan.target}</code> | SL <code>${plan.stop}</code>${lev}`,
    `  <i>${rationale}</i>`,
  ].join("\n");
}

export function formatDecisionCaption(decision: RecordedDecision): string {
  const header = formatHeaderLine(decision);
  const { symbol, action, confidence, current_price } = decision.arguments;
  const priceLine =
    current_price !== undefined
      ? `\n💰 <b>Price:</b> <code>${current_price}</code>`
      : "";
  const caption = `${header}${priceLine}`;
  if (visibleHtmlLength(caption) <= TELEGRAM_CAPTION_LIMIT) return caption;
  if (visibleHtmlLength(header) <= TELEGRAM_CAPTION_LIMIT) return header;
  const fallback = `${actionBadge(action)} ${escapeHtml(symbol)} — ${action} (${confidence.toFixed(0)}%)`;
  return fallback.slice(0, TELEGRAM_CAPTION_LIMIT);
}

function buildDecisionBlocks(
  decision: RecordedDecision,
  snapshots: readonly TimeframeSnapshot[],
  summaryBudget?: number,
): string[] {
  const a = decision.arguments;
  const summaryHtml = formatParagraphsHtml(a.summary);
  const summaryParts = summaryBudget
    ? splitTelegramText(summaryHtml, summaryBudget).map(
        (part) => `<blockquote>${part}</blockquote>`,
      )
    : [`<blockquote>${summaryHtml}</blockquote>`];
  const ichingBlock = formatIchingSummaryBlock(snapshots, a.iching_reasoning);
  const planHeading =
    a.trade_plans.length > 1 ? "<b>📋 Trade Plans</b>" : "<b>📋 Trade Plan</b>";
  return [
    `${formatHeaderLine(decision)}\n${formatMetaLine(decision)}`,
    ...summaryParts,
    ...(snapshots.length > 0 ? [formatSnapshotSection(snapshots)] : []),
    ...(ichingBlock ? [ichingBlock] : []),
    [planHeading, ...a.trade_plans.map(formatPlanBlock)].join("\n"),
  ];
}

export function formatDecisionMessage(
  decision: RecordedDecision,
  snapshots: readonly TimeframeSnapshot[] = [],
): string {
  return buildDecisionBlocks(decision, snapshots).join("\n\n");
}

export function formatDecisionHtmlChunks(
  decision: RecordedDecision,
  snapshots: readonly TimeframeSnapshot[] = [],
  maxLen: number = TELEGRAM_TEXT_LIMIT,
): string[] {
  const full = formatDecisionMessage(decision, snapshots);
  if (full.length <= maxLen) return [full];

  const summaryBudget = Math.max(
    256,
    maxLen - "<blockquote></blockquote>".length,
  );
  return packBlocks(
    buildDecisionBlocks(decision, snapshots, summaryBudget),
    maxLen,
  );
}

function packBlocks(blocks: readonly string[], maxLen: number): string[] {
  const chunks: string[] = [];
  let current = "";
  for (const block of blocks) {
    const candidate = current ? `${current}\n\n${block}` : block;
    if (candidate.length <= maxLen) {
      current = candidate;
      continue;
    }
    if (current) chunks.push(current);
    current = block.length <= maxLen ? block : block.slice(0, maxLen);
  }
  if (current) chunks.push(current);
  return chunks;
}

export function splitTelegramText(
  text: string,
  maxLen: number = TELEGRAM_TEXT_LIMIT,
): string[] {
  if (text.length <= maxLen) return [text];
  const chunks: string[] = [];
  let remaining = text;
  while (remaining.length > maxLen) {
    let cut = remaining.lastIndexOf("\n", maxLen);
    if (cut <= 0) cut = remaining.lastIndexOf(" ", maxLen);
    if (cut <= 0) cut = maxLen;
    chunks.push(remaining.slice(0, cut).trimEnd());
    remaining = remaining.slice(cut).trimStart();
  }
  if (remaining.length > 0) chunks.push(remaining);
  return chunks;
}
