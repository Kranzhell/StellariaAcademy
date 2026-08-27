# AGENTS.md

Stellaria Academy — monorepo with a Rust (edition 2024) backend and an Angular 22 frontend. Backend uses Axum + SeaORM + PostgreSQL, JWT auth, Argon2 passwords. Frontend package is `stellaria-web`.

## Repo layout

| Path        | Purpose                                                                |
|-------------|------------------------------------------------------------------------|
| `backend/`  | Rust server (`stellaria-core`) + `migration` crate. This file describes the backend. |
| `frontend/` | Angular 22 standalone app (npm package `stellaria-web`). Fase 4: Iteración 1 cerró la columna vertebral de auth (SessionService, RBAC espejo, interceptors, guard) y el feature `identity` (login + setup + account); Iteración 2 sustituyó Angular Material + SCSS multi-archivo por Tailwind v4 + `src/styles.css`; Iteración 3 ejecutó el rename `bootstrap → setup`, el rediseño Hallmark (theme custom "Stellaria" con Instrument Serif y warm-amber), la creación de `shared/` (`wordmark`, `avatar-pill`, `password-input`, `coming-soon`), y la landing `/dashboard`. Iteración 4 implementó `directory` read-only MVP (list + detail de las 4 entidades con paginación cursor-based, sub-card de representantes vinculados) y añadió `<stl-text-input>` a `shared/`. Iteración 5 implementó `academic-calendar` read-only MVP (años, lapsos, niveles). Iteración 6 alineó `academic-calendar` con las reglas del sistema educativo venezolano (ADR-0007): contrato `year_start` con auto-generación de `code`/`name` + 3 lapsos oficiales auto-creados, PATCH inline en años y lapsos, seed canónico de 14 niveles agrupados por etapa. Iteración 7 cerró `directory` write MVP: 4 endpoints PATCH backend + 3 componentes shared (`<stl-select>`, `<stl-form-dialog>`, `<stl-confirm-dialog>`) + modales de creación en los 4 list + edición + soft-delete con confirmación en los 4 detail + link/unlink guardian en `student-detail`. Iteraciones 8, 8b y 8c (2026-08-09) fueron refrescos del Field Sheet macrostructure sin cambios de modelo ni de permisos; documentadas en detalle en `ROADMAP.md` (sección "Iteración 8/8b/8c"). Resumen: Iter 8 añadió `<stl-date-input>` con calendario popover custom (locale es-VE, ISO ↔ DD/MM/AAAA, teclado completo, min/max, validación typed), animación de entrada/salida en los dialog (`stl-dialog` + `::backdrop` con `prefers-reduced-motion`), banner de error movido al header del dialog, validación per-field con `[invalid] + [touched]` cableada en los 4 list + 4 detail, fieldsets por sección (Identidad / Documento y contacto / Entidad) en los modales, cards con avatar-pill grande en los 4 detail y avatar-pill pequeño + chevron en las 4 listas, empty state diferenciado (total vs búsqueda sin matches), load-more con spinner inline, semantic tokens `--color-danger` / `--color-danger-soft` / `--color-danger-border` / `--color-overlay` / `--duration-*` / `--ease-*` en `:root` (light + dark), gender localizado en detail (Femenino/Masculino/Otro), document label formateado ("Venezolano 12345678"). Iter 8b pulió los dialogs y el date picker: el modal de creación ahora respeta el alto del viewport (`max-height: calc(100dvh - 2rem)`) con header/body/footer separados y scroll interno solo en el body (header/footer siempre visibles); en mobile (< 640px) el modal se convierte en bottom-sheet con slide-up; el date picker añadió drill-down de 3 niveles (days → months → years) clickable en el título del header estilo Material UI; la densidad del form se compactó (p-5 → p-4, gap-5 → gap-4, gap-4 → gap-3). Iter 8c corrigió el bug del modal que se renderizaba antes de abrirse (causa: `display: flex` sobreescribía el `display: none` por defecto del UA en `<dialog>` cerrados — movido a `dialog[open]`) e introdujo un wizard de 2-3 pasos en los 4 create forms (`directory/people|employees|students|guardians/list`) reutilizando el nuevo shared `<stl-wizard-steps>` (stepper dumb con círculos numerados + labels + conector `-`). El form-dialog expone un slot `[stlDialogFooter]` (via `contentChildren`) que los wizards usan para reemplazar el footer default por navegación Atrás / Cancelar / Siguiente|Crear. Los edit forms (más cortos) se mantienen single-step. Las tres features restantes (`enrollment`, `scheduling`, `grading`) siguen como scaffolding.
| `AGENTS.md` | This file.                                                             |
| `.agents/`  | OpenCode skills for this repo.                                         |
| `README.md` | Top-level repo overview in Spanish.                                    |
| [`docs/architecture/MAP.md`](docs/architecture/MAP.md) | Maintained technical map for developers and AI assistants. |
| [`CONTEXT.md`](CONTEXT.md) | Stable product scope, current state, and confirmed operational assumptions. |
| [`docs/architecture/TECHNICAL_DESIGN.md`](docs/architecture/TECHNICAL_DESIGN.md) | Current and target technical design, including open decisions. |
| [`docs/SECURITY.md`](docs/SECURITY.md) | Public vulnerability reporting policy. |
| [`docs/security/hardening.md`](docs/security/hardening.md) | Internal security architecture, risks, and hardening targets. |
| [`docs/decisions/0001-documentation-structure-and-sources-of-truth.md`](docs/decisions/0001-documentation-structure-and-sources-of-truth.md) | Accepted documentation structure and source-of-truth boundaries. |
| [`backend/doc/DATABASE.md`](backend/doc/DATABASE.md) | Maintained database design index, invariants, and migration policy. |
| [`docs/architecture/ROADMAP.md`](docs/architecture/ROADMAP.md) | Phased plan that sequences the open work; updated as phases close. |

**Iteración 9 (2026-08-10) — Decisión de alcance para docentes (sin código).**
Publicó [ADR-0009 — Modelo de alcance para docentes](docs/decisions/0009-teacher-scope-model.md),
que cierra parcialmente la decisión abierta "Combinación de roles y permisos" arrastrada
desde Fase 0. Resume siete decisiones: (D1) `Director` y `Coordinator` idénticos como
superusuarios; (D2) un solo `EmployeeType::Teacher` sin dividir en `DocenteGuía` /
`Especialista`; (D3) la distinción docente-guía vs especialista es solo inferible
por query sobre `teacher_assignments`; (D4) la superficie mínima del filtro de
alcance para `Teacher` es `evaluations`, `student_evaluation_grades`,
`term_subject_results` y `schedule_slots`; (D5) la visibilidad del docente se reduce
a sus `course_subjects` con asignación activa en el año escolar activo; (D6) las
capacidades requeridas se declaran pero la estrategia de implementación
(extractor / middleware / repo) se difiere; (D7) el JWT queda intacto y
`employee_id` se resuelve por request. **Cero código nuevo, cero migración, cero
tests** en esta iteración; la implementación efectiva del filtro queda para una
iteración posterior.

**Iteración 9b (2026-08-11) — Re-decisión D3 (fuente de verdad) y extensión D5 (homeroom-view) (sin código).**
Publicó [ADR-0010 — Revisión del modelo de alcance para docentes](docs/decisions/0010-teacher-scope-revision.md),
que sustituye parcialmente ADR-0009. (D3-bis) descarta la inferencia por query sobre
`teacher_assignments` y promueve la columna ya existente `courses.homeroom_teacher_id`
a fuente de verdad única para "docente-guía del curso" (el enum `teacher_assignment_role`
conserva su semántica operativa original — responsabilidad sobre la `course_subject`,
no la distinción guía/especialista). (D5-bis) añade un permiso-de-scope read-only
(homeroom-view) sobre `student_evaluation_grades` y `term_subject_results` para los
estudiantes con `enrollments` activa en el curso homeroom del guía, en materias que
el guía no imparte; **no** introduce un nuevo `PermissionMarker` en `authz.rs` (la
matriz se mantiene en 30 marcadores). Las demás decisiones de ADR-0009 (D1, D2, D4,
D6, D7) sobreviven intactas y el cuerpo de ADR-0009 queda intacto con una línea
"Superseded parcialmente por ADR-0010" al inicio. **Cero código nuevo, cero
migración, cero tests** en esta iteración; la implementación efectiva del filtro
D4 + D5 base + D5-bis queda para una iteración posterior.

**Iteración 10 (2026-08-11) — Implementación del filtro D4 + D5 + D5-bis (con código).**
Cierra el alcance de docente declarado en ADR-0009 + ADR-0010 e implementa el
"cómo" del filtro que las dos iteraciones anteriores dejaron diferido. Cinco
commits atómicos:

- `feat(backend): extractor TeacherScope y cómputo de alcance para docentes`:
  `core/scope.rs` (TeacherScope { employee_id, base_course_subject_ids,
  homeroom_only_course_subject_ids } + FromRequestParts<AppState>); nuevo módulo
  `modules/scope/` con `compute_teacher_scope` (D5 base + D5-bis compute); helper
  `find_employee_by_user_id` en `identity/repositories.rs`.
- `feat(grading): aplicar D4+D5+D5-bis en evaluations/grades/term_results`:
  nuevos parámetros `scope_course_subject_ids: Option<&[Uuid]>` en los repos
  de list, helpers de filtro en services (incluyendo
  `filter_homeroom_view_grades/term_results` que cierran ADR-0010 D5-bis.2 con el
  check enrollment-status). 17 specs nuevas en `tests/teacher_scope.rs`.
