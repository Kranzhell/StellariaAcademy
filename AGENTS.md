# AGENTS.md

Stellaria Academy — monorepo con backend Rust (Axum + SeaORM + PostgreSQL)
y frontend Angular 22 (`stellaria-web`). Este archivo es la guía de
convenciones para personas y agentes que trabajan en el repo.

> El backend está previsto rehacerse desde 0. La documentación de
> arquitectura, ADRs y referencia de API se regenerará durante esa fase;
> el material histórico quedó preservado en `docs/legacy/`.

## Layout

| Path            | Propósito                                                            |
|-----------------|----------------------------------------------------------------------|
| `backend/`      | Servidor Rust (`stellaria-core`) + crate `migration`.                |
| `frontend/`     | App Angular 22 standalone (pnpm, package `stellaria-web`).           |
| `tools/`        | Scripts auxiliares (p. ej. seeder de datos demo).                    |
| `docs/legacy/`  | Diseño histórico de BD y API. Solo referencia; no es fuente de verdad actual. |
| `SECURITY.md`   | Política pública de reporte de vulnerabilidades.                     |
| `.agents/`      | Skills locales de OpenCode.                                          |
| `.github/`      | CI (workflows) y configuración de GitHub Copilot.                    |
| `.opencode/`    | Configuración de OpenCode (agente greplm-search, skill code-search). |

Cada proyecto es independiente: no hay workspace manager unificado. Cargo
gestiona el backend, pnpm el frontend.

## Comandos

### Backend (desde `backend/`)

- `cargo run` → levanta el servidor. Requiere `backend/.env` (copiar de
  `backend/.env.example`); falla rápido si falta `DATABASE_URL`.
- `cargo run -p migration -- <subcomando>` → migrator (`up`, `down`,
  `fresh`, `refresh`, `reset`, `status`, `generate <NAME>`).
- `cargo build` / `cargo check` / `cargo clippy` / `cargo fmt`.
- Tests de integración en `backend/tests/` contra PostgreSQL real vía
  testcontainers: `cargo test`.
- Lint: `[lints.clippy] unwrap_used = "deny"` — usar `.expect("…")` con
  mensaje en vez de `.unwrap()` (tests: `.expect("test assertion")`).

### Frontend (desde `frontend/`)

- `pnpm start` (dev server), `pnpm build` (producción), `pnpm test` (Vitest).
- Estilos: Tailwind CSS v4 + tokens semánticos en `src/styles.css`; sin
  Angular Material. Features con lazy loading; componentes compartidos en
  `src/app/shared/`.

### Datos demo

```bash
node tools/scripts/seed-dev-data.mjs
```

Idempotente; llena la DB por la API pública tras el bootstrap.

## Entorno

Contrato completo en `backend/src/config/environment.rs`. Variables clave:

- `DATABASE_URL` — requerida; PostgreSQL.
- `JWT_SECRET` — requerida, ≥ 32 chars; rechaza placeholders conocidos.
- `JWT_ISSUER`, `JWT_AUDIENCE` — requeridas. `JWT_EXPIRATION_HOURS` 1..=24 (default 8).
- `BOOTSTRAP_TOKEN` — opcional; protege `POST /api/v1/auth/bootstrap`.
- `CORS_ALLOWED_ORIGINS` — lista separada por comas (default `http://localhost:4200`).
- `APP_ENV` — `development` | `production`.

Desarrollo local: `docker compose up` + copiar `backend/.env.example` a
`backend/.env`.

## Convenciones

