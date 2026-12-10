# Workspace Architecture

`algotrap` separates stateless market-data computation (Rust) from LLM orchestration, persistent learning state, and Telegram notification (Bun/TypeScript).

## C4 Level 1 — System Context

```mermaid
flowchart LR
    Operator["Operator / Telegram Recipient"]
    Browser["Browser / Chart Viewer"]
    MarketAgent["algotrap Scheduled Analyst<br/>(market-agent + algotrap-mcp)"]
    Cryptobot["algotrap Static Chart Producer<br/>(cryptobot)"]
    BingX["BingX Perpetual Futures API"]
    LLM["OpenAI-Compatible LLM API"]
    Browserless["Browserless Screenshot API"]
    R2["Cloudflare R2 Bucket"]
    Telegram["Telegram Bot API"]

    MarketAgent -->|"HTTPS klines"| BingX
    MarketAgent -->|"HTTPS chat completions"| LLM
    MarketAgent -->|"HTTP /screenshot"| Browserless
    MarketAgent -->|"HTTPS sendPhoto / sendMediaGroup / sendMessage"| Telegram
    Telegram -->|"Alerts + chart PNGs"| Operator

    Cryptobot -->|"HTTPS klines"| BingX
    Cryptobot -->|"index.html + data/*.json"| R2
    Browser -->|"Static assets"| R2
```

## C4 Level 2 — Containers & Ownership

```mermaid
flowchart TB
    subgraph AgentPod["Scheduled Analyst Container (market-agent)"]
        Scheduler["Bun Scheduler & Runner<br/>(src/main.ts)"]
        Pi["Pi SDK + codemode (QuickJS-WASI)"]
        MCP["algotrap-mcp (Rust stdio)"]
        State[("Persistent State Dir<br/>history.json + kb/*.md + sessions/*.jsonl")]
        Grammy["grammy Telegram Publisher<br/>+ Browserless Client"]
    end

    subgraph CIBatch["GitHub Actions Scheduled Job (cryptobot-data.yml)"]
        Crypto["cryptobot (Rust one-shot)"]
    end

    Scheduler --> Pi
    Pi <-->|"stdio MCP (4 grouped tools)"| MCP
    Pi <-->|"publish_analysis (buffered), recent_decisions, list/read/write_kb"| State
    Scheduler -->|"algotrap-mcp render-chart"| MCP
    Scheduler --> Grammy
    Crypto -->|"output/index.html + data/*.json"| R2Upload["wrangler r2 object put"]
```

## C4 Level 3 — Components & Data Flow

```mermaid
flowchart LR
    subgraph Core["crates/core (algotrap-core)"]
        Model["model (Kline, Timeframe, ValidatedTicker)"]
        BingXClient["exchange::bingx"]
        TA["ta (Synchronous operators + iching)"]
        Graph["indicators (Selective graph, gap_zones, chart_rows)"]
    end

    subgraph Chartlib["crates/chartlib"]
        Contract["contract (FixedChartDocument, ChartRegistry)"]
        Render["render (Lightweight Charts 5 HTML)"]
    end

    MCP["bins/algotrap-mcp"] --> Core
    MCP --> Chartlib
    Crypto["bins/cryptobot"] --> Core
    Crypto --> Chartlib
```

## Key Operational Invariants

- **Stateless MCP:** `bins/algotrap-mcp` owns zero persistent state. It shares an in-process `moka` BingX snapshot cache (`900s` TTL) across its 4 tools (`bingx_futures_bars`, `bingx_futures_indicators`, `atr_gap_zones`, `iching_plum_blossom`) and computes indicators over full fetch depth independent of `last_rows`.
- **Self-learning persistence & in-process dream swap:** `bins/market-agent` owns `$STATE_DIR/history.json` (bounded recent calls with consecutive unnotified `WAIT` collapsing) and `$STATE_DIR/kb/*.md` (11 whitelisted topics, including `iching-cycles`), coordinated by `$STATE_DIR/.state.lock`. A single `Deployment` runs an in-process `croner` scheduler (`SCAN_CRON="1,31 * * * *"`, `SCAN_TIMEZONE=UTC`, `SCAN_HEADROOM_SECS=300`) that clamps every session deadline to leave an idle headroom buffer before the next tick and validates against sparse/tight configs at startup. Normal slots run market scans with read-only KB (`list_kb`/`read_kb`) and `publish_analysis`, while the final scheduled slot of each day (`DREAM_ENABLED=true`) swaps into consolidation mode (`write_kb`, no `publish_analysis`) without overlapping writers on the `RWO` PVC.
- **Fail-closed & deduplicated Telegram delivery (outbound-only):** Decisions are buffered in-process during the Pi session and committed to `history.json` **only after** clean session completion, with `notified` status persisted per entry. Execution is strictly via in-process cron schedule or direct CLI invocations (no incoming Telegram command listener; manual inspection uses `cryptobot`). `WAIT` decisions are suppressed by default (`NOTIFY_WAIT=false`), and repeated directional alerts within the same candle/cooldown or marked `should_notify=false` are suppressed (`skipped_duplicate`) instead of spamming Telegram every scan.
- **Chart attachments:** For each notified decision, `market-agent` renders standalone HTML via `algotrap-mcp render-chart` (including Pane 3 Q-encoded I-Ching readings, Ti/Yong summary, and forward calendar horizon) and captures PNGs via `BROWSERLESS_URL` (waiting on `data-chart-state="ready"`). If Browserless is unset or fails, text delivery still proceeds with the error logged.
- **No DuckDB:** All indicator projection, `leverage`, `structure_power_direction`, and gap-zone filtering run synchronously in pure Rust inside `crates/core`.