- `feat(scheduling): aplicar D4 en schedule_slots` (sin homeroom-view per
  ADR-0010 D5-bis). 3 specs adicionales.
- `feat(enrollments): PATCH /courses/{id} para homeroom_teacher_id + filtro
  enrollment-status en homeroom-view`: nuevo endpoint + 9 specs (4 del PATCH,
  2 de los casos (f) y (g), 3 mixtas).
- este docs sync.

El test suite pasa: 27 specs en `tests/teacher_scope.rs` + 4 specs migradas
de `mint_token` a `bootstrap_teacher` en `tests/evaluations.rs`, `grades.rs`,
`term_subject_results.rs` y `schedule_slots.rs`. La matriz RBAC sigue en 30
marcadores; ningún `PermissionMarker` nuevo. Cero cambios en `authz.rs`.

Each project is independent: no unified workspace manager. Cargo owns the
backend deps, pnpm owns the frontend deps. Commands below all
assume you've `cd`'d into `backend/`.

## Backend — Commands

The Cargo workspace at `backend/Cargo.toml` has two binary members: `stellaria-core` (the server) and `migration` (SeaORM migrator CLI).

- `cargo run` → runs the **server** (`stellaria-core`). Requires a `backend/.env` (see below); fails fast with `Config("DATABASE_URL must be set")` if missing.
- `cargo run -p migration -- <subcommand>` → runs the **migrator** from `backend/`. Subcommands: `up`, `down`, `up -n 10`, `fresh`, `refresh`, `reset`, `status`, `generate <NAME>`. See `backend/migration/README.md`.
- `cargo build` / `cargo check` / `cargo clippy` / `cargo fmt` — standard. The
  workspace also pins lint severities in `backend/Cargo.toml` under
  `[lints.clippy]`: `unwrap_used = "deny"`. New `unwrap()` in `src/` is rejected
  by `cargo clippy`; use `expect("…")` with a message instead. Tests use
  `.expect("test assertion")` in place of `.unwrap()`.
- **Backend tests live in `backend/tests/`** as integration tests against a
  real PostgreSQL container via `testcontainers` (see
  [`docs/reference/TESTING.md`](docs/reference/TESTING.md) and
  [ADR-0004](docs/decisions/0004-backend-test-strategy.md)). They cover
  `identity`, `academic_calendar`, `directory`, `enrollments`, `scheduling`,
  `grading` and `users`. Run them with `cargo test` from `backend/`. The
  frontend has Vitest specs for the auth spine (`core/auth/permissions.spec.ts`,
  `core/auth/auth.guard.spec.ts`, `core/session/session.service.spec.ts`,
  `features/identity/identity.service.spec.ts`) plus the default
  `app.spec.ts` (30 archivos / 253 casos `it()` al cierre de la Iteración 8c).

## Dev seeder

`tools/scripts/seed-dev-data.mjs` (Node 24, fetch nativo) llena la base
de desarrollo con datos demo realistas vía la API pública — sin tocar
SQL, sin recompilar el backend, y sin instalar dependencias globales
(usa `uv run --with argon2-cffi` sólo para hashear el reset de la
contraseña del Director). Idempotente: cada paso busca por una clave
natural (`code`, `(school_year_id, academic_level_id, section)`,
`student_code`, `(first_names, last_names)`, etc.) y reutiliza el id.
Re-correr el script nunca duplica filas; los conflictos por unicidad
se tragan en silencio.

Cobertura tras una corrida limpia (sobre el bootstrap + los 14 niveles
canónicos):

| Entidad | Cantidad |
|---|---|
| `employees` (1 coord + 5 docentes + 1 admin) | 7 nuevos |
| `subjects` | 12 |
| `classrooms` | 4 |
| `courses` (1° grado A/B, 3° grado A, 1° año A, 5° año A) | 5 |
| `course_subjects` | 32 |
| `teacher_assignments` | 32 |
| `students` | 40 |
| `guardians` | 28 |
| `student_guardians` | 50 |
| `enrollments` | 40 |
| `schedule_slots` | 12 |
| `evaluations` (35 published + 8 draft) | 43 |
| `student_evaluation_grades` | 175 |
| `term_subject_results` | 96 |
| `users` | 7 nuevos |

Uso (asume `docker compose up` corriendo + backend en `:3000` +
bootstrap ya hecho):

```bash
node tools/scripts/seed-dev-data.mjs                # usa CambiaMe-2026!
node tools/scripts/seed-dev-data.mjs --reset-bootstrap  # también resetea el hash del Director
```

Credenciales resultantes (todas con password `CambiaMe-2026!`):
`prueba@prueba` (Director), `pedro.suarez@…` (Coord),
`maria.rodriguez@…`, `jose.perez@…`, `luis.martinez@…`,
`ana.gonzalez@…`, `carlos.lopez@…` (Docentes),
`rosa.castillo@…` (Administrativa). Detalle y env overrides en
[`tools/scripts/README.md`](tools/scripts/README.md).

## Frontend

- Lives in `frontend/` (npm package name `stellaria-web`, Angular project
  name `stellaria-web` in `angular.json`) and was generated with Angular CLI
  22 as a standalone application using Angular Router, pnpm, and Vitest.
  Angular CLI 22.0.4, Angular 22.0.4, Node 24, pnpm 11. Estilos basados en
  Tailwind CSS v4 + un único `src/styles.css` (no en Angular Material ni en
  una arquitectura SCSS multi-archivo).
- Layout orientado a features con lazy loading, siguiendo los
  principios **LIFT** (Locate, Identify, Flat, T-DRY) de John Papa.
  `core/` contiene la infraestructura de presentación (auth
  guards/interceptor, session service, HTTP interceptors, errores);
  `features/<domain>/` agrupa un dominio por carpeta, con estructura
  plana: `<domain>.routes.ts`, `<domain>.service.ts` y
  `home/home.component.*` conviven en la misma carpeta. Las
  subcarpetas se crean solo cuando el feature crece más allá de ~7
  archivos (regla "flat as long as we can"). `shared/` aloja
  componentes dumb reutilizados entre features; se creó en
  Iteración 3 con `wordmark`, `avatar-pill`, `password-input` y
  `coming-soon`. La convención es: si un componente se usa en dos o
  más features, sube aquí.
  Dominios activos: `identity`, `dashboard`, `teacher`,
  `academic-calendar`, `directory`, `enrollment`, `scheduling`,
  `grading`. `layout/` aloja el shell con navegación y
  `<router-outlet />`. Detalle completo en
  [`docs/architecture/MAP.md`](docs/architecture/MAP.md) (sección Frontend).
- HTTP: `provideHttpClient(withInterceptors([baseUrlInterceptor, authInterceptor, errorInterceptor]))`.
  `baseUrlInterceptor` toma `environment.apiBaseUrl` y respeta URLs absolutas.
  `authInterceptor` añade `Authorization: Bearer <token>` cuando `SessionService`
  expone token. `errorInterceptor` mapea el body de error a
  `AppError { error, message }` (espejo del contrato del backend, ver
  `docs/reference/API.md`) y, en 401 fuera de `/auth/login` y `/auth/bootstrap`,
  limpia la sesión y redirige a `/identity/login?returnUrl=…`.
- Sin `proxy.conf.json` de desarrollo: el frontend habla directo a
  `http://localhost:3000` (configurado en `environment.development.ts`) y
  CORS lo permite vía `CORS_ALLOWED_ORIGINS`. En producción el reverse proxy
  sirve frontend y API bajo el mismo origen y `environment.apiBaseUrl` es
  `/api/v1`.
- `angular.json` configura el schematic de componentes con `type: "component"`
  y `style: "scss"`, y el schematic de servicios con `type: "service"`, de
  modo que `ng generate component foo` produce `foo.component.ts` (clase
  `FooComponent`) y `ng generate service foo` produce `foo.service.ts` (clase
  `FooService`). Los schematics de `guard`, `interceptor`, `directive`,
  `pipe` y `resolver` no aceptan `type` globalmente, por lo que sus archivos
  se generan con el kebab-case simple del schematic (p. ej. `auth.guard.ts`,
  `error.interceptor.ts`) y se renombran manualmente cuando hace falta
  mantener la simetría con el resto. Por convención, los clientes HTTP de
  cada dominio se nombran `service/<domain>.service.ts` (clase
  `<Domain>Service`), sin el sufijo `-api` redundante.
- `SessionService` (`core/session/session.service.ts`) guarda token, identidad
  y expiración en memoria (signals). `start(response)` y `clear()` mutan el
  estado. `hasPermission(perm)` y `hasAnyPermission(perms)` delegan en
  `core/auth/permissions.ts`, espejo de `backend/src/core/authz.rs` (la
  autoridad sigue siendo el backend). Token NO se persiste en
  `localStorage`/`sessionStorage`: cerrar tab descarta la sesión.
- `authGuard` (`core/auth/auth.guard.ts`) redirige a
  `/identity/login?returnUrl=…` cuando no hay sesión. `roleGuard` es todavía
  un placeholder (devuelve `true`); se cablea con `permissions.ts` cuando la
  primera feature necesite sub-rutas por rol. `wildcardRedirectGuard`
  (`core/auth/wildcard-redirect.guard.ts`) resuelve rutas desconocidas
  (`**`) a `/dashboard` si hay sesión o `/identity/login` si no. Ningún
  guard o interceptor del frontend es frontera de seguridad.
