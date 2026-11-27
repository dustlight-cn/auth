# Multi-stage build for the Rust rewrite.
FROM rust:1-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
COPY openapi ./openapi
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /src/target/release/auth-server /usr/local/bin/auth-server
COPY config.yaml /app/config.yaml
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/auth-server"]
