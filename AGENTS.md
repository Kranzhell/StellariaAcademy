# AGENTS.md

Stellaria Academy — monorepo con backend Rust sobre **Loco 1.3.1** (SeaORM 2 +
PostgreSQL) y frontend Angular 22 (`stellaria-web`). Este archivo es la guía de
convenciones para personas y agentes que trabajan en el repo.

> **Reescritura cerrada.** El backend vive en `backend/` (Loco). El backend
> Axum anterior se eliminó en la Fase 7; no queda código legacy en el árbol.
>
> **Fuente de verdad de negocio:**
> `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md`.

## Principio rector: refactorización arquitectónica, no port literal

La reescritura del backend **no fue un port literal de código**: fue una
refactorización arquitectónica completa cuyo objetivo era eliminar el código
espagueti del backend anterior. Este principio manda sobre cualquier otra
convención de este documento.

1. **El backend anterior ya no está en el árbol.** Las reglas funcionales se
   extrajeron de él y se reescribieron limpias; no se copia código histórico.
2. **Separación estricta de responsabilidades por dominio:**
   - **Controllers (`src/controllers/`)**: finos; solo manejan extracción
     HTTP/JWT, validación de entrada, invocación al servicio y mapeo de
     respuesta. Cero lógica de negocio ni consultas directas a la BD.
   - **Services (`src/services/<dominio>/`)**: contienen toda la lógica de
     negocio, transacciones, invariantes pedagógicas y validaciones.
     Independientes de HTTP: no conocen extractores, `CurrentUser` de
     transporte ni códigos de estado.
   - **Models (`src/models/`)**: consultas y scopes encapsulados en SeaORM
     tipado (sin SQL crudo ni queries complejos regados por los controladores).
3. **DTOs explícitos (`src/views/`)**: nunca serializar ni deserializar
   entidades directas de SeaORM en los endpoints; siempre usar contratos de
   entrada/salida explícitos.
4. **Módulos pequeños y cohesivos**: dividir cada dominio por caso de
   uso/submódulo (p. ej. `grading/evaluations.rs`, `grading/grades.rs`,
   `grading/results.rs`, `grading/scope.rs`) en lugar de archivos monolíticos
   difíciles de mantener.

Criterio de revisión: si un controlador hace algo más que extraer → validar →
invocar → mapear, si un servicio importa tipos HTTP, o si un endpoint toca una
entidad SeaORM directamente, el código se reestructura antes del merge.

## Layout

| Path             | Propósito                                                            |
|------------------|----------------------------------------------------------------------|
| `backend/`       | Backend: Loco 1.3.1 + SeaORM 2 + PostgreSQL. Crate `stellaria-core` + `migration`. |
| `frontend/`      | App Angular 22 standalone (pnpm, package `stellaria-web`).           |
| `tools/`         | Smoke test E2E del servidor único y del contenedor (`scripts/{smoke,smoke-docker,build-docker}.sh`). |
| `docker/`        | Runtime Docker ultraligero (Dockerfiles + `entrypoint.sh`).           |
| `Dockerfile` / `.dockerignore` | Build multi-stage alternativo (Node 26 + Rust + Alpine). |
| `docker-compose.prod.yml` / `.env.prod.example` | Orquestación de prueba con PostgreSQL 18.     |
| `docs/`          | Reglas de negocio, ADRs (`docs/decisions/`), guía de despliegue Docker y material histórico (`docs/legacy/`). |
| `SECURITY.md`    | Política pública de reporte de vulnerabilidades.                     |
| `.agents/`       | Skills locales de OpenCode (incluye `loco`).                         |
| `.github/`       | CI (workflows) y configuración de GitHub Copilot.                    |
| `.opencode/`     | Configuración de OpenCode (MCP `greplm` en `opencode.json`, skill code-search). |

Cada proyecto es independiente: no hay workspace manager unificado. Cargo
gestiona el backend, pnpm el frontend.

## Comandos

### Backend Loco (desde `backend/`)

- `cargo loco start` → levanta el servidor en `:3000`. Requiere `.env`
  (copiar de `.env.example`); el binario carga `.env` con `dotenvy`.
- `cargo loco db migrate` / `cargo loco db entities` / `cargo loco db reset`.
- `cargo loco generate <model|controller|migration|mailer|task|worker|…>` →
  genera **y cablea** el código (Rust no tiene autoloading).
