# `cryptobot` Roadmap

One-shot Rust static chart-site producer deployed via GitHub Actions to Cloudflare R2. See [README.md](../README.md).

## Current State
- Fetches configured `TICKERS` across `CHART_TFS` from BingX concurrently, computes indicators + I-Ching trajectories + forward calendar `forecast` records via `algotrap-core`, validates via `chartlib`, and emits `output/index.html` + `output/data/<symbol>.json`.
- Emits `iching_orig_label`, `iching_trans_label`, `iching_mutual_label`, `iching_moving_line`, `iching_ti_yong`, and `forecast` horizon arrays for the web UI.

## Next
- [ ] Verify the next scheduled `.github/workflows/cryptobot-data.yml` R2 publish includes `forecast` and `iching_*` labels in `data/*.json`.
- [ ] Review default `TICKERS` and `CHART_TFS` coverage in `.env.example` / CI secrets.

## Verification
```bash
cargo test -p cryptobot
cargo clippy -p cryptobot --all-targets -- -D warnings
```
