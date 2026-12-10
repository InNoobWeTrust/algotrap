# algotrap

Market-data analysis, interactive charting, and scheduled Telegram alerting workspace.

## Workspace Layout

| Package | Role | Guide | Roadmap |
|---|---|---|---|
| `crates/core` | Shared Rust models (`Kline`, `Timeframe`), BingX client, synchronous TA + I-Ching math, and selective indicator/gap-zone graph | [crates/core/README.md](crates/core/README.md) | [crates/core/docs/roadmap.md](crates/core/docs/roadmap.md) |
| `crates/chartlib` | Typed chart document contract and Lightweight Charts 5 + Web Awesome 3 HTML renderer | [crates/chartlib/README.md](crates/chartlib/README.md) | [crates/chartlib/docs/roadmap.md](crates/chartlib/docs/roadmap.md) |
| `bins/algotrap-mcp` | Stateless Rust stdio MCP server (4 grouped market tools) + `render-chart` HTML generator | [bins/algotrap-mcp/README.md](bins/algotrap-mcp/README.md) | [bins/algotrap-mcp/docs/roadmap.md](bins/algotrap-mcp/docs/roadmap.md) |
| `bins/cryptobot` | One-shot Rust static chart-site producer (deployed via GitHub Actions to Cloudflare R2) | [bins/cryptobot/README.md](bins/cryptobot/README.md) | [bins/cryptobot/docs/roadmap.md](bins/cryptobot/docs/roadmap.md) |
| `bins/market-agent` | Unified Bun/TS scheduler, Pi SDK analyst (`codemode` + persistent KB/history), Browserless chart capture, and `grammy` Telegram publisher | [bins/market-agent/README.md](bins/market-agent/README.md) | [bins/market-agent/docs/roadmap.md](bins/market-agent/docs/roadmap.md) |

See [ROADMAP.md](ROADMAP.md) for workspace milestones, [docs/architecture.md](docs/architecture.md) for C4 system, container, and component diagrams, and [docs/decisions.md](docs/decisions.md) for architecture decision records.

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cd bins/market-agent && bun install --frozen-lockfile && bun run quality
```
