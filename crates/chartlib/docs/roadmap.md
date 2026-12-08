# `chartlib` Roadmap

Shared chart document contracts (`DatasetKey`, `InteractiveDataset`, `ForecastRecord`, `FixedChartDocument`) and Lightweight Charts 5.0.8 + Web Awesome 3.14.0 HTML renderer. See [README.md](../README.md).

## Current State
- Validates strictly increasing candle timestamps, gap-zone bounds, and forward-only finite `ForecastRecord` arrays (`validate_interactive_dataset`, `forecast_records_from_bars`, `to_timeframe_payload`).
- `interactive.html` renders 4 panes: Price + EMA200 + ATR bands + Gap Zones + Volume; Structure Power; ATR Reversion; and Pane 3 I-Ching (`NOW` vertical divider primitive, dimmed future horizon lines, `NOW:` + `Ti/Yong` + `Next +Nb` watermark, and `#iching-hover` crosshair HUD).
- `render_fixed_html` injects inline JSON + `data-chart-state="ready"` bridge for Browserless PNG capture.

## Next
- [ ] Check Pane 3 watermark truncation/wrapping on narrow mobile viewports (`< 480px`) and 1080×1080 Browserless captures when Chinese + Pinyin + English labels are long.
- [ ] Add a headless Browserless smoke check verifying `data-chart-state="ready"` and non-overlapping Pane 3 text on live `render_fixed_html` output.

## Verification
```bash
cargo test -p chartlib
cargo clippy -p chartlib --all-targets -- -D warnings
```
