# algotrap-mcp

Stateless Rust market-data MCP server (stdio) and chart HTML CLI generator.

## MCP Tools (4 Grouped Tools)

1. `bingx_futures_bars`: OHLCV bars with closed/forming filtering and `parent={timeframe, open_utc}` child slot alignment.
2. `bingx_futures_indicators`: selective TA computation over full fetch history (`limit`), with an optional `indicators` array parameter to request only needed columns (defaults to `ema200`, `atr`, `atr_percent`, `rssi`, `structure_power`, `volume_sma`).
3. `atr_gap_zones`: prior qualifying ATR gap zones strictly before the latest displayed candle.
4. `iching_plum_blossom`: Plum Blossom (Meihua Yishu) hexagram cast and Ti/Yong Five-Element macro-cycle readings in three flat modes: instant (`{datetime, leap_month_policy}`), candle-aligned (`{symbol, ..., forecast_bars?}`), or pure calendar forward horizon & cycle transitions (`{timeframe, horizon_bars?, from_datetime?, leap_month_policy?}`). Uses bottom-line MSB six-bit identity `Q` (`0..=63`, `energy = Q - 31.5`).

Optional environment variable `MARKET_AGENT_TICKER_PROFILES` supplies a JSON array of `{ symbol, timeframes, sl_percent, tol_percent }` defaults.

## CLI Subcommand

Accepts a JSON payload as a single argument or on stdin (`symbol` required; `timeframes`, `sl_percent`, `tol_percent`, and `limit` optional):

```bash
algotrap-mcp render-chart '{"symbol":"BTC-USDT","timeframes":["4h"],"sl_percent":0.02,"tol_percent":0.01}'
```

Writes `{ "symbol": "...", "charts": { "<tf>": "<html>..." }, "snapshots": { "<tf>": { ... } } }` to stdout.

See [docs/roadmap.md](docs/roadmap.md) for active package work and verification commands.
