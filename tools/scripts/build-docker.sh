#!/usr/bin/env bash
# Construye la imagen ultraligera de la Etapa 13.
#
# Camino local (por defecto): compila Angular y Rust en el host, empaqueta solo
# los artefactos en .docker-build/ y genera la imagen con docker/Dockerfile.runtime.
# Camino multi-stage (--multistage): reconstruye todo dentro de Docker con
# node:26-slim + rust:1.100-slim-trixie, útil en máquinas limpias o CI.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BACKEND_DIR="$ROOT/backend"
FRONTEND_DIR="$ROOT/frontend"
DIST_DIR="$FRONTEND_DIR/dist/stellaria-web/browser"
STAGE="$ROOT/.docker-build"

TAG="stellaria-academy:local"
MULTISTAGE=0
FORCE_GNU=0
SKIP_WEB=0
SKIP_RUST=0
NO_CACHE=0
PRUNE=0

die() { echo "ERROR: $*" >&2; exit 1; }

usage() {
  cat <<'USO'
Uso: tools/scripts/build-docker.sh [opciones]

  --tag NAME        Tag de la imagen (default: stellaria-academy:local)
  --multistage      Construir con el Dockerfile multi-stage raíz (sin toolchain local)
  --gnu             Forzar binario gnu nativo en vez de musl (solo modo local)
  --skip-web        Reutilizar frontend/dist/stellaria-web/browser
  --skip-rust       Reutilizar el binario release ya compilado
  --no-cache        docker build --no-cache
  --prune           Limpiar imágenes/capas huérfanas tras el build
  -h, --help        Mostrar esta ayuda
USO
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tag) TAG="$2"; shift 2 ;;
    --multistage) MULTISTAGE=1; shift ;;
    --gnu) FORCE_GNU=1; shift ;;
    --skip-web) SKIP_WEB=1; shift ;;
    --skip-rust) SKIP_RUST=1; shift ;;
    --no-cache) NO_CACHE=1; shift ;;
    --prune) PRUNE=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) die "opción desconocida: $1" ;;
  esac
done

command -v docker >/dev/null 2>&1 || die "falta Docker"
docker info >/dev/null 2>&1 || die "no se puede hablar con Docker; revisa el grupo 'docker' (newgrp docker / reinicia sesión)"

SHA="$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo dev)"
BUILD_ARGS=(
  --build-arg "BUILD_SHA=$SHA"
  --label "org.opencontainers.image.title=Stellaria Academy"
  --label "org.opencontainers.image.revision=$SHA"
)
[[ "$NO_CACHE" -eq 1 ]] && BUILD_ARGS+=(--no-cache)

echo "→ Construyendo $TAG (BUILD_SHA=$SHA)"

if [[ "$MULTISTAGE" -eq 1 ]]; then
  echo "→ Modo multi-stage: node:26-slim + rust:1.100-slim-trixie → alpine:3.24"
  docker build -f "$ROOT/Dockerfile" -t "$TAG" "${BUILD_ARGS[@]}" "$ROOT"
