#!/usr/bin/env bash
# Verificación end-to-end contra el stack Docker de la Etapa 13.
# Levanta PostgreSQL 18 + app, espera healthchecks, ejecuta smoke.sh en modo
# externo (contenedor generando los PDF y el logo) y reporta el tamaño de la
# imagen. El volumen de BD se conserva salvo --reset.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENV_FILE="${ENV_FILE:-$ROOT/.env.prod}"
COMPOSE_FILE="$ROOT/docker-compose.prod.yml"
KEEP=0
RESET=0
PRUNE=0
# Puerto del HOST para el smoke. Se publica 3100:3000 para no chocar con un
# servidor local que esté usando el puerto productivo (3000).
SMOKE_PORT="${SMOKE_PORT:-3100}"

die() { echo "ERROR: $*" >&2; exit 1; }

usage() {
  cat <<'USO'
Uso: tools/scripts/smoke-docker.sh [opciones]

  --env-file RUTA  Archivo de entorno (default: .env.prod)
  --port PUERTO    Puerto del host para el smoke (default: 3100)
  --keep           Deja el stack levantado al terminar
  --reset          Borra el volumen de PostgreSQL antes de arrancar
  --prune          Limpia imágenes/capas huérfanas al terminar
  -h, --help       Mostrar esta ayuda
USO
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --env-file) ENV_FILE="$2"; shift 2 ;;
    --port) SMOKE_PORT="$2"; shift 2 ;;
    --keep) KEEP=1; shift ;;
    --reset) RESET=1; shift ;;
    --prune) PRUNE=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) die "opción desconocida: $1" ;;
  esac
done

command -v docker >/dev/null 2>&1 || die "falta Docker"
docker info >/dev/null 2>&1 || die "no se puede hablar con Docker; revisa el grupo 'docker'"

if docker compose version >/dev/null 2>&1; then
  COMPOSE=(docker compose)
elif command -v docker-compose >/dev/null 2>&1; then
  COMPOSE=(docker-compose)
else
  die "falta Docker Compose"
fi
CMD=("${COMPOSE[@]}" --env-file "$ENV_FILE" -f "$COMPOSE_FILE")

[[ -f "$ENV_FILE" ]] || die "falta $ENV_FILE; copia .env.prod.example y rellénalo"
[[ -f "$COMPOSE_FILE" ]] || die "falta $COMPOSE_FILE"

IMAGE="$(grep -E '^APP_IMAGE=' "$ENV_FILE" 2>/dev/null | tail -1 | cut -d= -f2- || true)"
IMAGE="${IMAGE:-stellaria-academy:local}"

cleanup() {
  local code=$?
  if [[ "$code" -ne 0 ]]; then
    echo "→ Fallo ($code). Logs recientes:" >&2
    "${CMD[@]}" logs --tail=80 app postgres >&2 2>/dev/null || true
  fi
  if [[ "$KEEP" -eq 0 ]]; then
    echo "→ Bajando el stack (el volumen de BD se conserva)…"
    "${CMD[@]}" down >/dev/null 2>&1 || true
    if [[ "$PRUNE" -eq 1 ]]; then
      echo "→ Limpiando imágenes y capas huérfanas…"
      docker image prune -f
      docker builder prune -f
    fi
  fi
}
trap cleanup EXIT

if [[ "$RESET" -eq 1 ]]; then
  echo "→ --reset: borrando el volumen de PostgreSQL de la demo…"
  "${CMD[@]}" down -v >/dev/null 2>&1 || true
fi

# El smoke necesita el colegio demo. Se fuerza en el entorno del compose solo
# para este stack de prueba; no se modifica .env.prod (RUN_SEED sigue en false).
export RUN_SEED=true
# Compose prioriza el entorno del proceso sobre --env-file: publicamos 3100:3000
# durante el smoke aunque .env.prod diga APP_PORT=3000.
export APP_PORT="$SMOKE_PORT"

echo "→ Levantando stack productivo en el puerto $APP_PORT…"
"${CMD[@]}" up -d --wait --wait-timeout 300

PORT="$("${CMD[@]}" port app 3000 | awk -F: '{print $NF}' | tr -d '[:space:]')"
[[ -n "$PORT" ]] || die "no se pudo resolver el puerto publicado del servicio app"
export BASE_URL="http://127.0.0.1:$PORT"

echo "→ Smoke contra $BASE_URL…"
"$ROOT/tools/scripts/smoke.sh"

echo
"${CMD[@]}" ps
SIZE_BYTES="$(docker image inspect "$IMAGE" --format '{{.Size}}' 2>/dev/null || echo 0)"
SIZE_HUMAN="$(numfmt --to=iec --suffix=B "$SIZE_BYTES" 2>/dev/null || echo "$SIZE_BYTES bytes")"
echo
echo "Imagen: $IMAGE"
echo "Tamaño: $SIZE_HUMAN ($SIZE_BYTES bytes)"
docker images "$IMAGE" --format 'table {{.Repository}}\t{{.Tag}}\t{{.Size}}'

if [[ "$KEEP" -eq 1 ]]; then
  echo
  echo "Stack levantado en $BASE_URL. Para bajarlo:"
  echo "  ${COMPOSE[*]} --env-file $ENV_FILE -f $COMPOSE_FILE down"
else
  echo
  echo "Verificación completada; stack bajado y volumen de BD conservado."
fi
