# Architecture Decision Records

Concise record of consequential architectural choices across `algotrap`. See [architecture.md](architecture.md) for current C4 component diagrams and runtime invariants.

---

## ADR-001: Pure-Rust Synchronous TA & Indicator Graph (No DuckDB)

- **Status:** Accepted
- **Context:** Earlier revisions embedded `libduckdb` for indicator projection and SQL frames, complicating container builds, native loader paths, and cross-package coupling.
- **Decision:** Run all technical indicators (`compute_indicators`), I-Ching trajectories (`compute_iching_trajectory`), gap-zone filtering (`extract_recent_gap_zones`), and chart row assembly (`build_chart_rows`) synchronously in pure Rust inside `crates/core`.
- **Consequences:** Zero native C++ runtime dependencies, deterministic execution, and fast cross-platform builds across `algotrap-mcp` and `cryptobot`.

## ADR-002: Stateless 4-Tool Stdio MCP Server (`algotrap-mcp`)

- **Status:** Accepted
- **Context:** Separating market-data access from agent memory prevents coupling exchange API caching with LLM persistence and keeps tool behavior reproducible.
- **Decision:** `bins/algotrap-mcp` exposes exactly 4 grouped tools (`bingx_futures_bars`, `bingx_futures_indicators`, `atr_gap_zones`, `iching_plum_blossom`) backed by an in-process `moka` BingX snapshot cache (`900s` TTL) and owns zero persistent state on disk.
- **Consequences:** All state (`history.json`, `kb/*.md`, `sessions/*.jsonl`) lives in `bins/market-agent`; `algotrap-mcp` also hosts the stateless `render-chart` CLI subcommand for PNG generation.

## ADR-003: Unified Bun/TS `market-agent` on Pi SDK + Fail-Closed Telegram Delivery

- **Status:** Accepted
- **Context:** Splitting LLM orchestration between Rust and TypeScript introduced redundant JSON-RPC glue and custom loop bugs.
- **Decision:** Consolidate agent scheduling, Pi SDK (`@earendil-works/pi-coding-agent` + QuickJS-WASI `codemode`), file-backed KB/history, Browserless screenshot capture, and outbound-only `grammy` Telegram publishing into `bins/market-agent` (strictly scheduled cron and direct CLI triggers; no incoming Telegram command polling, with manual chart inspection handled by `cryptobot`). Decisions are buffered in-memory during the session and committed/published only after clean session exit; `WAIT` decisions persist to `history.json` and stay suppressed from Telegram unless `NOTIFY_WAIT=true` (or `--dry-run` for local inspection).
- **Consequences:** Clean process isolation, strict TypeScript/Biome/Depcruise/Knip/Jscpd quality gates, and atomic post-run delivery.

## ADR-004: Bottom-Line MSB `Q` Encoding & Classical Ti/Yong Semantics

- **Status:** Accepted
- **Context:** Legacy bottom-LSB binary indexing (`1 << i`) inverted nascent bottom-line Yang (`Fu`, `000001` → `-30.5`) versus dying top-line Yang (`Bo`, `100000` → `+0.5`), and exposing raw `0..=63` integers without King Wen / `Ti/Yong` structure prevented the LLM from interpreting readings meaningfully.
- **Decision:** Adopt bottom-line MSB six-bit identity `Q = 32*l1 + 16*l2 + 8*l3 + 4*l4 + 2*l5 + l6` (`energy = Q - 31.5`), keep physical bottom-first line arrays (`lines[0]` = bottom) for flips and mutual extraction, and attach compile-time `const` King Wen / Xiantian / Wu Xing `Ti/Yong` metadata plus 3-mode `iching_plum_blossom` support (instant, candle-aligned + `forecast_bars`, pure calendar `horizon_bars`).
- **Consequences:** Positive energy aligns with rising Yang from the base; both human charts and agent tools share consistent classical names, glyphs, and transition arcs without new dependencies.

## ADR-005: Shared `chartlib` Contract with Forward I-Ching Horizons

- **Status:** Accepted
- **Context:** `cryptobot` (static web viewer) and `market-agent` (Browserless fixed PNGs) previously risked drifting chart templates, and lacked forward calendar horizons on Pane 3.
- **Decision:** Share one `InteractiveDataset` + `ForecastRecord` contract and one Lightweight Charts 5 + Web Awesome 3 template (`crates/chartlib/src/templates/interactive.html`), rendering a `NOW` vertical divider, dimmed forward curves, static-visible Pane 3 watermark summaries, and an interactive hover HUD.
- **Consequences:** Identical visual semantics across interactive web charts and Telegram screenshot PNGs.

## ADR-006: In-Process `croner` Scheduler with Headroom Clamping and Daily Dream Swap

- **Status:** Accepted
- **Context:** Asking the agent to both evaluate markets and write KB lessons during 15-minute scans caused repetitive `"keep WAIT"` audit spam and drowned out real directional history in `history.json`. Running a separate Kubernetes `CronJob` alongside the `Deployment` against a `ReadWriteOnce` PVC also risked multi-node attach deadlocks and scan/dream overlap.
- **Decision:** Keep a single `Deployment` driven by an in-process `croner` scheduler (`SCAN_CRON="1,31 * * * *"`, `SCAN_TIMEZONE=UTC`, `SCAN_HEADROOM_SECS=300`, `DREAM_ENABLED=true`). Clamp every run deadline to `min(MARKET_AGENT_TIMEOUT_MS, nextGap - headroom)`, fail fast if headroom leaves zero runtime or suppress dream on sparse (`< 2` slots/day) or overly tight (`< 120s`) schedules, collapse consecutive unnotified `WAIT` rows in `history.json`, make KB read-only during scans, and swap the last scheduled slot of each day into `--dream` consolidation (`write_kb`, no `publish_analysis`).
- **Consequences:** Zero `RWO` multi-writer conflicts, guaranteed idle headroom before the next tick, aligned 30-minute candle boundaries, and mechanical separation between live signal evaluation and daily KB consolidation.
