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

export function formatSnapshotTable(
  snapshots: readonly TimeframeSnapshot[],
): string {
  const headers = ["TF", "Close", "EMA200", "ATR%", "RSSI", "Pwr"];
  const rows = snapshots.map((s) => [
    s.timeframe,
    formatCompactNum(s.close),
    formatCompactNum(s.ema200),
    s.atr_percent != null && Number.isFinite(s.atr_percent)
      ? `${(s.atr_percent * 100).toFixed(1)}%`
      : "—",
    s.rssi != null && Number.isFinite(s.rssi) ? s.rssi.toFixed(1) : "—",
    formatSignedPwr(s.structure_power),
  ]);
  const widths = headers.map((h, col) =>
    Math.max(h.length, ...rows.map((r) => (r[col] ?? "").length)),
  );
  const padRow = (cells: readonly string[]) =>
    cells
      .map((cell, col) =>
        col === 0
          ? cell.padEnd(widths[col] ?? cell.length)
          : cell.padStart(widths[col] ?? cell.length),
      )
      .join(" ");
  const sep = widths.map((w) => "-".repeat(w)).join(" ");
  return [padRow(headers), sep, ...rows.map(padRow)].join("\n");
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

export function formatDecisionMessage(
  decision: RecordedDecision,
  snapshots: readonly TimeframeSnapshot[] = [],
): string {
  const a = decision.arguments;
  const parts = [
    formatHeaderLine(decision),
    formatMetaLine(decision),
    "",
    `<blockquote>${escapeHtml(a.summary.trim())}</blockquote>`,
  ];
  if (snapshots.length > 0) {
    parts.push(
      "",
      `<b>📊 Market Snapshot</b>\n<pre>${escapeHtml(formatSnapshotTable(snapshots))}</pre>`,
    );
  }
  const planHeading =
    a.trade_plans.length > 1 ? "<b>📋 Trade Plans</b>" : "<b>📋 Trade Plan</b>";
  parts.push("", planHeading, ...a.trade_plans.map((p) => formatPlanBlock(p)));
  return parts.join("\n");
}

export function formatDecisionHtmlChunks(
  decision: RecordedDecision,
  snapshots: readonly TimeframeSnapshot[] = [],
  maxLen: number = TELEGRAM_TEXT_LIMIT,
): string[] {
  const full = formatDecisionMessage(decision, snapshots);
  if (full.length <= maxLen) return [full];

  const quoteOverhead = "<blockquote></blockquote>".length;
  const summaryBudget = Math.max(256, maxLen - quoteOverhead);
  const summaryParts = splitTelegramText(
    escapeHtml(decision.arguments.summary.trim()),
    summaryBudget,
  ).map((part) => `<blockquote>${part}</blockquote>`);

  const blocks = [
    `${formatHeaderLine(decision)}\n${formatMetaLine(decision)}`,
    ...summaryParts,
    ...(snapshots.length > 0
      ? [
          `<b>📊 Market Snapshot</b>\n<pre>${escapeHtml(formatSnapshotTable(snapshots))}</pre>`,
        ]
      : []),
    decision.arguments.trade_plans.length > 1
      ? "<b>📋 Trade Plans</b>"
      : "<b>📋 Trade Plan</b>",
    ...decision.arguments.trade_plans.map((p) => formatPlanBlock(p)),
  ];
  return packBlocks(blocks, maxLen);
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