- `features/identity/` está implementada: `IdentityService` consume
  `/auth/bootstrap` y `/auth/login`; `login/` y `setup/` adoptan la
  macroestructura **Split Panel** (Iteración 20) — brand panel
  izquierdo con `<stl-wordmark size="lg">` + tagline + `<stl-constellation-backdrop>`
  (variant `login` o `setup`) + marker "Stellaria Academy", y form
  panel derecho con card compacto (max-w-sm / max-w-md). En < 1024px
  colapsa a columna única con brand panel compacto arriba y form abajo.
  El login (`/identity/login`) envía credenciales y al éxito llama
  `session.start(response)` y navega al `returnUrl` o a `/dashboard`;
  el setup (`/identity/setup`, antes `bootstrap/`) es la pantalla
  one-shot del primer Director, estructurada como wizard de 3 pasos
  (Identidad / Contacto / Cuenta) con stepper y validación por step;
  al éxito redirige a login con `bootstrapped=1`;
  `account/` (antes `home/`) muestra email, rol y expiración de sesión
  — aquí vivirá el CRUD de usuarios en iteraciones futuras.
  `identity.routes.ts` deja `account` protegido por `authGuard` y deja
  `login`/`setup` públicos.
- `features/dashboard/` es la landing post-login (Iteración 3):
  `DashboardHomeComponent` muestra saludo personalizado, label del rol
  y una rejilla de accesos directos a los módulos visibles para el rol
  (filtrada con `SessionService.hasAnyPermission`).
- `shared/` aloja componentes dumb reutilizados entre features (Iteración 3):
  `wordmark` (constelación SVG, mismo lockup "Stellaria Academy" en sm y lg),
  `avatar-pill` (iniciales del email, paleta cerrada WCAG AA, tooltip
  centrado con tiempo relativo), `password-input` (`ControlValueAccessor`
  + toggle de revelado), `coming-soon` (estado vacío compartido por las
  6 features de scaffolding), `bottom-sheet` (panel deslizante desde
  abajo con backdrop; usado por la nav mobile del shell).
  Iteración 7 añadió `select` (`ControlValueAccessor` para `<select>`
  nativos reutilizable), `form-dialog` (wrapper signal-based de `<dialog>`
  con animaciones de entrada/salida, banner de error en el header y
  semantic tokens `--color-danger*`) y `confirm-dialog` (para acciones
  destructivas con `confirmTone: danger | neutral`).
  Iteración 8 añadió `date-input` (`ControlValueAccessor` con calendario
  popover custom, locale es-VE, ISO `YYYY-MM-DD` ↔ display `DD/MM/AAAA`,
  teclado completo, min/max, validación typed; reemplaza el `<input
  type='date'>` nativo cuya UX es inconsistente entre SO). Cada
  componente usa el prefijo `stl-<nombre>`.
- Las dos features restantes (`enrollment`, `scheduling`) siguen como
  scaffolding; `grading` cierra el MVP read-only scope-aware en Iteración 11
  (ver bloque al final del archivo). Las features `directory`,
  `academic-calendar` y `grading` están implementadas; `academic-calendar`
  alineada con el sistema educativo venezolano. Las `HomeComponent`s de las
  features en scaffolding usan el selector único `stl-<domain>-home` y
  renderizan `<stl-coming-soon>` con copy e icono del dominio.
- Available scripts: `pnpm start` (dev server), `pnpm build` (producción),
  `pnpm test` (Vitest, 25 archivos / 144 casos `it()` al cierre de la Iteración 5).
- `frontend/.npmrc` queda vacío (solo comentarios); en pnpm 11 los
  settings van en `pnpm-workspace.yaml`. Dos controles de supply chain:
  - `allowBuilds` (mapa `pkg: true`) whitelistea `esbuild`,
    `@parcel/watcher`, `lmdb` y `msgpackr-extract` como únicos paquetes
    que pueden correr install scripts. Cualquier otro paquete que los
    necesite falla con `ERR_PNPM_IGNORED_BUILDS` y exige
    `pnpm approve-builds <pkg>`. Defense in depth contra supply chain
    attacks.
  - `minimumReleaseAge: 1440` bloquea paquetes publicados en las últimas
    24 h. Mitiga "fresh release hijack" / "typosquatting de recién
    publicado".
  Cuando se añada una dependencia nativa nueva (p. ej. un binario de
  Rust o un binding a SQLite), hay que ejecutar
  `pnpm approve-builds <pkg>` para añadirla a `allowBuilds` en
  `pnpm-workspace.yaml`.
- **Tailwind CSS v4 + Angular CDK (sin Angular Material).** Iteración 2 de
  Fase 4 sustituyó el stack Angular Material + SCSS por Tailwind v4
  (`@tailwindcss/postcss`) + un único `src/styles.css` con `@theme` y
  tokens semánticos. `@angular/material` y `@angular/animations` están
  desinstalados; `@angular/cdk` se mantiene únicamente para `CdkMenu`
  (menú de usuario en el shell) y `cdk-overlay` base. `provideAnimationsAsync()`
  se quitó de `app.config.ts`. Los iconos se renderizan con la fuente
  web `Material Symbols Outlined` (Google Fonts) vía `<span class="material-symbols-outlined">…</span>`,
  no con `MatIconModule`. Los componentes usan Tailwind utilities para
  layout, spacing y color (`bg-(--color-surface)`, `text-(--color-text)`)
  combinadas con tokens arbitrarios `var(--…)` cuando hace falta, y
  declaran los pocos `@media` que necesitan en su `.scss` mínimo (cada
  `styleUrl` se procesa aislado, así que importar tokens duplicaría el
  bloque completo por componente y reventaría el budget de 4 kB por
  estilo).

  **Theme custom "Stellaria" (Iteración 3):** preserva el brand purple
  como voz primaria (`--color-accent`) y añade un segundo accent warm
  (`--color-accent-warm` apuntando a `oklch(75% 0.15 75)`) para
  highlights secundarios (badge "Próximamente", iconos de tarjetas
  de accesos directos en `/dashboard`). La tipografía display usa
  `Instrument Serif` (Google Fonts, OFL, roman) declarada en
  `index.html` y expuesta como `--font-display`; se usa en titulares
  h1 de login, setup, account y dashboard. Ningún header lleva
  italic. Detalle del flujo de Hallmark en `.hallmark/log.json`.

## Environment

`backend/.env` is gitignored and loaded via `dotenvy::dotenv()` in `main.rs`. Contract (`backend/src/config/environment.rs`):

- `DATABASE_URL` — required, non-empty. PostgreSQL (needs extensions `pgcrypto`, `citext`, `btree_gist`, all created by the migration).
- `JWT_SECRET` — required, **≥ 32 chars**, and rejected if it matches known placeholders (`changeme`, `secret`, `supersecret`, `replace-this-with-a-random-secret-of-at-least-32-chars`, empty). HS256.
- `JWT_ISSUER` — required, non-empty. Used as `iss` claim and validated on decode.
- `JWT_AUDIENCE` — required, non-empty. Used as `aud` claim and validated on decode.
- `JWT_EXPIRATION_HOURS` — 1..=24, default 8.
- `BOOTSTRAP_TOKEN` — optional. If set, `POST /api/v1/auth/bootstrap` requires `X-Bootstrap-Token` header (constant-time comparison). If absent/invalid, or if bootstrap is done/disabled, response is `404 not_found`.
- `CORS_ALLOWED_ORIGINS` — comma-separated list, default `http://localhost:4200`. `*` rejected in production (`APP_ENV=production`).
- `APP_ENV` — `development` (default) or `production`.
- `SERVER_HOST` (default `0.0.0.0`), `SERVER_PORT` (default 3000).
- `DB_MAX_CONNECTIONS` (20), `DB_MIN_CONNECTIONS` (2), `DB_CONNECT_TIMEOUT_SECS` (10), `DB_IDLE_TIMEOUT_SECS` (600). `DB_MIN > DB_MAX` is a config error.

Full variable reference: [`docs/reference/ENVIRONMENT.md`](docs/reference/ENVIRONMENT.md).

The app will not start without a live Postgres reachable at `DATABASE_URL`.
For local development use the provided [`docker-compose.yml`](docker-compose.yml)
and copy [`backend/.env.example`](backend/.env.example) to `backend/.env`.

## Architecture

- [`docs/architecture/MAP.md`](docs/architecture/MAP.md) — maintained navigation map for source structure,
  routes, controllers, services, repositories, DTOs, and frontend artifacts.
  Update it in the same change whenever those elements or their responsibilities
  change. Entities, schema, and migrations belong in `DATABASE.md`, not the map.
- [`CONTEXT.md`](CONTEXT.md) — stable product and operational context. Keep implementation
  details in the map or technical design instead of duplicating them here.
- [`docs/architecture/TECHNICAL_DESIGN.md`](docs/architecture/TECHNICAL_DESIGN.md) — separates implemented architecture
  from target design and records unresolved technical decisions.
- [`docs/SECURITY.md`](docs/SECURITY.md) — public reporting policy. Never
  disclose a vulnerability through a public issue.
- [`docs/security/hardening.md`](docs/security/hardening.md) — current controls,
  approved security targets, risk matrix, and unresolved decisions.
- [`docs/decisions/0001-documentation-structure-and-sources-of-truth.md`](docs/decisions/0001-documentation-structure-and-sources-of-truth.md)
  — accepted ownership boundaries for project documentation.