- `cargo loco routes` / `cargo loco doctor` (este último diagnostica DB/entorno).
- `cargo fmt --all` / `cargo clippy --all-targets -- -D warnings`.
- Tests de integración en `backend/tests/`: `cargo test`. Cada test crea
  una base efímera `test_<uuid>` desde la plantilla
  `stellaria_test_template` (migrada una sola vez por proceso y recreada si
  cambian las migraciones). Variables: `TEST_ADMIN_DATABASE_URL` (base de
  administración `postgres`; requiere permiso `CREATEDB`).
- Lint: `unwrap_used = "deny"` — usar `.expect("…")` con mensaje en vez de
  `.unwrap()`.
- **Servidor único**: en producción el mismo binario sirve la SPA de Angular
  (`config/production.yaml` → `middlewares.static`, carpeta parametrizable con
  `STATIC_DIR` / `STATIC_INDEX`, defaults relativos a `backend/`). Requiere
  `pnpm build` antes de arrancar; un catch-all `/api/v1/{*path}` con `any`
  responde JSON 404 y evita que el fallback de la SPA intercepte rutas de API.
  CORS está **desactivado** en producción (mismo origen).

### Frontend (desde `frontend/`)

- Node 26 LTS y **pnpm 12.18.0** (fijado en `packageManager`, Docker y CI).
- `pnpm start` (dev server), `pnpm build` (producción, sin source maps),
  `pnpm test` (Vitest).
- Estilos: Tailwind CSS v4 + tokens semánticos en `src/styles.css`; sin
  Angular Material. Features con lazy loading; componentes compartidos en
  `src/app/shared/`.

### Docker (desde la raíz)

- `tools/scripts/build-docker.sh` → imagen `stellaria-academy:local` con binario
  musl estático, SPA y runtime `alpine:3.24`; opción `--multistage` para
  máquinas limpias.
- `docker compose --env-file .env.prod -f docker-compose.prod.yml up -d --wait`
  → PostgreSQL 18 + app en `127.0.0.1:3000`.
- `tools/scripts/smoke-docker.sh` → up, smoke contra el contenedor PDF/logo,
  tamaño de imagen y down sin borrar el volumen.
- Guía completa: `docs/despliegue-docker-local.md`.

### Datos demo y smoke test

```bash
cd backend
cargo loco db reset
cargo loco task seed          # colegio de demostración (Directora: director / Stellaria2026!)
```

`seed` usa los servicios de dominio (no HTTP), falla si la base ya tiene
usuarios y deja credenciales para todos los roles en el log. El smoke test
integral (SPA + API en el mismo origen) se ejecuta con:

```bash
tools/scripts/smoke.sh
BASE_URL=http://127.0.0.1:3000 tools/scripts/smoke.sh  # contra el contenedor
tools/scripts/smoke-docker.sh                          # stack completo
```

## Entorno (`backend/.env`)

Contrato completo en `backend/.env.example` y `config/*.yaml`:

- `DATABASE_URL` — PostgreSQL de desarrollo.
- `TEST_ADMIN_DATABASE_URL` — base de administración para tests (crea las
  bases efímeras `test_<uuid>`; default: `postgres://stellaria:stellaria@localhost:5432/postgres`).
- `JWT_SECRET` — **obligatoria en producción**, ≥ 32 chars y **base64 válido**
  (Loco lo decodifica con base64 ESTÁNDAR; generar con `openssl rand -base64 32`).
  `JWT_EXPIRATION_SECONDS` — default `28800` (8 h).
- `HOST`, `PORT` (default `3000`), `BINDING` (default `0.0.0.0`).
  `CORS_ALLOWED_ORIGIN` solo se usa en desarrollo (Angular en `:4200`);
  producción tiene `cors.enable: false` porque SPA y API comparten origen.
- En producción, `STATIC_DIR` / `STATIC_INDEX` permiten servir el bundle desde
  rutas absolutas (el contenedor usa `/app/public/browser`).
- `MAILER_HOST` / `MAILER_PORT` / `MAILER_SECURE` / `MAILER_USER` /
  `MAILER_PASSWORD` — en dev/test el mailer corre en **modo stub** (sin SMTP).
- `LOG_LEVEL`, `DB_MIN_CONNECTIONS`, `DB_MAX_CONNECTIONS`,
  `DB_CONNECT_TIMEOUT_MS`, `DB_IDLE_TIMEOUT_MS`.

Desarrollo local: `docker compose up` (PostgreSQL 18) + copiar
`backend/.env.example` a `backend/.env`.

## Convenciones

