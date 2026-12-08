# `algotrap-core` Roadmap

Shared pure-Rust library for market models, BingX perpetual-futures klines, synchronous TA operators, selective indicator graph, and Plum Blossom I-Ching computation. See [README.md](../README.md).

## Current State
- `model`: `Kline`, `Timeframe` (`1m`–`1M`), `GapDirection`, `ValidatedTicker`.
- `exchange::bingx`: Async futures kline client (`MAX_LIMIT = 1440`, retry classification, oldest-first normalization).
- `ta`: Stateful/pure TA (`Sma`, `Ema`, `Rma`, `Atr`, `Rsi`, `ReverseRsi`, `BiasReversion`, `Sharpe`, ATR bands, `gap_candidate_facts`) and `ta::iching` (`Q` bottom-line MSB encoding, 8-trigram + 64-hexagram `catalog`, `Ti/Yong` Five-Element `enrich_signal`, `iching_bar_trajectory`, `materialize_iching_forecast`, `find_next_cycle_shift`, `format_cycle_summary`).
- `indicators`: 20-indicator dependency graph (`compute_indicators`), timeframe-duration I-Ching trajectories (`compute_iching_trajectory`), forward horizon wrapper (`compute_iching_forecast`), gap-zone extraction, and flat chart record builder (`build_chart_rows`).
- `time_utils`: UTC candle-close scheduling, `align_bar_open_ms`, and calendar-month-aware `bar_scheduled_close_ms` + `iching_forecast_horizon`.

## Next
- [ ] Add structured summary helpers for multi-horizon `Ti/Yong` element shifts (not only Original hexagram `Q` changes) in `forecast.rs`.
- [ ] Add property tests covering DST-agnostic UTC+08 cast transitions across multi-year leap-month boundaries.
- [ ] Evaluate separating `Gua Qi` / Twelve Sovereigns tidal sector classification as an explicit, non-mixed experimental feature module if empirical `iching-cycles` tracking warrants it.

## Verification
```bash
cargo test -p algotrap-core
cargo clippy -p algotrap-core --all-targets -- -D warnings
```
