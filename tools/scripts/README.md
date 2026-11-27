# Tools — scripts de soporte

Scripts one-off para el ciclo de vida local. **No forman parte del runtime**:
viven fuera de `backend/` y `frontend/` para ejecutarse sin compilar nada.

## `scripts/smoke.sh`

Prueba de humo integral del servidor único: compila el binario (debug o
release), lo levanta con `LOCO_ENV=production` en un puerto alterno y verifica
con `curl`:

- `/_health`, `/healthz` y `/readyz` responden por la API.
- `/` y una ruta profunda de Angular (`/grading/gradebook`) devuelven
  `index.html` con 200 (fallback de `StaticAssets`).
- `GET`/`POST`/`PUT`/`PATCH`/`DELETE` sobre `/api/v1/does-not-exist` responden
  **404 JSON** (nunca el HTML de la SPA).
- `POST /api/v1/auth/login` autentica al director sembrado y
  `GET /api/v1/auth/current` valida el JWT.
- `PUT` + `GET` del logo del plantel, con `ETag` y `304` ante `If-None-Match`.
  El logo original se restaura (o se borra si no existía) al terminar.
- Boletín individual y **lote** generados de verdad por Typst: `%PDF-`,
  `Content-Type: application/pdf` y `Content-Disposition: attachment`.

Requisitos: `curl` y `jq`, PostgreSQL arriba, base migrada y sembrada
(`cargo loco task seed` o `RUN_SEED=true` en Docker) y build de Angular.

```bash
tools/scripts/smoke.sh
SMOKE_PORT=3101 tools/scripts/smoke.sh   # puerto alterno
SMOKE_RELEASE=1 tools/scripts/smoke.sh   # compila y prueba el binario release
```

### Modo externo (contenedor / reverse proxy)

Si se define `BASE_URL`, el script **no compila ni arranca nada**: ataca un
servidor ya levantado. Es el modo que usa el smoke del contenedor:

```bash
BASE_URL=http://127.0.0.1:3000 tools/scripts/smoke.sh
```

Variables opcionales: `BASE_URL`, `SMOKE_PORT` (default `3100`),
`SMOKE_LOG` (default `/tmp/opencode/stellaria-smoke.log`), `SMOKE_RELEASE`,
`SMOKE_SKIP_BUILD`, `SMOKE_SKIP_DATA`, `DATABASE_URL` y `JWT_SECRET`.

## `scripts/smoke-docker.sh`

Orquesta el smoke contra el stack de la Etapa 13: levanta
`docker-compose.prod.yml` con `.env.prod`, espera a los healthchecks, ejecuta
`smoke.sh` en modo externo y reporta el tamaño de la imagen. Conserva el
volumen de PostgreSQL salvo que se pase `--reset`.

```bash
tools/scripts/smoke-docker.sh            # up → smoke → down (volumen intacto)
tools/scripts/smoke-docker.sh --port 3100  # puerto del host (default: 3100)
tools/scripts/smoke-docker.sh --keep     # deja el stack levantado
tools/scripts/smoke-docker.sh --prune    # + docker image/builder prune
tools/scripts/smoke-docker.sh --reset    # Borra el volumen de BD (demo limpia)
```

El smoke publica `3100:3000` aunque `.env.prod` tenga `APP_PORT=3000`, para no
chocar con un servidor local. La app sigue escuchando en 3000 dentro del
contenedor; cambia el puerto con `--port` o `SMOKE_PORT`.

## `scripts/backup-db.sh` y `scripts/restore-db.sh`

Respaldo lógico y restauración de PostgreSQL sobre el stack de producción. El
servicio del compose es `postgres`; las credenciales se leen dentro del
contenedor, así que no hay que parsear `.env.prod`.

```bash
tools/scripts/backup-db.sh                       # backups/stellaria-AAAAMMDD-HHMMSS.dump
RETENTION_DAYS=60 tools/scripts/backup-db.sh    # rotación distinta de 30 días
tools/scripts/restore-db.sh backups/stellaria-20261126-020000.dump
tools/scripts/restore-db.sh backups/stellaria-20261126-020000.dump --yes  # sin prompt
```

`backup-db.sh` valida que el volcado no esté vacío y que `pg_restore --list`
pueda leerlo, y elimina los `.dump` con más de `RETENTION_DAYS` días.
`restore-db.sh` valida el dump, pide confirmación explícita (`SI`), hace un
respaldo previo (desactivable con `PRE_RESTORE_BACKUP=0`), detiene `app`,
restaura con `pg_restore --clean --if-exists --no-owner --no-privileges` y
levanta `app` esperando al healthcheck. **Copia `backups/` a un medio externo**:
la rotación local no sustituye a un respaldo fuera del servidor.

## Datos de demostración

El antiguo seeder HTTP en Node se reemplazó por la tarea de Loco, que usa los
servicios de dominio y genera auditoría real:

```bash
cd backend
cargo loco db reset
cargo loco task seed
```
