# `algotrap-mcp` Roadmap

Stateless Rust stdio MCP server (4 grouped market tools) and `render-chart` standalone HTML + snapshot CLI. See [README.md](../README.md).

## Current State
- MCP tools: `bingx_futures_bars`, `bingx_futures_indicators`, `atr_gap_zones`, and `iching_plum_blossom` (3 flat modes: instant RFC3339, candle-aligned + optional `forecast_bars`, and pure calendar `{timeframe, horizon_bars?, from_datetime?, leap_month_policy?}` returning `current`, `forecast`, and `transitions`).
- Shared `moka` BingX snapshot cache (`900s` TTL) across tools; `model_page` caps responses at `20 KiB` with timeframe continuation.
- `render-chart` CLI outputs fixed HTML + `TimeframeSnapshot` JSON (including `iching_summary`).

## Next
- [ ] Monitor response byte size when agents request multi-row candle windows together with `forecast_bars >= 10` so `model_page` rarely hits `NARROW`.
- [ ] Consider an optional `compact: true` flag on `iching_plum_blossom` forecast mode if agents need `> 20` horizon bars without triggering page limits.
- [ ] Keep `MARKET_AGENT_TICKER_PROFILES` and `render-chart` snapshot schemas aligned with `bins/market-agent`.

## Verification
```bash
cargo test -p algotrap-mcp
cargo clippy -p algotrap-mcp --all-targets -- -D warnings
```