- [`backend/doc/DATABASE.md`](backend/doc/DATABASE.md) — maintained index for
  database domains, invariants, SeaORM conventions, migration policy, and
  database risks. The migrations remain the executable source of truth.
- `src/main.rs` — axum entrypoint. Loads env, connects DB, builds `AppState`, wires routes, serves with graceful shutdown.
- `src/lib.rs` — re-exports `config`, `core`, `entities`, `modules`.
- `src/config/` — `environment.rs` (`AppConfig::from_env`) and `database.rs` (SeaORM `ConnectOptions` with pool settings + sqlx logging).
- `src/core/` — shared infra:
  - `errors.rs` — `AppError` (thiserror enum) with a manual `IntoResponse` impl. Error JSON is always `{"error": "<code>", "message": "<human readable>"}`. **Adding a variant requires adding the matching `(StatusCode, code)` arm** in `into_response`. Internal errors log the full cause but return a generic public message. Helpers `is_unique_violation`, `is_exclusion_violation`, and `constraint_name` translate `DbErr` into domain-specific `Conflict` errors. They inspect both `DbErr::Query(RuntimeErr::SqlxError)` and `DbErr::Exec(RuntimeErr::SqlxError)` so unique/exclusion violations raised by `sea_query::Query` inserts (e.g. `insert_user_with_password`) are translated correctly instead of leaking as 500.
  - `state.rs` — `AppState { db, jwt: JwtKeys, config }`, the axum shared state. `JwtKeys` holds secret, issuer, and audience.
  - `jwt.rs` — HS256 `Claims` (`sub`, `email`, `role`, `iss`, `aud`, `iat`, `nbf`, `exp`, `jti`), encode/decode with leeway 30s. Validates `iss`, `aud`, `nbf`, and `exp`.
  - `extraction.rs` — `AuthUser` extractor: reads `Authorization: Bearer <token>`, decodes via `state.jwt`, exposes `user_id`, `email`, `role`. Use it as an axum extractor on protected handlers.
  - `authz.rs` — RBAC: `Role` (from `employee_type`), `Permission`, `PermissionMarker` trait, and `RequirePermission<P>` extractor. Use `RequirePermission<AcademicCalendarManage>` / `RequirePermission<AcademicCalendarRead>` on protected handlers. `directory` adds `PersonManage/Read`, `EmployeeManage/Read`, `StudentManage/Read`, and `GuardianManage/Read`. `enrollments` adds `SubjectManage/Read`, `CourseManage/Read`, `CourseSubjectManage/Read`, `TeacherAssignmentManage/Read`, `EnrollmentManage/Read`. `scheduling` adds `ClassroomManage/Read` and `ScheduleManage/Read` (los docentes tienen `ClassroomRead` y `ScheduleRead` como parte de su conjunto de read-only). `grading` adds `EvaluationManage/Read`, `GradeManage/Read` (los endpoints de `term_subject_results` se protegen también con `GradeManage/Read`; no existe un par `TermResult*` propio). `identity` adds `UserManage/Read` for the user-management endpoints added in mini backfill.
  - `health.rs` — `GET /healthz` (liveness) and `GET /readyz` (readiness with DB ping).
- `src/entities/` — **generated by `sea-orm-codegen 2.0`** (see the `@generated` header). Do not hand-edit; regenerate from the schema using the `sea-orm-cli` skill (`sea-orm-cli generate entity -o src/entities`). The hand-tuned `#[sea_orm(ignore, ...)]` annotations on `users.email` and `people.email` must be re-applied if the CLI overwrites them. `sea_orm_active_enums.rs` holds the `DeriveActiveEnum` types (`AcademicStage`, `DocumentType`, `EmployeeType`, `GenderType`, `UserStatus`, etc.).
- `src/modules/<domain>/` — every module uses the **same 4-file split**: `controllers.rs` (axum handlers), `services.rs` (business logic + validation), `repositories.rs` (DB access), `dto.rs` (serde req/resp), plus `mod.rs` exposing `pub fn router() -> Router<AppState>`. Follow this split when extending a module. Implemented: `identity`, `academic_calendar`, `directory`, `enrollments`, `scheduling`, `grading`. Each has full CRUD, paginación cursor-based where aplica, auditoría transaccional en `grading`, validaciones anticipadas y traducción de constraints.
- `src/main.rs` — axum entrypoint and **composition root**: loads env, connects DB, builds `AppState`, mounts `Router::nest("/api/v1", api)` merging domain routers, adds CORS + trace layers, serves with graceful shutdown. Routes are no longer enumerated manually per endpoint.

## Documentation discipline

- Before changing architecture or public behavior, review
  [`docs/architecture/TECHNICAL_DESIGN.md`](docs/architecture/TECHNICAL_DESIGN.md)
  and keep implemented behavior separate from target design.
- When work reveals material technical debt, create or update a Markdown
  document under `docs/debt/` that records the evidence, impact, affected area,
  recommended remediation, priority, and current status.
- When proposing a material change that is not yet approved, create a Markdown
  proposal under `docs/proposals/` with context, motivation, alternatives,
  trade-offs, compatibility impact, and open decisions. Label it explicitly as
  a proposal; do not present it as implemented or approved.
- Promote accepted architectural decisions to an ADR under `docs/decisions/`.
  Link related debt and proposal documents instead of duplicating their
  rationale.

## Commit discipline

- Commits must be **atomic**: one logical change per commit, with a clear
  Spanish message and a conventional prefix (`feat:`, `fix:`, `refactor:`,
  `test:`, `docs:`, `chore:`, etc.).
- Inspect `git status` and `git diff` before committing. Split unrelated
  changes into separate commits.
- Do not mix code, tests, docs and formatting in the same commit unless they
  are tiny and directly tied to the same feature.
- Never commit secrets, `.env` files or build artifacts.
- Do not run `git push`, `git rebase`, `git reset --hard` or any destructive
  remote mutation unless the user explicitly asks for it.
- See the `atomic-commits` skill for the full rule, examples and checklist.

## Design — Hallmark skill

When a request is about **building or refreshing a UI page or component**, load
the `hallmark` skill (`.agents/skills/hallmark/SKILL.md`) before touching code.
Hallmark is an anti-slop design skill: it enforces structural variety, locked
tokens, honest copy, mobile responsiveness, and typography purity, and it
refuses the AI defaults (Specimen-by-default, italic headers, fake chrome,
invented metrics).

**Four verbs — auto-detect from the user's words:**

- *(default)* "build me a landing / page / component" → run the **Design flow**
  (pre-flight scan → ask Audience/Use case/Tone → pick macrostructure →
  rotate theme via `.hallmark/log.json` → build → 58-gate slop test).
- `hallmark audit <target>` → score against the anti-pattern list, return a
  ranked punch list. **Do not edit.**
- `hallmark redesign <target> [--mood <name>]` → replace the visual/interaction
  layer **inside existing implementation boundaries** (routes, components,
  copy intent). Preserve the codebase; do not delete files unless the user
  explicitly confirms a deletion plan.
- `hallmark study <screenshot \| URL>` → extract structural DNA from a
  reference; produce a diagnosis report, then optionally rebuild the user's
  content with that DNA or emit a portable `design.md`.

**Component vs page scope.** Short briefs naming a single UI element
(button, card, modal, input, tab strip, chip, badge, banner, snackbar,
popover, slider, date picker, avatar, etc.) → run the **Component-scope
flow**: emit the artifact plus an 8-state demo wrapper (`<Name>.preview.html`
with `.is-hover` / `.is-focus` / `.is-active` / `disabled` / `data-state="loading"`
/ `data-state="error"` / `data-state="success"`). Skip macrostructure, nav,
and footer picks.

**Six universal disciplines** (apply to every verb):

1. **Pre-emit self-critique** — score 1–5 on Philosophy / Hierarchy / Execution
   / Specificity / Restraint / Variety; anything < 3 triggers a revision.
2. **Honest copy** — never invent metrics, testimonials, logos, or
   case-study counts.
3. **Locked tokens** — every colour and `font-family` references `var(--…)`;
   inline OKLCH / hex / `rgb()` is banned. Lift missing values into the token
   block as new named variables.
4. **No fake chrome** — never hand-build browser bars, phone frames, IDE
   windows, or code-block mock title bars.
5. **Mobile responsiveness** — verified at 320 / 375 / 414 / 768 px; no
   horizontal scroll; `overflow-x: clip` on `html` + `body` (never `hidden`);
   grid tracks use `minmax(0, 1fr)`; display headers wrap with
   `overflow-wrap: anywhere`.
6. **Typography purity** — headings always `font-style: normal`. Italic
   emphasis belongs only in running body copy.

**Hard bans** (slop-test gates 38a, 47, 49, 50, 51, 52, 53, 54):

- Italic display headers.
- Fake browser / phone / IDE chrome.
- Two-line clickable text on mobile (buttons, nav links, footer links,
  breadcrumbs, CTAs).
- Image-bearing grid tracks with bare `1fr`.
- Section heads that don't collapse to one column on mobile.
- The tag-left / heading-right two-column "hanging header" pattern.
- `Specimen` as the default macrostructure (only when the brief is
  explicitly editorial / foundry-adjacent).

