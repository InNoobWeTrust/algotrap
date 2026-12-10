# algotrap-core

Shared Rust library providing:
- `model`: `Kline`, `Timeframe`, `GapDirection`, `ValidatedTicker`
- `exchange::bingx`: BingX perpetual-futures kline client (`MAX_LIMIT = 1440`, oldest-first normalization)
- `ta`: synchronous stateful/pure TA operators (`Sma`, `Ema`, `Rma`, `Atr`, `Rsi`, `ReverseRsi`, `BiasReversion`, `Sharpe`, `bar_bias`, `body_ratio`, ATR bands, `gap_candidate_facts`) and Plum Blossom `iching` casting/trajectories
- `indicators`: selective 20-indicator dependency graph (`compute_indicators`), timeframe-duration I-Ching trajectories (`compute_iching_trajectory`), pure-Rust gap-zone extraction (`extract_recent_gap_zones`), and flat chart record builder (`build_chart_rows`)
- `time_utils`: UTC candle-close and schedule-alignment helpers

See [docs/roadmap.md](docs/roadmap.md) for active package work and verification commands.
