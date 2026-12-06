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

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json -p cryptobot
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY bins/algotrap-mcp bins/algotrap-mcp
COPY bins/cryptobot bins/cryptobot
RUN cargo build --release --locked -p cryptobot

FROM docker.io/library/debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates && \
    rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/cryptobot /app/cryptobot
ENTRYPOINT ["./cryptobot"]
