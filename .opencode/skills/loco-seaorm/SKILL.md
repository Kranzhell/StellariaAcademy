---
name: loco-seaorm
description: Backend Loco 1.3.1 + SeaORM 2.0.4 + Axum 0.8 de Stellaria Academy. Usar al escribir, revisar o depurar controladores, servicios de dominio, entidades, migraciones, RBAC/auditoría, transacciones, codegen de entidades o tests de integración. Cero SQL crudo en src/.
---

# Loco.rs + SeaORM (Stellaria Academy)

## Versiones fijadas (no asumir otras APIs)

| Crate | Declarada | Resuelta | Uso |
|---|---|---|---|
| `loco-rs` | `1.3` (`default-features = false`) | **1.3.1** | features `auth`, `cli`, `with-db`, `db-postgres`, `cache_inmem`, `worker`, `compression`, `generators`, `mailer`; dev `testing-core` |
| `sea-orm` | `2.0` | **2.0.4** | `sqlx-postgres`, `runtime-tokio-rustls`, `macros` |
| `axum` | `0.8` | **0.8.9** | extractores HTTP |
| `tokio` | `1.45` | **1.54.1** | solo `rt-multi-thread` |
| `typst` / `typst-pdf` | `0.15` | **0.15.1** | boletines PDF en memoria |

Edición Rust 2024. `rust_decimal 1.43` para promedios EBRA (nunca `f64`).

## Principio rector: refactorización, no port literal

La reescritura a Loco fue una refactorización arquitectónica. El backend Axum
anterior no está en el árbol: se extrajeron sus reglas, no su código.

- **`src/controllers/`**: finos. Solo extraen HTTP/JWT, validan entrada,
  invocan el servicio y mapean la respuesta. **Cero lógica de negocio y cero
  consultas a BD**.
- **`src/services/<dominio>/`**: toda la lógica de negocio, transacciones,
  invariantes pedagógicos y validaciones. **No conocen extractores,
  `CurrentUser` de transporte ni códigos de estado HTTP**.
- **`src/models/`**: consultas y scopes encapsulados en SeaORM tipado.
- **`src/views/`**: DTOs explícitos de entrada/salida. Nunca serializar ni
  deserializar entidades SeaORM directamente en un endpoint.
- Módulos pequeños por caso de uso (p. ej. `grading/{access,evaluations,grades,
  term_results,preschool,calc}.rs`), no archivos monolíticos.

**Criterio de revisión:** si el controlador hace algo más que extraer → validar
→ invocar → mapear, si un servicio importa tipos HTTP, o si un endpoint toca
una entidad directamente, se reestructura antes del merge.

Rutas reales: `backend/src/models/_entities/` (generadas), `backend/src/views/`,
`backend/src/core/authz.rs`, `backend/src/services/audit.rs`,
`backend/migration/src/lib.rs`, `backend/tests/common/mod.rs`.

## Generar y cablear

```sh
cd backend
cargo loco generate <model|controller|migration|mailer|task|worker|...>
cargo loco routes
cargo loco doctor
```

Rust no tiene autoloading: el generador escribe el archivo **y** su cableado
(`mod`, rutas, registros). Añadir un archivo a mano produce el clásico
«el handler existe pero 404s».

## `AppContext`

Los handlers reciben `State(ctx): State<AppContext>`. Campos: `ctx.db`
(`DatabaseConnection`), `ctx.config` (tipado desde `config/<env>.yaml`),
`ctx.mailer`, `ctx.storage`, `ctx.cache`, `ctx.queue_provider`,
`ctx.shared_store` (`Arc<SharedStore>`, DI tipado) y `ctx.environment`.

Patrón real de caché por instancia: `school_profile` se puebla en
`Hooks::after_context` como `RwLock<Option<Arc<CachedSchoolProfile>>>` con logo
`Arc<[u8]>`; las escrituras refrescan la caché desde el modelo persistido tras
el commit. No consultar en cada petición.

## RBAC, auditoría y sesión

- `Role` (`director`, `coordinator`, `teacher`, `administrative`) se deriva de
  `employees.employee_type` y viaja en el claim `role` del JWT junto a `sub`,
  `username`, `email` y `employee_id`. `CurrentUser` los expone.
- Matriz en `src/core/authz.rs`: `Permission` + `PermissionMarker`; el espejo
  frontend vive en `frontend/src/app/core/auth/permissions.ts`.
- En controladores Axum se usa el extractor `RequirePermission<P>`, p. ej.
  `RequirePermission<AcademicCalendarManage>`. `403 forbidden` para permisos
  denegados; `SchoolProfileManage` es **exclusivo de `director`**.
- Las escrituras de dominio reciben `&AuditActor` (`AuditActor::new(user_id,
  employee_id)` en `src/services/audit.rs`), nunca `CurrentUser`.
