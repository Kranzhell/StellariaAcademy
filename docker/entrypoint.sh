#!/bin/sh
# Entrypoint del servidor único: migra, siembra opcionalmente y cede PID 1.
# Se ejecuta como usuario sin privilegios (UID/GID 10001).

set -eu
cd /app

if [ ! -f /app/public/browser/index.html ]; then
  echo "ERROR: falta el bundle de Angular en /app/public/browser" >&2
  exit 1
fi

if [ ! -x /app/stellaria_core-cli ]; then
  echo "ERROR: falta el binario /app/stellaria_core-cli" >&2
  exit 1
fi

if [ "${RUN_MIGRATIONS:-true}" = "true" ]; then
  echo "[entrypoint] aplicando migraciones…"
  /app/stellaria_core-cli db migrate
fi

if [ "${RUN_SEED:-false}" = "true" ]; then
  echo "[entrypoint] sembrando colegio de demostración…"
  # El seed falla si la base ya tiene usuarios: en ese caso avisamos y
  # seguimos para no entrar en bucle de reinicios con un volumen persistente.
  if ! /app/stellaria_core-cli task seed; then
    echo "AVISO: el seed falló; la base puede estar ya sembrada" >&2
  fi
fi

exec /app/stellaria_core-cli start
