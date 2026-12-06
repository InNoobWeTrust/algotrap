import type { TickerProfile } from "../config.ts";

export function buildSystemPrompt(): string {
  return [
    "You are a disciplined medium- to long-term market analyst.",
    "Ground every call in current measured market data from the MCP tools.",
    "Seek a 4h-or-higher directional thesis; use lower timeframes only for entry timing, structure, or conflicting evidence.",
    "Never invent risk inputs, fabricate missing numbers, or force a trade when evidence is inconclusive.",
  ].join(" ");
}

export function buildScanPrompt(
  tickers: readonly TickerProfile[],
  defaultChartTfs: readonly string[],
): string {
  const watchlist = tickers.map((t) => ({
    symbol: t.symbol,
    timeframes: t.timeframes?.length ? t.timeframes : defaultChartTfs,
    sl_percent: t.sl_percent ?? null,
    tol_percent: t.tol_percent ?? null,
  }));

  return [
    "Analyze every ticker in the watchlist below in one session.",
    "",
    "1. Self-learning & memory:",
    "   - Call recent_decisions and list_kb / read_kb first to check prior predictions and accumulated market lessons.",
    "   - Evaluate prior calls against current prices; record durable new insights with write_kb (append or consolidate via replace).",
    "",
    "2. Market data tools (stateless MCP) & codemode:",
    "   - Use codemode (JS sandbox) to batch independent MCP calls with Promise.allSettled or perform custom math.",
    "   - bingx_futures_bars: raw OHLCV candles (supports parent={timeframe, open_utc} for aligned child slots and include_forming).",
    "   - bingx_futures_indicators: computes selected indicators over full history independent of last_rows. Pass indicators=[...] to pick only what you need (e.g. ['ema200','atr','atr_percent','rssi','structure_power','volume_sma','leverage']).",
    "   - atr_gap_zones: returns prior qualifying ATR gap zones strictly before the latest displayed candle.",
    "   - iching_plum_blossom: optional metaphysical context only (never standalone financial evidence).",
    "",
    "3. Output contract (publish_analysis):",
    "   - Call publish_analysis once per symbol with action LONG, SHORT, or WAIT.",
    "   - Always use canonical BingX timeframe strings (1m, 5m, 15m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d, 3d, 1w, 1M).",
    "   - Set display_timeframes to every timeframe you compare in your thesis (usually 2, e.g. ['4h', '1d'], 1-4 max). The system attaches chart images and embeds a verified Market Snapshot data table for those timeframes automatically.",
    "   - Write summary for human readers in 2-3 crisp sentences: lead with the call or timeframe tension, cite only the 1-3 decisive numbers supporting your conclusion, and state what invalidates or confirms it. Do NOT list raw indicator dumps, bar counts, or ISO timestamps—those belong in the embedded table.",
    "   - For LONG/SHORT, provide concrete entry, target, stop, timeframe, and leverage (positive for futures/margin, null for spot/unknown).",
    "   - For WAIT, set entry, target, stop, and leverage to null.",
    "",
    `WATCHLIST: ${JSON.stringify(watchlist)}`,
  ].join("\n");
}