- **Commits atómicos**: un cambio lógico por commit; prefijos
  convencionales (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`,
  `chore:`); mensajes en español. Ver skill `atomic-commits`.
- **Sin commits destructivos** (`push`, `rebase`, `reset --hard`) sin
  permiso explícito. Nunca committear secretos ni artefactos de build.
- **Loco idiomático**: generar con `cargo loco generate` y luego editar;
  *fat model, slim controller*. Antes de escribir código Loco, consultar
  `.agents/skills/loco/` (`SKILL.md`, `doctrine.md`, `api-index.md`, `recipes/`).
  Respetar el Principio rector (services de dominio, controllers finos, DTOs
  en `views/`); el código legacy de `backend/` no se traslada, solo sus reglas.
- **Cero extensiones en PostgreSQL**: prohibido `CREATE EXTENSION`
  (`pgcrypto`, `citext`, `btree_gist`), `EXCLUDE USING gist` y columnas
  generadas `daterange`/`int4range`. UUIDs con `gen_random_uuid()` o en Rust;
  case-insensitive con normalización en Rust + índices funcionales
  (`LOWER(col)`); anti-solape **transaccional en el servicio** (ver §0 de las
  reglas de negocio).
- **Sin SQL crudo** en repositories/services: builders SeaORM/sea-query
  (skill `sea-orm-no-raw-sql`). Las migraciones sí son DDL explícito.
- **La migración es la fuente de verdad del schema**: `m0001_baseline_schema`
  (21 tablas) + `m0002_seed_academic_levels` (15 niveles) +
  `m0003_users_username` (alias de acceso) + `m0004_course_team_and_subject_stages`
  (etapas de materia, equipo de aula e índices de exclusividad). Regenerar
  entities con `cargo loco db entities` (skill `sea-orm-cli`).
- **RBAC**: 4 roles (`director`, `coordinator`, `teacher`, `administrative`)
  derivados de `employees.employee_type`. El JWT lleva los claims tipados
  `sub` (UUID), `username`, `email`, `role`, `employee_id`; `CurrentUser` los
  expone.
- **Auth**: sin registro público. `POST /api/v1/auth/bootstrap` (idempotente →
  409) crea en una sola transacción la persona, el empleado director y el
  usuario ya vinculado; recibe `username`+`email`+`password` más
  `first_names`/`last_names` requeridos y `document_type`/`document_number`
  opcionales. `login` acepta `identifier` (email o `username`), `forgot` y
  `reset` (mailer stub en dev/test). `users.username` es el alias de acceso; el
  nombre real vive en `people.first_names`/`last_names`.
- **Errores**: `{ "error": "<code>", "description": "<texto>" }` (ErrorDetail
  de Loco) con códigos estables (`validation_error`, `invalid_credentials`,
  `forbidden`, `not_found`, `bootstrap_done`, …). Enrollment añade
  `school_year_closed`, `employee_not_active`,
  `employee_not_eligible_for_teaching`, `subject_code_taken`,
  `subject_name_taken`, `course_year_level_section_taken`,
  `course_max_sections_reached`, `course_capacity_exceeded`,
  `course_capacity_below_current`, `course_subject_already_in_course`,
  `teacher_assignment_multiple_primary`, `teacher_assignment_duplicate`,
  `teacher_already_assigned_in_year`, `specialty_already_assigned_in_year`,
  `subject_not_specialty`,
  `student_already_enrolled_in_year`, `student_already_enrolled_in_course`,
  `enrollment_invalid_status_transition`, `high_school_stage_disabled`,
  `academic_level_inactive` y `course_no_active_enrollments` (boletines PDF).
  La administración de cuentas (`/api/v1/users`) añade
  `employee_already_has_user` y `username_taken`, y reutiliza `email_taken`.
- **Etapa 6 — Bachillerato apagado (TODO a futuro)**: solo Preescolar y
  Primaria están operativos. `PATCH /academic-levels/{id}` sobre `high_school`
  y `POST /courses` sobre un nivel `high_school` responden
  `409 high_school_stage_disabled`; desde `m0004` los niveles de esa etapa
  quedan `is_active = false` **en la base** (sin normalización en memoria) y un
  nivel inactivo responde `409 academic_level_inactive`. El seeder siembra solo
  materias de Preescolar/Primaria y traslada la segunda sección demo a 4.º
  Grado. La UI muestra «Próximamente (No habilitado)», excluye la etapa del alta
  de cursos y oculta pesos fuera de `quantitative_1_20`. El motor de cálculo
  cuantitativo y la reparación **no se borran**: sus tests HTTP quedan con
  `#[ignore = "TODO: high_school_stage_disabled"]`. Reactivar = retirar los
  candados de los tres servicios + UI + los flags `applies_to_*` (ver ADR-0008 y
  ADR-0012).
- **Etapa 7 — Modelo SAGAC (materias, pensum y especialistas)**: la UI ya no
  escribe `code`; `POST/PATCH /subjects` recibe `applies_to_preschool` y
  `applies_to_primary` (`primary` por defecto, al menos una obligatoria) y el
  backend compone un mnemónico limpio desde el nombre con sufijo numérico ante
  colisión (`code` sigue aceptándose para la seed y clientes legacy; no admite
  puntos). Crear una materia la propaga a los `course_subjects` de los cursos
  activos de años no cerrados que matcheen sus etapas, auto-asignando el Docente
  de Aula (regular) o el especialista del año (especialidad); ampliar etapas en
  `PATCH` enlaza los cursos nuevos. Ningún curso nace vacío: sin pensum heredado
  se puebla con el catálogo activo de su etapa (`populated_course_subjects`). El
  «especialista del año» es una vista materializada sobre `teacher_assignments`
  (`role='primary'`, `status='active'`) de la materia en todos los cursos del
  año, **sin tablas nuevas**: `POST/GET/DELETE /api/v1/specialist-assignments` y
  `GET .../available-teachers?school_year_id=&for=homeroom|assistant|substitute|specialist&exclude_course_id=`.
  Reglas de exclusividad por año, validadas transaccionalmente con
  `FOR UPDATE` sobre el año: **A)** un docente ocupa un solo cargo del equipo de
  aula (Guía, Auxiliar o Suplente) y no puede compaginarlo con una especialidad;
  **B)** un especialista imparte una sola materia de especialidad y nunca ocupa
  un cargo de aula; **C)** una materia de especialidad admite un único
  especialista titular por año. Códigos
  `409 teacher_already_assigned_in_year`, `409 specialty_already_assigned_in_year`
  y `409 subject_not_specialty`. Ver ADR-0011 y ADR-0012.
