# Base de datos de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-06-29 |
| Última revisión manual | 2026-06-29 |
| Motor | PostgreSQL |
| Modelo de despliegue | Una base de datos por institución |

## Alcance

Este documento es el índice mantenido del diseño de datos. Resume dominios,
tipos, relaciones, invariantes y reglas de evolución sin reproducir el DDL.

Fuentes de verdad, en orden:

1. [`migration/src/`](../migration/src/): esquema ejecutable.
2. [`src/entities/`](../src/entities/): representación SeaORM generada desde el
   esquema aplicado.
3. Este documento: índice y convenciones.
4. [`docs/legacy/educore_schema_explicacion.md`](../../docs/legacy/educore_schema_explicacion.md) y
   [`docs/legacy/educore_schema_redisenado.sql`](../../docs/legacy/educore_schema_redisenado.sql):
   intención histórica, conservada solo como referencia de auditoría.

Si existe contradicción, prevalecen las migraciones. El inventario siguiente no
debe usarse para reconstruir el esquema.

## Decisiones actuales

- PostgreSQL es la autoridad final para integridad referencial, unicidad,
  rangos y conflictos bajo concurrencia.
- Cada instalación atiende una institución y utiliza una base independiente.
- Las entidades de negocio usan UUIDv4 generados con `gen_random_uuid()`.
- Los estados estables usan enums nativos de PostgreSQL.
- Los timestamps de sistema usan `timestamptz`; las fechas académicas usan
  `date`.
- El borrado lógico usa `deleted_at` donde el historial debe preservarse.
- Las notas se corrigen de forma append-only.
- No se usan triggers para reglas de negocio. Sí existe un trigger técnico
  compartido que mantiene `updated_at`.

Cambiar UUIDv4 por UUIDv7 o sustituir enums por tablas catálogo/columnas con
`CHECK` requiere un ADR. Las skills genéricas no sustituyen esa decisión.

## Extensiones

| Extensión | Uso |
|---|---|
| `pgcrypto` | Históricamente proporcionó `gen_random_uuid()`; desde PG 13 es built-in (no requiere extensión). |
| `citext` | Ya no se usa — email se normaliza a minúsculas en la app y se almacena como `text`. |
| `btree_gist` | Permite combinar igualdad y solapamiento en restricciones GiST. |

Las extensiones se crean en la migración inicial. El entorno PostgreSQL debe
permitir instalarlas antes del arranque funcional.

## Enums

El archivo generado
[`sea_orm_active_enums.rs`](../src/entities/sea_orm_active_enums.rs) representa
los 11 enums actuales.

| Tipo Rust / PostgreSQL | Valores |
|---|---|
| `AcademicStage` / `academic_stage` | `preschool`, `primary`, `high_school` (etapas oficiales VE) |
| `DocumentType` / `document_type` | `V`, `E`, `P` |
| `EmployeeType` / `employee_type` | `teacher`, `administrative`, `director`, `coordinator`, `staff`, `other` |
| `EnrollmentStatus` / `enrollment_status` | `active`, `withdrawn`, `transferred`, `promoted`, `repeating`, `graduated`, `cancelled` |
| `EvaluationStatus` / `evaluation_status` | `draft`, `published`, `closed`, `cancelled` |
| `GenderType` / `gender_type` | `male`, `female`, `other`, `unspecified` |
| `GradingScaleType` / `grading_scale_type` | `quantitative_1_20`, `qualitative_letters_a_e`, `qualitative_descriptive_ebra` |
| `QualitativeGradeType` / `qualitative_grade_type` | `E`, `B`, `R`, `A`, `C`, `D` |
| `TeacherAssignmentRole` / `teacher_assignment_role` | `primary`, `co_teacher`, `assistant`, `substitute` |
| `TeacherAssignmentStatus` / `teacher_assignment_status` | `active`, `inactive` |
| `UserStatus` / `user_status` | `active`, `inactive`, `blocked` |

Agregar, retirar o renombrar un valor exige una migración y regeneración de
entidades. Debe revisarse su compatibilidad con datos existentes y DTOs.

## Catálogo por dominio

### Identidad

