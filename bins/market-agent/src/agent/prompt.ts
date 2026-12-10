import type { TickerProfile } from "../config.ts";

function formatWatchlist(
  tickers: readonly TickerProfile[],
  defaultChartTfs: readonly string[],
) {
  return JSON.stringify(
    tickers.map((t) => ({
      symbol: t.symbol,
      timeframes: t.timeframes?.length ? t.timeframes : defaultChartTfs,
      sl_percent: t.sl_percent ?? null,
      tol_percent: t.tol_percent ?? null,
    })),
  );
}

export function buildSystemPrompt(): string {
  return [
    "You are a disciplined medium- to long-term market analyst.",
    "Ground every call in current measured market data from the MCP tools, synthesized with I-Ching macro-cycle crowd psychology.",
    "Seek a 4h-or-higher directional thesis; use 1h and forming 4h bars to detect live moves early rather than lagging closed-bar snapshots.",
    "Write clear, uncrowded paragraphs for human readers: never cram multiple raw numbers into one sentence.",
    "Never invent risk inputs, fabricate missing numbers, or force a trade when evidence is genuinely inconclusive.",
  ].join(" ");
}

export function buildScanPrompt(
  tickers: readonly TickerProfile[],
  defaultChartTfs: readonly string[],
): string {
  return [
    "Analyze every ticker in the watchlist below in one session.",
    "",
    "1. Prior context (read-only during scans):",
    "   - Call recent_decisions and list_kb / read_kb first to check prior calls, notified delivery status, and distilled market lessons.",
    "   - Focus on fresh market evaluation; KB consolidation and retrospective scoring happen in the separate daily dream cycle.",
    "",
    "2. Market data tools (stateless MCP) & codemode:",
    "   - Use codemode (JS sandbox) to batch independent MCP calls with Promise.allSettled.",
    "   - Inspect BOTH closed higher-timeframe bars (4h, 1d) AND live intra-bar price action (bingx_futures_bars / bingx_futures_indicators with include_forming: true on 4h, plus 1h bars) so 30-minute scans catch emerging breakouts or rejections promptly.",
    "   - bingx_futures_indicators: computes selected indicators over full history independent of last_rows (e.g. ['ema200','atr','atr_percent','rssi','structure_power','volume_sma','leverage']).",
    "   - atr_gap_zones: returns prior qualifying ATR gap zones strictly before the latest displayed candle.",
    "   - iching_plum_blossom: encodes the deterministic macro-cycle environment influencing collective market psychology. Use {symbol, timeframes, forecast_bars} (or {timeframe, horizon_bars, from_datetime?}) to inspect current/forming bar readings and upcoming cycle transitions:",
    "     * Original hexagram (本卦) reflects the active macro climate (Q 0–63 bottom-line MSB; energy = Q - 31.5, positive = rising Yang from the base).",
    "     * Mutual hexagram (互卦) reveals hidden internal buildup/tension beneath surface price action.",
    "     * Transformed hexagram (变卦) and moving line (1=emerging root .. 6=climax/reversal) show the near-term directional tendency.",
    "     * Ti/Yong Wu Xing (體用) evaluates whether the environment nourishes (用生體 support), aligns with (比和), advances under (體克用), drains (體生用), or pressures (用克體) the core state.",
    "",
    "3. Actionable setups vs WAIT & output contract (publish_analysis):",
    "   - Call publish_analysis once per symbol with action LONG, SHORT, or WAIT.",
    "   - Publish LONG or SHORT whenever 4h/1d structure, live 1h/forming momentum, and I-Ching cycle context align with clear stop and target levels. If price has already moved away from a broken pivot, use a disciplined pullback/retest limit entry rather than defaulting to WAIT.",
    "   - Reserve WAIT strictly for genuinely conflicting signals or choppy no-edge ranges.",
    "   - Always use canonical BingX timeframe strings (1m, 5m, 15m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d, 3d, 1w, 1M).",
    "   - Set display_timeframes to every timeframe compared in your thesis (usually 2, e.g. ['4h', '1d'], 1-4 max).",
    "   - Required iching_reasoning: BEFORE committing your action/confidence, synthesize your iching_plum_blossom readings in 1-2 short plain-language paragraphs explaining how Original, Mutual, Transformed, Ti/Yong, and upcoming transitions shaped your call, timing, or sizing.",
    "   - Summary formatting: write 2-3 short, readable paragraphs separated by a blank line (\\n\\n), citing at most 1-2 decisive levels per sentence.",
    "   - Deduplication (should_notify & notify_reason): ALWAYS record your true stance in action, and inspect notified=true entries in recent_decisions. Set should_notify=false if an already-notified post covers the same symbol, direction, timeframe, and levels with nothing materially new; set should_notify=true for new setups, direction flips, or material level/thesis updates.",
    "   - For LONG/SHORT, provide concrete entry, target, stop, timeframe, and leverage (positive for futures/margin, null for spot/unknown). For WAIT, set entry, target, stop, and leverage to null.",
    "",
    `WATCHLIST: ${formatWatchlist(tickers, defaultChartTfs)}`,
  ].join("\n");
}

export function buildDreamSystemPrompt(): string {
  return [
    "You are a retrospective trading analyst and knowledge-base curator running an end-of-day dream/consolidation cycle.",
    "Your sole job is to audit prior decisions against actual market outcomes and distill concise, high-signal knowledge across the persistent KB.",
    "Do NOT attempt to publish trade alerts; focus strictly on honest outcome evaluation, identifying missed opportunities (such as overly conservative WAITs), and pruning repetitive noise.",
  ].join(" ");
}

export function buildDreamPrompt(
  tickers: readonly TickerProfile[],
  defaultChartTfs: readonly string[],
): string {
  return [
    "Run the daily knowledge-base consolidation and retrospective review.",
    "",
    "1. Audit prior decisions & read existing KB:",
    "   - Call recent_decisions and list_kb first, then call read_kb on every non-empty topic.",
    "   - Fetch recent 4h and 1d bars (and iching_plum_blossom if evaluating cycle turns) via codemode for the watchlist below to verify how prior LONG, SHORT, and WAIT calls actually played out.",
    "   - Explicitly check whether repeated WAITs missed clear tradable breakouts or breakdowns and record what early 1h/forming-4h signals were overlooked.",
    "",
    "2. Consolidate & prune KB topics (write_kb with mode='replace'):",
    "   - Replace bloated, repetitive, or chronological audit logs with clean, structured, durable knowledge.",
    "   - Target <= 6,000-8,000 chars per topic (hard max 12,000 chars for mode='replace'). Never preserve 'repeated snapshot, no new bars' fluff.",
    "   - Distribute insights cleanly into the right topics: 'lessons-learned' (execution & timing rules), 'iching-cycles' (empirical hexagram/Ti-Yong/transition correlations vs outcomes), 'successful-setups', 'false-signal-patterns', 'ticker-personalities', 'market-regimes', and 'cross-ticker-signals'.",
    "   - Ensure every surviving claim cites real observed outcomes without inventing unverified numbers.",
    "",
    `WATCHLIST: ${formatWatchlist(tickers, defaultChartTfs)}`,
  ].join("\n");
}
