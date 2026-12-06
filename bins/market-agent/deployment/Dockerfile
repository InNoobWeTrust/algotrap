FROM docker.io/lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef
WORKDIR /app

FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY bins/algotrap-mcp/Cargo.toml bins/algotrap-mcp/Cargo.toml
COPY bins/cryptobot/Cargo.toml bins/cryptobot/Cargo.toml
RUN mkdir -p bins/algotrap-mcp/src bins/cryptobot/src && \
    echo "fn main() {}" > bins/algotrap-mcp/src/main.rs && \
    echo "fn main() {}" > bins/cryptobot/src/main.rs && \
    cargo chef prepare --recipe-path recipe.json

FROM chef AS mcp-builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json -p algotrap-mcp
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY bins/algotrap-mcp bins/algotrap-mcp
COPY bins/cryptobot/Cargo.toml bins/cryptobot/Cargo.toml
RUN mkdir -p bins/cryptobot/src && echo "fn main() {}" > bins/cryptobot/src/main.rs && \
    cargo build --release --locked -p algotrap-mcp

FROM docker.io/oven/bun:1.4.2-slim AS runtime
WORKDIR /app
RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates && \
    rm -rf /var/lib/apt/lists/*
COPY --from=mcp-builder /app/target/release/algotrap-mcp /usr/local/bin/algotrap-mcp
COPY bins/market-agent/package.json bins/market-agent/bun.lock ./
RUN bun install --frozen-lockfile --production
COPY bins/market-agent/src ./src
RUN find ./src -name '*.test.ts' -delete
COPY bins/market-agent/tsconfig.json ./tsconfig.json
ENV STATE_DIR=/data/market-agent
ENV MARKET_AGENT_MCP_BIN=/usr/local/bin/algotrap-mcp
ENTRYPOINT ["bun", "run", "src/main.ts"]