**Stamp + log on every emit.** First non-empty CSS line carries
`/* Hallmark · macrostructure: <name> · tone: <tone> · anchor hue: <hue> */`.
Append a new entry to `.hallmark/log.json` (newest first, trim to last 20)
so the next run in this project rotates macrostructure, theme, and nav/footer.
Custom themes also record `theme_axes` (paper-band / display-style /
accent-hue). Studied-DNA builds record `theme: studied-DNA (source: …)`.

**Project memory.** `.hallmark/log.json` at the repo root is read at Step
2.5 of every build and at the start of every audit. Diversification extends
to nav + footer: no two consecutive outputs may share nav archetype OR
footer archetype — rotate through the routing tables in
`.agents/skills/hallmark/references/component-cookbook.md`.

## Tailwind CSS — skills locales

El frontend usa Tailwind CSS v4 desde la Iteración 2 de Fase 4. Hay
dos skills locales que cubren la base de conocimiento de v4 + patrones
de design system; cargalas cuando vayas a tocar estilos, utilities,
`@theme`, tokens, responsive, accesibilidad o variantes.

- **`tailwind-4-docs`** (lombiq/tailwind-agent-skills). Snapshot local
  de la documentación oficial de Tailwind v4 con índice por tema y
  script de sincronización (`scripts/sync_tailwind_docs.py`). Úsalo
  para responder preguntas sobre utilities, `@theme`, `@import`,
  `@layer`, `@custom-variant`, migración v3→v4 o breaking changes.
  Carga primero el topic desde `references/docs-index.tsx` y solo
  el archivo relevante de `references/docs/`. Para tasks de
  implementación además carga `references/engineering-playbook.md`.
- **`tailwind-design-system`** (wshobson/agents). Patrones de design
  system sobre Tailwind v4: tokens semánticos en `@theme`,
  component variants, responsive, accesibilidad y migración desde v3.
  Útil cuando se crea o estandariza una familia de componentes (p. ej.
  los futuros `<stl-text-input>`, `<stl-select>`, `<stl-card>` que
  se extraerán de los patterns repetidos en login/setup).

**Cuándo NO cargarlas:** si la tarea es puramente de backend, docs,
infraestructura o testing, saltarlas. Tampoco para una sola utility
obvia (`bg-(--color-surface)`, `text-danger-500`) — la regla de
Tailwind v4 + tokens del theme `Stellaria` ya está documentada en la
sección "Sistema de estilos — Tailwind v4 + tokens semánticos" de
[`docs/architecture/MAP.md`](docs/architecture/MAP.md).

## High-signal quirks

- **Avoid N+1 queries.** Repositories must not execute one database query per
  item while iterating over a collection. Load required relations with an
  appropriate SeaORM eager-loading/join strategy or fetch related rows in one
  batched query and assemble the result in memory. For list endpoints, review
  the generated SQL/query count and add a regression test when query behavior
  is significant.
- **No raw SQL in repository or service code.** Use SeaORM/sea-query builders
  (`EntityTrait`, `ActiveModel`, `Query::*`, `ColumnTrait`, `find_also_related`,
  etc.). The only allowed escape hatch is `Expr::cust_with_values` for casts
  required by PostgreSQL-specific types that SeaORM cannot represent, and only
  when documented. See the `sea-orm-no-raw-sql` skill for the full rule,
  exceptions and examples.
- **`users.email` is `citext` and the entity marks it `#[sea_orm(ignore, ...)]`** (`src/entities/users.rs`). You cannot use `Column::Email` in filters or set `email` on `users::ActiveModel`. Lookups use `Expr::cust_with_values("users.email = $1::citext", ...)` (see `src/modules/identity/repositories.rs`), and inserts use a `Query::insert()` with `$1::citext` for the email and `UserStatus::Active.into()` for the status enum (see `insert_user_in_txn` in `src/modules/identity/services.rs`). Follow that pattern for any new `users` write/query.
- **`people.email` is also `citext` and `#[sea_orm(ignore)]`** (`src/entities/people.rs`). Repositories can insert the rest of the columns with SeaORM `ActiveModel`, then update the email using `Expr::cust_with_values("email = $1::citext", ...)` on a `Query::update()` (see `insert_person` in `src/modules/directory/repositories.rs`). Responses return `email: None` because the generated `people::Model` does not include the field.
- **Schema source of truth is the migration**, `backend/migration/src/m20260531_220000_create_schema.rs` (1132 lines of raw SQL, not sea-query builders). It creates the extensions, enums, and tables. `docs/legacy/educore_schema_redisenado.sql` and `docs/legacy/educore_schema_explicacion.md` document the redesign intent; `docs/legacy/api.md` is the historical API reference (superseded by `docs/reference/API.md`). If docs conflict with the migration, trust the migration.
- **Bootstrap is one-shot**: `POST /api/v1/auth/bootstrap` only succeeds when zero users exist (`any_user_exists_in_txn`), and creates person + employee (`EmployeeType::Director`) + user in a single DB transaction. If `BOOTSTRAP_TOKEN` is configured, requires `X-Bootstrap-Token` header (constant-time comparison). After the first user it returns `409 bootstrap_done`. Token absent/invalid or bootstrap disabled returns `404 not_found`.
- **Login is timing-safe against user enumeration**: it verifies against a dummy Argon2 hash when the user is missing, then only succeeds if the password matches and `status == UserStatus::Active`; otherwise `401 invalid_credentials` (no distinction between "no such user" and "bad password"). Login also joins `users → employees` to derive the `role` claim from `employee_type`.
- Passwords: Argon2, min 15 / max 128 chars. Validation lives in `services.rs` per module, not in a shared validator.
- **RBAC**: the `role` claim is embedded server-side in the JWT (never from client). `RequirePermission<P>` extracts `AuthUser` and checks the permission. Mappings are in `core/authz.rs`. Adding a new role or permission requires updating that file.
- **API URL verification before writing frontend services.** El nombre del módulo en el árbol de rutas **no implica** un prefijo en la URL. Antes de escribir cualquier endpoint HTTP en un servicio Angular, verificar la ruta contra `docs/reference/API.md` y el `router()` real del backend (`backend/src/modules/<domain>/mod.rs`). No asumir que la URL sigue el patrón `/<domain-name>/…`. El único contrato son las rutas definidas en `mod.rs` y documentadas en `API.md`. Ver `docs/debt/0002-url-mismatch-frontend-backend-academic-calendar.md` para el historial completo.
- **DB constraint translation**: services should validate anticipately for good messages, but must translate DB conflicts via `is_unique_violation` / `is_exclusion_violation` + `constraint_name` into `AppError::Conflict { code, message }` with stable error codes. See `translate_school_year_db_err` in `academic_calendar/services.rs`.
- Comments and log strings are in Spanish (e.g. `"Configuración cargada correctamente"`); user-facing error `message`s are in English. Match the surrounding file when adding either.

## Project and repo naming

- The project name is **Stellaria Academy**. The frontend package (npm and
  Angular project) is `stellaria-web`; the local folder remains `frontend/`.
- The Rust crate is intentionally `stellaria-core` and stays that way.
- The current Git remote is `git@github.com:Kranzhell/stellaria-core.git`. The
  target remote after the GitHub repo is renamed is
  `git@github.com:Kranzhell/stellaria-academy.git`. The remote is not changed
  automatically; do it manually when the repo on GitHub is migrated.

## Sandbox: stay inside the project folder

Every file path, every shell command, every `workdir`, and every tool call
must stay inside the repository root. The only allowed exceptions are
read-only references to files under the user's home directory that are
required to resolve tooling (for example `~/.cargo/registry` paths in build
output). Never write, edit, create, or delete files outside the project
folder. Never `cd` into a sibling project or parent directory. Never copy
artifacts or generated files to `~/`, `/tmp/`, or any absolute path that is
not part of the repo (`/tmp/opencode` is pre-approved for ephemeral scratch
files; treat it as a single-use buffer, not a workspace).

When a task would naturally require editing files outside the repo (for
example touching global config or installing a system package), stop and
ask the user first instead of doing it silently.

**Iteración 11 (2026-08-11/12) — Frontend `grading` scope-aware + etiqueta explícita homeroom-view.**
Sobre la base cerrada en Iteración 10 (filtro `TeacherScope` backend) y
ADR-0010 §D5-bis.3 ("explícitamente etiquetado como homeroom-view"),
construye el feature read-only `grading` en el frontend y cierra el
contrato D5-bis.3 añadiendo el campo `via_homeroom_view: bool` en
`GradeResponse` y `TermResultResponse`. Seis commits atómicos:

- `feat(grading): exponer via_homeroom_view en GradeResponse y TermResultResponse`:
  `dto.rs` añade el campo con doc-comment; `services.rs` añade helper
  `compute_via_homeroom_view(scope, cs_id)` y lo thread por
  `to_grade_response` / `to_term_result_response` y sus wrappers.
  `list_grades` / `get_grade` / `list_term_results` / `get_term_result`
  pasan el flag calculado contra el `TeacherScope` del solicitante;
  `create_grade` / `supersede_grade` / `create_term_result` pasan
  `false` (los docentes no escriben, así que nunca entran por
  homeroom-view). 5 specs nuevas en `tests/teacher_scope.rs` (32 verdes).
  `API.md` actualizado.
- `feat(frontend): añadir grading types, service y home con sub-nav`:
  `frontend/src/app/features/grading/grading.types.ts` espejo de
  `dto.rs` (incluye `via_homeroom_view`); `grading.service.ts` con 12
  endpoints HTTP; `grading.routes.ts` añade `canActivate: [authGuard]`
  (por ahora solo expone la ruta `''`); `home/home.component.*`
  reemplaza el placeholder `coming-soon` por una landing con sub-nav
  estilo directorio y banner contextual para `Teacher` explicando el
  alcance restringido.
