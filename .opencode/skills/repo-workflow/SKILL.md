---
name: repo-workflow
description: Flujo de trabajo del repo Stellaria Academy — commits atómicos en español, convención de ADRs, compuertas de verificación (fmt/clippy/test, build/vitest, smoke) y Docker local. Usar antes de commitear, proponer un ADR o ejecutar checks. No aplica a decisiones de código de dominio (ver stellaria-domain).
---

# Flujo de trabajo del repo

## Commits atómicos

- **Un cambio lógico por commit**. Mezclar limpieza de tooling con cambios de
  aplicación, o refactor con nueva funcionalidad, obliga a separarlos.
- Prefijos convencionales: `feat:`, `fix:`, `refactor:`, `test:`, `docs:`,
  `chore:`; mensajes **en español**, imperativos y sin ruido.
- **Sin commits destructivos** (`push`, `rebase`, `reset --hard`, fuerza) sin
  permiso explícito del usuario.
- Nunca committear secretos ni artefactos de build: `.env*`, `opencode.json`
  (contiene un token de Penpot), `target/`, `node_modules/`, `dist/`,
  `frontend/.angular/`, `.docker-build/`.
- Verificar `git status --short` antes y después; el árbol debe quedar limpio.

## ADRs y documentación

- Los ADRs viven en `docs/decisions/NNNN-slug.md` con título
  `ADR-NNNN: …` y registran contexto, decisión, alternativas rechazadas y
  consecuencias. No reescribir ADRs aceptados: se añade uno nuevo que los
  supera.
- La fuente de verdad del esquema es la carpeta de migraciones:
  `backend/migration/src/lib.rs` registra `m0001_baseline_schema`,
  `m0002_seed_academic_levels`, `m0003_users_username`,
  `m0004_course_team_and_subject_stages`, `m0005_school_profile`,
  `m0006_users_must_change_password` y `m0007_subject_name_snapshot`.
  Tras cualquier cambio de esquema: migrar → regenerar entities → ADR si la
  decisión es arquitectónica.
- `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md` manda en
  reglas de negocio; `docs/design-system.md` en visual; la guía de estilo y
  reparto de responsabilidades está en `AGENTS.md` y las skills.
- Los cambios puramente de tooling/configuración del agente no requieren ADR
  nuevo.

## Compuertas de verificación

Backend (desde `backend/`):

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
cargo loco routes
```

Lint `unwrap_used = "deny"`: usar `.expect("mensaje")` con mensaje. Los tests
de integración crean bases efímeras desde `stellaria_test_template` y exigen
`TEST_ADMIN_DATABASE_URL` con permiso `CREATEDB`.

Frontend (desde `frontend/`):

```sh
pnpm build
pnpm test        # ng test → Vitest 4 + jsdom
```

`pnpm build` no genera source maps. Los specs deben ser deterministas (fechas
fijas, sin timers reales, sin requests sin flush).

Servidor único / smoke (desde la raíz):

```sh
tools/scripts/smoke.sh
BASE_URL=http://127.0.0.1:3000 tools/scripts/smoke.sh
```

Verifica SPA, 404 JSON de API, login, boletín individual y de lote, y logo con
`ETag`/`304`. En producción SPA y API comparten origen: CORS desactivado.

## Docker local

```sh
tools/scripts/build-docker.sh                 # imagen stellaria-academy:local
tools/scripts/build-docker.sh --multistage    # máquina limpia (Node 26 / pnpm 12.18 / Rust 1.100)
docker compose --env-file .env.prod -f docker-compose.prod.yml up -d --wait
tools/scripts/smoke-docker.sh                 # up + smoke + down sin borrar volumen
```

Imagen de un solo proceso sobre `alpine:3.24`, usuario `10001:10001`,
`TZ=America/Caracas`, healthcheck `/readyz`. El entrypoint migra y siembra con
`RUN_SEED`; sirve la SPA desde `STATIC_DIR` (por defecto
`/app/public/browser`). Guía completa: `docs/despliegue-docker-local.md`.

## Datos demo

```sh
cd backend
cargo loco db reset
cargo loco task seed
```

`seed` falla si ya hay usuarios, usa servicios de dominio (no HTTP) y deja las
credenciales de todos los roles en el log (Directora: `director` /
`Stellaria2026!`). No ejecutar contra una base real sin confirmación.

## Reglas de alcance para tareas de mantenimiento

- Los cambios de tooling no deben arrastrar cambios de `backend/src/`,
  `frontend/src/`, migraciones ni `backend/assets/templates/boletin.typ`.
- Si un check falla por código de aplicación, se reporta; no se "arregla" de
  pasillo dentro de un commit de configuración.
- Preferir siempre la herramienta del repo (generadores de Loco, pnpm, scripts
  de `tools/scripts/`) antes que comandos ad hoc equivalentes.
