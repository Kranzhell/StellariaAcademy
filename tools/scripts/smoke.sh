#!/usr/bin/env bash
# Smoke test integral: binario Loco en modo producción sirviendo la SPA de
# Angular y la API en el mismo origen.
#
# Verifica:
#   - `/_health` y `/healthz` responden por la API.
#   - `/` y una ruta profunda de Angular (`/grading/report-card`) devuelven
#     `index.html` con 200 (fallback de StaticAssets).
#   - Cualquier verbo sobre `/api/v1/<inexistente>` responde 404 JSON, nunca
#     el index.html de la SPA.
#   - `POST /api/v1/auth/login` autentica al director sembrado por
#     `cargo loco task seed`.
#
# Requisitos: base migrada y sembrada, y `pnpm build` en `frontend/`.
#
# Uso:
#   tools/scripts/smoke.sh
#   SMOKE_PORT=3101 tools/scripts/smoke.sh

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BACKEND_DIR="$ROOT/backend-loco"
DIST_DIR="$ROOT/frontend/dist/stellaria-web/browser"
BIN="$BACKEND_DIR/target/debug/stellaria_core-cli"
PORT="${SMOKE_PORT:-3100}"
BASE="http://127.0.0.1:$PORT"
LOG="${SMOKE_LOG:-/tmp/opencode/stellaria-smoke.log}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/stellaria-smoke.XXXXXX")"

SERVER_PID=""
cleanup() {
  if [[ -n "$SERVER_PID" ]]; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

if [[ ! -f "$DIST_DIR/index.html" ]]; then
  echo "ERROR: falta el build de Angular en frontend/dist/stellaria-web/browser" >&2
  echo "Ejecuta: (cd \"$ROOT/frontend\" && pnpm build)" >&2
  exit 1
fi

echo "→ Compilando binario (debug)…"
(cd "$BACKEND_DIR" && cargo build --quiet --bin stellaria_core-cli)

mkdir -p "$(dirname "$LOG")"
export LOCO_ENV=production
export PORT HOST="$BASE" BINDING=127.0.0.1
export DATABASE_URL="${DATABASE_URL:-postgres://stellaria:stellaria@localhost:5432/stellaria_academy}"
export JWT_SECRET="${JWT_SECRET:-$(openssl rand -base64 32)}"
export CORS_ALLOWED_ORIGIN="$BASE"
export MAILER_HOST=localhost
export MAILER_PORT=1025
export MAILER_USER=smoke
export MAILER_PASSWORD=smoke
export MAILER_SECURE=false
export LOG_LEVEL="${LOG_LEVEL:-warn}"

echo "→ Arrancando servidor en $BASE (log: $LOG)…"
(cd "$BACKEND_DIR" && exec "$BIN" start) >"$LOG" 2>&1 &
SERVER_PID=$!

ready=0
for _ in $(seq 1 120); do
  if ! kill -0 "$SERVER_PID" 2>/dev/null; then
    break
  fi
  if curl -fsS "$BASE/_health" >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 0.5
done
if [[ "$ready" -ne 1 ]]; then
  echo "ERROR: el servidor no arrancó. Últimas líneas del log:" >&2
  tail -40 "$LOG" >&2 || true
  exit 1
fi

pass=0
fail=0
ok() {
  pass=$((pass + 1))
  echo "  ✓ $1"
}
ko() {
  fail=$((fail + 1))
  echo "  ✗ $1" >&2
}

request() {
  local method="$1" path="$2" body="${3:-}"
  local out="$WORK/body"
  local code
  if [[ "$method" == GET ]]; then
    code=$(curl -sS -o "$out" -w '%{http_code}' "$BASE$path")
  else
    code=$(curl -sS -o "$out" -w '%{http_code}' -X "$method" \
      -H 'Content-Type: application/json' -d "$body" "$BASE$path")
  fi
  printf '%s' "$code"
}

expect_status() {
  local label="$1" expected="$2" actual="$3"
  if [[ "$actual" == "$expected" ]]; then
    ok "$label ($actual)"
  else
    ko "$label: esperado $expected, recibido $actual"
  fi
}

expect_contains() {
  local label="$1" needle="$2" file="$3"
  if grep -q "$needle" "$file"; then
    ok "$label"
  else
    ko "$label: no se encontró «$needle»"
  fi
}

echo "→ Verificando API…"
code=$(request GET /_health)
expect_status "GET /_health" 200 "$code"

code=$(request GET /healthz)
expect_status "GET /healthz" 200 "$code"
expect_contains "healthz devuelve JSON de la API" '"ok"' "$WORK/body"

echo "→ Verificando SPA…"
code=$(request GET /)
expect_status "GET /" 200 "$code"
expect_contains "GET / sirve index.html" '<stl-root' "$WORK/body"

code=$(request GET /grading/report-card)
expect_status "GET /grading/report-card (fallback SPA)" 200 "$code"
expect_contains "ruta profunda sirve index.html" '<stl-root' "$WORK/body"

echo "→ Verificando catch-all de API (todos los verbos)…"
for method in GET POST PUT PATCH DELETE; do
  code=$(request "$method" /api/v1/ruta-inexistente '{}')
  expect_status "$method /api/v1/ruta-inexistente" 404 "$code"
  expect_contains "$method /api/v1/ruta-inexistente devuelve JSON" 'not_found' "$WORK/body"
done

echo "→ Verificando login del director sembrado…"
code=$(request POST /api/v1/auth/login '{"identifier":"director","password":"Stellaria2026!"}')
if [[ "$code" == "200" ]]; then
  ok "POST /api/v1/auth/login (200)"
  expect_contains "login devuelve token" '"token"' "$WORK/body"
elif [[ "$code" == "401" ]]; then
  ko "login devolvió 401: ejecuta \`cargo loco db reset && cargo loco task seed\`"
else
  ko "login devolvió $code"
fi

echo
echo "Resultado: $pass pasaron, $fail fallaron"
if [[ "$fail" -ne 0 ]]; then
  echo "Log del servidor: $LOG" >&2
  exit 1
fi
echo "Smoke test OK — SPA y API conviven en $BASE"