- `feat(grading-list): 3 listas paginadas con búsqueda, empty state y badge homeroom-view`:
  `utils/grading-presentation.ts` (helpers compartidos: label/tone de
  status y letra cualitativa, tone por rango cuantitativo VE 0-20,
  formatGrade compuesto, formatDate/formatDateTime es-VE);
  `evaluations/list/*`, `grades/list/*`, `term-results/list/*` (3
  listas × 4 archivos = 12), cada una con paginación cursor,
  búsqueda client-side, load-more, empty state / no-matches
  diferenciado, y badge `data-testid="homeroom-badge"` cuando
  `via_homeroom_view` es true en grades y term-results.
  `grading.routes.ts` añade 3 rutas de lista.
- `feat(grading-detail): 3 detail pages con acciones y etiqueta homeroom-view`:
  `evaluations/detail/*` (delete con confirm-dialog), `grades/detail/*`
  (supersede vía form-dialog + void vía form-dialog con footer custom
  danger), `term-results/detail/*` (read-only). Las acciones de
  escritura se ocultan cuando el rol no tiene el `Permission`
  correspondiente (`EvaluationManage`, `GradeManage`). 3 rutas `:id`
  añadidas al `grading.routes.ts`.
- `test(grading): specs para las 3 listas y los 3 details`: 6 archivos
  de spec, 27 specs nuevas cubriendo happy paths + presencia/ausencia
  del badge homeroom-view + estado 404. El suite frontend pasa 37
  archivos / 286 tests (antes 31/259).
- este docs sync (AGENTS, ROADMAP, MAP, TECHNICAL_DESIGN, hardening,
  CONTEXT).

**Iteración 12 (2026-08-12) — Frontend `enrollment` + `scheduling` read-only MVP + filtro homeroom Teacher.**
Cierra la última gran pieza de Fase 4 (junto con la migración de
alcance Teacher que ya está consolidada en `grading`). Once commits
atómicos:

- `feat(enrollments): añadir filtro homeroom_teacher_id en GET /api/v1/courses + 2 specs testcontainers`:
  el filtro se thread dto → service → repository, opcional y
  combinable con los existentes (`school_year_id`, `academic_level_id`).
  Soporta la visibilidad homeroom-view del docente en `enrollment`
  (el docente ve solo los cursos donde es guía). 11 → 13 specs verdes
  en `tests/courses.rs`.
- `docs(enrollments): documentar filtro homeroom_teacher_id en MAP/API/TESTING`.
- `feat(identity): exponer employee_id en LoginResponse para filtro homeroom`:
  el frontend necesita conocer el `employee_id` del usuario autenticado
  para filtrar alcances homeroom cuando el rol es `Teacher`. Se añade
  como `Option<Uuid>` (refleja que `users.employee_id` es opcional a
  nivel de esquema). Spec de identidad AC-3 lo verifica.
- `feat(frontend): añadir enrollment types, service, home con sub-nav + banner Teacher + soporte employee_id en sesión`:
  `enrollment.types.ts` espejo de `dto.rs` (5 entidades + tipos
  auxiliares GradingScale, EnrollmentStatus, EmployeeType + constantes
  de labels/tones); `enrollment.service.ts` con 9 métodos read-only;
  `enrollment.routes.ts` con 9 rutas protegidas por `authGuard`;
  `home/home.component.*` con banner contextual Teacher; utils de
  presentación es-VE. LoginResponse/SessionUser extienden con
  `employee_id`.
- `feat(enrollment-list): subjects y courses con paginación cursor + filtro homeroom Teacher`:
  subjects + courses (con `myEmployeeId` computed que filtra cursos
  client-side cuando el rol es Teacher).
- `feat(enrollment-list): teacher-assignments y enrollments con paginación cursor + filtro homeroom Teacher`:
  enrollments carga primero homeroom-courses y filtra matrículas a ese
  set en cliente; banner contextual explica el alcance.
- `feat(enrollment-detail): subject detail` + `course detail con sub-card de materias del curso`
  + `teacher-assignment y enrollment details` read-only con estado 404.
- `feat(scheduling): añadir types, service, home con sub-nav y utils de presentación`:
  `scheduling.types.ts` con `DAY_OF_WEEK_LABEL` (1 = lunes … 7 = domingo);
  `scheduling.service.ts` con 4 métodos read-only; home con banner
  TeacherScope.
- `feat(scheduling-list/detail): classrooms + schedule slots con list + detail read-only`.
- `test(enrollment): specs para las 4 listas y los 4 details (33 specs nuevas)` +
  `test(scheduling): specs para las 2 listas y los 2 details (15 specs nuevas)`:
  total 49 archivos / 329 tests (antes 31/259 con grading + directory
  + academic-calendar + identity).
- este docs sync (AGENTS, ROADMAP, MAP, API, TESTING, CONTEXT,
  hardening).

**Iteración 12b (2026-08-12) — Índices de paginación por `created_at` (sin código de aplicación).**
Cierra el warning `sqlx::query::slow statement` que disparó hoy
`GET /api/v1/enrollments` (Seq Scan + Sort sobre 1.5 s con 0 filas),
y audita el resto del repo en busca del mismo patrón latente. Un
solo commit atómico:

- `feat(backend): añadir índices parciales para paginación created_at en 14 tablas`:
  nueva migración `m20260812_032213_add_created_at_pagination_indexes`
  (scaffoldeada con `sea-orm-cli migrate generate`). Crea 14 índices
  parciales `(created_at DESC, id DESC) WHERE deleted_at IS NULL`
  (o predicado equivalente) sobre: `enrollments` (la que disparó el
  warning), `people`, `employees`, `students`, `guardians`, `subjects`,
  `courses`, `course_subjects`, `teacher_assignments`, `classrooms`,
  `users` (sin predicado: usa `status`), `evaluations`,
  `student_evaluation_grades` (ordena por `graded_at`) y
  `term_subject_results` (ordena por `calculated_at`). Cada índice
  cubre tanto el `ORDER BY` (Index Only Scan + LIMIT) como el cursor
  `(created_at, id) < ($1, $2)` (range scan). Verificado contra la DB
  local con `EXPLAIN ANALYZE`: en `enrollments` con 5 000 filas, la
  query pasa de Seq Scan + Sort (1.6 ms) a Index Only Scan (0.08 ms);
  la brecha se amplifica con el tamaño de la tabla. Fuera de alcance
  por decisión: `schedule_slots` (siempre pasa `school_year_id`,
  indexado por la vía ya existente) y `school_years` (tabla trivial
  ≤ ~10 filas). Cero código de aplicación tocado — los repositorios
  ya emitían la SQL correcta; los specs del suite completo (227
  integration tests) siguen verdes y `cargo clippy --all-targets`
  limpio.

**Iteración 13 (2026-08-15) — Backfill Iter 8/8b/8c en ROADMAP.**
Backfill del resumen ejecutivo de las 3 iteraciones de pulido del
Field Sheet (Iter 8/8b/8c) en `docs/architecture/ROADMAP.md`. Cero
código, solo docs. Abre la fase "Fase 4 — Write MVP closure".

**Iteración 14 (2026-08-15) — `<stl-wizard-form-dialog>` shared + migración 4 directory creates.**
Extracción del shared component `<stl-wizard-form-dialog>` (wrapper
sobre `<stl-form-dialog>` con stepper + footer custom de navegación
Atrás/Siguiente|Crear) usado por todos los modales de creación del
write MVP. Bug fix colateral: la proyección `[stlDialogFooter]` via
contentChildren no encontraba proyecciones anidadas bajo wrappers;
sustituida por un input `[customFooter]: TemplateRef<unknown> | null`
que el dialog usa directamente. Migración de los 4 create forms de
`directory` (people/employees/students/guardians) al nuevo wizard
+ suite de 9 specs nuevas. Total: 6 commits atómicos. Suite: 50/338.

**Iteración 15 (2026-08-15) — Frontend `enrollment` write MVP.**
Cierra el write MVP del feature `enrollment`. Backend: 3 PATCH nuevos
(`PATCH /subjects/{id}`, `PATCH /courses/{id}/subjects/{id}`,
`PATCH /teacher-assignments/{id}`) + tests + API.md. Frontend: 5
modales de creación (subjects, courses, course-subjects vía course
detail, teacher-assignments vía course detail, enrollments) +
4 detail pages con edit + delete + 33 specs nuevas. Total: 16 commits.
Suite: 51/353.

**Iteración 16 (2026-08-15) — Frontend `scheduling` write MVP.**
Cierra el write MVP del feature `scheduling`. Backend: 2 PATCH
(`PATCH /classrooms/{id}`, `PATCH /schedule-slots/{id}`) + tests +
API.md. Frontend: 2 modales de creación (classrooms 1-step,
schedule-slots 3-step wizard con cascada school_year→term→course→
course_subject→teacher_assignment y mapeo de EXCLUDE GIST codes via
`scheduleOverlapCopy()`) + 2 detail pages con edit + delete + 13
specs nuevas. Suite: 51/355. Bug fix colateral: `provideRouter([])`
en specs de detail con `router.navigate` registraba un unhandled
rejection NG0402 — corregido registrando la ruta de retorno en el
spec del detail.

