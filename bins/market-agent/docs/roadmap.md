# `market-agent` Roadmap

Unified Bun/TypeScript scheduled market analyst (Pi SDK + QuickJS-WASI `codemode` + stdio `algotrap-mcp`), persistent KB/history, Browserless PNG capture, and `grammy` Telegram publisher. See [README.md](../README.md).

## Current State
- **Agent runtime & in-process cron split:** `src/scheduler.ts` (`croner`, `SCAN_CRON="1,31 * * * *"`, `SCAN_TIMEZONE=UTC`, `SCAN_HEADROOM_SECS=300`) runs a single `Deployment` that enforces per-slot deadlines (`min(MARKET_AGENT_TIMEOUT_MS, nextGap - headroom)`) and automatically swaps the final slot of each day (`DREAM_ENABLED=true`) from read-only market scans (`publish_analysis`) to KB consolidation (`--dream`, `write_kb`, no `publish_analysis`), suppressing dream or failing fast on invalid headroom/sparse schedules. Consecutive unnotified `WAIT` rows collapse per symbol in `history.json`, and `$STATE_DIR/.state.lock` guards manual CLI `--once`/`--dream` runs.
- **Telegram & charts:** Fail-closed post-run delivery via `grammy`, embedding rich HTML Market Snapshot cards, `Macro Cycle (I-Ching)` readings + required `iching_reasoning`, Browserless chart PNGs, and same-candle/cooldown alert deduplication (`notified` + `should_notify`).

## Next
- [x] Consolidate scan and daily `--dream` execution into the single `Deployment` in-process `croner` scheduler with headroom validation.
- [ ] Audit `iching-cycles.md` vs `history.json` outcomes after a week of live scans to refine prompt synthesis weights.

## Verification
```bash
bun install --frozen-lockfile
bun run quality
```