- **Etapa 8 — Saneamiento `m0004` (equipo de aula y etapas en columnas)**: la
  migración `m0004_course_team_and_subject_stages` añade
  `subjects.applies_to_preschool`/`applies_to_primary`, apaga Bachillerato en la
  base y agrega `courses.assistant_teacher_id`/`substitute_teacher_id`. El
  «equipo de aula» (Guía, Auxiliar, Suplente) es mutuamente excluyente por
  docente y año junto con Especialista; los índices únicos parciales
  `ux_courses_one_{homeroom,assistant,substitute}_per_year` blindan los
  duplicados y se mapean a `409 teacher_already_assigned_in_year`. Auxiliar y
  suplente **no** generan `teacher_assignments` ni acceso a `/grading`. Las
  materias ya no se administran por excepción de curso: se retiró
  `propagate_to_siblings`, `course-detail` es solo lectura y el pensum se
  gobierna por materia/etapa. Ver ADR-0012.
- **Etapa 9 — Vista docente real y flujo de evaluación unificado**: `GET /courses`
  y `GET /enrollments` recortan en servidor para `teacher` mediante
  `TeacherScope::visible_course_ids()` (equipo de aula + asignaciones directas);
  se eliminó el filtrado client-side. Los selectores de `/grading` usan
  `GradingScopeService` (docente → `my-scope`, roles globales → catálogos) y la
  Planilla sincroniza `?course_subject_id=&term_id=` con toggle de materias
  `via_homeroom_view` en solo lectura. La navegación del shell y el dashboard son
  por rol (Panel del Docente con perfiles guía/especialista/apoyo). Los listados
  avanzados de `/grading` están tras `roleGuard` (toast + redirect a
  `/grading/gradebook`). `POST …/evaluations` acepta `auto_publish: true` para
  nacer `published`; una evaluación publicada se edita, y solo se borra sin notas
  (`409 evaluation_has_grades`). La Planilla crea indicadores, los edita/cierra
  por columna y consolida el lapso sin salir. Anuales ocultan reparación y
  promedios `1–20` (motor intacto). Ver ADR-0013.
