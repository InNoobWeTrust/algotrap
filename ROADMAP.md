# algotrap Roadmap

Workspace-level milestone and package tracking for `algotrap`. See [docs/architecture.md](docs/architecture.md) for system boundaries and [docs/decisions.md](docs/decisions.md) for settled architecture decisions.

## Package Status

| Package | Role | Current Focus | Tracker |
|---|---|---|---|
| `crates/core` | TA operators, BingX client, `Q`-encoded I-Ching & Ti/Yong math | Hardening cycle horizons & empirical evaluation hooks | [crates/core/docs/roadmap.md](crates/core/docs/roadmap.md) |
| `crates/chartlib` | Shared LWC 5 + Web Awesome 3 contract and HTML renderer | Visual polish & Browserless snapshot regression checks | [crates/chartlib/docs/roadmap.md](crates/chartlib/docs/roadmap.md) |
| `bins/algotrap-mcp` | Stateless 4-tool stdio MCP server & `render-chart` CLI | Multi-TF response budgeting & transition summaries | [bins/algotrap-mcp/docs/roadmap.md](bins/algotrap-mcp/docs/roadmap.md) |
| `bins/cryptobot` | One-shot static chart-site generator (R2 CI) | Verifying live `forecast` JSON payloads on R2 | [bins/cryptobot/docs/roadmap.md](bins/cryptobot/docs/roadmap.md) |
| `bins/market-agent` | Bun/TS Pi SDK analyst, KB persistence, Telegram publisher | Empirical calibration of `iching-cycles.md` & daily dream consolidation | [bins/market-agent/docs/roadmap.md](bins/market-agent/docs/roadmap.md) |

---

## Active Milestone: I-Ching Macro-Cycle Representation & Market-Agent Integration

### Completed
- **Core math & classical semantics (`crates/core`):** Fixed hexagram encoding to bottom-line MSB `Q` (`E = Q - 31.5`), added compile-time 8-trigram + 64-King-Wen catalog (`catalog.rs`), Plum Blossom `Ti/Yong` Five-Element interaction (`ti_yong.rs`), `moving_line_open` on trajectories, and scheduled calendar horizon forecasting (`forecast.rs`, `time_utils.rs`).
- **Human visuals (`crates/chartlib`, `bins/cryptobot`, `bins/algotrap-mcp render-chart`):** Added `ForecastRecord` validation, vertical `NOW` divider, dimmed horizon curves on Pane 3, static-PNG-visible `NOW` / `Ti/Yong` / `Next +Nb` watermark, interactive `#iching-hover` HUD, and `iching_summary` on `TimeframeSnapshot`. Verified live BingX rendering in browser.
- **Agent tool & reasoning (`bins/algotrap-mcp`, `bins/market-agent`):** Extended `iching_plum_blossom` to 3 flat modes (instant, candle-aligned + `forecast_bars`, pure calendar `horizon_bars`) with enriched classical readings + `transitions`; added `iching-cycles` KB topic (11 topics), `Macro Cycle (I-Ching)` Telegram HTML block, scan prompt guidance, and `--dry-run` mode. Verified end-to-end with OpenRouter `~openai/gpt-luna-latest`.

### Remaining
- [x] Run live Telegram delivery test with `NOTIFY_WAIT=true` and `BROWSERLESS_URL` to visually verify the delivered message + PNG charts in Telegram.
- [x] Build updated container image (`bins/market-agent/deployment/Dockerfile`) and roll out to Kubernetes (`bins/market-agent/k8s/deployment.yaml`).
- [ ] Review `iching-cycles.md` observations after multi-day live runs and consolidate empirical patterns.

---

## Upcoming Milestones

1. **Empirical Cycle Calibration:** Measure directional/volatility dispersion around `Ti/Yong` shifts and `12 Sovereign` transitions logged in `iching-cycles` against `history.json` outcomes.
2. **Chart & Alert Ergonomics:** Mobile viewport density checks for Pane 3 watermarks and multi-ticker Telegram caption compactness.
3. **Additional Macro-Cycle Lenses (Research):** Evaluate `Gua Qi` / Twelve Sovereigns solar-ecliptic sector alignment and `Fu Xi` circular wheel phase features as separate, explicitly labeled channels in `crates/core`.
