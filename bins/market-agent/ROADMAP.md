# `market-agent` Roadmap

Unified Bun/TypeScript scheduled market analyst (Pi SDK + QuickJS-WASI `codemode` + stdio `algotrap-mcp`), persistent KB/history, Browserless PNG capture, and `grammy` Telegram publisher. See [README.md](README.md).

## Current State
- **Agent runtime:** `src/agent/session.ts` orchestrates `codemode`, `publish_analysis`, `recent_decisions`, `list_kb`/`read_kb`/`write_kb` (11 whitelisted topics including `iching-cycles`), and `mcp__market__*`.
- **Telegram & charts:** Fail-closed post-run delivery via `grammy`, embedding rich HTML Market Snapshot cards, `Macro Cycle (I-Ching)` readings + required `iching_reasoning`, Browserless chart PNGs, and same-candle/cooldown alert deduplication (`notified` + `should_notify`).
- **Verification:** `--dry-run` mode prints decisions and rendered Telegram HTML without sending to Telegram; verified live against OpenRouter (`~openai/gpt-luna-latest`).

## Next
- [ ] Run live `--once` with `NOTIFY_WAIT=true` and `BROWSERLESS_URL` set to visually confirm Telegram formatting and attached Pane 3 PNGs end-to-end.
- [ ] Rebuild `bins/market-agent/deployment/Dockerfile` image and deploy updated manifests under `bins/market-agent/k8s/`.
- [ ] Audit `iching-cycles.md` vs `history.json` outcomes after a week of live scans to refine prompt synthesis weights.

## Verification
```bash
bun install --frozen-lockfile
bun run quality
```
