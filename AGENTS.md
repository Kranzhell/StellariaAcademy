# AGENTS.md — Stellaria Academy

Monorepo con backend Rust sobre **Loco 1.3.1** (SeaORM 2.0.4 + PostgreSQL) y
frontend Angular 22.2 (`stellaria-web`). Guía de convenciones para personas y
agentes. Los detalles operativos viven en las skills de `.opencode/skills/`;
las reglas de negocio en `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md`.

> **Reescritura cerrada.** El backend vive en `backend/` (Loco). El backend
> Axum anterior se eliminó en la Fase 7; no queda código legacy en el árbol.

## Principio rector: refactorización arquitectónica, no port literal

La reescritura no fue un port literal: se extrajeron las reglas funcionales y
se reescribieron limpias, con separación estricta por dominio.

1. **Controllers** (`src/controllers/`): finos; extraen HTTP/JWT, validan,
   invocan al servicio y mapean la respuesta. Cero lógica de negocio ni
   consultas a BD.
2. **Services** (`src/services/<dominio>/`): toda la lógica, transacciones e
   invariantes. Independientes de HTTP: no conocen extractores ni `CurrentUser`
   de transporte.
3. **Models** (`src/models/`): consultas y scopes encapsulados en SeaORM tipado.
4. **DTOs** (`src/views/`): contratos explícitos; nunca serializar entidades
   SeaORM directamente en endpoints.
5. **Módulos pequeños** por caso de uso, no archivos monolíticos.

Criterio de revisión: si un controlador hace algo más que extraer → validar →
invocar → mapear, si un servicio importa tipos HTTP, o si un endpoint toca una
entidad SeaORM directamente, se reestructura antes del merge.
Detalle y ejemplos: skill `loco-seaorm`.

## Layout

| Path | Propósito |
|---|---|
| `backend/` | Loco 1.3.1 + SeaORM 2 + PostgreSQL. Crate `stellaria-core` + `migration`. |
| `frontend/` | App Angular 22 standalone (pnpm 12.18, `stellaria-web`). |
| `tools/scripts/` | Smoke E2E y build Docker (`smoke.sh`, `smoke-docker.sh`, `build-docker.sh`). |
| `docker/` | Runtime Alpine ultraligero (Dockerfiles + `entrypoint.sh`). |
| `docs/` | Reglas de negocio, ADRs (`docs/decisions/`), guía Docker y material histórico. |
| `.opencode/skills/` | **Única ubicación canónica** de skills del agente (Markdown puro). |
| `.github/` | CI (workflows) y configuración de Copilot. |

Cada proyecto es independiente: Cargo gestiona el backend, pnpm el frontend.
No hay workspace manager unificado.

## Comandos

Backend (desde `backend/`): `cargo loco start` (`:3000`), `cargo loco db migrate|
entities|reset`, `cargo loco generate …`, `cargo loco routes`, `cargo loco doctor`,
`cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.

Frontend (desde `frontend/`): `pnpm start`, `pnpm build` (producción, sin source
maps), `pnpm test` (Vitest vía `ng test`).

Docker (desde la raíz): `tools/scripts/build-docker.sh`,
`docker compose --env-file .env.prod -f docker-compose.prod.yml up -d --wait`,
`tools/scripts/smoke-docker.sh`. Guía: `docs/despliegue-docker-local.md`.

Demo y smoke: `cargo loco db reset` + `cargo loco task seed` (Directora:
`director` / `Stellaria2026!`); `tools/scripts/smoke.sh` y
`BASE_URL=http://127.0.0.1:3000 tools/scripts/smoke.sh`.

**Servidor único:** el mismo binario sirve la SPA (`config/production.yaml`,
`STATIC_DIR`/`STATIC_INDEX`) y la API; un catch-all `/api/v1/{*path}` responde
404 JSON. CORS desactivado en producción (mismo origen).

## Entorno

Contrato completo en `backend/.env.example` y `config/*.yaml`: `DATABASE_URL`,
`TEST_ADMIN_DATABASE_URL` (CREATEDB, bases `test_<uuid>` desde
`stellaria_test_template`), `JWT_SECRET` (**obligatorio en producción**, ≥32
chars y base64 estándar; `openssl rand -base64 32`), `JWT_EXPIRATION_SECONDS`
(default `28800`), `HOST`/`PORT`/`BINDING`, `CORS_ALLOWED_ORIGIN` solo en
desarrollo, `STATIC_DIR`/`STATIC_INDEX` en producción, `MAILER_*` (stub en
dev/test) y `LOG_LEVEL`/`DB_*`. Desarrollo local: `docker compose up` con
PostgreSQL 18 y copiar `backend/.env.example` a `backend/.env`.

## Convenciones esenciales