| Tabla | Responsabilidad | Relaciones e invariantes principales |
|---|---|---|
| `people` | Identidad personal compartida. | Documento opcional como par tipo/número; unicidad parcial entre registros activos; email `text` normalizado a minúsculas. |
| `employees` | Perfil laboral de una persona. | Relación uno a uno con `people`; código único entre activos; fechas laborales coherentes; `employee_type` incluye `staff` y `other`. |
| `users` | Credenciales y estado de cuenta. | Asociación opcional y única con empleado; correo `text` único normalizado; exige password hash o sujeto externo. |
| `students` | Perfil estudiantil de una persona. | Relación uno a uno con `people`; código único entre activos; fechas de ingreso/egreso coherentes. |
| `guardians` | Perfil de representante. | Relación uno a uno con `people`. |
| `student_guardians` | Relación estudiante–representante. | Par único; como máximo un representante principal por estudiante. |

El modelo todavía no vincula una cuenta directamente con `students`,
`guardians` o `people`. Es una decisión bloqueante para acceso de estudiantes y
representantes.

### Directorio

El módulo `directory` opera sobre las tablas compartidas de identidad
(`people`, `employees`, `students`, `guardians`, `student_guardians`). No añade
tablas propias, pero centraliza su creación y consulta. El borrado lógico usa
`deleted_at` en todas las tablas de perfil; `student_guardians` se elimina
físicamente.

### Calendario académico

Reglas del sistema educativo venezolano aplicadas — ver
[`docs/decisions/0007-academic-calendar-venezuelan-rules.md`](../../docs/decisions/0007-academic-calendar-venezuelan-rules.md).

| Tabla | Responsabilidad | Relaciones e invariantes principales |
|---|---|---|
| `school_years` | Periodos escolares. | Fechas válidas (`end_date >= start_date`), rangos sin solapamiento entre años activos y un solo año vigente; actual y archivado son excluyentes. `code` y `name` se generan en el servicio a partir de `year_start`. |
| `academic_terms` | Lapsos dentro de un año. | Número 1–3 (siempre tres lapsos oficiales VE); unicidad `(school_year_id, term_number)`; rangos sin solapamiento dentro del mismo año. Columna `is_default` distingue los 3 lapsos auto-creados de los añadidos manualmente. |
| `academic_levels` | Niveles o grados académicos canónicos. | UNIQUE `(stage, level_number)`, no sobre `level_number` solo; `stage ∈ {preschool, primary, high_school}`; columnas adicionales `is_active` (override institucional) y `stage_order` (orden pedagógico). Sembradas canónicamente por la migración `m20260808_120000_venezuelan_academic_calendar` (3 + 6 + 5 = 14 filas). |

### Oferta académica y matrícula

| Tabla | Responsabilidad | Relaciones e invariantes principales |
|---|---|---|
| `subjects` | Catálogo global de materias. | Código y nombre únicos entre activos; orden de reporte no negativo. |
| `courses` | Curso o sección para un año y nivel. | Consistencia con año escolar; capacidad positiva; sección única por año/nivel. |
| `course_subjects` | Materia impartida en un curso. | Une curso y materia; una asignación activa por par; horas y orden no negativos. |
| `teacher_assignments` | Asignación docente a una materia de curso. | Consistencia empleado/materia; carga 0–100; un docente principal activo. El enum `teacher_assignment_role` describe la responsabilidad del docente sobre esa `course_subject` (`primary`/`co_teacher`/`assistant`/`substitute`), **no** la distinción guía/especialista del curso. La distinción guía vs especialista se materializa de forma explícita en la columna `courses.homeroom_teacher_id` (D3-bis de ADR-0010); cualquier docente con asignaciones activas que no figure como `homeroom_teacher_id` del curso es especialista por defecto. Ver ADR-0009 (D4–D7) y ADR-0010 (D3-bis, D5-bis). |
| `enrollments` | Matrícula anual de estudiante en curso. | FK compuesta curso/año; retiro exige fecha; una matrícula vigente por estudiante/año. |
| `classrooms` | Espacios físicos usados en horarios. | Código único; capacidad positiva cuando existe. |

### Evaluación, horarios y auditoría