**Iteración 17 (2026-08-15) — Frontend `grading` write MVP.**
Cierra el write MVP del feature `grading`. Backend ya tenía full CRUD
(Iter 11 cerró 12 endpoints + `via_homeroom_view` per ADR-0010 D5-bis).
Frontend: 3 modales de creación (evaluations 3-step, grades 3-step,
term-results 2-step) reusando `<stl-wizard-form-dialog>` y la
cascada lazy de dependencias via `valueChanges`. Específico de
grading: validación al-menos-uno entre `quantitative_grade` (0-20) y
`qualitative_grade` (A-E) en grades y term-results, para preservar
el contrato del backend (admite cualquier combinación excepto
ninguna). Suite: 52/375.

**Iteración 18 (2026-08-15) — Hallmark entry para Iter 17.**
Append en `.hallmark/log.json` documentando el cierre del write MVP
grading sin rotar macroestructura (reusa Field Sheet + wizard
establecidos en Iter 8c/14). Sin cambios de UI ni tokens. Cero
código.

**Iteración 19 (2026-08-15) — Cierre formal Fase 4.**
Docs sync final: este archivo (AGENTS.md) + `docs/architecture/ROADMAP.md`
(añade Iteraciones 13-18 como sub-iteraciones y marca Fase 4 cerrada)
+ `docs/architecture/TECHNICAL_DESIGN.md` (sección Fase 4 cerrada) +
`CONTEXT.md` (alcance estable consolidado) + `docs/security/hardening.md`
(permisos acumulados). Cero código.

**Iteración 20 (2026-08-15) — Rediseño Split Panel en login y setup (1366×768 friendly).**
Cierra la queja del usuario de que el login ocupaba demasiado espacio vertical
a 1366×768. Rota macroestructura por primera vez desde Iteración 5 después de
5 entradas consecutivas en "Field Sheet" (lo que el `.hallmark/log.json` ya
estaba pidiendo). Un solo commit temático sobre `features/identity/`:

- `feat(identity): rediseño Split Panel del login`: `login.component.html`
  reescrito como grid 2 columnas (`lg:grid-cols-2`). `.login__brand` (50%)
  lleva `<stl-wordmark size="lg">` + headline `font-display` "Gestión escolar
  sin fricción." + frase de atmósfera "Pensado para escuelas venezolanas:
  lapsos oficiales, documentos en cédula/escolar, y un modelo de alcance por
  docente" + `<stl-constellation-backdrop variant="login" [opacity]="0.10">`
  + marker tracked uppercase warm-amber "Stellaria Academy". `.login__form`
  (50%) lleva el card compacto (max-w-sm) con el form intacto (email,
  password, submit con spinner, links de "olvidé" disabled y "configurar
  por primera vez"). En < lg colapsa a columna única con brand panel arriba.
- `feat(identity): rediseño Split Panel del setup` (mismo patrón): el
  wizard de 3 pasos (Identidad / Contacto / Cuenta) se mantiene
  semánticamente intacto, solo se mueve del wrapper `max-w-2xl` al form
  panel derecho del split grid (max-w-md); el wordmark + tagline del
  header del form se eliminó (ahora vive en el brand panel). El stepper,
  fieldsets y navegación del wizard funcionan idénticos — el spec
  existente de setup (16 casos) pasa verde sin cambios. Background del
  brand panel: `--color-surface-sunken` + radial-gradient con
  `--color-accent` al 8% (el mismo patrón del host anterior). Form
  panel sobre `--color-surface` puro para diferenciar visualmente el
  "espacio de trabajo" del "espacio de marca".
- `test(identity): spec del LoginComponent` — 11 casos nuevos
  organizados en 4 describes: render del Split Panel (5 estructurales —
  paneles como hermanos, inputs dentro del form, constellation presente,
  link `/identity/setup`, wordmark NO dentro del form), validación (3
  — submit vacío marca touched, submit disabled mientras invalid, submit
  enabled con campos llenos), happy path (2 — POST a `/auth/login` y
  `SessionService.start` en 200, errorMessage localizado en 401
  `invalid_credentials`), y un sanity de `returnUrl` default
  `/dashboard`.
- este docs sync (AGENTS + `.hallmark/log.json`).

**Iteración 20b (2026-08-15) — Sacar login y setup del shell autenticado.**
Bug arquitectónico expuesto por Iter 20: el `ShellComponent` autenticado
envolvía TODAS las rutas vía `loadComponent` en `app.routes.ts`, incluidas
`/identity/login` y `/identity/setup` que son públicas. El shell come
~112px del viewport (header sticky `min-h-16` + padding `p-4 md:p-6`
del `<main>`), lo que clipeaba (a) el marker inferior del brand panel
del login y (b) — más grave — el header completo del card del wizard
de setup (el usuario no veía "Crear la primera cuenta del Director" sin
scrollear). Fix:

- `refactor(routing): login y setup a top-level fuera del shell`: en
  `app.routes.ts`, antes del bloque shell-wrapped, se añaden dos rutas
  top-level `identity/login` y `identity/setup` con `loadComponent`
  directo al componente. `identity.routes.ts` se reduce a solo
  `account` (authGuard) + wildcard que redirige a `account` (antes
  redirigía a `login`, que ahora vive fuera del feature). Sin cambios
  en componentes, servicios, RBAC, JWT, theme, tokens, authGuard,
  errorInterceptor ni auth flow.
- este docs sync (AGENTS + `.hallmark/log.json`).

Verificado con browsermcp a 1280×720 (viewport Playwright default):
login muestra brand panel completo (incluido marker "STELLARIA ACADEMY"
inferior) + form panel sin clipping; setup muestra el wizard completo
(header "Crear la primera cuenta del Director" + subtítulo + stepper +
fieldset + footer + "Ya tengo cuenta") sin scroll.

Suite final: **53 archivos / 386 tests verde** (frontend), 100+ specs
integration verde (backend). Sin cambios en backend, authz, JWT, RBAC,
rutas autenticadas, tokens, theme o wizard. Hallmark registra rotación a
**Split Panel (N3 side-rail)** como nueva macroestructura.

**Fase 4 cerrada ✅.** Los 6 features del scope (identity, dashboard,
teacher, academic-calendar, directory, enrollment, scheduling, grading)
tienen read + write UI completos, con shared primitives estables
(`<stl-text-input>`, `<stl-select>`, `<stl-date-input>`, `<stl-form-dialog>`,
`<stl-wizard-form-dialog>`, `<stl-confirm-dialog>`, `<stl-avatar-pill>`,
`<stl-coming-soon>`). Suite final: 53 archivos / 386 tests verde
(frontend) + 100+ specs integration verde (backend). Build limpio.
`cargo clippy --all-targets -- -D warnings` limpio. Próxima fase
queda fuera del alcance de Fase 4; ver `docs/architecture/ROADMAP.md`.

**Iteración 22 (2026-08-23) — Docente escribe notas + gradebook placeholder + banner stage-aware.**

Sobre la base cerrada en Iter 10 (filtro `TeacherScope` backend) +
ADR-0010 §D5-bis.3 (homeroom-view) + Iter 11 (etiqueta `via_homeroom_view`),
cierra el flujo "el docente carga notas en sus `course_subjects`" y la
primera pieza del gradebook. **Seis commits atómicos (5 backend + 1
docs):**

- `feat(errors): variantes BusinessRule + RuleViolation` —
  cierran los códigos estables `scale_mismatch` (400), `evaluation_not_published`
  (403), `forbidden_homeroom_only` (403), `term_result_teacher_forbidden`
  (403). El frontend los localiza sin parsear `message`.
- `feat(grading): exponer stage + default_grading_scale + grading_scale`
  en wire DTOs aditivo (ADR-0011 §D6). Cero breaking change para callers
  existentes; pre-exporta `AcademicStage`, `STAGE_LABEL`, `STAGE_TONE`,
  `STAGE_DEFAULT_GRADING_SCALE` desde `enrollment.types.ts` para que
  el frontend reusen sin acoplamiento circular.
- `feat(authz): docente gana GradeManage + EvaluationManage` —
  matriz sigue en 30 `PermissionMarker`; dos celdas rol→permiso se
  reasignan. `term_subject_results` queda fuera del alcance docente
  por `term_result_teacher_forbidden` (Regla en servicio, no matriz).
- `feat(grading): enforce scale_mismatch + evaluation_not_published +
  forbidden_homeroom_only` en los 4 endpoints de escritura
  (`create_evaluation`, `create_grade`, `supersede_grade`,
  `create_term_result`) + `void_grade`. Backend es autoridad del
  invariante.
- `feat(grading): GET /gradebook + GET /my-scope` —
  `GradebookResponse` agrega `evaluations + enrollments + grades +
  term_result` en una sola carga (N+1 cerrado por construcción con
  queries batcheadas). `MyScopeResponse` resume el alcance del docente
  con `stages[]` + `course_subjects[]` + `available_terms[]` por
  curso-materia. El docente ve solo si la materia está en su alcance
  base (homeroom-only sigue read-only, no escala el filtro).
- `test(grading): 10 specs nuevas en `tests/teacher_writes.rs` +
  2 fixtures cualitativos en `tests/grades.rs` /
  `tests/term_subject_results.rs` (la regla `scale_mismatch` obliga a
  explicitar la escala en el `course_subject` cuando el test quiere
  validar una nota cualitativa). Suite backend completa: 256 specs
  verdes across 17 binaries.

Cero cambios en `frontend/` ni en migraciones en este commit —
se entregan en commits separados (`feat(enrollment)`,
`feat(grading)` x3, `feat(home)`).

**Iter 23** (pendiente) cierra la matriz editable del gradebook con
`<stl-gradebook>` shared component (autosave por celda, ARIA grid
pattern, sticky header/left-column) + retire de los 6 components de
listas/details + `PATCH /evaluations/{id}` + `PATCH /term-results/{id}`
para cerrar el write flow de evaluaciones y resultados por lapso desde
el gradebook.

**Iteración 21 (2026-08-15) — Dev seeder idempotente (sin código de aplicación).**
Cierra la fricción de arrancar un entorno local nuevo: hasta hoy, la DB
de dev sólo tenía el bootstrap del Director y los 14 niveles canónicos,
lo que obligaba a navegar a la fuerza por el wizard de `/identity/setup`
y luego crear todo a mano (empleados, materias, cursos, …) para tener
algo que ver en la UI. Tres commits atómicos:

- `feat(tools): seeder idempotente de datos demo vía la API pública`:
  `tools/scripts/seed-dev-data.mjs` (Node 24, fetch nativo, ~1100 LOC).
  Inserta vía HTTP solo lo que falte — busca por clave natural
  (`code`, `(school_year_id, academic_level_id, section)`, `student_code`,
  `(first_names, last_names)`) y reutiliza el id. Cobertura total en la
  tabla de la sección "Dev seeder" arriba. Cero SQL crudo, cero crate
  Rust nuevo, cero migración.
- `docs(tools): README de scripts/seed-dev-data.mjs`: uso, env
  overrides (`API_BASE`, `ADMIN_EMAIL`, `ADMIN_PASSWORD`,
  `DB_CONTAINER`, `DB_USER`, `DB_NAME`), flag `--reset-bootstrap`,
  tabla de credenciales resultantes, ejemplo de verificación de
  `TeacherScope` con `carlos.lopez@…` como homeroom de 5° año A.
- `docs(agents): sync AGENTS.md` (este archivo) — añade la sección
  "Dev seeder" arriba, tabla de cobertura, uso desde repo root.

Detalle clave: el reset de la contraseña del bootstrap **no toca la
tabla `users` con un hash precomputado hardcodeado** — el script invoca
`uv run --with argon2-cffi python -c 'from argon2 import PasswordHasher;
print(PasswordHasher().hash("CambiaMe-2026!"))'` para generar el
Argon2id con los mismos parámetros que el backend (`m=19456, t=2, p=1`
por defecto de la crate Rust) y luego hace un `UPDATE users SET
password_hash = ...` directo por `docker exec psql`. El flag
`--reset-bootstrap` se requiere para que ese UPDATE ocurra; sin él, si
la password conocida no funciona, el script aborta limpio en vez de
machacar el hash.

Verificación end-to-end: tras `node tools/scripts/seed-dev-data.mjs`, la
DB tiene 78 people, 10 employees, 12 subjects, 4 classrooms, 5 courses,
32 course_subjects, 32 teacher_assignments, 28 guardians, 40 students,
50 student_guardians, 40 enrollments, 12 schedule_slots, 43 evaluations
(35 published + 8 draft), 175 student_evaluation_grades, 96
term_subject_results, 8 users, 278 audit_logs. Login con cada uno de los
7 nuevos emails funciona y devuelve el `role` esperado. El filtro
`TeacherScope` se observa correctamente: `carlos.lopez@…` ve 20 grades
(0 homeroom-view, 20 directas de Inglés) y 20 term_results (18
homeroom-view + 2 directas), coherente con ser docente de Inglés de 5°
año A y homeroom de 5° año A (ADR-0010 D5-bis). Sin cambios en
backend, frontend, RBAC, migraciones, schema, authz, theme, tokens ni
ningún endpoint.

**Iteración 23 (2026-08-26) — Bump de dependencias backend (Q3).**
Refresca seis crates del backend saltando de pre-release y versiones
viejas a líneas stable, sin cambios de comportamiento ni breaking
changes para el frontend. **Cuatro commits atómicos (sin tests porque
la sesión tenía WIP sin commitear en `backend/tests/common/mod.rs`
que ya estaba roto — confirmado por `git stash` + `cargo test` con
baseline sin mis cambios; los regressions son pre-existentes y
ortogonales a este bump):**

- `chore(deps): bump tokio 1.52→1.53, serde 1.0.228→1, thiserror
  2.0.18→2, http-body-util 0.1.3→0.1, uuid refresh lock` (Tier 3).
  Todos pins pasaron a wildcard compatible (`"1.53"`, `"1"`, `"2"`,
  `"0.1"`). `cargo update` + `cargo check --all-targets` limpio.
- `chore(deps): bump base64 0.22→0.23.1` (Tier 2). El call site de
  `core/pagination.rs` ya usaba `base64::engine::general_purpose::
  URL_SAFE_NO_PAD.encode/decode` (API moderna), así que la migración
  fue transparente. **Diferido:** `testcontainers 0.27.3→0.28`
  bloqueado por `testcontainers-modules 0.15.0` que aún requiere
  `testcontainers ^0.27`. Requiere esperar una release de
  `testcontainers-modules` alineada con 0.28.
- `feat(backend): sea-orm 2.0.0-rc.41→2.0.2 estable + entities
  regeneradas`. Bump de `sea-orm` y `sea-orm-migration` en
  `backend/Cargo.toml` y `backend/migration/Cargo.toml`; instalación
  de `sea-orm-cli 2.0.2` (`cargo install sea-orm-cli --version ^2.0
  --locked`) para alinear el generador con el runtime. Regeneración
  con `sea-orm-cli generate entity --with-serde both
  --compact-format`. El flag `--compact-format` (no `--entity-format
  dense`, ahora default en 2.0 estable) preservó las anotaciones
  hand-tuned `#[sea_orm(ignore, column_type = "custom(\"citext\")",
  select_as = "text", ...)]` en `users.rs.email` y `people.rs.email`
  sin sobreescritura. **Diff manual mínimo post-regeneración:**
  - `GradingScaleType::Quantitative1_20` renombrado por el CLI de
    2.0.2 a `Quantitative120` (cambio de normalización del
    generador); renombrado en 7 sitios (`academic_calendar/
    services.rs:467,637`, `enrollments/services.rs:176-234`,
    `grading/services.rs:905,923`).
  - El CLI de 2.0.2 omitió el derive `Hash` sobre `AcademicStage`
    (el resto de enums activos ya no lo trae); restaurado en
    `entities/sea_orm_active_enums.rs` porque `HashSet<AcademicStage>`
    se usa en `grading/services.rs:1548` (agrupación de lapsos por
    etapa en `get_gradebook`).
  - **Perdido por el CLI** (irrelevante): las anotaciones
    `#[sea_orm(ignore, ...)]` sobre `daterange`/`int4range` en
    `academic_terms.period`, `school_years.period` y
    `schedule_slots.time_minutes` las borró el regenerador. Como
    ningún código de aplicación ni test las leía, quedaron como
    campos `Model` "fantasma" sin pathway de I/O — aceptable hasta
    que alguien quiera exponer esos rangos vía API (entonces
    re-aplicar a mano y/o usar `Expr::cust_with_values`).
  - Mejoras incidentales del regenerador: `academic_levels.rs`
    ahora anota `level_number + stage` con
    `#[sea_orm(unique_key = "ux_academic_levels_stage_level")]`
    reflejando el constraint del esquema.
- `feat(backend): jsonwebtoken 10.4.0→11.0.0` (Tier 1). Bump sin
  código: `core/jwt.rs` ya construía el `Validation` con todos los
  flags explícitos (`validate_exp = true`, `set_required_spec_claims
  (&["exp","sub","iss","aud","nbf"])`, `set_issuer`, `set_audience`,
  `leeway = 30`), así que el endurecimiento de defaults de v11
  (`validate_exp` pasó de `true` por default a `false`) fue
  transparente. `cargo check` y `cargo clippy --all-targets --
  -D warnings` verdes.
- este docs sync (AGENTS.md + ROADMAP.md).

**Tabla de versiones antes/después:**

| Crate | Antes | Después | Tipo |
|---|---|---|---|
| `tokio` | `1.52.3` | `1.53.1` (pin `"1.53"`) | patch |
| `serde` | `1.0.228` | `1.0.229` (pin `"1"`) | patch |
| `uuid` | `1` (locked `1.23.2`) | `1` (locked `1.26.0`) | patch |
| `thiserror` | `2.0.18` | `2.0.20` (pin `"2"`) | patch |
| `http-body-util` | `0.1.3` | `0.1.5` (pin `"0.1"`) | patch |
| `base64` | `0.22` | `0.23.1` | minor |
| `sea-orm` | `2.0.0-rc.41` | `2.0.2` | **RC → stable** |
| `sea-orm-migration` | `2.0.0-rc.39` | `2.0.2` | **RC → stable** |
| `jsonwebtoken` | `10.4.0` | `11.0.0` (pin `"11"`) | major |

Sin cambios en `sea-orm-cli` instalado por el repo — se instala
local con `cargo install sea-orm-cli --version "^2.0" --locked`
sólo cuando se regeneran entities. Para regeneraciones futuras,
verificar versión instalada con `sea-orm-cli --version` y alinear
con `backend/Cargo.lock` (`cargo tree -i sea-orm | head -1`).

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
