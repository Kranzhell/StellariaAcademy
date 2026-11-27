# Operación llave en mano — despliegue LAN

Hoja rápida para el técnico del colegio. Para construcción de la imagen,
variables y troubleshooting detallado ver `docs/despliegue-docker-local.md`.
Todos los comandos se ejecutan desde la raíz del repositorio.

Convención usada abajo:

```bash
COMPOSE="docker compose --env-file .env.prod -f docker-compose.prod.yml"
```

El stack tiene dos servicios: `postgres` (base) y `app` (SPA + API en el mismo
puerto). Para exponerlo a la LAN, `APP_BIND=0.0.0.0` en `.env.prod` y abrir solo
el puerto `APP_PORT` en el firewall del servidor.

## 1. Arranque inicial limpio

1. Preparar `.env.prod` una sola vez:

   ```bash
   cp .env.prod.example .env.prod && chmod 600 .env.prod
   openssl rand -base64 32     # pegar en JWT_SECRET
   ```

   Valores para el primer arranque: `RUN_SEED=false`, `BOOTSTRAP_ENABLED=true`.
   La app arranca sin datos de demostración y con el alta fundadora abierta.

2. Construir la imagen y levantar:

   ```bash
   tools/scripts/build-docker.sh --tag stellaria-academy:local
   docker compose --env-file .env.prod -f docker-compose.prod.yml up -d --wait
   ```

3. Crear al Director (una sola vez):

   ```bash
   curl -sS -X POST http://127.0.0.1:3000/api/v1/auth/bootstrap \
     -H 'Content-Type: application/json' \
     -d '{
       "username": "director",
       "email": "director@escuela.local",
       "password": "ClaveSeguraLarga123",
       "first_names": "Nombre",
       "last_names": "Apellido"
     }'
   ```

   Si ya existe un usuario, responde `409 bootstrap_done`. Verifica que
   `GET /api/v1/auth/public-context` devuelva `setup_available: false`.

4. **Cerrar el alta** antes de exponer el servicio: editar `.env.prod` con
   `BOOTSTRAP_ENABLED=false` y aplicar:

   ```bash
   docker compose --env-file .env.prod -f docker-compose.prod.yml up -d --wait app
   curl -sS http://127.0.0.1:3000/api/v1/auth/public-context | jq .setup_available
   ```

   Debe devolver `false`. Dejar `BOOTSTRAP_ENABLED=true` de forma permanente
   permite que cualquiera intente crear el primer usuario.

## 2. Comandos del día a día

```bash
$COMPOSE ps                                  # estado de postgres y app
$COMPOSE logs -f --tail=200 app              # logs de la app (Ctrl-C para salir)
$COMPOSE logs --tail=100 postgres
$COMPOSE restart app                         # reinicio sin tocar la BD
$COMPOSE up -d --wait app                    # aplicar cambios de .env.prod
```

Verificación de salud:

```bash
curl -fsS http://127.0.0.1:3000/healthz      # liveness: {"ok":true}
curl -fsS http://127.0.0.1:3000/readyz       # readiness: exige BD viva
curl -fsS http://127.0.0.1:3000/_health      # atajo de Loco
```

> Las sondas están en `/healthz` y `/readyz` (y los atajos `/_health`, `/_ping`
> de Loco), **no** bajo `/api/v1`: el catch-all `/api/v1/*` responde 404 JSON.
> Si el healthcheck del contenedor está `unhealthy`, revisa primero `readyz`.

## 3. Backup diario y restauración

Backup manual:

```bash
tools/scripts/backup-db.sh                   # backups/stellaria-AAAAMMDD-HHMMSS.dump
RETENTION_DAYS=60 tools/scripts/backup-db.sh # otra retención (default 30 días)
```

Programar en `cron` (ajusta la ruta absoluta):

```cron
0 2 * * * cd /srv/StellariaAcademy && ./tools/scripts/backup-db.sh >> backups/backup.log 2>&1
```

`backup-db.sh` valida que el volcado no esté vacío y que `pg_restore --list`
pueda leerlo, y rota los antiguos. **`backups/` está en `.gitignore`**: copia
esa carpeta a un USB/NAS u otra máquina cada semana; la rotación local no
protege contra un fallo del disco.

Restaurar:

```bash
# 1) (recomendado) bajar un respaldo reciente antes de tocar nada
# 2) restaurar: valida el dump, pide SI, hace respaldo previo, detiene app,
#    restaura y levanta app esperando al healthcheck
tools/scripts/restore-db.sh backups/stellaria-20261126-020000.dump
# En automatización: añadir --yes
```

## 4. El Director olvidó su contraseña

**Opción A — con SMTP real configurado.** Desde la pantalla de login, *¿Olvidó
su contraseña?*, o por API:

```bash
curl -sS -X POST http://127.0.0.1:3000/api/v1/auth/forgot \
  -H 'Content-Type: application/json' \
  -d '{"email":"director@escuela.local"}'
```

El endpoint siempre responde 200 (no revela si el email existe). Si el mailer
está en modo stub o `MAILER_HOST=localhost` sin servidor SMTP, usar la opción B.

**Opción B — token de reset de un solo uso (funciona siempre).** Reutiliza el
mismo flujo de la app, sin meter hashes a mano:

```bash
COMPOSE=(docker compose --env-file .env.prod -f docker-compose.prod.yml)
DB_USER="$("${COMPOSE[@]}" exec -T postgres printenv POSTGRES_USER | tr -d '\r\n')"
DB_NAME="$("${COMPOSE[@]}" exec -T postgres printenv POSTGRES_DB | tr -d '\r\n')"
TOKEN="$(cat /proc/sys/kernel/random/uuid)"

"${COMPOSE[@]}" exec -T postgres psql -U "$DB_USER" -d "$DB_NAME" -v ON_ERROR_STOP=1 \
  -c "UPDATE users SET reset_token='$TOKEN', reset_sent_at=NOW() WHERE lower(email)=lower('director@escuela.local');"

curl -sS -X POST http://127.0.0.1:3000/api/v1/auth/reset \
  -H 'Content-Type: application/json' \
  -d "{\"token\":\"$TOKEN\",\"password\":\"NuevaClaveSegura123\"}"
```

El token caduca en **30 minutos** y solo sirve una vez. El reset limpia
`must_change_password`, así que se ingresa directamente con la nueva clave.

> **No** ejecutar `cargo loco db reset` ni `smoke-docker.sh --reset` sobre la
> base real: borran el volumen. Para empezar de cero, usa una copia del volumen.
