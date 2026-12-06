# algotrap-mcp

Stateless Rust market-data MCP server (stdio) and chart HTML CLI generator.

## MCP Tools (4 Grouped Tools)

1. `bingx_futures_bars`: OHLCV bars with closed/forming filtering and `parent={timeframe, open_utc}` child slot alignment.
2. `bingx_futures_indicators`: selective TA computation over full fetch history (`limit`), with an optional `indicators` array parameter to request only needed columns (defaults to `ema200`, `atr`, `atr_percent`, `rssi`, `structure_power`, `volume_sma`).
3. `atr_gap_zones`: prior qualifying ATR gap zones strictly before the latest displayed candle.
4. `iching_plum_blossom`: Plum Blossom hexagram cast for an explicit RFC3339 instant or bar `[open, open + timeframe_duration)` trajectories (metaphysical context only, not financial evidence).

Optional environment variable `MARKET_AGENT_TICKER_PROFILES` supplies a JSON array of `{ symbol, timeframes, sl_percent, tol_percent }` defaults.

## CLI Subcommand

Accepts a JSON payload as a single argument or on stdin (`symbol` required; `timeframes`, `sl_percent`, `tol_percent`, and `limit` optional):

```bash
algotrap-mcp render-chart '{"symbol":"BTC-USDT","timeframes":["4h"],"sl_percent":0.02,"tol_percent":0.01}'
```

Writes `{ "symbol": "...", "charts": { "<tf>": "<html>..." }, "snapshots": { "<tf>": { ... } } }` to stdout.