| Tabla | Responsabilidad | Relaciones e invariantes principales |
|---|---|---|
| `evaluations` | Evaluaciones de una materia y lapso. | Consistencia con asignación docente; número único por materia/lapso; peso individual 0–100. |
| `student_evaluation_grades` | Historial inmutable de notas. | Una nota vigente por matrícula/evaluación; nota cuantitativa o cualitativa; anulación completa y cadena de reemplazo. |
| `term_subject_results` | Resultado final de materia por lapso. | Un resultado por matrícula/materia/lapso; valor cuantitativo o cualitativo. |
| `schedule_slots` | Bloques horarios. | Consistencia curso/materia/docente/lapso; día y horas válidos; sin solapes. |
| `academic_audit_logs` | Trazabilidad de cambios académicos. | Actor opcional, entidad y acción obligatorias, datos anterior/posterior en JSONB. |

## Invariantes de alto valor

### Consistencia compuesta

Las FK compuestas impiden asociaciones válidas por separado pero incoherentes
en conjunto:

- matrícula con curso de otro año escolar;
- evaluación con asignación de otra materia de curso;
- nota con evaluación de otra materia;
- horario con materia, asignación o lapso ajenos al curso/año.

No deben reemplazarse por validación exclusiva en servicios.

### Rangos y horarios

`school_years` y `academic_terms` usan columnas `daterange` generadas y
restricciones GiST para impedir solapamientos.

`schedule_slots` genera un `int4range` de minutos y aplica tres restricciones
`EXCLUDE USING gist` para evitar solapes simultáneos de:

- curso o sección;
- docente;
- aula.

Estas restricciones son la protección final bajo concurrencia. Los servicios
pueden validar antes para mejorar el mensaje, pero deben traducir el conflicto
devuelto por PostgreSQL.

### Evaluaciones y notas

- `weight_percentage` acepta `NULL` o un valor entre 0 y 100.
- La suma de pesos por materia/lapso no está garantizada por una restricción
  declarativa; corresponde al servicio o a una decisión futura.
- Solo puede existir una nota no anulada por matrícula/evaluación.
- Corregir una nota anula la vigente y crea una nueva fila con
  `supersedes_grade_id`; no se sobrescribe el historial.
- El constraint `chk_grades_void_data` exige que `voided_at` y `void_reason`
  sean ambos `NOT NULL` o ambos `NULL`. `voided_by_employee_id` es opcional y
  se completa con el actor del JWT en una fase posterior. Esta relajación se
  introdujo en la migración D15 para que la anulación via `DELETE` (que
  recibe solo `reason` del cliente) no falle con 500.

### Borrado lógico

Los índices parciales ignoran filas con `deleted_at` cuando la unicidad aplica
solo a registros activos. Los repositorios deben filtrar registros eliminados
de forma explícita y consistente.

## Migraciones aplicadas

| Migración | Código | Resumen |
|---|---|---|
| `m20260531_220000_create_schema` | — | Esquema inicial: extensiones, enums, todas las tablas, FKs, restricciones de unicidad y GiST, trigger de `updated_at`. |
| `m20260628_100000_add_integrity_and_index_constraints` | D11–D14 | Cierra las decisiones D11 (FK compuestas y parciales), D12 (coherencia `enrollments` ↔ `school_years` y `academic_terms`), D13 (índices covering y unicidad parcial) y D14 (GIN sobre `before_data` de auditoría). |
| `m20260630_120000_relax_grades_void_constraint` | D15 | Relaja `chk_grades_void_data` para que `voided_by_employee_id` pueda ser `NULL`; exige solo que `voided_at` y `void_reason` vayan juntos. Habilita la anulación via `DELETE` con cuerpo `{reason}` del cliente. |
| `m20260808_120000_venezuelan_academic_calendar` | ADR-0007 | Aplica las reglas VE al calendario académico: truncate + recambio de los enums `academic_stage` (3 valores oficiales) y `grading_scale_type` (2 oficiales + 1 práctica), CHECK `term_number ∈ 1..=3`, columnas `is_default` (lapsos) y `is_active`/`stage_order` (niveles), y sembrado canónico de 14 niveles académicos. La app estaba en desarrollo — la migración es destructiva por acuerdo documentado en el ADR. |
| `m20260812_032213_add_created_at_pagination_indexes` | — | Cierra el riesgo de `sqlx::query::slow statement` por ordenación sobre `created_at` (y `graded_at` / `calculated_at`) en listados paginados: añade 14 índices parciales `(created_at DESC, id DESC) WHERE deleted_at IS NULL` (o predicado equivalente) sobre `enrollments`, `people`, `employees`, `students`, `guardians`, `subjects`, `courses`, `course_subjects`, `teacher_assignments`, `classrooms`, `users` (sin predicado, usa `status`), `evaluations`, `student_evaluation_grades` y `term_subject_results`. Cada índice cubre tanto el camino sin filtros (Index Only Scan + LIMIT) como el cursor de paginación `(created_at, id) < ($1, $2)` (range scan). No añade ni quita tablas — solo `CREATE INDEX`. |

