# Stellaria Academy

Sistema de gestión escolar con backend **Rust + Loco 1.3.1** (SeaORM 2 +
PostgreSQL) y frontend **Angular 22** (`stellaria-web`). En producción el
binario del backend sirve también la SPA compilada: un solo proceso para API y
frontend.

## Estructura

| Carpeta        | Contenido                                                        |
|----------------|------------------------------------------------------------------|
| `backend/`     | API y servidor único: Loco + SeaORM + PostgreSQL (`stellaria-core` + `migration`). |
| `frontend/`    | App Angular 22 standalone (pnpm, package `stellaria-web`).       |
| `tools/`       | Smoke test E2E del servidor único (`scripts/smoke.sh`).          |
| `docs/`        | Reglas de negocio, ADRs (`docs/decisions/`) y material histórico (`docs/legacy/`). |

Cada proyecto es independiente: Cargo gestiona el backend, pnpm el frontend.

## Requisitos

- **Backend**: toolchain Rust estable y PostgreSQL 18 **sin extensiones**
  (UUIDs con `gen_random_uuid()`, validaciones en Rust).
- **Frontend**: Node.js ≥ 20, pnpm ≥ 9.

## Quick start

```bash
docker compose up -d
cp backend/.env.example backend/.env

cd backend
cargo loco db reset          # migra m0001 (schema) + m0002 (niveles) + m0003
cargo loco task seed         # colegio de demostración completo
cargo loco start             # servidor en :3000
```

Credenciales del seed: `director` / `Stellaria2026!` (el resto de cuentas por
rol queda en el log de la tarea).

Desarrollo del frontend:

```bash
cd frontend
pnpm start                   # http://localhost:4200 con proxy/CORS al backend
```

## Servidor único (producción)

```bash
cd frontend && pnpm build
cd ../backend
LOCO_ENV=production cargo loco start
```

`config/production.yaml` sirve `frontend/dist/stellaria-web/browser` con
fallback a `index.html` para las rutas de Angular; `/api/v1/*` y las sondas de
salud siguen respondiendo por la API (las rutas inexistentes devuelven JSON
404, nunca el HTML de la SPA). Requiere `PORT`, `DATABASE_URL`, `JWT_SECRET`,
`HOST`, `CORS_ALLOWED_ORIGIN` y `MAILER_*` desde el entorno.

## Verificación

```bash
# Backend
cd backend
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend
cd frontend
pnpm test
pnpm build

# E2E del servidor único (requiere DB sembrada y build de Angular)
tools/scripts/smoke.sh
```

Detalles completos en [`AGENTS.md`](AGENTS.md).

## Seguridad

Reporta vulnerabilidades de forma privada siguiendo [`SECURITY.md`](SECURITY.md).
No publiques detalles sensibles en un issue.