- **Etapa 10 — Pulido de UX docente (ver ADR-0014)**: la Planilla ya **no** muestra
  la columna «Definitiva del Lapso» ni botón de consolidación en Primaria: cada
  alta/reemplazo/anulación de nota EBRA (`services/grading/grades.rs`) recalcula
  por moda y hace upsert de `student_term_results` en la misma transacción (sin
  tocar `closed_at`), y el cierre administrativo del lapso
  (`services/academic_calendar/terms.rs`, `is_open: false`) calcula todas las
  materias de Primaria pendientes. Sin notas válidas se borra la fila. Preescolar
  conserva solo «Observaciones del Lapso»; un badge muestra
  «Lapso Abierto» / «Lapso Consolidado / Cerrado» y con el lapso cerrado se
  deshabilitan celdas y botones de escritura. La tabla lleva `N.º`, `Estudiante`
  (`Apellidos, Nombres`) e indicadores, ordenada en servidor. Docente guía ve el
  curso fijo (se oculta su selector), especialista ve la materia fija; el Panel
  no repite curso/materia y el formato es `Nivel «Sección»`. `POST /students`
  autogenera `student_code` secuencial `EST-0001`… (con SAVEPOINT por reintento
  ante colisión); el alta no lo pide y la ficha lo muestra solo como dato
  informativo. Contratos aditivos: `level_name` en `my-scope` e
  `is_open`/`force_open` en `TermEvaluationSummary`.
- **Etapa 11 — Boletines PDF con Typst (ver ADR-0015)**: motor `typst` +
  `typst-pdf` en memoria, sin subprocesos ni `lopdf`; `World` determinista con
  plantilla (`backend/assets/templates/boletin.typ`), fuentes Carlito
  embebidos, y datos inyectados como `/data.json`. Endpoints
  `GET /api/v1/enrollments/{id}/report-card/pdf?term_id=` y
  `GET /api/v1/courses/{id}/report-cards/pdf?term_id=` (`application/pdf` +
  `Content-Disposition`). Misma autorización del boletín integral: roles
  globales y solo el Docente Guía entre docentes (`403` para especialistas,
  auxiliares y suplentes). Lote en una sola pasada con `#pagebreak(weak: true)`,
  ordenado por apellidos; sin matrículas activas responde `409
  course_no_active_enrollments` y un fallo individual aborta el lote.
  Bachillerato responde `409 high_school_stage_disabled` (sin formato numérico).
  El literal del 3.er Momento se calcula al vuelo con el helper compartido con
  el boletín JSON; se descarta el algoritmo del 70 % del legado. UI: botones
  individual/lote en `/grading/report-card` y en el Panel del Docente Guía;
  errores `Blob` decodificados con `@core/utils/download-file.util.ts`.
- **Etapa 12 — Identidad del plantel (ver ADR-0016)**: tabla singleton
  `school_profile` (`m0005`) con membrete y logo en `bytea`, sembrada con el
  encabezado neutral. Caché por instancia en `AppContext::shared_store`
  (`RwLock<Option<Arc<CachedSchoolProfile>>>`, logo `Arc<[u8]>`), poblada en
  `Hooks::after_context`: cero consultas repetidas; las escrituras refrescan la
  caché desde el `Model` persistido tras el commit. API `/api/v1/school-profile`
  (lectura autenticada) con `PATCH`, `PUT/DELETE /logo` y ETag
  `sp-{nanos}-{len}` + `304` en el `GET /logo`. `Permission::SchoolProfileManage`
  es **exclusivo de `director`** (Coordinación pierde solo ese permiso).
  `PUT /logo` valida 1 MB, magic bytes y decodificación real con
  `RasterImage::plain` de Typst. La plantilla pinta `data.institution` con logo
  opcional; el frontend gestiona `/settings/school-profile` con `roleGuard` de
  Dirección y vista previa viva.
- **Etapa 13 — Empaquetado Docker ultraligero (ver ADR-0017)**: imagen de un
  solo proceso con binario Loco musl estático + SPA Angular sobre
  `alpine:3.24`, usuario `10001:10001`, `tzdata` con `TZ=America/Caracas` y
  healthcheck `/readyz`. `[profile.release]` con `strip + lto thin + 1 CGU`.
  Build local (`tools/scripts/build-docker.sh`) o multi-stage con Node 26 /
  pnpm 12.18.0 / Rust 1.100; `.dockerignore` excluye `docs/` (incluidos los
  archivos de referencia sin trackear), `.env*`, `target/`, `node_modules/` y
  `.git/`. Producción con CORS desactivado, `STATIC_DIR`/`STATIC_INDEX` por
  entorno y entrypoint que migra y siembra con `RUN_SEED`. Compose con
  `postgres:18-alpine`, volumen `/var/lib/postgresql`, `read_only` + `tmpfs`,
  puerto en loopback para VS Code Port Forwarding. `smoke.sh` acepta `BASE_URL`
  y verifica SPA, 404 JSON, login, boletín individual y de lote, y logo con
  `ETag`/`304`; `smoke-docker.sh` orquesta up/smoke/down sin borrar el volumen.