Cada nueva migración se nombra con la fecha UTC de creación
(`YYYYMMDD_HHMMSS`) y un slug descriptivo. Las entidades generadas se
regeneran después de aplicar el esquema actualizado.

## Índices relevantes

La migración inicial define índices de unicidad y acceso por dominio. La
migración `m20260628_100000_add_integrity_and_index_constraints.rs` añade o
refuerza:

| Grupo | Índices |
|---|---|
| FK faltantes | Representante, asignación/creador de evaluación, materia y calificadores de nota, cierre de resultados, lapso/materia/asignación de horario. |
| Covering | Nota vigente incluye valores y fecha; matrícula vigente incluye curso y fecha; búsqueda de personas incluye documento y correo. |
| Unicidad parcial | Una nota vigente; una matrícula actual por estudiante/año. |
| JSONB | GIN sobre `before_data`; la migración inicial ya incluye GIN sobre `after_data`. |
| Paginación por `created_at` (Iteración 12b) | Parciales `(created_at DESC, id DESC) WHERE deleted_at IS NULL` sobre `enrollments`, `people`, `employees`, `students`, `guardians`, `subjects`, `courses`, `course_subjects`, `teacher_assignments`, `classrooms`, `evaluations`. `users` lleva el mismo índice pleno (sin predicado: usa `status`, no `deleted_at`). `student_evaluation_grades` y `term_subject_results` ordenan por `graded_at` y `calculated_at` respectivamente — sus índices parciales reflejan esos nombres de columna y los predicados `WHERE voided_at IS NULL` / `WHERE closed_at IS NULL`. Cubren el Index Only Scan del `ORDER BY` y el range scan del cursor `(ts, id) < ($1, $2)`. |

Un índice nuevo requiere un patrón de consulta demostrado. Revisar el plan con
`EXPLAIN`; usar `EXPLAIN ANALYZE` solo sabiendo que ejecuta la consulta. Para
sentencias con efectos, envolver el análisis en una transacción y revertirla.
No eliminar índices únicamente porque las estadísticas recientes indiquen poco
uso.

## Triggers

No existen triggers para reglas de negocio. La migración inicial sí crea
`update_updated_at_column()` y un trigger `BEFORE UPDATE` para mantener
`updated_at` en las tablas que poseen esa columna.

Una nueva regla de negocio debe preferir, en orden:

1. constraint declarativa;
2. transacción y validación de servicio;
3. trigger únicamente mediante decisión documentada cuando las anteriores no
   puedan garantizar la invariante.

## SeaORM

- `src/entities/` es código generado: no editar manualmente.
- Todo cambio inicia con una nueva migración.
- Después de aplicar el esquema actualizado, regenerar entidades y revisar el
  diff antes de confirmar.
- El procedimiento exacto y versión del generador deben quedar fijados antes
  de automatizar la regeneración.
- Los tipos PostgreSQL no representados correctamente por SeaORM pueden exigir
  SQL o expresiones explícitas, con el motivo documentado.

### Particularidad de `users.email`

`users.email` y `people.email` son `text` normal. La app normaliza a minúsculas
en todos los puntos de entrada. El índice funcional `ux_users_email_lower` garantiza
la unicidad case-insensitive a nivel de schema.

## Convenciones de consulta

### Evitar N+1

No ejecutar una consulta por elemento de una colección. Usar eager loading
según la cardinalidad:

- `find_also_related` para una relación uno a uno;
- `find_with_related` o Entity Loader para colecciones;
- carga por lotes cuando un join no sea adecuado.

Revisar el número de consultas y añadir una prueba de regresión en caminos
relevantes.

### Paginación

