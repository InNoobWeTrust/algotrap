# AGENTS.md

Repository-local guidance for agents working in `algotrap`.

1. **Architecture & boundaries:** Read [docs/architecture.md](docs/architecture.md) before modifying cross-package contracts. Shared math and BingX types live in `crates/core`; charting lives in `crates/chartlib`; market tools live in `bins/algotrap-mcp`; static site generation lives in `bins/cryptobot`; scheduling, Pi `codemode`, persistent KB/history, and Telegram delivery live in `bins/market-agent`.
2. **Cargo outputs:** Keep generated Rust artifacts under `target/` using Cargo-managed commands (`cargo check`, `cargo test`, `cargo clippy`). Never leave `.rlib`/`.rmeta` artifacts in the repository root.
3. **Quality gates:** Run Rust formatting/clippy/tests at workspace root and `bun run quality` inside `bins/market-agent` for any change touching those packages.
4. **Secrets & portability:** Never commit `.env` files, real credentials, or host-specific filesystem paths.
