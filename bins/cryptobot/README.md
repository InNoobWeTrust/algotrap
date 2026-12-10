# cryptobot

One-shot static chart-site producer for GitHub Actions + Cloudflare R2 (`.github/workflows/cryptobot-data.yml`).

Reads `TICKERS` and `CHART_TFS`, fetches BingX klines, computes indicators/I-Ching/gap zones via `algotrap-core`, and writes `output/index.html` + `output/data/<symbol>.json` via `chartlib`. Exits non-zero if the scan cycle fails.

Pass `--loop` only for local continuous testing; production updates run strictly on the scheduled CI workflow.

See [docs/roadmap.md](docs/roadmap.md) for active package work and verification commands.