- `CurrentUser::from_request_parts` bloquea con `403 password_change_required`
  toda petición autenticada si `users.must_change_password`, salvo la whitelist
  exacta `POST /auth/change-password` y `GET /auth/current`. El flag se resuelve
  en BD, no en el JWT.

## Transacciones y anti-solape

- Las reglas de exclusividad se validan **transaccionalmente en el servicio**
  con `FOR UPDATE` en orden fijo (año → curso → empleado). Nunca con
  `CREATE EXTENSION`, `EXCLUDE USING gist` ni columnas `daterange`/`int4range`.
- Solape de horarios: `existing.starts_at < new.ends_at AND existing.ends_at >
  new.starts_at`. Un bloque anual (`term_id IS NULL`) solapa con cualquier
  lapso; dos lapsos distintos no solapan entre sí.
- Códigos 409: `teacher_already_assigned_in_year`,
  `specialty_already_assigned_in_year`, `course_schedule_conflict`,
  `teacher_schedule_conflict`, `school_year_closed`, `academic_term_closed`.
- `schedule_slots` deriva `school_year_id` del curso y `teacher_employee_id` de
  la asignación `primary` activa; no se recibe `teacher_assignment_id`.

## Cero SQL crudo en `src/`

Usa builders SeaORM/sea-query: `Entity::find()`, `QueryFilter`, `QueryOrder`,
`PaginatorTrait`, `ConditionBuilder`, `TransactionTrait`. Las migraciones sí son
DDL explícito.

```rust
// bien: builder tipado
let course = courses::Entity::find_by_id(id).one(&db).await?;
let rows = grades::Entity::find()
    .filter(grades::Column::EnrollmentId.is_in(ids))
    .order_by_asc(grades::Column::CreatedAt)
    .all(&db)
    .await?;
```

Prohibido en repositorios/servicios: `sqlx::query*`, `Statement::from_string`,
`ORDER BY` concatenado y `format!` con SQL. UUID con `gen_random_uuid()` o en
Rust; case-insensitive con normalización en Rust + índices `LOWER(col)`.

## Esquema y codegen

- La migración es la fuente de verdad: `backend/migration/src/lib.rs` registra
  `m0001_baseline_schema` (21 tablas), `m0002_seed_academic_levels`,
  `m0003_users_username`, `m0004_course_team_and_subject_stages`,
  `m0005_school_profile`, `m0006_users_must_change_password` y
  `m0007_subject_name_snapshot`.
- `m0007` congela `course_subjects.subject_name_snapshot` al cerrar el año:
  los hechos históricos conservan el nombre aunque el catálogo se renombre.
- Regenerar con `cargo loco db entities`. `Cargo.toml` fija
  `compact_format = true` y `with_serde = "both"`: las entidades salen en
  `backend/src/models/_entities/` con `DeriveEntityModel`. **No editarlas a mano**.
- `cargo loco db migrate|reset|seed`; `cargo loco task seed` siembra el colegio
  demo (Directora: `director` / `Stellaria2026!`).

## Errores y reglas de calificación

- Forma: `{ "error": "<code>", "description": "<texto>" }` (`ErrorDetail` de
  Loco). Códigos estables; descripción en inglés, comentarios y logs en español.
- Escritura: año abierto (`school_year_closed`) y lapso abierto o `force_open`
  (`academic_term_closed`).
- Evaluaciones: `draft → published → closed | cancelled` (terminales). Sin
  pesos: `weight_percentage` es columna legacy. Borrar solo sin notas
  (`evaluation_has_grades`).
- Notas `student_evaluation_grades` append-only: corregir anula la vigente y
  crea otra con `supersedes_grade_id`; anular exige motivo y se excluye del
  denominador (nunca se usa `0`). Tipo exacto por régimen (EBRA o progreso).
- Cierre de lapso: Primaria por moda EBRA (desempate `E > B > R > A`);
  Preescolar persiste el `descriptive_summary` del docente.
- `TeacherScope`: escribir exige asignación activa; la guía solo lee con
  `via_homeroom_view = true`. Auxiliar y suplente no tienen acceso a `/grading`.

## Tests de integración

`backend/tests/` usa `TestApp::spawn()` (o `spawn_with_settings`) de
`tests/common/mod.rs`: crea una base efímera `test_<uuid>` desde la plantilla
`stellaria_test_template`, migrada una sola vez por proceso; `Drop` la borra.
No migrar ni truncar dentro del test. Requiere `TEST_ADMIN_DATABASE_URL` con
permiso `CREATEDB`. Peticiones con `loco_rs::testing::prelude::*` y
`app.server.get/post(...)`.

```rust
let app = TestApp::spawn().await;
let resp = app.server.get("/api/v1/health").await;
```

## Antes de terminar

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings   # unwrap_used = "deny"
cargo test
```

Antipatrones: `.unwrap()` (usar `.expect("mensaje")`), `tokio::spawn`,
`std::env::var` directo, entidades en respuestas, tipos HTTP en servicios, SQL
crudo y ediciones bajo `_entities/`.