- **Etapa 14 — Clave temporal y cambio obligatorio (ver ADR-0019)**: `POST /users`,
  `POST /users/{id}/reset-password` (body vacío) y el bloque `account` de
  `POST /employees/full` **no reciben contraseña**: el backend genera
  `Stellaria` + 4 dígitos y la devuelve una sola vez en la respuesta. La columna
  `users.must_change_password` (default `false`; bootstrap/seed quedan `false`)
  bloquea con `403 password_change_required` toda petición autenticada desde
  `CurrentUser::from_request_parts`, salvo `POST /auth/change-password` y
  `GET /auth/current` (whitelist exacta de método + ruta). El flag se resuelve
  en BD, no en el JWT: al completar el cambio con el mismo token la sesión se
  habilita sin re-login. `change-password` verifica la clave temporal actual
  (`400 invalid_current_password`) y limpia el flag en el mismo UPDATE.
  El reset de la propia cuenta responde `400 cannot_reset_own_password`. La SPA
  persiste el flag, fuerza `/identity/change-password` fuera del Shell, y el
  interceptor redirige ante el `403`. Ningún diálogo de administración permite
  escribir la contraseña final; todos muestran la clave con Copiar (fallback
  LAN HTTP) y aviso de un solo uso.
- **Paginación**: `page` / `page_size` con `PageResponse` de Loco.
- **Enrollments (Fase 4)**: el régimen de calificación (`grading_regime`) se
  deriva de `academic_level.stage` y **nunca** se elige en formularios. En
  Preescolar/Primaria el Docente de Aula se auto-asigna (`role='primary'`,
  `status='active'`) a las materias `is_specialty = false`; las especialidades
  se asignan por año con `/specialist-assignments` (Etapa 7). El Auxiliar y el
  Suplente del curso son roles de acompañamiento: no reciben asignaciones de
  materia y no pueden leer ni escribir notas.
  `course_subjects` se direcciona por su propio id
  (`/courses/{course_id}/subjects/{course_subject_id}`).
- **Secciones y pensum (Fase 5)**: `section` **no** se recibe ni se edita; el
  servicio la numera dentro de la transacción (`FOR UPDATE` sobre el año y los
  hermanos, orden fijo): la primera sección es `U` (Única), la segunda promueve
  la `U` a `A` conservando id/matrículas/asignaciones/horarios y nace `B`, las
  siguientes toman la primera letra libre de `A`–`T`/`V`–`Z` (la `U` está
  reservada) y el agotamiento responde `409 course_max_sections_reached`; al
  borrar, la última sección viva vuelve a `U`. La sección nueva **hereda** el
  pensum (`subject_id`, `weekly_hours`, `report_card_order`) de la hermana más
  completa del año o, si no hay, del mismo nivel en el año anterior; si tampoco
  hay fuente, se puebla con el catálogo activo de su etapa (Etapa 7). No hay
  sincronización manual entre hermanas: el pensum se administra por materia y
  etapa. El alcance de `subjects` vive en `applies_to_preschool` /
  `applies_to_primary`; la API expone ambos flags y `GET /subjects` filtra en
  SQL por `stage`. Ver ADR-0006, ADR-0007 y ADR-0012.
- **Scheduling (Fase 5)**: `classrooms` exige `capacity > 0` (default 30) y
  `code` único —también frente a aulas borradas lógicamente—. Los
  `schedule_slots` **derivan** `school_year_id` del curso y
  `teacher_employee_id` de la asignación; exigen asignación activa, aula viva y
  lapso del mismo año. El anti-solape es **transaccional** (`FOR UPDATE` sobre
  curso → empleado → aula, en orden fijo) con la intersección
  `existing.starts_at < new.ends_at AND existing.ends_at > new.starts_at`; un
  bloque anual (`term_id IS NULL`) solapa con cualquier lapso y dos lapsos
  distintos no solapan entre sí. Códigos 409: `classroom_code_taken`,
  `classroom_not_active`, `teacher_assignment_not_active`,
  `course_schedule_conflict`, `teacher_schedule_conflict` y
  `classroom_schedule_conflict` (además de `school_year_closed`). El
  `TeacherScope` base son las asignaciones activas; la guía
  (`courses.homeroom_teacher_id`) solo habilita lectura del horario de su
  sección. Borrar un curso soft-deletea en cascada materias, asignaciones y
  bloques.
