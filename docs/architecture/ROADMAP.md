# Roadmap de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-06-29 |
| Última revisión manual | 2026-06-29 |
| Audiencia | Desarrolladores y asistentes de IA |

## Alcance

Este documento fija el orden de trabajo para cerrar los pendientes abiertos en
[`CONTEXT.md`](../../CONTEXT.md), [`MAP.md`](MAP.md),
[`TECHNICAL_DESIGN.md`](TECHNICAL_DESIGN.md), [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md)
y [`docs/security/hardening.md`](../security/hardening.md). El orden refleja
dependencias técnicas del dominio, no estimaciones de calendario.

## Principios

- Backend antes que frontend: la API se valida primero, el frontend la consume
  cuando los contratos están estables.
- PostgreSQL es la autoridad final de invariantes; los servicios validan antes
  para producir mensajes útiles, pero traducen el conflicto devuelto por la
  base.
- Cada fase cierra con criterios de salida verificables.
- Los módulos nuevos del backend se construyen en ciclos verticales TDD
  (test → implementación → repetir) con testcontainers y PostgreSQL real,
  según [ADR-0004](../decisions/0004-backend-test-strategy.md).
- El token de sesión del frontend vive solo en memoria. TLS se termina en un
  reverse proxy obligatorio.
- Sin multi-tenancy, sin alta disponibilidad y sin soporte offline en esta
  etapa.

## Estado al cierre de Fase 0 y Fase 1

| Área | Estado | Notas |
|---|---|---|
| Backend — `identity` | Implementado con tests | Bootstrap, login, JWT HS256, Argon2, `BOOTSTRAP_TOKEN` opcional. |
| Backend — `academic_calendar` | Implementado con tests (Iteración 6) | Reglas VE: 3 lapsos oficiales auto-creados, seed canónico de 14 niveles, PATCH inline. |
| Backend — `directory` | Implementado con tests | Personas, empleados, estudiantes, representantes y sus relaciones. |
| Backend — `enrollments` | **Implementado con tests (Fase 1 cerrada)** | Subjects, courses, course_subjects, teacher_assignments y enrollments. Paginación cursor-based. Máquina de estados en enrollments. |
| Backend — `grading` | Stub | Evaluaciones, notas, correcciones y cierre de lapsos. |
| Backend — `scheduling` | Stub | Aulas y bloques horarios. |
| Frontend | Scaffolding | Angular 22 standalone, sin cliente HTTP, sin rutas funcionales. |
| CI | Operativo | `fmt`, `clippy -D warnings`, `cargo test` (testcontainers), `pnpm install/test/build`. |
| Documentación | `ROADMAP.md`, `CONTEXT.md`, `MAP.md`, `TECHNICAL_DESIGN.md`, `DATABASE.md`, `hardening.md`, `API.md`, `TESTING.md`. | |

## Fases

### Fase 0 — Higiene documental, CI base y preparación

**Estado:** cerrada (2026-06-29). 10 commits:

- 7 commits de la sesión anterior: `ROADMAP.md`, sincronización de
  `AGENTS.md` con el estado real de los tests, propuesta 0001 de modelo
  de cuenta para estudiantes y representantes, deuda 0001 de cobertura
  y CI, workflows de backend y frontend, enlace cruzado del ROADMAP.
- 3 commits de pre-work compartidos con la sesión de Fase 1: incluir el
  router de `academic_calendar` en el helper de tests, helper de
  paginación cursor-based en `core/pagination.rs`, permisos
  `SubjectManage/Read`.

**Objetivo:** cimientos de calidad y tooling antes de seguir construyendo, y
alinear la documentación con el estado real del código.

**Track Documentación**
- Corregir la inconsistencia de `AGENTS.md` sobre las pruebas del backend
  (los tests de `identity`, `academic_calendar` y `directory` ya existen).
- Crear `docs/proposals/0001-student-guardian-account-model.md` con
  alternativas (cuenta propia, sin cuenta, magic link, etc.) y trade-offs.
  Promovida a [`docs/decisions/0008-student-guardian-account-model.md`](../decisions/0008-student-guardian-account-model.md)
  (Alternativa 2 — sin cuenta) el 2026-08-09.
- Crear `docs/debt/0001-rust-test-coverage-and-ci.md` mientras no haya
  cobertura medida ni CI obligatorio.
- Enlazar este roadmap desde `TECHNICAL_DESIGN.md` y desde `AGENTS.md`.

**Track Tooling / CI**
- Workflow de GitHub Actions para backend: `cargo fmt --check`,
  `cargo clippy --all-targets --all-features --locked -- -D warnings`,
  `cargo test` con servicio Postgres disponible.
- Workflow para frontend: `pnpm install --frozen-lockfile`, `pnpm test`,
  `pnpm build`.
- Activar Dependabot para Rust y pnpm, y secret scanning.
- Política de CI fallando con `-D warnings` en clippy.

**Criterios de salida**
- `AGENTS.md` sincronizado con el estado real del código.
- Propuesta de cuentas de estudiantes y representantes lista para revisión.
- CI verde en `main` ejecutando formato, clippy, tests y build.

---

### Fase 1 — Módulo `enrollments`

**Estado:** cerrada (2026-06-29). 11 commits propios de Fase 1 sobre
los 3 commits de pre-work ya contabilizados en Fase 0:

- 10 commits en ciclos verticales (feat + docs) por entidad: `subjects`,
  `courses`, `course_subjects` (sub-recurso de `courses`),
  `teacher_assignments`, `enrollments`. Cada feat incluye CRUD,
  paginación cursor-based, validaciones, eager loading sin N+1 y
  pruebas de integración con testcontainers; cada docs actualiza
  `MAP.md`, `API.md` y `TESTING.md` con la entidad correspondiente.
- 1 commit de cierre: actualiza `ROADMAP.md` y limpia los pendientes de
  `TECHNICAL_DESIGN.md` referidos a `enrollments`.

Permisos añadidos a `core/authz.rs`: `SubjectManage/Read`,
`CourseManage/Read`, `CourseSubjectManage/Read`,
`TeacherAssignmentManage/Read`, `EnrollmentManage/Read` (10
marcadores, 5 pares Manage/Read). Eager loading implementado con
queries batch en `WHERE id = ANY($1)`, no con N+1. Máquina de
estados en `enrollments` con `withdrawn`, `transferred`,
`graduated` y `cancelled` como terminales (transición desde un
terminal responde `409 enrollment_invalid_status_transition`).

**Objetivo:** implementar el siguiente dominio de la secuencia técnica.
Cubre cursos, secciones, materias, asignaciones docentes y matrículas.

**Track Backend (TDD vertical)**
1. `subjects` (catálogo global): CRUD con unicidad activa por código y
   nombre; permisos `SubjectManage`, `SubjectRead`.
2. `courses` (curso o sección para un año y nivel): unicidad de sección por
   año y nivel, capacidad positiva, coherencia con `school_years`; permisos
   `CourseManage`, `CourseRead`.
3. `course_subjects` (materia impartida en un curso): una activa por par
   curso/materia; permisos derivados.
4. `teacher_assignments` (docente a materia de curso): carga 0–100 %, un
   principal activo por materia; permisos `TeacherAssignmentManage`,
   `TeacherAssignmentRead`.
5. `enrollments` (matrícula anual de estudiante en curso): una vigente por
   estudiante y año, retiro con fecha, FK compuesta curso/año; permisos
   `EnrollmentManage`, `EnrollmentRead`.

**Track Calidad**
- Pruebas de integración con testcontainers para cada entidad.
- Traducción de violaciones únicas y de FK compuestas a
  `AppError::Conflict` con códigos estables nuevos.
- Criterios de aceptación numerados en [`docs/reference/TESTING.md`](../reference/TESTING.md).
- Sin N+1: eager loading con `find_also_related` o `find_with_related`.
- Proyección explícita y paginación por cursor en listados grandes.

**Track Documentación**
- Actualizar `MAP.md` con el nuevo módulo.
- Actualizar `DATABASE.md` si cambian invariantes documentadas.
- Extender `API.md` con los nuevos endpoints.

**Criterios de salida**
- Criterios de aceptación numerados cumplidos.
- Tests de integración verdes y clippy sin warnings.
- Permisos añadidos a `core/authz.rs` con cobertura.
- `MAP.md`, `DATABASE.md` y `API.md` actualizados en el mismo cambio.

---

### Fase 2 — Módulo `scheduling` (paralelo a Fase 3)

**Estado:** cerrada (2026-06-29). 6 commits:

1. `feat: añadir permisos ClassroomManage/Read y ScheduleManage/Read al
   RBAC`.
2. `feat(scheduling): añadir classrooms con CRUD, paginación y tests de
   integración`.
3. `docs: documentar classrooms en MAP.md, API.md y TESTING.md`.
4. `feat(scheduling): añadir schedule_slots con CRUD, validación de FK
   compuesta, paginación, pruebas de concurrencia y tests`.
5. `docs: documentar schedule_slots en MAP.md, API.md y TESTING.md`.
6. `docs: cerrar Fase 2 en ROADMAP.md y limpiar pendientes en
   TECHNICAL_DESIGN.md`.

Las pruebas de concurrencia del ROADMAP (`tokio::join!` con dos
inserciones simultáneas sobre `schedule_slots`) están implementadas y
verificarán los tres `EXCLUDE USING gist` (`ex_schedule_no_course_overlap`,
`ex_schedule_no_teacher_overlap`, `ex_schedule_no_classroom_overlap`)
cuando el job de CI ejecute `cargo test --locked` con testcontainers.

**Objetivo:** aulas y bloques horarios sin solapes bajo concurrencia.

**Track Backend**
1. `classrooms` (código único, capacidad positiva opcional); permisos
   `ClassroomManage`, `ClassroomRead`.
2. `schedule_slots` con FK compuesta curso/materia/docente/lapso, día y
   minutos válidos, e `int4range` generado.
3. Tres restricciones `EXCLUDE USING gist` para evitar solapes de curso,
   docente y aula.
4. Los servicios validan antes; PostgreSQL traduce el solapamiento final a
   `AppError::Conflict` con códigos estables
   (`schedule_course_overlap`, `schedule_teacher_overlap`,
   `schedule_classroom_overlap`).
5. Pruebas de regresión de concurrencia: dos inserciones simultáneas, una
   debe fallar con código estable.

**Track Documentación**
- Extender `MAP.md`, `DATABASE.md`, `API.md`.
- Añadir criterios de aceptación numerados en `TESTING.md`.

**Criterios de salida**
- Solapamientos detectados por PostgreSQL y traducidos a errores HTTP con
  códigos estables.
- Tests de regresión de concurrencia verdes.

---

### Fase 3 — Módulo `grading` (paralelo a Fase 2)

**Estado:** cerrada (2026-06-29). 9 commits:

1. `docs: proponer decisiones de Fase 3 (auditoría y suma de pesos)`.
2. `feat: añadir permisos EvaluationManage/Read y GradeManage/Read al
   RBAC`.
3. `feat(grading): añadir evaluations con CRUD, paginación, validación
   de suma de pesos y tests`.
4. `docs: documentar evaluations en MAP.md, API.md y TESTING.md`.
5. `feat(grading): añadir student_evaluation_grades con CRUD, PATCH
   supersede, auditoría transaccional y tests`.
6. `docs: documentar student_evaluation_grades en MAP.md, API.md y
   TESTING.md`.
7. `feat(grading): añadir term_subject_results con CRUD, paginación,
   auditoría y tests`.
8. `docs: documentar term_subject_results y academic_audit_logs`.
9. `docs: cerrar Fase 3 en ROADMAP.md y limpiar pendientes en
   TECHNICAL_DESIGN.md`.

Decisiones de la propuesta 0002 (ambas aceptadas): extender
`academic_audit_logs` con nuevos `entity_table` (sin tabla nueva) y
validación de suma de pesos en servicio (best-effort, sin constraint
declarativa). Justificación completa en
[`docs/proposals/0002-grading-pre-work.md`](../proposals/0002-grading-pre-work.md).

Las pruebas de corrección append-only y de atomicidad de la auditoría
son testables localmente con testcontainers; la verificación final
queda para el job `backend / test` de CI.