else
  node_major="$(node -v 2>/dev/null | sed 's/^v//' | cut -d. -f1)"
  [[ "$node_major" == "26" ]] || die "se requiere Node 26 (encontrado: ${node_major:-ninguno})"
  pnpm_major="$(pnpm -v 2>/dev/null | cut -d. -f1)"
  [[ -n "$pnpm_major" && "$pnpm_major" -ge 12 ]] || die "se requiere pnpm >= 12 (encontrado: ${pnpm_major:-ninguno})"
  rustc_version="$(rustc -V 2>/dev/null | awk '{print $2}')"
  [[ -n "$rustc_version" ]] || die "falta rustc"
  if [[ "$(printf '%s\n' '1.92' "$rustc_version" | sort -V | head -1)" != "1.92" ]]; then
    die "se requiere rustc >= 1.92 para typst 0.15.1 (encontrado: $rustc_version)"
  fi

  if [[ "$FORCE_GNU" -eq 0 ]]; then
    TARGET="x86_64-unknown-linux-musl"
    RUNTIME_DOCKERFILE="$ROOT/docker/Dockerfile.runtime"
    rustup target list --installed | grep -qx "$TARGET" \
      || die "falta el target musl: rustup target add $TARGET"
    command -v musl-gcc >/dev/null 2>&1 \
      || die "falta musl-gcc: sudo pacman -S musl (o usa --multistage / --gnu)"
    # musl-gcc se usa solo como compilador C (ring y demás crates con C).
    # No se fija como linker: su modo -static genera un ELF no-PIE que falla en
    # Alpine 3.24. El linker por defecto de Rust produce static-PIE, que sí
    # funciona; crt-static garantiza que no quede loader dinámico.
    export CC_x86_64_unknown_linux_musl=musl-gcc
    export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
    BIN="$BACKEND_DIR/target/$TARGET/release/stellaria_core-cli"
    LINKAGE="musl"
  else
    TARGET=""
    RUNTIME_DOCKERFILE="$ROOT/docker/Dockerfile.runtime-glibc"
    BIN="$BACKEND_DIR/target/release/stellaria_core-cli"
    LINKAGE="gnu"
  fi

  if [[ "$SKIP_WEB" -eq 0 ]]; then
    echo "→ Compilando Angular con Node $node_major / pnpm $(pnpm -v)…"
    (cd "$FRONTEND_DIR" && pnpm install --frozen-lockfile && pnpm build)
  fi
  [[ -f "$DIST_DIR/index.html" ]] || die "falta $DIST_DIR/index.html"
  if find "$DIST_DIR" -name '*.map' -print -quit | grep -q .; then
    die "el build de producción contiene source maps"
  fi
  grep -q "apiBaseUrl: '/api/v1'" "$FRONTEND_DIR/src/environments/environment.ts" \
    || die "apiBaseUrl no es relativo en production"

  if [[ "$SKIP_RUST" -eq 0 ]]; then
    echo "→ Compilando Rust --release ($LINKAGE)…"
    export BUILD_SHA="$SHA"
    if [[ -n "$TARGET" ]]; then
      (cd "$BACKEND_DIR" && cargo build --release --locked --target "$TARGET" --bin stellaria_core-cli)
    else
      (cd "$BACKEND_DIR" && cargo build --release --locked --bin stellaria_core-cli)
    fi
  fi
  [[ -x "$BIN" ]] || die "no existe el binario $BIN"

  if [[ "$LINKAGE" == "musl" ]]; then
    file "$BIN"
    # file distingue "statically linked" de "static-pie linked"; ldd informa
    # "statically linked" en ambos casos. Aceptar las dos formas.
    if ! ldd "$BIN" 2>&1 | grep -Eq 'statically linked|not a dynamic executable'; then
      die "el binario musl no es estático (revisa RUSTFLAGS +crt-static)"
    fi
  else
    max_glibc="$(objdump -T "$BIN" 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | sort -V | tail -1 | sed 's/GLIBC_//')"
    echo "→ glibc máxima requerida por el binario: ${max_glibc:-desconocida}"
    if [[ -n "$max_glibc" ]] && [[ "$(printf '%s\n' '2.41' "$max_glibc" | sort -V | head -1)" != "2.41" ]]; then
      die "el binario necesita glibc > 2.41; usa musl o --multistage"
    fi
  fi

  echo "→ Empaquetando artefactos en .docker-build/…"
  rm -rf "$STAGE"
  mkdir -p "$STAGE/config" "$STAGE/browser"
  cp "$BIN" "$STAGE/stellaria_core-cli"
  cp "$BACKEND_DIR/config/production.yaml" "$STAGE/config/production.yaml"
  cp -a "$DIST_DIR/." "$STAGE/browser/"
  cp "$ROOT/docker/entrypoint.sh" "$STAGE/entrypoint.sh"
  cp "$RUNTIME_DOCKERFILE" "$STAGE/Dockerfile"
  cat >"$STAGE/.dockerignore" <<'IGNORE'
*
!Dockerfile
!stellaria_core-cli
!entrypoint.sh
!config/
!config/production.yaml
!browser/
!browser/**
IGNORE

  # El contexto de build es el staging: ni .git, ni docs/, ni .env*, ni target/.
  echo "→ Construyendo imagen con $RUNTIME_DOCKERFILE…"
  docker build -t "$TAG" "${BUILD_ARGS[@]}" "$STAGE"
fi

if [[ "$PRUNE" -eq 1 ]]; then
  echo "→ Limpiando imágenes y capas huérfanas…"
  docker image prune -f
  docker builder prune -f
fi

SIZE_BYTES="$(docker image inspect "$TAG" --format '{{.Size}}')"
SIZE_HUMAN="$(numfmt --to=iec --suffix=B "$SIZE_BYTES" 2>/dev/null || echo "$SIZE_BYTES bytes")"
echo
echo "Imagen: $TAG"
echo "Tamaño: $SIZE_HUMAN ($SIZE_BYTES bytes)"
docker images "$TAG" --format 'table {{.Repository}}\t{{.Tag}}\t{{.Size}}'
