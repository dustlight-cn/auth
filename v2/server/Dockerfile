# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
COPY openapi.json ./openapi.json
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata \
 && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 --create-home auth
WORKDIR /app
COPY --from=builder /src/target/release/auth-server /usr/local/bin/auth-server
COPY config.yaml /app/config.yaml
COPY openapi.json /app/openapi.json
# writable storage for avatars and logos (mount a volume here in production)
RUN mkdir -p /app/data && chown -R auth:auth /app
USER auth
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/auth-server"]