# market-agent

Unified Bun/TypeScript scheduled market analyst and Telegram publisher.

- **Agent runtime:** `@earendil-works/pi-coding-agent` with `codemode` (QuickJS-WASI sandbox) and stdio `algotrap-mcp`.
- **Self-learning persistence:** `$STATE_DIR/history.json` (`recent_decisions`, storing all `LONG`/`SHORT`/`WAIT` calls) and `$STATE_DIR/kb/*.md` (11 whitelisted topics including `iching-cycles`, via `list_kb`, `read_kb`, `write_kb`).
- **Delivery (`grammy`):** Fail-closed post-exit publication. Suppresses `WAIT` alerts by default (`NOTIFY_WAIT=false`), captures ticker chart PNGs via `algotrap-mcp render-chart` + `BROWSERLESS_URL`, and sends photo/media-group + text posts via Telegram Bot API.

See [.env.example](.env.example) for configuration and [ROADMAP.md](ROADMAP.md) for active package work.

## Commands

Set `MARKET_AGENT_MCP_BIN` if `algotrap-mcp` is not on `PATH` (for example `/path/to/target/release/algotrap-mcp`) when running locally:

```bash
bun install --frozen-lockfile
bun run quality
MARKET_AGENT_MCP_BIN=../../target/debug/algotrap-mcp bun run start -- --once
MARKET_AGENT_MCP_BIN=../../target/debug/algotrap-mcp bun run start -- --once --dry-run
```

## Kubernetes

Manifests live in [k8s/](k8s/). Ensure `telegrambot-env` (Telegram credentials and `TICKERS`) and `market-agent-llm` (`LLM_API_KEY`) exist in the target namespace, load `localhost/market-agent:latest`, and apply:

```bash
kubectl apply -n telegrambot -f bins/market-agent/k8s/browserless.yaml -f bins/market-agent/k8s/deployment.yaml
```