- **Commits atómicos** en español con prefijo convencional (`feat:`, `fix:`,
  `refactor:`, `test:`, `docs:`, `chore:`). Sin commits destructivos (`push`,
  `rebase`, `reset --hard`) sin permiso explícito. Nunca secretos ni artefactos
  de build. → `repo-workflow`.
- **Loco idiomático**: generar con `cargo loco generate` y editar; Rust no tiene
  autoloading. *Fat model, slim controller*. → `loco-seaorm`.
- **Cero extensiones en PostgreSQL**: prohibido `CREATE EXTENSION`,
  `EXCLUDE USING gist` y columnas generadas `daterange`/`int4range`. UUID con
  `gen_random_uuid()` o en Rust; case-insensitive con normalización en Rust +
  índices `LOWER(col)`; anti-solape transaccional en el servicio.
- **Sin SQL crudo** en repositorios/servicios: builders SeaORM/sea-query. Las
  migraciones sí son DDL explícito. → `loco-seaorm`.
- **La migración es la fuente del schema**: `backend/migration/src/lib.rs`
  (`m0001`–`m0007`). Regenerar entities con `cargo loco db entities` hacia
  `backend/src/models/_entities/` (`compact_format = true`). → `repo-workflow`.
- **RBAC**: 4 roles (`director`, `coordinator`, `teacher`, `administrative`)
  derivados de `employees.employee_type`. JWT con claims tipados; `CurrentUser`
  los expone; `RequirePermission<P>` en controladores y `AuditActor` en
  servicios. → `loco-seaorm`.
- **Auth**: sin registro público. `POST /api/v1/auth/bootstrap` (idempotente →
  409), `login` por email o `username`, `forgot`/`reset` (mailer stub).
  `users.must_change_password` bloquea con `403 password_change_required` salvo
  `POST /auth/change-password` y `GET /auth/current`. → `stellaria-domain`.
- **Errores**: `{ "error": "<code>", "description": "<texto>" }` con códigos
  estables. Descripción al usuario en inglés; comentarios y logs en español.
- **Alcance cerrado**: solo Preescolar y Primaria (ADR-0021). Sin Bachillerato,
  escala 1–20, pesos ni reparación anual. → `stellaria-domain`.
- **Sin comentarios en código de producción**: prohibido `//`, `///`, `//!`,
  `/* */` y `<!-- -->` en `backend/src/` y `frontend/src/`. Únicas excepciones:
  tests (`backend/tests/**`, bloques `#[cfg(test)]`, `*.spec.ts`) y directivas
  indispensables de compilador/linter/seguridad.
- **Calificaciones**: EBRA por moda, notas append-only, cierre de lapso y
  definitivas anuales en la misma transacción. Promedios con `rust_decimal`
  (half-up a 2 decimales), nunca `f64`. → `stellaria-domain`.
- **Frontend**: Angular standalone, señales, `@if`/`@for`, componentes `stl-*`,
  tokens `--stl-*`, 100 % offline en LAN. → `angular-vitest` y `stl-design`.
- **`backend/assets/templates/boletin.typ` es intocable** salvo petición
  explícita y dedicada. Es el contrato de maquetación de los boletines; el motor
  Typst inyecta `/data.json`. → `stellaria-domain`.

La fuente de verdad de negocio es
`docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md`; los ADRs están
en `docs/decisions/` (hasta ADR-0027). No duplicar su contenido aquí.

## Skills del agente (catálogo único)

| Skill | Cuándo usarla |
|---|---|
| `code-search` | Buscar/navegar/entender código con el MCP `greplm` |
| `loco-seaorm` | Backend Loco/SeaORM/Axum, RBAC, transacciones, codegen, tests |
| `angular-vitest` | Componentes Angular, señales, formularios, `stl-*`, specs Vitest |
| `stl-design` | Tokens `--stl-*`, badges EBRA, Tailwind v4, a11y, Penpot MCP |
| `stellaria-domain` | Reglas escolares, códigos 409, ADRs, boletines |
| `repo-workflow` | Commits, ADRs, compuertas de verificación, Docker local |

No existen copias en `.agents/`, `.claude/` ni `frontend/`/`backend/`: la única
ubicación es `.opencode/skills/`. `backend/AGENTS.md` y `frontend/AGENTS.md`
son entradas cortas por proyecto que apuntan a este catálogo.

## Sandbox

Todos los paths, comandos y tool calls quedan dentro de la raíz del repo.
Excepciones: referencias de solo lectura fuera del repo para resolver tooling y
`/tmp/opencode` como buffer efímero aprobado.

Para búsqueda de código, la primera llamada es una herramienta `greplm_*`
(skill `code-search`); `grep`/`read` solo como confirmación puntual o para
archivos que no son código.
