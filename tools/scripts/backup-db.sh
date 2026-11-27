#!/usr/bin/env bash
# Respaldo lógico de PostgreSQL en formato custom (pg_dump -Fc).
# El servicio del compose se llama `postgres` (no `db`).

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENV_FILE="${ENV_FILE:-$ROOT/.env.prod}"
COMPOSE_FILE="${COMPOSE_FILE:-$ROOT/docker-compose.prod.yml}"
BACKUP_DIR="${BACKUP_DIR:-$ROOT/backups}"
RETENTION_DAYS="${RETENTION_DAYS:-30}"

die() { echo "ERROR: $*" >&2; exit 1; }

[[ -f "$ENV_FILE" ]] || die "falta $ENV_FILE; copia .env.prod.example y rellénalo"
[[ -f "$COMPOSE_FILE" ]] || die "falta $COMPOSE_FILE"
[[ "$RETENTION_DAYS" =~ ^[0-9]+$ ]] || die "RETENTION_DAYS debe ser un número entero"
command -v docker >/dev/null 2>&1 || die "falta Docker"

COMPOSE=(docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE")

if ! "${COMPOSE[@]}" ps --status running --services 2>/dev/null | grep -qx postgres; then
  die "el servicio postgres no está corriendo; levanta el stack antes de respaldar"
fi

# Se consultan las credenciales dentro del contenedor: evita parsear .env.prod
# y respeta contraseñas con caracteres reservados.
DB_USER="$("${COMPOSE[@]}" exec -T postgres printenv POSTGRES_USER | tr -d '\r\n')"
DB_NAME="$("${COMPOSE[@]}" exec -T postgres printenv POSTGRES_DB | tr -d '\r\n')"
[[ -n "$DB_USER" && -n "$DB_NAME" ]] || die "no se pudo resolver POSTGRES_USER/POSTGRES_DB"

mkdir -p "$BACKUP_DIR"
TS="$(date -u +%Y%m%d-%H%M%S)"
TMP="$BACKUP_DIR/.stellaria-${TS}.dump.part"
FINAL="$BACKUP_DIR/stellaria-${TS}.dump"
cleanup() { rm -f "$TMP"; }
trap cleanup EXIT

echo "→ Volcando $DB_NAME (usuario $DB_USER)…"
"${COMPOSE[@]}" exec -T postgres pg_dump -U "$DB_USER" -d "$DB_NAME" --format=custom >"$TMP"

[[ -s "$TMP" ]] || die "el volcado quedó vacío; no se publica el archivo"
# Validación extra: el formato custom debe ser legible por pg_restore.
"${COMPOSE[@]}" exec -T postgres pg_restore --list <"$TMP" >/dev/null \
  || die "el volcado no es legible por pg_restore --list"

mv "$TMP" "$FINAL"
echo "✓ Respaldo: $FINAL ($(du -h "$FINAL" | cut -f1))"

# Rotación: conserva los últimos RETENTION_DAYS días.
deleted="$(find "$BACKUP_DIR" -maxdepth 1 -type f -name 'stellaria-*.dump' \
  -mtime "+${RETENTION_DAYS}" -print -delete | wc -l)"
echo "✓ Rotación: $deleted respaldo(s) eliminado(s) (retención ${RETENTION_DAYS} días)"
echo "→ Copia $BACKUP_DIR a un medio externo (USB/NAS) fuera del servidor."
