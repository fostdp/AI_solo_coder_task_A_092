# syntax=docker/dockerfile:1.6

FROM rust:1.75-alpine3.19 AS builder

WORKDIR /app

RUN apk add --no-cache \
    musl-dev \
    perl \
    make \
    openssl-dev \
    openssl-libs-static

ENV RUSTFLAGS="-C target-feature=+crt-static"
ENV CARGO_TARGET_DIR=/app/target

RUN rustup target add x86_64-unknown-linux-musl

COPY Cargo.toml ./
COPY src ./src
COPY config ./config

RUN cargo build --release --target x86_64-unknown-linux-musl

FROM alpine:3.19

RUN apk add --no-cache \
    ca-certificates \
    tzdata

ENV TZ=Asia/Shanghai
ENV RUST_LOG=info

WORKDIR /app

COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/watermill-backend /app/watermill-backend
COPY --from=builder /app/config /app/config

RUN addgroup -S appgroup && adduser -S appuser -G appgroup
RUN chown -R appuser:appgroup /app

USER appuser

EXPOSE 8080
EXPOSE 9090

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD wget --no-verbose --tries=1 --spider http://localhost:8080/health || exit 1

CMD ["/app/watermill-backend"]