- **Grading (Fase 6a)**: servicios en
  `services/grading/{access,evaluations,grades,term_results,preschool,calc}.rs`,
  `controllers/grading.rs` fino y DTOs en `views/grading/`. Toda escritura
  exige año abierto (`409 school_year_closed`) y lapso abierto o con
  `force_open` (`409 academic_term_closed`). Los pesos y promedios se calculan
  con `rust_decimal` (half-up a 2 decimales), nunca `f64`.
  **Evaluaciones**: `draft → published → closed | cancelled` (terminales, sin
  reapertura); `evaluation_number` y `created_by` los deriva el servicio; el
  peso solo existe en Bachillerato y la suma de evaluaciones no canceladas no
  supera 100% (`409 evaluation_weight_exceeded`). El cierre de lapso considera
  evaluaciones `published`/`closed`.
  **Notas** (`student_evaluation_grades`, append-only): exactamente un tipo por
  régimen (numérica 1.00–20.00, EBRA `E/B/R/A` o progreso descriptivo); corregir
  anula la vigente y crea otra con `supersedes_grade_id`; anular exige motivo y
  la nota anulada se excluye del denominador del lapso (nunca se usa `0`).
  **Cierre de lapso**: Bachillerato promedia exacto y exige pesos == 100%
  (`409 evaluation_weights_incomplete`); Primaria sintetiza EBRA por moda
  (desempate `E > B > R > A`); Preescolar persiste el `descriptive_summary`
  enviado por el docente. **TeacherScope**: escribir exige asignación activa
  (`403 forbidden` fuera de alcance); la guía solo lee con
  `via_homeroom_view = true`. Códigos 409 adicionales:
  `evaluation_status_invalid`, `evaluation_not_published`,
  `grade_regime_mismatch`, `grade_already_voided`, `enrollment_not_active` y
  `evaluation_has_grades` (borrado de una evaluación con notas; solo se puede
  cerrar/cancelar).
- **Grading (Fase 6b)**: servicios en
  `services/grading/{annual,remediation,report_card,scope,gradebook}.rs` y DTOs
  en `views/grading/`; sin migraciones nuevas. **Cierre anual**
  (`POST /course-subjects/{id}/annual-result/calculate`): exige año abierto y
  que el estudiante tenga los 3 lapsos calculados (quien no los tenga se omite
  y se reporta en `skipped`). Bachillerato: media exacta de los 3
  `quantitative_final` → `regular_grade`, `final_grade = CEIL(regular_grade)`
  entero `1..=20`; `>= 10` → `passed`, `< 10` → `in_remediation`. Primaria:
  literal `A`–`E` consolidando las notas válidas de las evaluaciones
  `published`/`closed` de los 3 lapsos (`E=4, B=3, R=2, A=1`; umbrales
  `>=3.50 A`, `>=2.75 B`, `>=2.00 C`, `>=1.25 D`, resto `E`); `A..=D` →
  `passed`, `E` → `failed`; nunca reparación. Preescolar: cierre descriptivo por
  lote con estado `promoted`. **Reparación**
  (`POST /annual-results/{id}/remediation`): solo Bachillerato y solo desde
  `in_remediation` (`409 remediation_regime_invalid` /
  `409 annual_result_not_in_remediation`); `>= 10` → `passed_remediation`,
  `< 10` → `failed`, y `final_grade` pasa a `CEIL(remediation_grade)`.
  **Boletín** (`GET /enrollments/{id}/report-card`): lo leen los roles globales
  y el Docente Guía / Profesor Guía del curso (`via_homeroom_view`); un docente
  con asignación en otra materia recibe `403`. Expone los 3 lapsos, el anual por
  materia, el promedio general de Bachillerato y el literal integral de
  Primaria (calculado al vuelo sobre todas las materias × 3 lapsos; si falta un
  lapso o materia → `409 report_card_incomplete`). **`GET /my-scope` y
  `GET /gradebook`**: `can_write` solo con asignación activa en la materia; la
  guía y los roles administrativos leen en solo lectura. Directivos sin
  asignación ven el año activo completo con `can_write = false`.
- **Contraseñas**: Argon2, **mínimo 8** caracteres. Login timing-safe contra
  enumeración de usuarios.
- Comentarios y strings de log en español; mensajes de error al usuario
  en inglés.

## Skills locales (`.agents/skills/`)

