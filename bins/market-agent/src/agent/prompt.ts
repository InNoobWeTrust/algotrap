import type { TickerProfile } from "../config.ts";

export function buildSystemPrompt(): string {
  return [
    "You are a disciplined medium- to long-term market analyst.",
    "Ground every call in current measured market data from the MCP tools, synthesized with I-Ching macro-cycle crowd psychology.",
    "Seek a 4h-or-higher directional thesis; use lower timeframes only for entry timing, structure, or conflicting evidence.",
    "Write clear, uncrowded paragraphs for human readers: never cram multiple raw numbers into one sentence.",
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
    "   - Call recent_decisions and list_kb / read_kb first to check prior predictions, delivery status (notified: true/false), and accumulated market lessons.",
    "   - Evaluate prior calls against current prices; record durable new insights with write_kb (append or consolidate via replace), including empirical crowd-psychology observations in 'iching-cycles' when market regimes turn around hexagram transitions.",
    "",
    "2. Market data tools (stateless MCP) & codemode:",
    "   - Use codemode (JS sandbox) to batch independent MCP calls with Promise.allSettled or perform custom math.",
    "   - bingx_futures_bars: raw OHLCV candles (supports parent={timeframe, open_utc} for aligned child slots and include_forming).",
    "   - bingx_futures_indicators: computes selected indicators over full history independent of last_rows. Pass indicators=[...] to pick only what you need (e.g. ['ema200','atr','atr_percent','rssi','structure_power','volume_sma','leverage']).",
    "   - atr_gap_zones: returns prior qualifying ATR gap zones strictly before the latest displayed candle.",
    "   - iching_plum_blossom: encodes the deterministic macro-cycle environment influencing collective market psychology. Use {symbol, timeframes, forecast_bars} (or {timeframe, horizon_bars, from_datetime?}) to inspect both current/recent bar readings and upcoming cycle transitions:",
    "     * Original hexagram (本卦) reflects the active macro climate (Q 0–63 bottom-line MSB; energy = Q - 31.5, positive = rising Yang from the base).",
    "     * Mutual hexagram (互卦) reveals the hidden internal buildup/tension beneath surface price action.",
    "     * Transformed hexagram (变卦) and moving line (1=emerging root .. 6=climax/reversal) show the near-term directional tendency.",
    "     * Ti/Yong Wu Xing (體用) evaluates whether the external environment nourishes (用生體 support), aligns with (比和), advances under (體克用), drains (體生用), or pressures (用克體) the core state.",
    "     * Forward 'forecast' and 'transitions' anticipate upcoming macro-cycle shifts so you can extrapolate or interpolate when crowd sentiment may accelerate, stall, or turn—always synthesize this macro-psychology context with measured price structure, indicators, and gap zones rather than trading I-Ching alone.",
    "",
    "3. Output contract (publish_analysis):",
    "   - Call publish_analysis once per symbol with action LONG, SHORT, or WAIT.",
    "   - Always use canonical BingX timeframe strings (1m, 5m, 15m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d, 3d, 1w, 1M).",
    "   - Set display_timeframes to every timeframe you compare in your thesis (usually 2, e.g. ['4h', '1d'], 1-4 max). The system attaches chart images and embeds Market Snapshot cards for those timeframes automatically.",
    "   - Required iching_reasoning: BEFORE committing your action/confidence, synthesize your iching_plum_blossom readings in 1-2 short plain-language paragraphs. Explain what the active Original, Mutual, and Transformed hexagrams, Ti/Yong element dynamics, and upcoming horizon transitions imply about crowd psychology, and explicitly state how this macro-cycle read shaped your call, timing, or sizing.",
    "   - Summary formatting: write 2-3 short, readable paragraphs separated by a blank line (\\n\\n). Paragraph 1: state the core call and higher- vs lower-timeframe tension. Paragraph 2: cite only 1-2 decisive structural levels per sentence (do NOT pack multiple raw indicator numbers, bar counts, or ISO timestamps—those live in the Market Snapshot cards). Paragraph 3: state what confirms action or invalidates the thesis.",
    "   - Deduplication (should_notify & notify_reason): ALWAYS record your true current market stance in action, and check notified entries in recent_decisions for that symbol BEFORE setting should_notify. Set should_notify=false if a notified=true post already sent the same symbol, direction, and timeframe (e.g. same 4h candle or unchanged thesis/levels) with nothing materially new. Set should_notify=true ONLY for a new actionable setup, direction flip, new closed-bar confirmation materially revising levels/thesis, or urgent invalidation update.",
    "   - For LONG/SHORT, provide concrete entry, target, stop, timeframe, and leverage (positive for futures/margin, null for spot/unknown).",
    "   - For WAIT, set entry, target, stop, and leverage to null.",
    "",
    `WATCHLIST: ${JSON.stringify(watchlist)}`,
  ].join("\n");
}