Usar cursor estable, con desempate único, para colecciones grandes como
matrículas, notas y auditoría. Evitar `OFFSET` profundo. El cursor debe fijar un
orden determinista, por ejemplo timestamp más UUID.

### Proyección

Evitar `SELECT *` en caminos calientes. Seleccionar solo columnas necesarias o
usar partial models cuando reduzca transferencia y permita índices covering.

### Análisis

Usar `EXPLAIN (ANALYZE, BUFFERS)` ante consultas lentas o antes de justificar un
índice. Ejecutarlo con datos representativos y considerar estadísticas
actualizadas.

Referencias:

- [SeaORM: selección, eager loading y cursor](https://www.sea-ql.org/SeaORM/docs/basic-crud/select/)
- [SeaORM: Entity Loader](https://www.sea-ql.org/SeaORM/docs/relation/entity-loader/)
- [PostgreSQL: `EXPLAIN`](https://www.postgresql.org/docs/current/using-explain.html)

## Evolución y migraciones

- La migración es la fuente de verdad.
- Cada cambio usa un archivo nuevo; no se reescribe una migración aplicada.
- Las entidades generadas se actualizan después del esquema.
- Toda migración se prueba desde una base vacía y desde la versión anterior.
- Los cambios con datos separan alteración, backfill y restricción cuando sea
  necesario.
- Las migraciones deben documentar precondiciones, impacto de locks y plan de
  recuperación cuando exista riesgo.

Antes del primer release se permiten `down`, `fresh` y `reset` en entornos de
desarrollo. Después del primer release:

- los `down` destructivos quedan prohibidos por defecto;
- `down`, `fresh` o `reset` requieren aprobación explícita;
- debe existir backup previo y restauración probada;
- el procedimiento de recuperación debe estar documentado.

El mecanismo de enforcement —CI, flag del migrador o runbook— sigue abierto.
Los comandos permanecen documentados únicamente en
[`migration/README.md`](../migration/README.md) y
[`../../AGENTS.md`](../../AGENTS.md).

## Respaldo y recuperación

La aplicación no realiza backups. El operador de PostgreSQL es responsable de:

- respaldo coherente;
- cifrado y control de acceso;
- supervisión del último backup válido;
- definición de RPO, RTO y retención;
- pruebas periódicas de restauración;
- PITR si los objetivos lo requieren.

Comandos, herramientas, retención y procedimientos pertenecerán a
`DEPLOYMENT.md` o a un runbook específico.

## Riesgos

| Riesgo | Severidad | Estado | Acción |
|---|---|---|---|
| Rollback destructivo sin backup | Alta | Abierto | Aplicar aprobación y recuperación obligatorias después del release. |
| Restauración nunca probada | Alta | Abierto | Definir runbook y ejecutar pruebas periódicas. |
| Migraciones sin pruebas automatizadas | Alta | Abierto | Probar base vacía, upgrade y restricciones críticas. |
| Crecimiento append-only de notas y auditoría | Media | Abierto | Medir volumen y definir retención/archivo sin destruir trazabilidad requerida. |
| Índices sin carga representativa | Media | Abierto | Validar con métricas y `EXPLAIN ANALYZE`. |
| Fragmentación por UUIDv4 | Baja | Aceptado | Medir; evaluar UUIDv7 solo mediante ADR. |

## Decisiones confirmadas

- Este documento es un índice; no duplica el DDL.
- PostgreSQL y las migraciones son la fuente de verdad.
- UUIDv4 y enums nativos se mantienen hasta un ADR contrario.
- No se editan entidades generadas.
- Sin triggers de negocio; el trigger técnico de `updated_at` se conserva.
- Paginación por cursor, proyección explícita y prevención de N+1.
- Los procedimientos de backup/restore se documentarán fuera de este archivo.
- Tras el primer release se restringen operaciones destructivas.

## Decisiones abiertas

- Destino final de los documentos históricos de esquema.
- Enforcement de la política de migraciones destructivas.
- Procedimiento y versión fijada para regenerar entidades.
- RPO, RTO, retención, PITR y herramientas de respaldo.
- Política de archivo para tablas append-only.

## Pendientes

- Crear pruebas de migración.
- Crear runbook de backup y restauración.
- Validar índices con carga representativa.
- Resolver el vínculo de cuentas con estudiantes y representantes.
