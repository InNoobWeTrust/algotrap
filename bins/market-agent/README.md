# market-agent

Unified Bun/TypeScript scheduled market analyst and Telegram publisher.

- **Agent runtime:** `@earendil-works/pi-coding-agent` with `codemode` (QuickJS-WASI sandbox) and stdio `algotrap-mcp`.
- **Two mechanically separated modes on a single in-process `croner` schedule (`SCAN_CRON="1,31 * * * *"`, `SCAN_TIMEZONE=UTC`):**
  - **Periodic scan:** reads `recent_decisions` and KB topics read-only (`list_kb`, `read_kb`), inspects forming `4h` + `1h` action alongside `4h`/`1d` context, and records decisions via `publish_analysis` (no `write_kb`). Each run deadline is clamped to `min(MARKET_AGENT_TIMEOUT_MS, nextGap - SCAN_HEADROOM_SECS)` (`300s` default idle headroom).
  - **Daily dream / consolidation (swaps the last scheduled slot of each day when `DREAM_ENABLED=true`, or manual `--dream` / `--consolidate`):** reads `recent_decisions`, scores prior calls against fresh market bars, and consolidates/prunes the 11 KB topics (`write_kb`) under `$STATE_DIR/.state.lock` (no `publish_analysis`, no Telegram posts). Startup validation fails fast if `SCAN_HEADROOM_SECS` leaves zero runtime and warns + suppresses dream swapping if any full day has `< 2` slots or minimum headroom runtime drops below `120s`.
- **Delivery (`grammy`):** Outbound-only, fail-closed post-exit publication (scheduled cron + direct CLI triggers only; no incoming Telegram command listener — use `cryptobot` for manual chart inspection). Suppresses `WAIT` alerts by default (`NOTIFY_WAIT=false`), deduplicates repeated directional alerts (`should_notify` + same-candle/cooldown guard), captures ticker chart PNGs via `algotrap-mcp render-chart` + `BROWSERLESS_URL`, and sends photo/media-group + text posts via Telegram Bot API.

See [.env.example](.env.example) for configuration and [docs/roadmap.md](docs/roadmap.md) for active package work.

## Commands

Set `MARKET_AGENT_MCP_BIN` if `algotrap-mcp` is not on `PATH` (for example `/path/to/target/release/algotrap-mcp`) when running locally:

```bash
bun install --frozen-lockfile
bun run quality
MARKET_AGENT_MCP_BIN=../../target/debug/algotrap-mcp bun run start -- --once
MARKET_AGENT_MCP_BIN=../../target/debug/algotrap-mcp bun run start -- --once --dry-run
MARKET_AGENT_MCP_BIN=../../target/debug/algotrap-mcp bun run start -- --dream
```

## Kubernetes

Manifests live in [k8s/](k8s/). Ensure `telegrambot-env` (Telegram credentials and `TICKERS`) and `market-agent-llm` (`LLM_API_KEY`) exist in the target namespace, load `localhost/market-agent:latest`, and apply:

```bash
kubectl apply -n telegrambot -f bins/market-agent/k8s/browserless.yaml -f bins/market-agent/k8s/deployment.yaml
```
