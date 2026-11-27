# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata \
 && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 --create-home auth
WORKDIR /app
COPY --from=builder /src/target/release/auth-server /usr/local/bin/auth-server
COPY config.yaml /app/config.yaml
USER auth
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/auth-server"]