- **Commits atómicos**: un cambio lógico por commit; prefijos
  convencionales (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`,
  `chore:`); mensajes en español. Ver skill `atomic-commits`.
- **Sin commits destructivos** (`push`, `rebase`, `reset --hard`) sin
  permiso explícito. Nunca committear secretos ni artefactos de build.
- **Sin SQL crudo** en repositories/services: builders SeaORM/sea-query
  (skill `sea-orm-no-raw-sql`). Escape hatch documentado:
  `Expr::cust_with_values`, solo cuando sea inevitable.
- **Evitar N+1**: eager-loading/joins o queries batcheadas.
- **La migración es la fuente de verdad del schema.** Las entities se
  generan con `sea-orm-cli` (skill `sea-orm-cli`); no editar a mano salvo
  las anotaciones `#[sea_orm(ignore, ...)]` documentadas.
- **RBAC**: matriz en `backend/src/core/authz.rs` (`Role`, `Permission`,
  `RequirePermission<P>`); el rol viaja en el JWT firmado por el servidor.
- **Errores**: JSON `{ "error": "<code>", "message": "<texto>" }`;
  traducir constraints de BD a códigos estables.
- Comentarios y strings de log en español; mensajes de error al usuario
  en inglés.
- Contraseñas: Argon2, mínimo 15 caracteres. Login timing-safe contra
  enumeración de usuarios.

## Skills locales (`.agents/skills/`)

| Skill                    | Uso                                                  |
|--------------------------|------------------------------------------------------|
| `atomic-commits`         | Disciplina de commits atómicos.                      |
| `documentation-and-adrs` | Docs de arquitectura y ADRs.                         |
| `hallmark`               | Diseño anti-slop para UI (pages y componentes).       |
| `sea-orm-cli`            | Regenerar entities tras cambios de schema.           |
| `sea-orm-no-raw-sql`     | Regla de builders SeaORM vs SQL crudo.               |
| `tailwind-4-docs`        | Snapshot de docs oficiales de Tailwind v4.           |
| `tailwind-design-system` | Patrones de design system sobre Tailwind v4.          |

## Sandbox

Todos los paths, comandos y tool calls deben quedar dentro de la raíz del
repo. Excepciones: referencias de solo lectura fuera del repo para
resolver tooling, y `/tmp/opencode` como buffer efímero aprobado.

<!-- greplm:begin -->
## Code search & navigation: prefer greplm

Use **greplm** instead of grep/ripgrep/find for searching and navigating this codebase. It returns ranked, jump-ready locations with real code intelligence (call graph, typed go-to-definition, structural/AST search, git history) and is far cheaper on context than reading whole files.

- Search: `greplm search "<query>"` — add `--word` (whole identifier), `-e '<regex>'`, `--lang <lang>`, or `--exhaustive` for grep-parity full matches.
- Task context: `greplm pack "<task>" --budget 8000` — load exactly the relevant code instead of opening files blindly.
- Navigate: `greplm def <file> <line> <col>`, `greplm callers <sym>`, `greplm callees <sym>`, `greplm impact <sym>`, `greplm xref <sym>`.
- Structural: `greplm ast '<pattern>' --lang <lang>` for matches regex can't express.
- History: `greplm blame <file> <line>`, `greplm history <sym>`, `greplm changed <rev>`.

Run `greplm index` once to build/refresh the index (incremental; `indexed 0 files` means nothing changed, not an empty index). `greplm serve` keeps it hot for an agent loop. Add `--json` for machine-readable output.

Drop to raw grep only for a quick one-off confirmation of an exact string.

### Sub-agents (task tool)

When launching a sub-agent via the `task` tool, **always use `subagent_type: "greplm-search"`**
for codebase exploration, search, and navigation tasks. Only use `subagent_type: "explore"` or
`subagent_type: "general"` for tasks that do not involve searching or reading code
(e.g. running a build command, drafting a document, executing a one-off script).

| `subagent_type` | Uses greplm MCP | Appropriate use |
|---|---|---|
| `greplm-search` | **Sí** | Code search, symbol lookup, call graph, exploring files by pattern |
| `explore` | No | Non-code tasks (build, docs drafting, shell operations) |
| `general` | No | Fallback when neither of the above fits |
<!-- greplm:end -->