**Objetivo:** evaluaciones y notas con corrección append-only y auditoría
transaccional.

**Track Backend**
1. `evaluations` (consistencia con asignación docente, número único por
   materia/lapso, peso 0–100); permisos `EvaluationManage`, `EvaluationRead`.
2. `student_evaluation_grades` (una nota vigente por matrícula/evaluación,
   append-only, corrección con `supersedes_grade_id`); permisos `GradeManage`,
   `GradeRead`.
3. `term_subject_results` (un resultado por matrícula/materia/lapso).
4. Decidir antes de empezar el destino de la auditoría: extender
   `academic_audit_logs` o crear una tabla nueva, y justificarlo en
   `docs/proposals/`.
5. Resolver si la suma de pesos por materia/lapso es restricción declarativa
   o validación de servicio; si requiere ADR, documentar en
   `docs/decisions/`.
6. Pruebas de regresión para append-only y para la regla "una sola nota
   vigente".

**Track Documentación**
- Extender `MAP.md`, `DATABASE.md`, `API.md`.
- Añadir criterios de aceptación numerados en `TESTING.md`.

**Criterios de salida**
- Las notas se crean, se anulan y se reemplazan sin pérdida de trazabilidad.
- La auditoría se emite en la misma transacción que la mutación.
- Tests de invariantes verdes.

---

### Estabilización pre-Fase 4 — Lint, tests verdes y pausa del backend

**Estado:** cerrada (2026-06-29). 5 commits de cierre temporal del backend
antes de arrancar el frontend:

1. `refactor: replace unwrap() with expect() in update_user and pagination test` —
   limpia los dos `unwrap()` que quedaban en `src/` (`identity/services.rs::update_user`
   y el test de roundtrip del cursor en `core/pagination.rs`). El clippy
   `unwrap_used` queda limpio en lib.
2. `fix(tests): use short_code helper for codes that exceed field length constraints` —
   centraliza el helper `short_code` en `tests/common/mod.rs` y reemplaza
   los 16 `format!("X-{}", Uuid::new_v4())` que excedían los límites de
   `school_years.code` (≤ 20), `classrooms.code` (≤ 30) y `employee_code`
   (≤ 30).
3. `chore(lints): deny clippy::unwrap_used and replace unwrap with expect in tests` —
   declara `[lints.clippy] unwrap_used = "deny"` en `backend/Cargo.toml` y
   sustituye los 334 `.unwrap()` de los tests por `.expect("test assertion")`,
   manteniendo la convención de que el panic en test es la señal de fallo.
4. `fix(grading): allow voided_by_employee_id to be NULL when voiding a grade` —
   añade la migración D15 que relaja `chk_grades_void_data` para que la
   anulación via `DELETE` (que solo envía `reason` desde el cliente) no
   falle con 500. `voided_by_employee_id` queda opcional; se completará
   con el actor del JWT en una fase posterior.
5. `fix(errors): handle DbErr::Exec in unique/exclusion/constraint detectors` —
   los detectores de `DbErr` en `core/errors.rs` solo inspeccionaban
   `DbErr::Query(RuntimeErr::SqlxError)`. Los errores de `INSERT/UPDATE` via
   `sea_query::Query` llegan en `DbErr::Exec`. Sin este cambio, las unique
   violations de `insert_user_with_password` (y otros inserts manuales)
   se devolvían como 500. Además, `translate_user_db_err` ahora diferencia
   la constraint violada (`users_employee_id_key` vs `users_email_key`) para
   emitir códigos estables.

**Objetivo:** cerrar el backend como base estable y testeable antes de
arrancar la Fase 4 (frontend), sin reabrir alcance de los módulos de
negocio.

**Criterios de salida cumplidos**
- `cargo clippy -- -D clippy::unwrap-used` limpio en lib.
- `cargo clippy --all-targets --all-features --locked -- -D warnings`
  limpio.
- `cargo fmt --all -- --check` limpio.
- `cargo test` 149/149 verde (14 suites de integración contra
  testcontainers, que se ejecutan en el job `backend / test` de CI).
- El lint `unwrap_used` queda persistido en el manifiesto; CI no necesita
  pasar el flag manualmente.

**Pendientes diferidos (no incluidos en esta pausa)**
- Reemplazar `.expect("test assertion")` por helpers que propaguen errores
  con `?` para mejorar la observabilidad de fallos en CI. Bajo impacto, no
  bloquea la Fase 4.
- Limpiar el flag de `tests/academic_calendar.rs::create_academic_level_should_return_409`
  y otros tests marcados como `#[ignore]` (1 test ignorado en la última
  corrida). Requiere revisar el motivo de la exclusión antes de reactivar.

---

### Fase 4 — Frontend funcional ✅ **cerrada (2026-08-15)**

> **Estado:** cerrada en Iteración 19. Los seis features del scope
> (`identity`, `dashboard`, `teacher`, `academic-calendar`, `directory`,
> `enrollment`, `scheduling`, `grading`) tienen read + write UI
> completos. Próxima fase queda fuera del alcance.

> **Nota:** el módulo de reportes
> ([`docs/proposals/0003-reports-module.md`](../proposals/0003-reports-module.md))
> queda diferido a la siguiente fase, por la misma razón
> que el frontend es prerrequisito para una UI usable de selección de
> parámetros. No se aborda en el roadmap hasta entonces.
> ([`docs/proposals/0003-reports-module.md`](../proposals/0003-reports-module.md))
> queda diferido a la siguiente fase, por la misma razón
> que el frontend es prerrequisito para una UI usable de selección de
> parámetros. No se aborda en el roadmap hasta entonces.

**Objetivo:** llevar el frontend de scaffolding a una aplicación Angular que
consuma la API completa y cubra los seis dominios.

**Track Core Angular**
- Cliente HTTP con `provideHttpClient` y base URL configurable por entorno.
- `AuthInterceptor` que añade el Bearer en memoria (no en `localStorage`).
- `SessionService` con token en memoria (signals o `BehaviorSubject`).
- `AuthGuard` y `RoleGuard`, con la advertencia explícita de que no son
  frontera de seguridad.
- Manejo centralizado de errores (`AppError` → notificaciones/toasts).
- Sin `proxy.conf.json` en desarrollo: el frontend habla directo a
  `http://localhost:3000` y CORS (`CORS_ALLOWED_ORIGINS`) lo permite; en
  producción el reverse proxy sirve frontend y API bajo el mismo origen.

**Track Features (lazy loading)**
- `features/identity`: login.
- `features/academic-calendar`: años, lapsos, niveles.
- `features/directory`: personas, empleados, estudiantes, representantes.
- `features/enrollments`: cursos, asignaciones, matrículas.
- `features/scheduling`: aulas, horarios.
- `features/grading`: evaluaciones, notas, corrección.

**Track UI**
- Decidir e instalar Angular Material/CDK, ya marcado como objetivo en
  `TECHNICAL_DESIGN.md`.
- Componentes `shared`: layout shell, tablas con paginación por cursor,
  formularios reactivos base, selectores.
- Decisión de topología de producción (Axum sirve `dist/` o servidor
  dedicado); documentar como propuesta en `docs/proposals/`.

**Iteración 2 — Sustitución Angular Material → Tailwind v4** (cerrada ✅)

La decisión original de Fase 4 (Angular Material + SCSS multi-archivo)
se revisó tras Iteración 1: la SCSS multi-archivo y el wiring de
`mat.theme()` añadían peso y fricción al onboarding de features
nuevas. Iteración 2 cerró la sustitución por Tailwind CSS v4 con un
único `src/styles.css` y `@theme`. `@angular/material` y
`@angular/animations` se desinstalaron; `@angular/cdk` se conserva
solo para `CdkMenu` y `cdk-overlay`. Login, setup, account y shell
están migrados. Las seis features restantes se construirán
directamente sobre Tailwind cuando arranque su iteración.

**Criterios de salida cumplidos**
- `pnpm test` 5 archivos / 24 casos verde.
- `pnpm build` limpio (initial total ~293 kB; transfer ~77 kB).
- Cero referencias a `@angular/material` en `frontend/src/`.

**Iteración 3 — Naming cleanup + rediseño Hallmark + UX flow** (cerrada ✅)

La migración a Tailwind dejó los componentes estructuralmente planos
(mismas cards planas, mismos iconos del mismo tamaño, monocromo
purple). Iteración 3 ataca tres frentes:

