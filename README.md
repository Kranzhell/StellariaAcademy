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
| `tools/`       | Smoke E2E del servidor único y del contenedor, y build Docker (`scripts/`). |
| `docs/`        | Reglas de negocio, ADRs (`docs/decisions/`) y material histórico (`docs/legacy/`). |

Cada proyecto es independiente: Cargo gestiona el backend, pnpm el frontend.

## Requisitos

- **Backend**: toolchain Rust ≥ 1.92 (en uso, 1.100.0) y PostgreSQL 18 **sin
  extensiones** (UUIDs con `gen_random_uuid()`, validaciones en Rust).
- **Frontend**: Node.js 26 LTS y pnpm 12.18.0.
- **Docker opcional**: para la imagen ultraligera de la Etapa 13,
  `x86_64-unknown-linux-musl` + `musl-gcc`, o `build-docker.sh --multistage`.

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
salud (`/_health`, `/healthz`, `/readyz`) siguen respondiendo por la API (las
rutas inexistentes devuelven JSON 404, nunca el HTML de la SPA). La carpeta se
puede override con `STATIC_DIR` / `STATIC_INDEX`. Requiere `PORT` (default
`3000`), `DATABASE_URL`, `JWT_SECRET`, `HOST` y `MAILER_*` desde el entorno.
**CORS está desactivado en producción**: SPA y `/api/v1` comparten origen, así
que el mismo bundle funciona tras cualquier dominio o túnel de VS Code sin
recompilar.

### Imagen Docker y despliegue de prueba

```bash
cp .env.prod.example .env.prod    # rellenar JWT_SECRET y contraseñas
tools/scripts/build-docker.sh     # musl estático + alpine:3.24
RUN_SEED=true tools/scripts/smoke-docker.sh
```

El stack publica la app en `127.0.0.1:3000`; en VS Code solo hay que hacer
*Forward a Port* de `3000` y marcarlo como **Public** para compartirlo. Guía
completa en [`docs/despliegue-docker-local.md`](docs/despliegue-docker-local.md)
y decisión en
[`docs/decisions/0017-empaquetado-docker-ultraligero.md`](docs/decisions/0017-empaquetado-docker-ultraligero.md).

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
SMOKE_RELEASE=1 tools/scripts/smoke.sh              # binario release
BASE_URL=http://127.0.0.1:3000 tools/scripts/smoke.sh  # contra el contenedor
tools/scripts/smoke-docker.sh                       # stack Docker completo
```

Detalles completos en [`AGENTS.md`](AGENTS.md).

## Seguridad

Reporta vulnerabilidades de forma privada siguiendo [`SECURITY.md`](SECURITY.md).
No publiques detalles sensibles en un issue.
