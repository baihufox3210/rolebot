# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release -p rolebot

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates fonts-wqy-zenhei \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /data baihu \
    && mkdir -p /data \
    && chown baihu:baihu /data

COPY --from=builder /src/target/release/rolebot /usr/local/bin/rolebot

ENV BIND_ADDR=0.0.0.0:7200 \
    DATABASE_URL=sqlite:///data/rolebot.db?mode=rwc \
    RUST_LOG=info,serenity=warn

USER baihu
WORKDIR /data
VOLUME ["/data"]
EXPOSE 7200
ENTRYPOINT ["/usr/local/bin/rolebot"]
