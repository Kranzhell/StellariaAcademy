# Build multi-stage para CI o máquinas limpias (alternativa al build local).
# No requiere Node, pnpm, Rust ni musl en el host: solo Docker.
# La imagen final es la misma que la del camino local: alpine:3.24 + binario
# musl estático + SPA + entrypoint no-root.

FROM node:26-slim AS web

WORKDIR /src/frontend
# Node 26 puede no incluir Corepack: instalar pnpm explícitamente.
RUN npm install -g pnpm@12.18.0
COPY frontend/pnpm-lock.yaml frontend/package.json frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY frontend/ ./
RUN pnpm build && test -f dist/stellaria-web/browser/index.html

FROM rust:1.100-slim-trixie AS api

RUN apt-get update \
 && apt-get install -y --no-install-recommends build-essential pkg-config musl-tools \
 && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-unknown-linux-musl

ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc \
    CC_x86_64_unknown_linux_musl=musl-gcc \
    RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-static"
ARG BUILD_SHA=dev
ENV BUILD_SHA=$BUILD_SHA

WORKDIR /src/backend
COPY backend/ ./
RUN cargo build --release --locked --target x86_64-unknown-linux-musl --bin stellaria_core-cli

FROM alpine:3.24 AS runtime

RUN apk add --no-cache ca-certificates tzdata

WORKDIR /app
COPY --from=api /src/backend/target/x86_64-unknown-linux-musl/release/stellaria_core-cli /app/stellaria_core-cli
COPY --from=api /src/backend/config/production.yaml /app/config/production.yaml
COPY --from=web /src/frontend/dist/stellaria-web/browser /app/public/browser
COPY docker/entrypoint.sh /app/entrypoint.sh
RUN chmod 0755 /app/stellaria_core-cli /app/entrypoint.sh

ENV LOCO_ENV=production \
    LOCO_CONFIG_FOLDER=/app/config \
    STATIC_DIR=/app/public/browser \
    STATIC_INDEX=/app/public/browser/index.html \
    PORT=3000 \
    BINDING=0.0.0.0 \
    TZ=America/Caracas \
    HOME=/tmp \
    TMPDIR=/tmp

USER 10001:10001
EXPOSE 3000

HEALTHCHECK --interval=10s --timeout=5s --start-period=60s --retries=6 \
  CMD wget -q -O /dev/null "http://127.0.0.1:${PORT}/readyz" || exit 1

STOPSIGNAL SIGTERM
ENTRYPOINT ["/app/entrypoint.sh"]