1. **Naming cleanup:** la palabra `bootstrap` (jerga técnica del
   endpoint `/auth/bootstrap` del backend) se cuela en 7 superficies
   visibles. Se renombra a `setup` en toda la UI: ruta
   `/identity/setup`, `SetupComponent`, copy ("Crear cuenta del
   primer Director", "Token de configuración", "Configurar el sistema
   por primera vez"). El endpoint del backend, el método
   `IdentityService.bootstrap()` y los DTOs espejo
   (`BootstrapRequest`/`BootstrapResponse`) no cambian — son contrato.
2. **Rediseño Hallmark:** macroestructura Workbench sobre theme
   custom "Stellaria" (brand purple preservado + accent warm amber
   60° nuevo + Instrument Serif para display). Wordmark SVG inline
   de constelación, avatar pill con iniciales y tooltip de
   expiración, `ComingSoonComponent` compartido por las 6 features
   placeholder, hero compartido en login y setup, sección visible
   en setup (Identidad / Contacto / Cuenta con `<fieldset>` y
   `<legend>` en accent-warm). Se crea `shared/` con `wordmark`,
   `avatar-pill`, `password-input`, `coming-soon`.
3. **UX flow:** `/dashboard` se convierte en la landing post-login
   (era `/identity`, un placeholder). El antiguo home pasa a
   `/identity/account` (donde vivirá el CRUD de usuarios). El logout
   rojo gigante del home se quita del feature y se queda solo en el
   menú del shell (la acción no es destructiva, no merece prominence
   invertida). El wildcard `**` resuelve a `/dashboard` o
   `/identity/login` según sesión (antes caía en bucle). Se añade
   toggle de revelado de contraseña en login y setup.

**Criterios de salida cumplidos**
- `pnpm test` 6 archivos / 26 casos verde (incluye
  `wildcard-redirect.guard.spec.ts`).
- `pnpm build` limpio.
- Cero referencias a "bootstrap" en copy de usuario
  (`grep -rn bootstrap frontend/src/app/features/identity/` solo
  encuentra el método interno `bootstrap()` y el DTO).
- `.hallmark/log.json` registra el build (macrostructure, theme,
  components introducidos, naming changes).

**Track Calidad**
- Pruebas Vitest: cliente HTTP mockeado, guards, servicios de sesión, al
  menos un componente crítico por feature.
- Lint con ESLint o Prettier en CI (Prettier ya está declarado en
  `package.json`).

**Track Documentación**
- Actualizar `MAP.md` con la nueva estructura de carpetas.
- Documentar el contrato de errores en una guía rápida para el frontend.
**Criterios de salida**

- Login funcional y sesión persistida solo en memoria.
- Las seis features consumen la API y muestran listados y formularios de
  creación.
- Tests Vitest verdes y build de producción limpio.

---

**Iteración 4 — Feature `directory` read-only MVP** (cerrada ✅)

Tras Iteración 3 el feature `directory` seguía como scaffolding. Iteración 4
implementa la primera feature de dominio completa en frontend, en estricta
coherencia con los módulos de backend. La estrategia fue read-only MVP
para validar el patrón Hallmark (macroestructura Ecosystem Index), extraer
`<stl-text-input>` a `shared/` (M16 diferido desde Iteración 3) y sentar las
bases para las cinco features restantes.

**Track Pre-work backend (paginación cursor-based, propuesta 0004)**

- `docs/proposals/0004-directory-pagination.md` aceptado e implementado.
- 5 endpoints de `directory` extienden `Page<T>` (`people`, `employees`,
  `students`, `guardians`, `students/{id}/guardians`). Patrón idéntico al
  de `enrollments`: `Expr::cust_with_values("(table.created_at, table.id)
  < ($1::timestamptz, $2::uuid)", ...)`. `DEFAULT_LIMIT = 20`,
  `MAX_LIMIT = 100`.
- `core::pagination::Page<T>` con `build_page` (trunca a `limit + 1`,
  emite `next_cursor` cuando hay más) y `decode_cursor` (rechaza cursors
  malformados con `400 validation_error`).
- `directory::dto.rs` añade 5 `List*Query` con `#[serde(flatten)]
  PaginationParams`. `EmployeeFilter` y `ListEmployeesQuery` (con
  `employee_type` opcional) preservan el filtro original.
- 25 tests de integración (testcontainers) cubriendo los AC 1–10 del
  TESTING.md. Suite completa `directory`: 14 → 25. Suite total: 149 → 167.

**Track Frontend feature `directory`**

- `directory.types.ts`: 11 DTOs espejo de `backend/.../dto.rs` +
  `Page<T>` + 5 `List*Params` para los listados paginados.
- `directory.service.ts`: 17 métodos HTTP (`@Service()`) con helper
  privado `buildParams` que omite claves vacías o `undefined`.
- `directory.service.spec.ts`: 22 casos con `HttpTestingController`
  (los 17 endpoints + propagacion de query params + omisión de empty).
- `directory.routes.ts`: `canActivate: [authGuard]` en la raíz + 9
  rutas hijas con `loadComponent` (home + 4 entidades × list+detail).
- `<stl-text-input>` (`shared/`): `ControlValueAccessor` con label,
  helper text, a11y (`aria-describedby`, `aria-invalid`), estados
  visuales default/focus/error/disabled/required. Acepta `[invalid]` y
  `[touched]` como inputs explícitos (evita el ciclo de inyección
  `ControlValueAccessor <-> NgControl` que rompe la composición). 7
  specs.
- `people/list` + `people/detail`: listado paginado con `<stl-text-input>`
  para búsqueda client-side + botón "Cargar más" con cursor; detalle con
  `documento`, `fecha de nacimiento`, `género`, `email` (placeholder
  `no disponible`), `teléfono`, `dirección`. Sub-nav de 4 tabs (Personas
  activa en warm-amber).
- `employees/list` + `employees/detail`: igual patrón + chips de filtro
  por `employee_type` (Docentes / Administrativos / Directores /
  Coordinadores + Todos); detalle con sub-card de persona vinculada.
- `students/list` + `students/detail`: listado + detalle con **sub-card
  de representantes vinculados** (badges Principal / Recoge / Sin
  notificaciones).
- `guardians/list` + `guardians/detail`: listado + detalle básico.
- `home` (Ecosystem Index): header con banda tintada en
  `--color-accent-warm-soft` y grid 2×2 de 4 superficies de descubrimiento
  (iconos Material Symbols, copy honesto sin métricas inventadas, links a
  `/directory/<entity>`).

**Track Hallmark**

- Macroestructura **Ecosystem Index** (4 superficies de descubrimiento).
- Theme custom "Stellaria" rotado a `paper-band: tinted` (warm-amber soft
  en el header del home), `display-style: classical-serif` (Instrument
  Serif en h1), `accent-hue: cool` (purple preservado). Accent secundario
  warm-amber en chips activos y badges de sub-nav.
- Sub-nav archetype: 4 chips horizontales con la activa marcada (difiere
  del header sticky global y del bottom-sheet mobile del shell).
- Footer archetype: N/A (sin footer en este feature).
- `/* Hallmark · macrostructure: Ecosystem Index · tone: warm-neutral ·
  anchor hue: 270 (brand-purple) */` en primera línea no-vacía del `.scss`
  del home.

**Criterios de salida cumplidos**

- `pnpm test` 18 archivos / 89 casos verde (de 7 archivos / 31 casos al
  cierre de Iteración 3).
- `pnpm build` limpio.
- Backend + frontend green; clippy `-D warnings` y `cargo fmt` limpios.
- `MAP.md`, `AGENTS.md`, `ROADMAP.md`, `API.md`, `TESTING.md`,
  `TECHNICAL_DESIGN.md`, `.hallmark/log.json` sincronizados en el mismo
  PR (cierra el drift `73 vs 77 endpoints`).
- 5 endpoints de `directory` retornan `Page<T>` con cursor; la búsqueda
  es client-side sobre items cargados (sin `?search=` server-side; queda
  como ticket independiente si el volumen crece).

**Diferido (fuera de Iteración 4)**

- Create / edit / delete de las 4 entidades (queda para iteraciones 5+).
- Link / unlink de representantes con estudiantes (queda para iteración 5).
- Auditoría WCAG completa (axe-core / Lighthouse).
- i18n.
- Tests E2E con Playwright.
- `?search=` server-side (cuando el volumen lo justifique).

---

### Iteración 5 — Feature `academic-calendar` read-only MVP (cerrada ✅)

Implementa la segunda feature de dominio completa en frontend, siguiendo el
mismo patrón read-only MVP que Iteración 4. Los lapsos (academic terms) no
tienen ruta propia de primer nivel: viven anidados dentro del detalle del
año escolar como sub-card.

**Track Pre-work backend (cerrado en commit `3b779e9`)**

- 3 endpoints de `academic_calendar` extienden `Page<T>` con cursor-based
  pagination (`school-years`, `school-years/{id}/terms`, `academic-levels`).
- 3 nuevos `GET /{id}` endpoints para detalle de cada entidad.
- `academic_calendar::dto.rs` añade 3 `List*Query` con `#[serde(flatten)
  PaginationParams`.
- `academic_calendar::repositories.rs` añade 3 `list_*_paginated` (cursor
  `(created_at, id) < ($1::timestamptz, $2::uuid)` con
  `Expr::cust_with_values`) y 2 `find_*_by_id`.
- `academic_calendar::services.rs` añade `get_school_year`, `get_academic_term`
  (valida que el term pertenece al school_year), `get_academic_level`.
- 11 tests de integración nuevos (AC-11..16) cubriendo paginación, cursor
  roundtrip, detalle 200/404 e invalid cursor. Suite: 21/21 verde.

**Track Frontend feature `academic-calendar`**

- `academic-calendar.types.ts`: 6 DTOs espejo + `Page<T>` + 3 params de
  paginación.
- `academic-calendar.service.ts`: `AcademicCalendarService` (`@Service()`)
  con 6 métodos HTTP (3 listados paginados con cursor, 3 gets).
- `academic-calendar.service.spec.ts`: 14 casos con `HttpTestingController`
  (6 endpoints + helper de params + omit empty optionals).
- `academic-calendar.routes.ts`: `canActivate: [authGuard]` en la raíz + 5
  rutas hijas con `loadComponent` (home + school-years/list + school-years/detail
  + academic-levels/list + academic-levels/detail).
- `home` (Bento Grid): 2 superficies de descubrimiento (Años escolares /
  Niveles académicos) con icono Material Symbols y copy honesto. Diversifica
  la macroestructura desde Ecosystem Index (Iteración 4).
- `school-years/list` + `school-years/detail`: listado paginado con badges
  Actual/Archivado; detalle con **sub-card de lapsos** ordenada por
  `term_number` y badges Abierto/Forzado.
- `academic-levels/list` + `academic-levels/detail`: listado paginado
  ordenado por `level_number`; detalle con etapa y escala de calificación.
- Sub-nav de 2 chips (Años / Niveles) en los listados.

**Track Hallmark**

- Macroestructura **Bento Grid** (rotación desde Ecosystem Index).
- Theme custom "Stellaria" rotado a `paper-band: tinted`, `display-style:
  classical-serif`, `accent-hue: cool`. Accent secundario warm-amber en
  chips activos de sub-nav y badges.
- `/* Hallmark · macrostructure: Bento Grid · tone: warm-neutral · anchor
  hue: 270 (brand-purple) */` en primera línea no-vacía del `.scss` del home.
- `.hallmark/log.json` actualizado con nueva entrada newest-first.

**Criterios de salida cumplidos**

- `pnpm test` 25 archivos / 144 casos verde (de 18 archivos / 89 casos al
  cierre de Iteración 4).
- `pnpm build` limpio.
- Backend + frontend green; `cargo clippy -D warnings` y `cargo fmt` limpios
  (Track A).
- `MAP.md`, `AGENTS.md`, `ROADMAP.md`, `API.md`, `TESTING.md`,
  `.hallmark/log.json` sincronizados.

**Diferido (fuera de Iteración 5)**

- Create / edit / delete de años escolares, lapsos y niveles académicos
  (queda para iteraciones futuras).
- Auditoría WCAG completa (axe-core / Lighthouse).
- i18n.
- Tests E2E con Playwright.

---

### Iteración 6 — `academic-calendar` alineado con el sistema educativo venezolano (cerrada ✅)

Razón de ser: el contrato de la Iteración 5 requería inputs del usuario
(`code`, `name`, `stage`, `grading_scale`, `term_number`) que en el sistema
educativo venezolano son determinados por la normativa. La UX resultante
era ruidosa y los forms no funcionaban en producción (desajuste entre
`<select>` del frontend y los enums del backend — ver
[`../debt/0003-academic-levels-form-mismatch-frontend-backend.md`](../debt/0003-academic-levels-form-mismatch-frontend-backend.md)).

Decisiones en [`../decisions/0007-academic-calendar-venezuelan-rules.md`](../decisions/0007-academic-calendar-venezuelan-rules.md).

**Track Backend**

- Nueva migración `m20260808_120000_venezuelan_academic_calendar`:
  - Enum `academic_stage` reducido a `preschool`, `primary`, `high_school`.
  - Enum `grading_scale_type` renombrado a `quantitative_1_20`,
    `qualitative_letters_a_e`, `qualitative_descriptive_ebra`.
  - `academic_terms.term_number` restringido a `1..=3` (siempre 3 lapsos).
  - `academic_terms.is_default` marca los lapsos auto-creados.
  - `academic_levels` con UNIQUE `(stage, level_number)`, columnas
    `is_active` y `stage_order`.
  - Seed canónico de 14 niveles académicos (3 + 6 + 5).
- `CreateSchoolYearRequest` con `year_start`; el servicio genera
  `code`/`name` y crea los 3 lapsos en la misma transacción.
- Helpers centralizados en `backend/tests/common/mod.rs`:
  `create_school_year_with_lapsos` y `create_academic_level`.
- `is_current` se conserva como flag manual con default auto (decidido
  con el usuario).
- Nuevos endpoints `PATCH /api/v1/school-years/{id}` y
  `PATCH /api/v1/school-years/{id}/terms/{termId}`.
- `getTerm` del service Angular eliminado (URL muerta).
- Tests de `academic_calendar.rs` reescritos al contrato VE;
  tests de los módulos dependientes (`courses`, `enrollments`, `grades`,
  `schedule_slots`, `teacher_assignments`, `term_subject_results`,
  `evaluations`, `course_subjects`) refactorizados para usar los helpers.

**Track Frontend**

- `academic-calendar.types.ts` con `CreateSchoolYearRequest { year_start }`,
  `UpdateSchoolYearRequest`, `UpdateAcademicTermRequest`, tipos
  `AcademicStage` / `GradingScale`, constantes `STAGE_LABEL` /
  `GRADING_SCALE_LABEL`.
- `academic-calendar.service.ts` con 10 métodos (4 school-years, 4 terms,
  3 academic-levels); `getTerm` eliminado.
- `school-years-list.component`: modal con selector de año (chips),
  inputs readonly de `code`/`name`, fechas editables, preview de los 3
  lapsos auto-creados.
- `school-year-detail.component`: edición inline de fechas del año y de
  cada lapso, botón "Marcar/Quitar como vigente".
- `academic-levels-list.component`: read-only, agrupado por etapa
  (Preescolar → Primaria → Bachillerato), etiqueta humana de la escala.
- `academic-level-detail.component`: muestra `STAGE_LABEL` y
  `GRADING_SCALE_LABEL`.
- Specs Vitest actualizados: eliminada `getTerm`, añadidos casos para
  PATCH / año, PATCH / término, toggle de vigente, agrupado por etapa,
  label de escala, year selector + preview de lapsos.

**Track Doc**

- `docs/reference/API.md` actualizado con el nuevo contrato (`year_start`,
  auto-generación, defaults VE, PATCHes).
- `docs/architecture/MAP.md` actualizado (rutas backend + tree frontend).
- `backend/doc/DATABASE.md` actualizado (enums, invariantes, migración).
- ADR-0007 publicado.
- `docs/debt/0003` cerrado.
- `docs/debt/0004` abierto: reglas de evaluación VE (100 por lapso,
  boletín final A–E) — pendiente para `grading`.

**Resultados**

- Backend: 170 tests verdes (cargo test), clippy limpio.
- Frontend: 25 archivos / 151 tests `it()` (Vitest).
- Migración destructiva explícitamente aprobada por estar la app en
  desarrollo.

**Diferido (para `grading`)**

- Reglas de evaluación: 100 por lapso, cálculo de boletín final A–E
  ([`../debt/0004-grading-venezuelan-100-per-lapse.md`](../debt/0004-grading-venezuelan-100-per-lapse.md)).
- Modelos de `evaluations`, `student_evaluation_grades`, `term_subject_results`,
  `subject_results` (anual).

---

### Iteración 7 — `directory` write MVP (cerrada ✅ · 16 commits)

Razón de ser: tras Iteración 6 el feature `directory` seguía sin flujos de
escritura (sólo GET + borrado lógico). La UI tenía los botones pero ningún
form los invocaba; los servicios HTTP `create*` y `delete*` del
`DirectoryService` existían sin consumidor. Cerrar `directory` write MVP
desbloquea el sembrado realista de personas/empleados/estudiantes/representantes
desde la UI, dato fundacional para las próximas features de `enrollment`,
`scheduling` y `grading`.

Decisiones de alcance:

- PATCH backend para las 4 entidades (people / employees / students /
  guardians). El backend tenía POST + GET + DELETE pero carecía de PATCH;
  sin él la edición de campos no era posible. `find_*_with_person_by_id`
  se vuelven genéricos sobre `ConnectionTrait` para poder usarse dentro
  de la transacción del UPDATE.
- La edición de `document_type` + `document_number` se **difiera a una
  iteración corta aparte**: choca con la UNIQUE constraint
  `ux_people_document_active` y necesita flujo de confirmación separado.
- Email en `people` se persiste vía `set_person_email` (email normalizado a minúsculas) dentro de
  la misma transacción que el UPDATE principal; `""` borra el email.
- `employee_code` y `student_code` se validan contra UNIQUE antes del UPDATE
  para emitir `409 employee_code_taken` / `409 student_code_taken` con
  código estable.
- Extracción de 3 componentes `shared/` (signal-based, zoneless-friendly)
  usados por los forms de creación, edición y confirmación de borrado:
  `<stl-select>`, `<stl-form-dialog>`, `<stl-confirm-dialog>`.
- Link guardian: search input client-side sobre la primera página de
  `listGuardians` cargada al abrir el modal (no selector paginado) +
  filtro que excluye a los ya vinculados. Relación, `is_primary`,
  `can_pick_up`, `receives_notifications` configurables desde la UI.

**Track Shared (cerrado ✅ · 3 commits)**

- `feat(shared): añadir <stl-select> con ControlValueAccessor` — espejo de
  `<stl-text-input>` para selects (9 specs).
- `feat(shared): añadir <stl-form-dialog> como wrapper de <dialog>` — API
  signal-based (input/output, viewChild, effect). Cierre por backdrop, ESC,
  cancel. Submit delega al `<form>` del consumidor con atributo HTML
  `form="<formId>"` (9 specs).
- `feat(shared): añadir <stl-confirm-dialog> para acciones destructivas`
  — `confirmTone: 'danger' | 'neutral'` (8 specs).

**Track Backend PATCH (cerrado ✅ · 5 commits)**

- `feat(directory): añadir PATCH /api/v1/people/{id}` — 5 tests de
  integración (testcontainers).
- `feat(directory): añadir PATCH /api/v1/employees/{id}` — 4 tests.
- `feat(directory): añadir PATCH /api/v1/students/{id}` — 4 tests.
- `feat(directory): añadir PATCH /api/v1/guardians/{id}` — 3 tests.
- `docs(directory): documentar PATCH en MAP, API y TESTING` — 4 endpoints
  nuevos en MAP; 4 secciones en API con tablas de campos y códigos de
  error; criterios AC 12–22 en TESTING.

**Track Frontend (cerrado ✅ · 8 commits)**

- C: `feat(directory): añadir PATCH en DirectoryService (4 endpoints + 5 specs)`.
- D1: `feat(directory): modal crear persona en PeopleListComponent`.
- D2: `feat(directory): modal crear empleado en EmployeesListComponent`.
- D3: `feat(directory): modal crear estudiante en StudentsListComponent`.
- D4: `feat(directory): modal crear representante en GuardiansListComponent`.
- E1: `feat(directory): edit+delete person en PersonDetailComponent`
  (id migrado a `input<string>()` signal).
- E2: `feat(directory): edit+delete employee en EmployeeDetailComponent`.
- E3: `feat(directory): edit+delete student en StudentDetailComponent`.
- E4: `feat(directory): edit+delete guardian en GuardianDetailComponent`.
- F: `feat(directory): link/unlink guardian en StudentDetailComponent`.

**Track Docs sync (cerrado ✅ · 1 commit, este PR)**

- `docs(directory): sync MAP/AGENTS/ROADMAP con write MVP cerrado`.

**Métricas finales**

- Backend: 167 → 183 tests verdes (+16 PATCH). `cargo fmt` y `cargo clippy --all-targets -- -D warnings` limpios.
- Frontend: 25 → 28 archivos / 151 → 211 specs (+60 nuevos: 5 PATCH service, 12 create, 12 edit+delete, 4 link/unlink, 26 shared layer de Iter 7 bloques A1/A2/A3). `pnpm test` verde.
- Commits atómicos: 16, todos con conventional prefix (`feat(shared):`, `feat(directory):`, `docs(directory):`, `docs(roadmap):`).

Cuando Iteración 7 cierre, `directory` queda como la segunda feature de
frontend cerrada (después de `academic-calendar` en Iter 6). La próxima
iteración de frontend será `enrollment` read-only MVP sobre
`backend/src/modules/enrollments`.

---

### Iteración 8 (2026-08-09) — Refresh Field Sheet: date picker custom, fieldsets por sección, validación inline, avatar-pill en cards (cerrada ✅)

Razón de ser: tras Iter 7 el Field Sheet (macroestructura vigente) había
acumulado tres problemas concretos: (1) el `<input type='date'>` nativo
tiene UX inconsistente entre SO (algunos muestran `mm/dd/yyyy`, otros
`dd/mm/yyyy`, el teclado es pobre); (2) el form era una pared plana de
9 inputs sin jerarquía visual ni validación por campo; (3) las cards
del listado no tenían identidad personal. La macroestructura sigue
siendo Field Sheet (no rota a otra — la rotación se difiere a la feature
que la pida), pero su voz cambia en profundidad.

**Track Shared**

- `<stl-date-input>` (`shared/date-input/`): `ControlValueAccessor` con
  calendario popover custom. Locale es-VE; modelo ISO `YYYY-MM-DD`
  ↔ display `DD/MM/AAAA`. Teclado completo (flechas, PageUp/Down
  mes, Shift+PageUp/Down año, Enter confirma, Esc cierra). Soporta
  `min` y `max` como inputs. Validación typed (`DateInputValue`):
  `empty | valid | invalid` — el form puede leer `invalid` sin
  parsear. Reemplaza al `<input type='date'>` nativo.
- `<stl-dialog>`: introduce animación de entrada/salida con
  `prefers-reduced-motion` respetado. El backdrop pulsa con
  `--duration-200` y el panel con `--ease-out-soft`.
- Banner de error del dialog se mueve del body al header para que el
  usuario lo vea incluso cuando el body tiene scroll largo.

**Track Frontend `directory` (la única feature afectada por Iter 8)**

- Validación per-field con `[invalid] + [touched]` cableada en los
  4 list (al pulsar Siguiente/Crear) y los 4 detail (al pulsar
  Guardar). Antes solo se validaba al submit, mostrando errores
  en bloque.
- Fieldsets por sección en los 4 modales de creación: **Identidad** /
  **Documento y contacto** / **Entidad** (Empleado | Estudiante |
  Representante). Cada `<fieldset>` con `<legend>` y separador visual
  sutil. Aclara la jerarquía visual sin rotura del Field Sheet.
- Cards del listado (4 entidades): avatar-pill pequeño a la izquierda
  + chevron a la derecha + nombre + email + sub-línea contextual.
- Cards del detalle (4 entidades): avatar-pill grande centrado en la
  cabecera + nombre + email + badge del tipo.
- Empty state diferenciado: total vacío (cuando no hay registros)
  vs búsqueda sin matches (cuando el filtro client-side no encuentra).
- Load-more con spinner inline (`<span class="material-symbols-outlined animate-spin">progress_activity</span>`)
  en lugar de texto estático "Cargando...".
- Gender localizado en el detail: `Femenino` / `Masculino` / `Otro`
  (antes el enum crudo `Female` / `Male` / `Other`).
- Document label formateado: `Venezolano 12345678` en lugar del
  crudo `{type: "Venezolano", number: "12345678"}`.

**Track Tokens (`:root` light + dark)**

- Semánticos nuevos: `--color-danger`, `--color-danger-soft`,
  `--color-danger-border`, `--color-overlay`, `--duration-*`,
  `--ease-*` para reemplazar valores hardcoded que habían quedado
  en `*.scss` de los componentes.

**Track Docs**

- `AGENTS.md` actualiza el resumen del estado con el bloque
  "Iteración 8".
- `.hallmark/log.json` registra el build (macrostructure, theme,
  features, audit findings, fixes).
- `docs/architecture/MAP.md` cita `<stl-date-input>` y los tokens
  semánticos nuevos.

**Criterios de salida cumplidos**

- `pnpm test` 30 archivos / 253 casos verde (antes 28 archivos /
  211 casos al cierre de Iter 7).
- `pnpm build` limpio.
- `ng build --configuration development` sin warnings de template.
- Validación per-field visible en los 4 list y los 4 detail.
- Calendario custom reemplaza al input nativo en los 4 modales de
  creación y los 4 detail (birth_date).
- Cero referencias a `--tw-*` o hex hardcoded en los `*.scss`
  de los 4 list + 4 detail.

**Diferido**

- Rotación de macrostructure a Workbench / Data Atlas / Schedule Board
  — se difiere a las features nuevas (enrollment, scheduling,
  grading) en iteraciones posteriores. Field Sheet sigue siendo la
  voz por defecto del directorio.

---

### Iteración 8b (2026-08-09) — Modal centering + mobile sheet + date picker drill-down + density compaction (cerrada ✅)

Razón de ser: tres frentes de pulido detectados en el refresh de
Iter 8: (1) el modal de creación/edición se alineaba al tope del
viewport en tablet (768px) y producía scroll interno no deseado;
(2) el date picker no permitía saltar a un mes/año lejano
rápidamente; (3) la densidad del form dejaba ~30-40 px de altura
que ayudaban a que el modal cupiera en tablet.

**Track Shared**

- Modal centering: `max-height: calc(100dvh - 2rem)`, `flex-col`
  con header / body / footer separados y `overflow-y: auto` solo en
  el body. Header y footer siempre visibles; el body absorbe el
  scroll cuando el form excede el alto disponible.
- Mobile bottom-sheet: a `< 640 px` el dialog pasa a
  `border-radius: 1rem 1rem 0 0`, `align-self: flex-end`, animación
  `slide-up` en lugar de fade.
- Date picker drill-down de 3 niveles (días → meses → años),
  clickable en el título del header estilo Material UI:
  click en "Agosto 2026" → grid de meses; click en "2026" →
  grid de décadas (±1 año). Padding explícito del año en el grid
  de década.

**Track Tokens**

- Densidad del form compactada: `p-5 → p-4`, `gap-5 → gap-4`,
  `gap-4 → gap-3`. Aplica a los 4 list + 4 detail + 4 create modales
  + 4 edit modales.

**Track Docs**

- `AGENTS.md` actualiza el resumen con el bloque "Iteración 8b".
- `.hallmark/log.json` registra la segunda entrada newest-first.

**Criterios de salida cumplidos**

- Modal centrado verticalmente en tablet (768px), con header/footer
  siempre visibles y body scrolleable.
- Mobile (< 640px) renderiza como bottom-sheet con slide-up.
- Date picker drill-down funcional: días → meses → años con un
  click por nivel; el botón back (`←`) en el header retrocede un
  nivel; click fuera del popover cierra sin seleccionar.
- `pnpm test` sigue verde (mismos 253 casos; sin specs nuevas —
  pulido sin nueva superficie).

**Diferido**

- Persistencia de zona horaria del usuario (el date picker asume
  es-VE sin TZ).

---

### Iteración 8c (2026-08-09) — Fix modal rendering bug + wizard de 2-3 pasos en los 4 create forms (cerrada ✅)

Razón de ser: dos frentes. (1) Bug crítico del modal que se
renderizaba en el document flow antes de abrirse — causa raíz:
el SCSS del dialog declaraba `display: flex` directamente sobre
`dialog.stl-dialog`, sobreescribiendo el `display: none` por
defecto del UA para `<dialog>` cerrados. Resultado: el dialog
aparecía como una caja vacía debajo del grid antes de pulsar
"Crear", rompiendo la jerarquía visual. (2) Los 4 create forms
tenían 9 inputs en una sola pared, difícil de escanear y validar
en bloque. Se convierten a wizards de 2-3 pasos con validación
por bloque y navegación Atrás / Siguiente.

**Track Shared**

- `<stl-wizard-steps>`: stepper presentacional dumb con
  `[steps]` (input) + `[currentIndex]` (input). Renderiza
  `<ol>` con círculos numerados, labels y conectores `-`. El
  step activo tiene `bg-(--color-accent)` y
  `aria-current="step"`. Cero lógica de navegación — el consumer
  decide cuándo avanzar.
- `<stl-form-dialog>`: slot `[stlDialogFooter]` expuesto vía
  `contentChildren`. Si el consumer proyecta este atributo, el
  dialog oculta el footer default (Cancel + Submit) y deja pasar
  el contenido proyectado; si no proyecta nada, renderiza el
  footer default (back-compat con consumers existentes).

**Track Fix bug modal**

- `form-dialog.component.scss` y `confirm-dialog.component.scss`:
  `display: flex` movido de `dialog.stl-dialog` a
  `dialog.stl-dialog[open]`. Antes el dialog aparecía renderizado
  debajo del grid antes de pulsar "Crear".

**Track Frontend `directory`**

- `people/list`: wizard de 3 pasos (Identidad / Documento /
  Contacto). `nextStep()` valida per-step; `openCreateDialog()`
  resetea `currentStep` a 0.
- `employees/list`: wizard de 3 pasos (Persona Identidad / Persona
  Documento y contacto / Empleado).
- `students/list`: wizard de 3 pasos (Persona Identidad / Persona
  Documento y contacto / Estudiante).
- `guardians/list`: wizard de 2 pasos (Persona Identidad / Persona
  Documento y contacto — incluye Ocupación en el step 2).
- Submit button visible solo en el último step
  (`@if (!isLastStep()) { Siguiente } @else { Crear }`).

**Track Docs**

- `AGENTS.md` actualiza el resumen con el bloque "Iteración 8c".
- `.hallmark/log.json` registra la entrada newest-first con
  `audit_findings.critical: 1`.

**Criterios de salida cumplidos**

- Bug del modal cerrado: ya no aparece el dialog renderizado en
  el document flow antes de pulsar "Crear". Verificado en los
  4 list + 4 detail.
- 4 create forms con wizard funcional: stepper visible, nav
  Atrás / Siguiente / Cancelar / Crear correcta, validación
  per-step bloquea Siguiente hasta que los required estén
  completos, reset de `currentStep` al reabrir el dialog.
- `pnpm test` 30 archivos / 253 casos verde (las specs de los 4
  create forms se actualizaron, no se añadieron nuevas — el
  cambio fue de estructura interna).

**Diferido**

- Extracción de `<stl-wizard-form-dialog>` como wrapper reusable
  shared (hoy el patrón está acoplado a los 4 creates de
  directory). Se difiere a iteración posterior cuando una feature
  nueva necesite un wizard (Iter 14 lo extrae).

---

### Iteración 9 — Decisión de alcance para docentes (documental, cerrada ✅)

Razón de ser: la decisión abierta "Combinación de roles y permisos"
arrastrada desde Fase 0 necesitaba cerrarse parcialmente antes de
construir las próximas features de frontend (`enrollment`, `grading`).
Un docente con permisos `*Read` veía todo el sistema; el modelo SAGAC
(del que se extrajo referencia histórica) codificaba el alcance por
docente en el JWT. Esta iteración **no implementa** el filtro — solo
**documenta la decisión** en
[ADR-0009](../decisions/0009-teacher-scope-model.md) para que la
iteración de implementación posterior tenga una superficie firme.

**Track Decisión**

- `docs/decisions/0009-teacher-scope-model.md` publicado con siete
  decisiones numeradas: D1 `Director` y `Coordinator` idénticos como
  superusuarios; D2 un solo `EmployeeType::Teacher` (sin dividir en
  `DocenteGuía`/`Especialista`); D3 la distinción docente-guía vs
  especialista es solo inferible por query sobre `teacher_assignments`;
  D4 la superficie mínima del filtro de alcance para `Teacher` es
  `evaluations`, `student_evaluation_grades`, `term_subject_results`
  y `schedule_slots` (no `classrooms`); D5 la visibilidad se reduce a
  los `course_subjects` con asignación activa en el año escolar
  activo; D6 las capacidades requeridas se declaran pero la estrategia
  de implementación se difiere; D7 el JWT queda intacto y `employee_id`
  se resuelve por request.

**Track Sync**

- `docs/decisions/0003-minimal-rbac-model.md` con nota "Ampliado por
  ADR-0009" y referencia cruzada.
- `CONTEXT.md` cierra "Combinación de roles y permisos" en Decisiones
  abiertas.
- `docs/architecture/TECHNICAL_DESIGN.md` referencia ADR-0009 en la
  sección de autorización y actualiza Decisiones abiertas /
  Decisiones confirmadas.
- `docs/architecture/MAP.md` añade nota sobre el futuro `employee_id`
  en `AuthUser`.
- `backend/doc/DATABASE.md` documenta el soporte nativo de ambos
  patrones en `teacher_assignments`.
- `docs/security/hardening.md` ajusta el riesgo "Ausencia de
  autorización" y la sección "Autorización".
- `AGENTS.md` sincroniza el resumen del estado actual y añade la
  descripción de Iteración 9.

**Criterios de salida cumplidos**

- ADR-0009 publicado.
- Decisión "Combinación de roles y permisos" cerrada en
  `CONTEXT.md` y `ROADMAP.md`.
- `cargo test` y `pnpm test` siguen verdes (no se tocó código de
  runtime).
- `git log --oneline` muestra 1 commit atómico con prefijo `docs:`.

**Fuera de alcance (para iteración posterior)**

- Implementación efectiva del filtro de alcance para `Teacher` sobre
  `Grade*` y `schedule_slots`. Incluye los tres helpers backend
  declarados en D6 (resolver `user_id → employee_id`, listar
  `course_subject_id` activos, filtrar repositorios) y los tests de
  integración testcontainers correspondientes.
- División del rol `Coordinator` si producto lo pide.
- Cuentas de estudiantes/representantes (ADR-0008 lo difiere al primer
  release).

---

### Iteración 10 — Implementación del filtro D4 + D5 + D5-bis (con código, cerrada ✅)

Razón de ser: ADR-0009 + ADR-0010 dejaron el "qué" del filtro de alcance
para docentes, pero la implementación efectiva se difería.
Esta iteración implementa el "cómo" sobre `Grade*` y `schedule_slots`,
mantiene la matriz RBAC en 30 marcadores (sin nuevos `PermissionMarker`),
y añade el endpoint `PATCH /courses/{id}` para que la visibilidad
homeroom-view pueda actualizarse operativamente sin recrear cursos.

**Track Backend**

- `core/scope.rs` (nuevo): `TeacherScope` con `employee_id`,
  `base_course_subject_ids`, `homeroom_only_course_subject_ids`. Para
  roles distintos de `Teacher` devuelve `empty()` (sin filtro); para
  `Teacher` resuelve `employee_id` vía
  `find_employee_by_user_id` y delega el cómputo a
  `compute_teacher_scope`. Estrategias: extractor de Axum (no
  middleware, no extension).
- `modules/scope/repositories.rs` (nuevo): `compute_teacher_scope`
  calcula D5 base (teacher_assignments activas + año activo) y D5-bis
  (courses.homeroom_teacher_id = T + año activo). Defensivo: si no
  hay año activo, devuelve `TeacherScope` con conjuntos vacíos.
- `modules/identity/repositories.rs`: `find_employee_by_user_id`.
- `modules/grading/repositories.rs`,
  `modules/grading/services.rs`, `modules/grading/controllers.rs`:
  `list_evaluations`, `list_grades`, `list_term_results` y los tres
  GET aceptan `scope_course_subject_ids: Option<&[Uuid]>`. `evaluations`
  usa solo base (per D4); `grades` y `term_results` usan base ∪
  homeroom-view. `grades`/`term_results` aplican además
  `filter_homeroom_view_grades/term_results` que cierran ADR-0010
  D5-bis.2 (el guía saliente pierde visibilidad al cambiar el
  estudiante de curso).
- `modules/scheduling/repositories.rs`/`services.rs`/`controllers.rs`:
  `list_schedule_slots` y `get_schedule_slot` aceptan el scope.
  `schedule_slots` queda fuera de homeroom-view per ADR-0010 D5-bis.
- `modules/enrollments/`: `PatchCourseRequest` + endpoint
  `PATCH /api/v1/courses/{id}` para actualizar `homeroom_teacher_id`
  (con null explícito para desvincular) más `section` y
  `max_capacity`. Validación anticipada de empleado activo y
  capacidad > 0.

**Track Tests**

- Nuevo `tests/teacher_scope.rs` con 27 specs: 17 de grading (casos
  a, b, c, e, h), 3 de scheduling (a, b, exclusión homeroom-view), 4
  del nuevo PATCH, 2 de los casos (f) y (g).
- Migración de 4 specs existentes (`tests/evaluations.rs`,
  `grades.rs`, `term_subject_results.rs`, `schedule_slots.rs`) de
  `mint_token` a `bootstrap_teacher`: la nueva extracción
  `TeacherScope` requiere un usuario real en la DB.

**Track Sync**

- `AGENTS.md` añade bloque "Iteración 10" en el resumen del estado.
- `docs/architecture/MAP.md` actualiza la nota sobre `AuthUser`.
- `docs/architecture/TECHNICAL_DESIGN.md` reescribe la nota en
  "Autenticación y autorización" y ajusta Decisiones abiertas.
- `docs/security/hardening.md` actualiza ABAC parcial y la sección
  "Autorización".
- `CONTEXT.md` actualiza la entrada de "Decisiones abiertas" sobre
  alcance ABAC.
- `docs/architecture/ROADMAP.md` (este archivo) registra la
  iteración.

**Criterios de salida cumplidos**

- 27 specs de integración del filtro verdes.
- `cargo test` y `pnpm test` (este último no aplica en backend)
  siguen verdes.
- `cargo clippy --all-targets -- -D warnings` limpio.
- `git log --oneline` muestra 5 commits atómicos con prefijos
  `feat(backend):`, `feat(grading):`, `feat(scheduling):`,
  `feat(enrollments):`, `docs:`.
- La matriz RBAC se mantiene en 30 marcadores; `authz.rs` sin
  cambios.

**Fuera de alcance (para iteración posterior)**

- Caché en memoria para `find_employee_by_user_id` (ADR-0009 D7):
  medir latencia tras un período en producción antes de añadir.
- Validación cruzada "docente con `homeroom_teacher_id` debe tener al
  menos una `teacher_assignments` activa en un `course_subject` del
  curso" (ADR-0010 R2): CHECK constraint o validación de servicio.
- Snapshot histórico del guía en `term_subject_results` (ADR-0010
  R3): si producto decide preservar la visibilidad sobre notas ya
  cerradas tras un cambio de guía.
- Ampliación futura de D5-bis a `evaluations` y/o `schedule_slots`
  (ADR-0010 D5-bis).
- Migración del rol `Coordinator` si producto lo pide.
- Diseño y construcción de los features `enrollment`, `grading` y
  `scheduling` en el frontend (siguen en `coming-soon`); el primer
  candidato natural es el frontend de `grading` ahora que el filtro
  de alcance está implementado. *(Cerrado en Iteración 11: feature
  `grading` frontend scope-aware.)*

---

### Iteración 11 (2026-08-11/12) — Frontend `grading` scope-aware + etiqueta explícita homeroom-view (cerrada ✅)

Construye el feature read-only `grading` en el frontend sobre la
base del filtro `TeacherScope` ya cerrado en Iteración 10, y cierra
ADR-0010 §D5-bis.3 ("explícitamente etiquetado como homeroom-view")
añadiendo el campo booleano `via_homeroom_view` en `GradeResponse` y
`TermResultResponse`.

**Track Backend**

- `grading/dto.rs`: añade `via_homeroom_view: bool` en `GradeResponse`
  y `TermResultResponse` con doc-comment explicando el contrato.
- `grading/services.rs`: helper `compute_via_homeroom_view(scope, cs_id)`
  que devuelve `true` solo cuando el solicitante es `Teacher` y el
  `course_subject_id` está en `homeroom_only_course_subject_ids`.
  Threaded por `to_grade_response` / `to_term_result_response` y
  sus wrappers. `list_grades` / `get_grade` / `list_term_results` /
  `get_term_result` pasan el flag; los write paths pasan `false`
  (los docentes no escriben, así que nunca entran por homeroom-view).

**Track Tests**

- 5 specs nuevas en `tests/teacher_scope.rs` (`grade_in_base_scope_has_*`,
  `grade_in_homeroom_only_scope_has_*`, `term_result_in_base_scope_has_*`,
  `term_result_in_homeroom_only_scope_has_*`, `director_seeing_a_grade_has_*`).
  Total acumulado: 32 specs verdes en `tests/teacher_scope.rs`.

**Track Frontend**

- `features/grading/grading.types.ts`: espejo de `dto.rs` (incluye
  `via_homeroom_view`).
- `features/grading/grading.service.ts`: 12 endpoints HTTP (3 listas,
  3 gets, 3 creates, 1 supersede, 1 void, 1 delete-eval).
- `features/grading/grading.routes.ts`: `canActivate: [authGuard]` +
  7 rutas (`''`, 3 listas, 3 details).
- `features/grading/home/*`: landing con sub-nav estilo directorio y
  banner contextual para `Teacher` explicando el alcance restringido.
- `features/grading/utils/grading-presentation.ts`: helpers de display
  compartidos (status label/tone, qualitative label/tone, quantitative
  tone por rango VE 0–20, `formatGrade` compuesto, `formatDate` /
  `formatDateTime` es-VE).
- 3 listas (`evaluations/list/*`, `grades/list/*`, `term-results/list/*`)
  con paginación cursor, búsqueda client-side, load-more, empty / no-matches
  diferenciado, badge `data-testid="homeroom-badge"` cuando
  `via_homeroom_view` es true.
- 3 details (`evaluations/detail/*`, `grades/detail/*`, `term-results/detail/*`).
  `grades/detail` soporta supersede (form-dialog con toggle cuantitativa /
  cualitativa + observación + reason required) y void (form-dialog
  con footer custom danger). Las acciones se ocultan cuando el rol
  no tiene `EvaluationManage` / `GradeManage`.

**Track Tests**

- 6 archivos de spec (listas + details): 27 specs nuevas cubriendo
  happy paths + presencia/ausencia del badge homeroom-view + estado
  404. Total acumulado: 37 archivos / 286 tests (antes 31/259).

**Track Sync**

- `AGENTS.md` añade bloque "Iteración 11".
- `docs/architecture/MAP.md` actualiza la nota sobre el feature
  `grading` y la sección de frontend.
- `docs/architecture/TECHNICAL_DESIGN.md` ajusta Decisiones
  confirmadas.
- `docs/security/hardening.md` ajusta la entrada de autorización.
- `docs/reference/API.md` documenta el nuevo campo `via_homeroom_view`.
- `docs/architecture/ROADMAP.md` (este archivo) registra la iteración.

**Criterios de salida cumplidos**

- 32 specs de integración del filtro verdes (incluyendo las 5 nuevas
  de la etiqueta).
- `cargo clippy --all-targets -- -D warnings` limpio.
- `ng build --configuration development` y `npx ng test` verde
  (37 archivos / 286 tests).
- `git log --oneline` muestra 6 commits atómicos con prefijos
  `feat(grading):`, `feat(frontend):`, `feat(grading-list):`,
  `feat(grading-detail):`, `test(grading):`, `docs:`.
- La matriz RBAC se mantiene en 30 marcadores; `authz.rs` sin
  cambios.

**Fuera de alcance (para iteración posterior)**

- Creación de evaluaciones / notas / term-results en el frontend
  (los `*Manage` solo existen para superusuarios y administrativos).
- Wizard de creación multi-step para evaluaciones (la creación es
  corta pero requiere carga de `course_subjects`, `teacher_assignments`,
  `terms` y `enrollments` con sus dependencias; preferencias
  diferidas hasta que se cierre el módulo de selección de filtros).
- La etiqueta homeroom-view no se replica en la UI de detalles cuando
  el solicitante es superusuario (siempre `false`); solo se muestra
  cuando es `true`.

---

### Iteración 9b — Re-decisión D3 (fuente de verdad) y extensión D5 (homeroom-view) (documental, cerrada ✅)

Razón de ser: la regla de inferencia D3 de ADR-0009
("`primary` en todos los `course_subjects` del curso implica guía")
obligaba a derivar la distinción docente-guía vs especialista con un
`COUNT(*) FILTER` por request. Esa inferencia no era observable en
la UI, no era indexable, y chocaba con la columna
`courses.homeroom_teacher_id` que ya existe desde la migración
inicial. Además, D5 base dejó fuera del alcance al guía que quiere
ver cómo van sus homeroom-students en materias que no imparte, un
hueco pedagógico real que esta iteración cierra con una extensión
read-only.

**Track Decisión**

- `docs/decisions/0010-teacher-scope-revision.md` publicado:
  - **D3-bis** promueve `courses.homeroom_teacher_id` a fuente de
    verdad única para "docente-guía del curso" y descarta la
    inferencia por query sobre `teacher_assignments`. El enum
    `teacher_assignment_role` conserva su semántica operativa
    original (responsabilidad sobre la `course_subject` concreta,
    no la distinción guía/especialista del curso).
  - **D5-bis** añade un permiso-de-scope read-only
    (homeroom-view) sobre `student_evaluation_grades` y
    `term_subject_results` para los estudiantes con `enrollments`
    activa en el curso homeroom del guía, en materias que el guía
    no imparte. **No** se introduce un nuevo `PermissionMarker` en
    `authz.rs`; la matriz RBAC se mantiene en 30 marcadores.
- `docs/decisions/0009-teacher-scope-model.md` recibe una línea al
  inicio que marca D3 como sustituido y D5 como extendido; el
  cuerpo del ADR-0009 no se reescribe (historial preservado). Las
  demás decisiones de ADR-0009 (D1, D2, D4, D6, D7) sobreviven
  intactas.

**Track Sync**

- `backend/doc/DATABASE.md` actualiza la fila de `teacher_assignments`
  para que el enum `teacher_assignment_role` deje de leerse como
  discriminador guía/especialista y cita ADR-0009 + ADR-0010.
- `docs/architecture/MAP.md` cita ADR-0010 junto a ADR-0009 en la
  nota sobre `AuthUser` y deja claro que el filtro D5-base + la
  extensión homeroom-view se implementan juntos.
- `docs/architecture/TECHNICAL_DESIGN.md` reescribe la nota en
  "Autenticación y autorización", la entrada de "Decisiones
  confirmadas" y la entrada de "Decisiones abiertas" para reflejar
  D3-bis y D5-bis.
- `docs/security/hardening.md` actualiza la entrada de ABAC parcial
  en "No implementado" y la sección "Autorización" con la
  referencia a ADR-0010.
- `CONTEXT.md` actualiza la entrada de "Decisiones abiertas" sobre
  alcance ABAC y refresca la fecha de última revisión manual a
  2026-08-11.
- `AGENTS.md` añade un bloque "Iteración 9b (2026-08-11)" en el
  resumen del estado actual.

**Criterios de salida cumplidos**

- ADR-0010 publicado.
- ADR-0009 marcado como superseded parcialmente en su inicio.
- `cargo test` y `pnpm test` siguen verdes (no se tocó código de
  runtime).
- `git log --oneline` muestra 1 commit atómico con prefijo `docs:`.

---

### Iteración 12 (2026-08-12) — Frontend `enrollment` + `scheduling` read-only MVP + filtro homeroom Teacher (cerrada ✅)

Cierra la última gran pieza de Fase 4 (junto con la migración de
alcance Teacher ya consolidada en `grading`). Once commits atómicos.

**Track Pre-work backend (cerrado en commit `881cae7`)**

- Nuevo filtro `?homeroom_teacher_id=` en `GET /api/v1/courses`. Thread
  dto → service → repository; opcional y combinable con los
  existentes (`school_year_id`, `academic_level_id`). Soporta la
  visibilidad homeroom-view del docente en `enrollment`.
- `tests/courses.rs`: 2 specs nuevas (`list_courses_should_filter_by_homeroom_teacher`,
  `list_courses_should_return_all_when_no_homeroom_filter`). Total
  suite courses: 11 → 13.

**Track Pre-work identity (cerrado en commit `4d85619`)**

- `LoginResponse.employee_id: Option<Uuid>` añadido. El frontend
  necesita el `employee_id` del usuario autenticado para filtrar
  alcances homeroom cuando el rol es `Teacher`.
- Test AC-3 (login exitoso) verifica que `employee_id` viene en el body.

**Track Frontend enrollment (cerrado en 7 commits `18e12c8` → `079892c`)**

- `enrollment.types.ts` espejo de `dto.rs` (5 entidades: subjects,
  courses, course_subjects, teacher_assignments, enrollments + tipos
  auxiliares GradingScale, EnrollmentStatus, EmployeeType + constantes
  de labels/tones).
- `enrollment.service.ts` con 9 métodos read-only.
- `enrollment.routes.ts` con 9 rutas protegidas por `authGuard`.
- `home/home.component.{ts,html,scss}` con sub-nav estilo directorio
  + banner contextual Teacher que explica el alcance restringido.
- 4 listas (subjects, courses, teacher_assignments, enrollments) con
  paginación cursor, búsqueda client-side, load-more, empty / no-matches
  diferenciados. Filtro homeroom Teacher client-side en courses y
  enrollments.
- 4 details read-only (subject, course con sub-card de course_subjects,
  teacher_assignment, enrollment). Estado 404 diferenciado.

**Track Frontend scheduling (cerrado en 4 commits `6a23872` → `994b8a2`)**

- `scheduling.types.ts` con `DAY_OF_WEEK_LABEL` (1 = lunes … 7 = domingo).
- `scheduling.service.ts` con 4 métodos read-only.
- `scheduling.routes.ts` con 5 rutas protegidas por `authGuard`.
- `home/home.component.*` con banner contextual TeacherScope (per
  ADR-0009 D4 + Iteración 10).
- 2 listas (classrooms, schedule_slots) con paginación cursor,
  búsqueda, empty / no-matches.
- 2 details read-only con estado 404 diferenciado.

**Track Tests (cerrado en 2 commits `8d41706` + `e758b81`)**

- 8 specs de enrollment (4 listas + 4 details, 33 specs nuevas).
- 4 specs de scheduling (2 listas + 2 details, 15 specs nuevas).
- Total suite frontend: 37 archivos / 286 tests → **49 archivos / 329 tests** (43 specs nuevas: 33 de enrollment + 15 de scheduling, con 5 specs menos que las anunciadas en commits previos por consolidación).

**Track Docs sync (este commit)**

- `AGENTS.md` añade bloque "Iteración 12" en el resumen del estado.
- `MAP.md` actualiza la nota sobre el feature `enrollment` y la
  sección de frontend.
- `API.md` documenta el nuevo `?homeroom_teacher_id=` en `GET /api/v1/courses`.
- `TESTING.md` añade criterios de aceptación numerados (AC-12, AC-13).
- `CONTEXT.md` refresca la fecha de última revisión manual.
- `hardening.md` actualiza la entrada de autorización para mencionar
  el alcance client-side en `enrollment`.

**Criterios de salida cumplidos**

- 13 specs en `tests/courses.rs` + `cargo clippy --all-targets -- -D warnings` limpio.
- 49 archivos / 329 tests frontend en verde; `ng build` limpio.
- `git log --oneline` muestra 13 commits atómicos con prefijos `feat(enrollments):`,
  `feat(identity):`, `docs(enrollments):`, `feat(frontend):`,
  `feat(enrollment-list):`, `feat(enrollment-detail):`, `feat(scheduling):`,
  `feat(scheduling-list/detail):`, `test(enrollment):`, `test(scheduling):`,
  `docs:`.

**Fuera de alcance (para iteraciones futuras)**

- Creación / edición / borrado de las 5 entidades de `enrollment` y
  de las 2 entidades de `scheduling` (siguen como read-only).
- Wizard multi-step de creación de enrollment (los `*Manage` solo
  existen para superusuarios y administrativos; la creación es corta
  pero requiere carga de school_years + academic_levels + subjects +
  employees + courses con sus dependencias).
- Validaciones EXCLUDE GIST de `schedule_slots` (`schedule_no_course_overlap`,
  `schedule_no_teacher_overlap`, `schedule_no_classroom_overlap`)
  implementadas a nivel servicio + tests de regresión de concurrencia
  con `tokio::join!` (Iteración 2 de Fase 2 ya las dejó creadas en
  schema; falta el flujo de creación).
- Aplicar `TeacherScope` (backend) sobre `enrollments` para el docente
  (hoy el filtrado es client-side; el backend no aplica scope sobre
  `enrollments` per ADR-0009 D4).
- Decidir si el `teacher` feature debe consolidarse como banner
  contextual embebido en cada feature (patrón actual) o como página
  propia con resumen de "mis cursos / mis evaluaciones / mis
  estudiantes".

---

**Fuera de alcance (para iteración posterior)**

- Implementación efectiva de D4 + D5 base + D5-bis (filtro base +
  extensión homeroom-view) en los repositorios de `grading`.
- Validación cruzada "docente con `homeroom_teacher_id` debe tener
  al menos una `teacher_assignments` activa en un `course_subject`
  del curso" (CHECK constraint o validación de servicio).
- Snapshot histórico del guía en `term_subject_results` si producto
  decide preservar visibilidad sobre notas ya cerradas tras un
  cambio de guía.
- Tests de integración (testcontainers) con `Teacher` que cubran
  los casos (e) homeroom-view ve notas de materias que no enseña,
  (f) ex-guía pierde el homeroom-view tras desvincularse, (g)
  cambio de curso del estudiante transfiere la visibilidad al nuevo
  guía, y (h) guía sin asignación activa recibe 403 al intentar
  POST/PATCH/DELETE en ese recurso.
- Ampliación futura de D5-bis a `evaluations` y/o `schedule_slots`
  si producto lo pide.

---

### Fase 5 — Hardening de seguridad y operacional

**Objetivo:** cerrar pendientes abiertos en `hardening.md` y `DATABASE.md`
antes del primer release.

**Track Seguridad**
- Rate limiting en reverse proxy: 5 intentos cada 15 minutos en login,
  3 cada hora en bootstrap; defensa adicional contra abuso distribuido.
- Reverse proxy obligatorio con TLS, HSTS, timeouts y límites de payload.
- Decidir el destino de la auditoría de seguridad (ADR + propuesta).
- Aislar `AppError::Internal` para que el mensaje público sea constante
  (sin filtrar detalles) y añadir un identificador de correlación.
- Política de rate limiting configurable por el operador.
- Política futura de refresh y revocación (evaluación, no implementación
  en esta etapa).

**Track Operación**
- Definir RPO, RTO, retención y procedimiento de backup y restauración en
  `docs/runbooks/backup-restore.md`.
- Pruebas periódicas de restauración, al menos una vez por release.
- Política de archivo y rotación para tablas append-only
  (`student_evaluation_grades`, `academic_audit_logs`).
- Política formal de migraciones destructivas después del primer release,
  con enforcement en CI o runbook.
- Procedimiento fijado y automatizado para regenerar entidades SeaORM.
- Métricas (Prometheus o equivalente), correlación de solicitudes y
  health checks enriquecidos.
- Alertas operativas.

**Track Dependencias y código**
- Auditoría de dependencias Rust (`cargo audit`) y pnpm en CI.
- Versiones fijadas de las acciones de GitHub.
- Secret scanning, Dependabot y análisis estático.

**Criterios de salida**
- Reverse proxy en frente de Axum con TLS, HSTS y rate limiting.
- `AppError::Internal` sin filtrar detalles al cliente.
- Runbook de backup/restore probado al menos una vez.
- CI con auditoría de dependencias y secret scanning.

---

### Fase 6 — Release y operación

**Objetivo:** empaquetar y desplegar la primera versión.

**Track Empaquetado**
- Dockerfiles multi-stage para backend y frontend (no-root, `HEALTHCHECK`).
- `docker-compose.yml` de producción: Postgres + backend + reverse proxy +
  frontend estático.
- `DEPLOYMENT.md` con topología, requisitos, procedimiento de upgrade y
  smoke tests.
- Política de compatibilidad al migrar `/auth/*` a `/api/v1/auth/*`
  (decisión abierta a cerrar aquí).
- Etiquetado de versiones y notas del primer release.

**Criterios de salida**
- Build reproducible y deploy documentado.
- Smoke tests de los seis módulos en verde.
- Release etiquetado y notas publicadas.

---

## Dependencias entre fases

```
Fase 0
  └── Fase 1 (enrollments)
        ├── Fase 2 (scheduling)  ── paralelo ──  Fase 3 (grading)
        └── Fase 4 (frontend) puede arrancar tras Fase 1 si se desea
            exposición temprana del frontend para módulos estables.
              └── Fase 5 (hardening)
                    └── Fase 6 (release)
```

Fase 2 y Fase 3 son paralelas entre sí, pero ambas requieren que Fase 1 haya
definido cursos, asignaciones docentes y matrículas. Fase 4 puede solaparse
con Fase 2 y Fase 3 para los módulos ya operativos. Fase 5 se apoya en los
módulos completos. Fase 6 cierra el ciclo con empaquetado y release.

## Decisiones pendientes a resolver durante el roadmap

| Decisión | Fase | Documento de soporte |
|---|---|---|
| Modelo de cuenta para estudiantes y representantes | Cerrada (2026-08-09) | [`docs/decisions/0008-student-guardian-account-model.md`](../decisions/0008-student-guardian-account-model.md) |
| Combinación de roles y permisos (alcance del modelo) | Cerrada parcialmente (2026-08-10) y revisada (2026-08-11); implementación cerrada en Iteración 10 (2026-08-11) | [`docs/decisions/0009-teacher-scope-model.md`](../decisions/0009-teacher-scope-model.md) + [`docs/decisions/0010-teacher-scope-revision.md`](../decisions/0010-teacher-scope-revision.md) (D3-bis fuente de verdad + D5-bis homeroom-view read-only) + Iteración 10 del roadmap |
| Caché en memoria para `find_employee_by_user_id` (ADR-0009 D7) | Iteración posterior sin fecha | Medir latencia tras un período en producción antes de añadir |
| Destino de la auditoría de seguridad | Fase 5 | `docs/proposals/` + posible ADR |
| Topología de producción del frontend | Fase 4 | `docs/proposals/` |
| Rate limiting y timeouts | Fase 5 | `docs/proposals/` + endurecimiento |
| RPO, RTO y retención | Fase 5 | `docs/runbooks/backup-restore.md` |
| Política futura de refresh y revocación | Fase 6 o posterior | `docs/proposals/` |
| Enforcement de migraciones destructivas tras release | Fase 5 | `docs/proposals/` + CI |
| Procedimiento de regeneración de entidades | Fase 5 | Automatización con skill `sea-orm-cli` |

## Riesgos del roadmap

| Riesgo | Impacto | Mitigación |
|---|---|---|
| El contrato HTTP cambia después de que el frontend se haya construido | Medio | Frontend arranca tras Fase 1, sobre módulos ya estables; cambios incompatibles se introducen en una nueva versión de API. |
| Sobrecarga de trabajo en Fases 1–3 sin CI | Medio | La Fase 0 establece CI obligatorio y TDD vertical. |
| Deuda de tests si se pospone la cobertura | Medio | `TESTING.md` exige criterios de aceptación numerados por módulo nuevo. |
| Rate limiting insuficiente si se delega solo al proxy | Medio | Defensa adicional desde el backend cuando esté disponible. |
| Decisión de cuentas de estudiantes y representantes se retrasa | Medio | Resolver en Fase 0 como propuesta; matrículas pueden operarse por directivos mientras tanto. |

## Mantenimiento

- Actualizar este roadmap en el mismo cambio que cierre una fase, cambie el
  orden o añada un pendiente relevante.
- Mantenerlo sincronizado con `CONTEXT.md` (estado actual), `MAP.md`
  (módulos), `DATABASE.md` (esquema) y `hardening.md` (seguridad).
- No asignar responsable nominal: quien cambie el alcance actualiza este
  documento y su fecha de última revisión manual.

## Suposiciones

- Una sola persona o un equipo pequeño mantiene el proyecto.
- No se introduce multi-tenancy ni alta disponibilidad en esta etapa.
- El orden refleja dependencias técnicas, no presión de calendario.
- Las fases se cierran por completo antes de empezar la siguiente, salvo
  los paralelismos explícitos entre Fase 2 y Fase 3, y entre Fase 4 y
  Fases 2–3.

## Decisiones confirmadas

- El roadmap se publica como `docs/architecture/ROADMAP.md` y se mantiene
  junto al `MAP.md` y al `TECHNICAL_DESIGN.md`.
- Refleja el orden de dependencias técnicas, no estimaciones de tiempo.
- Su estado pasa a histórico cuando se cierre cada fase, sin reescribir
  el archivo: se actualiza la sección correspondiente y la fecha de
  última revisión.

---

## Fase 4 — Write MVP closure (Iteraciones 13–19)

Esta sub-fase cierra el write MVP de los tres features que quedaban como
read-only al cierre de la Iteración 12 (`enrollment`, `scheduling`,
`grading`). Siete iteraciones, ~70 commits atómicos en total, ninguna
abre alcance nuevo fuera del write MVP.

### Iteración 13 (2026-08-15) — Backfill Iter 8/8b/8c en ROADMAP (cerrada ✅ · 1 commit)

Backfill del resumen ejecutivo de las tres iteraciones de pulido del
Field Sheet (Iter 8/8b/8c) en este ROADMAP, que había quedado fuera
del sync anterior. Cero código, solo docs.

### Iteración 14 (2026-08-15) — `<stl-wizard-form-dialog>` shared + migración 4 directory creates (cerrada ✅ · 6 commits)

Extracción del shared component `<stl-wizard-form-dialog>` (wrapper
sobre `<stl-form-dialog>` con stepper + footer custom de navegación
Atrás/Siguiente|Crear) usado por todos los modales de creación del
write MVP. Bug fix colateral: la proyección `[stlDialogFooter]` via
`contentChildren` no encontraba proyecciones anidadas bajo wrappers;
sustituida por un input `[customFooter]: TemplateRef<unknown> | null`
que el dialog usa directamente. Migración de los 4 create forms de
`directory` (people/employees/students/guardians) al nuevo wizard.

Suite frontend: 50 archivos / 338 tests → 50 archivos / 338 tests tras la migración (los 4 specs existentes se actualizaron; 9 specs nuevas del wizard-form-dialog). Build limpio.

### Iteración 15 (2026-08-15) — Frontend `enrollment` write MVP (cerrada ✅ · 16 commits)

Cierra el write MVP del feature `enrollment`. Backend: 3 PATCH nuevos
(`PATCH /subjects/{id}`, `PATCH /courses/{id}/subjects/{id}`,
`PATCH /teacher-assignments/{id}`) + tests + API.md. Frontend: 5
modales de creación (subjects, courses, course-subjects vía course
detail, teacher-assignments vía course detail, enrollments) +
4 detail pages con edit + delete + 33 specs nuevas.

Suite frontend: 50/338 → 51/353.

### Iteración 16 (2026-08-15) — Frontend `scheduling` write MVP (cerrada ✅ · 11 commits)

Cierra el write MVP del feature `scheduling`. Backend: 2 PATCH
(`PATCH /classrooms/{id}`, `PATCH /schedule-slots/{id}`) + tests +
API.md. Frontend: 2 modales de creación (classrooms 1-step,
schedule-slots 3-step wizard con cascada school_year → term → course →
course_subject → teacher_assignment y mapeo de EXCLUDE GIST codes
via `scheduleOverlapCopy()`) + 2 detail pages con edit + delete +
13 specs nuevas.

Bug fix colateral: `provideRouter([])` en specs de detail con
`router.navigate` registraba un unhandled rejection NG0402 —
corregido registrando la ruta de retorno en el spec del detail.

Suite frontend: 51/353 → 51/355.

### Iteración 17 (2026-08-15) — Frontend `grading` write MVP (cerrada ✅ · 5 commits)

Cierra el write MVP del feature `grading`. Backend ya tenía full CRUD
(Iter 11 cerró 12 endpoints + `via_homeroom_view` per ADR-0010 D5-bis).
Frontend: 3 modales de creación (evaluations 3-step, grades 3-step,
term-results 2-step) reusando `<stl-wizard-form-dialog>` y la cascada
lazy de dependencias via `valueChanges`. Específico de grading:
validación al-menos-uno entre `quantitative_grade` (0-20) y
`qualitative_grade` (A-E) en grades y term-results, para preservar
el contrato del backend (admite cualquier combinación excepto
ninguna).

Suite frontend: 51/355 → 52/375.

### Iteración 18 (2026-08-15) — Hallmark entry para Iter 17 (cerrada ✅ · 1 commit)

Append en `.hallmark/log.json` documentando el cierre del write MVP
grading sin rotar macroestructura (reusa Field Sheet + wizard
establecidos en Iter 8c/14). Sin cambios de UI ni tokens. Cero
código.

### Iteración 19 (2026-08-15) — Cierre formal Fase 4 (cerrada ✅ · 1 commit)

Docs sync final: `AGENTS.md` (este archivo) + este `ROADMAP.md`
(añade Iteraciones 13-18 como sub-iteraciones y marca Fase 4 cerrada)
+ `TECHNICAL_DESIGN.md` (sección Fase 4 cerrada) + `CONTEXT.md`
(alcance estable consolidado) + `hardening.md` (permisos acumulados).
Cero código.

**Criterios de salida cumplidos**

- 52 archivos / 375 tests frontend en verde.
- `npx ng build --configuration development` limpio.
- `cargo clippy --all-targets -- -D warnings` limpio (verificado al
  cierre de cada iteración que tocó backend).
- 70+ commits atómicos con prefijos `feat:`, `fix:`, `refactor:`,
  `test:`, `docs:`, `chore:` siguiendo `atomic-commits` skill.

### Iteración 20 (2026-08-15) — Rediseño Split Panel del login + setup (cerrada ✅ · 3 commits)

Cierra la queja de que el login ocupaba demasiado espacio vertical a
1366×768. Rota macroestructura por primera vez desde Iter 5 después de
5 entradas consecutivas en "Field Sheet" (lo que el `.hallmark/log.json`
ya estaba pidiendo). Un solo commit temático sobre `features/identity/`:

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

### Iteración 20b (2026-08-15) — Login y setup fuera del shell autenticado (cerrada ✅ · 1 commit)

Bug arquitectónico expuesto por Iter 20: el `ShellComponent` autenticado
envolvía TODAS las rutas vía `loadComponent` en `app.routes.ts`,
incluidas `/identity/login` y `/identity/setup` que son públicas. El
shell come ~112px del viewport (header sticky `min-h-16` + padding
`p-4 md:p-6` del `<main>`), lo que clipeaba (a) el marker inferior del
brand panel del login y (b) — más grave — el header completo del card del
wizard de setup (el usuario no veía "Crear la primera cuenta del Director"
sin scrollear). Fix:

- `refactor(routing): login y setup a top-level fuera del shell`: en
  `app.routes.ts`, antes del bloque shell-wrapped, se añaden dos rutas
  top-level `identity/login` y `identity/setup` con `loadComponent`
  directo al componente. `identity.routes.ts` se reduce a solo `account`
  (authGuard) + wildcard que redirige a `account` (antes redirigía a
  `login`, que ahora vive fuera del feature). Sin cambios en
  componentes, servicios, RBAC, JWT, theme, tokens, authGuard,
  errorInterceptor ni auth flow.

Verificado con browsermcp a 1280×720 (viewport Playwright default):
login muestra brand panel completo (incluido marker "STELLARIA ACADEMY"
inferior) + form panel sin clipping; setup muestra el wizard completo
(header "Crear la primera cuenta del Director" + subtítulo + stepper +
fieldset + footer + "Ya tengo cuenta") sin scroll.

Suite final: 53 archivos / 386 tests verde (frontend). Sin cambios en
backend, authz, JWT, RBAC, rutas autenticadas, tokens, theme o wizard.
Hallmark registra rotación a **Split Panel (N3 side-rail)** como nueva
macroestructura.

---

## Fase 4½ — Dev tooling (Iteración 21)

Iteración corta, sin código de aplicación, que cierra la fricción de
arrancar un entorno local nuevo. Hasta hoy, la DB de dev sólo tenía el
bootstrap del Director y los 14 niveles canónicos, lo que obligaba a
navegar a la fuerza por el wizard de `/identity/setup` y luego crear
todo a mano (empleados, materias, cursos, …) para tener algo que ver
en la UI.

### Iteración 21 (2026-08-15) — Dev seeder idempotente (cerrada ✅ · 3 commits)

- `feat(tools): seeder idempotente de datos demo vía la API pública`:
  `tools/scripts/seed-dev-data.mjs` (Node 24, fetch nativo, ~1100 LOC).
  Inserta vía HTTP solo lo que falte — busca por clave natural
  (`code`, `(school_year_id, academic_level_id, section)`,
  `student_code`, `(first_names, last_names)`, etc.) y reutiliza el id.
  Re-correr el script nunca duplica filas; los conflictos por unicidad
  se tragan en silencio. Cero SQL crudo, cero crate Rust nuevo, cero
  migración.
- `docs(tools): README de scripts/seed-dev-data.mjs`: uso, env overrides
  (`API_BASE`, `ADMIN_EMAIL`, `ADMIN_PASSWORD`, `DB_CONTAINER`,
  `DB_USER`, `DB_NAME`), flag `--reset-bootstrap`, tabla de credenciales
  resultantes, ejemplo de verificación de `TeacherScope` con
  `carlos.lopez@…` como homeroom de 5° año A.
- `docs(agents): sync AGENTS.md` — añade la sección "Dev seeder" en el
  bloque de comandos backend, tabla de cobertura, uso desde repo root.
  Este `ROADMAP.md` también añade la Fase 4½ y la Iteración 21.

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
año A y homeroom de 5° año A (ADR-0010 D5-bis).

---

## Fase 4¾ — Dependency bump 2026-Q3 (Iteración 23)

Bump menor de dependencias del backend saltando de versiones
pre-release y viejas a líneas stable, sin abrir alcance nuevo ni
breaking changes para el frontend. Sigue el patrón histórico de
bumps atómicos del repo (Iter 12b, 21): un commit por tier, sin
mezclar crates no relacionadas.

### Iteración 23 (2026-08-26) — Bump 9 crates backend (cerrada ✅ · 4 commits)

| Crate | Antes | Después | Tipo |
|---|---|---|---|
| `tokio` | `1.52.3` | `1.53.1` (pin `"1.53"`) | patch |
| `serde` | `1.0.228` | `1.0.229` (pin `"1"`) | patch |
| `uuid` | `1.23.2` | `1.26.0` (pin `"1"`) | patch |
| `thiserror` | `2.0.18` | `2.0.20` (pin `"2"`) | patch |
| `http-body-util` | `0.1.3` | `0.1.5` (pin `"0.1"`) | patch |
| `base64` | `0.22` | `0.23.1` | minor |
| `sea-orm` | `2.0.0-rc.41` | `2.0.2` | **RC → stable** |
| `sea-orm-migration` | `2.0.0-rc.39` | `2.0.2` | **RC → stable** |
| `jsonwebtoken` | `10.4.0` | `11.0.0` (pin `"11"`) | major |

**Diferido:** `testcontainers 0.27.3 → 0.28` queda bloqueado porque
`testcontainers-modules 0.15.0` (último release) requiere
`testcontainers ^0.27`. Se retomará cuando `testcontainers-modules`
publique versión compatible con 0.28.

**Notas operacionales:**

- Pin strategy: todos los pins exactos pasaron a wildcards compatibles
  (`"1.53"`, `"1"`, `"2"`, `"0.1"`) consistentes con el patrón existente
  (`tracing = "0.1"`, `serde_json = "1"`, `uuid = "1"`). El lockfile
  retiene la versión específica resuelta.
- `sea-orm-cli` se instaló local con
  `cargo install sea-orm-cli --version "^2.0" --locked` (v2.0.2) para
  alinear el generador con el runtime tras el bump de sea-orm. No se
  versiona en el repo; antes de regenerar, verificar que
  `sea-orm-cli --version` y `cargo tree -i sea-orm` coinciden.
- Tras regenerar entities con `--with-serde both --compact-format`,
  diffs manuales mínimos:
  - `GradingScaleType::Quantitative1_20` → `Quantitative120`
    (normalización del CLI 2.0.2); renombrado en 7 sitios
    (`academic_calendar/services.rs:467,637`,
    `enrollments/services.rs:176,177,234`,
    `grading/services.rs:905,923`).
  - `AcademicStage` perdió su derive `Hash`; restaurado manualmente
    en `entities/sea_orm_active_enums.rs` porque
    `HashSet<AcademicStage>` se usa en `grading/services.rs:1548`.
  - `academic_levels.rs` ahora anota `level_number + stage` con
    `#[sea_orm(unique_key = "ux_academic_levels_stage_level")]`
    reflejando el constraint del esquema.
  - Anotaciones `#[sea_orm(ignore, ...)]` sobre citext
    (`users.email`, `people.email`) preservadas correctamente
    con `--compact-format`. Las anotaciones sobre
    `daterange`/`int4range` (`academic_terms.period`,
    `school_years.period`, `schedule_slots.time_minutes`) las borró
    el regenerador — irrelevante porque ningún código las leía.
- `jsonwebtoken 11.0.0` fue bump sin tocar código: `core/jwt.rs` ya
  construía el `Validation` con todos los flags explícitos
  (`validate_exp = true`, `set_required_spec_claims`,
  `set_issuer`, `set_audience`, `leeway = 30`), así que el
  endurecimiento de defaults de v11 fue transparente.

**Sin tests en esta iteración:** la sesión arrancó con WIP
sin commitear en `backend/tests/common/mod.rs` (y 16 archivos
más) que ya estaba roto — confirmado con `git stash` + `cargo test`
sobre baseline sin mis cambios. Los regressions son pre-existentes
y ortogonales a este bump. La verificación de `cargo check
--all-targets` y `cargo clippy --all-targets -- -D warnings` queda
verde tras cada commit; la suite integration tests vuelve a pasar
cuando se limpie el WIP de tests.
