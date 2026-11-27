#!/usr/bin/env bash
# Restauración segura de un volcado custom. Detiene la app durante el restore
# y la levanta (con healthcheck) al terminar, incluso si pg_restore falla.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENV_FILE="${ENV_FILE:-$ROOT/.env.prod}"
COMPOSE_FILE="${COMPOSE_FILE:-$ROOT/docker-compose.prod.yml}"
PRE_RESTORE_BACKUP="${PRE_RESTORE_BACKUP:-1}"
DUMP=""
YES=0

die() { echo "ERROR: $*" >&2; exit 1; }
usage() {
  cat <<'USO'
Uso: tools/scripts/restore-db.sh <archivo.dump> [--yes]

  --yes               No pide confirmación (para cron/automatización).
  ENV_FILE=RUTA       .env.prod alternativo (default: <root>/.env.prod).
  PRE_RESTORE_BACKUP=0  Salta el respaldo automático previo (default: 1).

Ejemplo:
  tools/scripts/restore-db.sh backups/stellaria-20261126-020000.dump
USO
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --yes) YES=1 ;;
    -h|--help) usage; exit 0 ;;
    -*) die "opción desconocida: $1" ;;
    *)
      [[ -z "$DUMP" ]] || die "solo se acepta un archivo .dump"
      DUMP="$1"
      ;;
  esac
  shift
done

[[ -n "$DUMP" ]] || { usage; die "falta la ruta del volcado"; }
[[ -f "$DUMP" && -r "$DUMP" ]] || die "no existe o no es legible: $DUMP"
[[ -f "$ENV_FILE" ]] || die "falta $ENV_FILE"
[[ -f "$COMPOSE_FILE" ]] || die "falta $COMPOSE_FILE"
command -v docker >/dev/null 2>&1 || die "falta Docker"

COMPOSE=(docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE")
DB_USER="$("${COMPOSE[@]}" exec -T postgres printenv POSTGRES_USER | tr -d '\r\n')"
DB_NAME="$("${COMPOSE[@]}" exec -T postgres printenv POSTGRES_DB | tr -d '\r\n')"
[[ -n "$DB_USER" && -n "$DB_NAME" ]] || die "no se pudo resolver POSTGRES_USER/POSTGRES_DB"

echo "→ Validando $DUMP con pg_restore --list…"
"${COMPOSE[@]}" exec -T postgres pg_restore --list <"$DUMP" >/dev/null \
  || die "pg_restore --list no pudo leer el volcado; restore abortado"

if (( YES == 0 )); then
  echo "Va a SOBRESCRIR la base '$DB_NAME' con $DUMP."
  read -r -p "Escribe SI para continuar: " reply
  [[ "$reply" == "SI" ]] || { echo "Cancelado."; exit 0; }
fi

if [[ "$PRE_RESTORE_BACKUP" == "1" ]]; then
  echo "→ Respaldo de seguridad previo…"
  ENV_FILE="$ENV_FILE" COMPOSE_FILE="$COMPOSE_FILE" "$ROOT/tools/scripts/backup-db.sh"
fi

APP_STOPPED=0
restart_app() {
  if (( APP_STOPPED )); then
    echo "→ Levantando app tras el restore…"
    if "${COMPOSE[@]}" up -d --wait --no-recreate app; then
      APP_STOPPED=0
    else
      echo "AVISO: no se pudo verificar el healthcheck de app; revisa 'docker compose ps'." >&2
    fi
  fi
}
trap restart_app EXIT

echo "→ Deteniendo app para evitar escrituras durante el restore…"
"${COMPOSE[@]}" stop app >/dev/null
APP_STOPPED=1

echo "→ Restaurando $DB_NAME…"
"${COMPOSE[@]}" exec -T postgres pg_restore \
  -U "$DB_USER" -d "$DB_NAME" \
  --clean --if-exists --no-owner --no-privileges --exit-on-error <"$DUMP"

restart_app
echo "✓ Restore completado. Verifica /healthz y /readyz antes de abrir al plantel."