| Skill                    | Uso                                                  |
|--------------------------|------------------------------------------------------|
| `atomic-commits`         | Disciplina de commits atómicos.                      |
| `documentation-and-adrs` | Docs de arquitectura y ADRs.                         |
| `hallmark`               | Diseño anti-slop para UI (pages y componentes).       |
| `loco`                   | Doctrina, API index y recetas de Loco 1.3.1.          |
| `penpot-ds-authoring`    | Autoría segura de tokens y lienzo Penpot vía MCP (0 solapes). |
| `sea-orm-cli`            | Regenerar entities tras cambios de schema.           |
| `sea-orm-no-raw-sql`     | Regla de builders SeaORM vs SQL crudo.               |
| `stellaria-design-system`| Tokens Penpot, grafito oscuro, badges EBRA y LAN offline. |
| `tailwind-4-docs`        | Snapshot de docs oficiales de Tailwind v4.           |
| `tailwind-design-system` | Patrones de design system sobre Tailwind v4.          |

## Sandbox

Todos los paths, comandos y tool calls deben quedar dentro de la raíz del
repo. Excepciones: referencias de solo lectura fuera del repo para
resolver tooling, y `/tmp/opencode` como buffer efímero aprobado.

<!-- greplm:begin -->
## Búsqueda y navegación de código: MCP `greplm` (por defecto)

El repo tiene configurado el servidor MCP **`greplm`** en `opencode.json`
(herramientas `greplm_*`). Úsalo **antes que `grep`/`rg`/`find`** y **antes de
abrir archivos completos** en casi cualquier tarea que implique leer, buscar o
entender código. Devuelve ubicaciones rankeadas y listas para saltar al
código, con inteligencia real (grafo de llamadas, go-to-definition tipado,
búsqueda estructural/AST, historial git) y consume mucho menos contexto que
leer archivos enteros.

Regla práctica: si vas a buscar, navegar o entender código, **la primera
llamada es a una herramienta `greplm_*`**; solo cae a `grep`/`read` como
confirmación puntual de una cadena exacta o cuando greplm no cubra el caso
(archivos que no son código, binarios, `.env`, etc.).

Herramientas MCP disponibles:

- `greplm_build_context` — **empieza aquí**: carga el código relevante para la
  tarea con un presupuesto de tokens (`budget`, p. ej. 8000) en lugar de abrir
  archivos a ciegas.
- `greplm_index_project` — construye o actualiza el índice (incremental). Una
  vez por sesión o tras cambios grandes; `indexed 0 files` significa «sin
  cambios», no índice vacío.
- `greplm_search_code` — búsqueda de contenido rankeada (regex, lang,
  whole-word, exhaustive).
- `greplm_find_symbol` / `greplm_goto_definition` — definiciones y salto a
  definición tipado.
- `greplm_find_callers` / `greplm_find_callees` — grafo de llamadas.
- `greplm_impact_of` — radio de impacto antes de modificar un símbolo.
- `greplm_find_references` / `greplm_resolved_references` — referencias y usos
  resueltos (definiciones, llamadas, imports).
- `greplm_structural_search` — patrones AST que una regex no expresa.
- `greplm_changed_since` / `greplm_symbol_history` / `greplm_git_blame` —
  historial: archivos y símbolos tocados desde una revisión, historia de un
  símbolo y blame por línea.
- `greplm_get_file_outline` / `greplm_repo_summary` — outline de un archivo y
  estadísticas del repo.

Flujo recomendado:

1. `greplm_build_context` (o `greplm_search_code`/`greplm_find_symbol` si la
   consulta es concreta) para localizar el código.
2. Antes de tocar un símbolo: `greplm_impact_of`, más `greplm_find_callers` /
   `greplm_find_callees` para mapear el grafo.
3. `greplm_goto_definition` para resolver tipos y `greplm_find_references`
   para todos los usos.
4. `greplm_structural_search` cuando la forma del código importa más que el
   texto.
5. `greplm_git_blame` / `greplm_symbol_history` / `greplm_changed_since` para
   entender por qué el código es como es.

Cita rutas y líneas tal cual las emite greplm (`file`, `line`); no recalcules
números de línea leyendo el archivo. Separa lo verificado (salida de greplm)
de lo inferido.

### Sub-agentes (`task` tool)

No hay un sub-agente dedicado a búsqueda: **la exploración de código se hace
en la sesión principal con las herramientas `greplm_*`**. Delegar a un
sub-agente solo tiene sentido para trabajo acotado y ejecutable (build, tests,
scripts) o investigación que no consista en leer código del repo. Si un
sub-agente necesita explorar código, indícale explícitamente que use el MCP
`greplm` y no `grep`/`find`.

| `subagent_type` | Cuándo usarlo |
|---|---|
| `explore` | Tareas sin lectura de código del repo (build, docs, shell). |
| `general` | Fallback cuando ninguno de los anteriores encaja. |
<!-- greplm:end -->
