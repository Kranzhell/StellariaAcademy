# Tools — scripts de soporte

Scripts one-off para el ciclo de vida local. **No forman parte del runtime**:
viven fuera de `backend/` y `frontend/` para ejecutarse sin compilar nada.

## `scripts/smoke.sh`

Prueba de humo integral del servidor único: compila el binario (debug), lo
levanta con `LOCO_ENV=production` en un puerto alterno y verifica con `curl`:

- `/_health` y `/healthz` responden por la API.
- `/` y una ruta profunda de Angular (`/grading/report-card`) devuelven
  `index.html` con 200 (fallback de `StaticAssets`).
- `GET`/`POST`/`PUT`/`PATCH`/`DELETE` sobre `/api/v1/<inexistente>` responden
  **404 JSON** (nunca el HTML de la SPA).
- `POST /api/v1/auth/login` autentica al director sembrado.

Pre-requisitos:

- PostgreSQL arriba (`docker compose up -d`).
- Base migrada y sembrada (`cargo loco db reset && cargo loco task seed`).
- Build de Angular (`cd frontend && pnpm build`).

```bash
tools/scripts/smoke.sh
SMOKE_PORT=3101 tools/scripts/smoke.sh   # puerto alterno
```

Variables opcionales: `SMOKE_PORT` (default `3100`), `SMOKE_LOG` (default
`/tmp/opencode/stellaria-smoke.log`), `DATABASE_URL` y `JWT_SECRET`.

## Datos de demostración

El antiguo seeder HTTP en Node se reemplazó por la tarea de Loco, que usa los
servicios de dominio y genera auditoría real:

```bash
cd backend
cargo loco db reset
cargo loco task seed
```
