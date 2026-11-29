---
name: stellaria-domain
description: Reglas de negocio de Stellaria Academy (Educación Inicial y Primaria, EBRA, progresión, snapshots históricos, códigos 409 y boletines). Usar antes de cambiar servicios de dominio, contratos HTTP, flujos de matrícula/calificación o al buscar el ADR que explica una decisión. No sustituye a docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md.
---

# Dominio escolar (índice operativo)

**Fuente de verdad:** `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md`.
Esta skill es un índice corto para no recargar `AGENTS.md`; ante duda, manda el
documento y los ADRs de `docs/decisions/`.

## Alcance cerrado

- Solo **Preescolar** y **Primaria** (ADR-0021). Bachillerato sigue sembrado e
  inactivo en la BD: `GET /academic-levels` filtra `high_school` en SQL, su
  detalle responde `404` y un nivel inactivo responde `409
  academic_level_inactive`. No reintroducir la escala 1–20, pesos de evaluación
  ni reparación anual.
- **No escala numérica**: en Primaria se usa EBRA (`E`, `B`, `R`, `A`) y en
  Preescolar progreso descriptivo. `weight_percentage` es columna legacy sin uso.

## Estructura académica

- `grading_regime` **se deriva** de `academic_level.stage`; nunca se elige en un
  formulario.
- **Equipo de aula**: guía (`homeroom_teacher_id`), auxiliar y suplente. Los
  tres son mutuamente excluyentes por docente y año junto con la especialidad.
  Auxiliar y suplente **no** generan `teacher_assignments` ni acceso a
  `/grading`.
- **Materias**: `applies_to_preschool` / `applies_to_primary` (al menos una).
  La UI ya no escribe `code`: el backend compone un mnemónico limpio del nombre
  con sufijo numérico ante colisión. Crear una materia propaga a los
  `course_subjects` de los cursos activos de años no cerrados que matcheen sus
  etapas; ampliar etapas en `PATCH` enlaza los cursos nuevos.
- **Especialista del año**: vista sobre `teacher_assignments`
  (`role='primary'`, `status='active'`) en todos los cursos del año, sin tablas
  nuevas. Un docente ocupa un solo cargo del equipo o una sola especialidad;
  una materia de especialidad admite un único titular por año.
- **Secciones**: las numera el servicio dentro de la transacción (no se recibe
  ni se edita). Primera `U` (Única); al crear la segunda, `U` pasa a `A` y nace
  `B`; las siguientes toman la primera letra libre de `A`–`T`/`V`–`Z` (la `U`
  está reservada); agotamiento → `409 course_max_sections_reached`. Al borrar,
  la última viva vuelve a `U`. La sección nueva **hereda** el pensum de la
  hermana más completa del año o del mismo nivel del año anterior; si no hay
  fuente, se puebla con el catálogo activo de su etapa.
- **Horarios**: `schedule_slots` derivan año del curso y docente de la
  asignación `primary` activa. En Preescolar/Primaria el bloque es anual
  (`term_id = null`). Anti-solape transaccional con `FOR UPDATE`, orden fijo.

## Evaluación y calificación

- Escritura: año abierto y lapso abierto (o `force_open`).
- Evaluaciones `draft → published → closed | cancelled` (terminales, sin
  reapertura); `evaluation_number` y `created_by` los deriva el servicio.
- Notas append-only: corregir anula la vigente (`supersedes_grade_id`); anular
  exige motivo y la nota anulada **se excluye del denominador** (nunca `0`).
- Cierre de lapso: Primaria sintetiza EBRA por moda (desempate `E > B > R >
  A`) y hace upsert de `student_term_results` en la misma transacción; sin notas
  válidas se borra la fila. Preescolar persiste `descriptive_summary`. El cierre
  administrativo del lapso (`is_open: false`) calcula lo pendiente.
- Cierre anual: `A..=D → passed`, `E → failed`; umbrales sobre la media
  `E=4, B=3, R=2, A=1`: `>=3.50 A`, `>=2.75 B`, `>=2.00 C`, `>=1.25 D`, resto
  `E`. Preescolar cierra descriptivo por lote con estado `promoted`.
- `TeacherScope`: escribir exige asignación activa; la guía solo lee con
  `via_homeroom_view = true`. El boletín lo leen roles globales y el docente
  **guía**; especialistas, auxiliares y suplentes reciben `403`.
- Promedios con `rust_decimal` y half-up a 2 decimales, nunca `f64`.

## Snapshots históricos y auditoría

- Al cerrar el año, `m0007_subject_name_snapshot` congela
  `course_subjects.subject_name_snapshot`: el hecho histórico conserva el
  nombre vigente aunque el catálogo se renombre después
  (`models/course_subjects.rs` prefiere el snapshot). **No reescribir snapshots**.
- Las escrituras de dominio registran `AuditActor` y eventos con actor
  (`actor_user_id` / `actor_employee_id`), acción y snapshots consultables en
  `services/audit.rs`.

## Boletines PDF — plantilla intocable

- Motor `typst` + `typst-pdf` **0.15.1** en memoria (sin subprocesos ni
  `lopdf`), `World` determinista con
  `backend/assets/templates/boletin.typ` y fuentes Carlito embebidas. Los datos
  llegan como `/data.json`.
- **`backend/assets/templates/boletin.typ` es intocable** salvo petición
  explícita y dedicada: es el contrato de maquetación de los boletines.
- Endpoints: `GET /enrollments/{id}/report-card/pdf?term_id=` y
  `GET /courses/{id}/report-cards/pdf?term_id=`. Lote en una pasada con
  `#pagebreak(weak: true)`, ordenado por apellidos; sin matrículas activas →
  `409 course_no_active_enrollments`.

## Códigos 409 clave

`school_year_closed`, `academic_term_closed`, `academic_level_inactive`,
`employee_not_active`, `employee_not_eligible_for_teaching`,
`subject_code_taken`, `subject_name_taken`,
`course_year_level_section_taken`, `course_max_sections_reached`,
`course_capacity_exceeded`, `course_capacity_below_current`,
`course_subject_already_in_course`, `teacher_assignment_multiple_primary`,
`teacher_assignment_duplicate`, `teacher_already_assigned_in_year`,
`specialty_already_assigned_in_year`, `subject_not_specialty`,
`student_already_enrolled_in_year`, `student_already_enrolled_in_course`,
`enrollment_invalid_status_transition`, `course_no_active_enrollments`,
`evaluation_has_grades`, `grade_regime_mismatch`, `grade_already_voided`,
`enrollment_not_active`, `report_card_incomplete`.

Además: `403 password_change_required`, `403 forbidden` (fuera de `TeacherScope`),
`400 invalid_current_password`, `400 cannot_reset_own_password`.

## Índice de ADRs (hasta ADR-0027)

| ADR | Tema |
|---|---|
| 0001 | Alias de acceso `users.username` y login por `identifier` |
| 0002 | Cierre de la reescritura: Loco, auditoría transaccional, servidor único |
| 0003 | Administración de cuentas y fechas opcionales |
| 0004 | Summaries legibles en matrícula y horarios |
| 0005 | Summaries legibles y detalle por id en calificaciones |
| 0006 | Secciones automáticas y pensum heredado |
| 0007 | Alcance de materias por etapa y año en `subjects.code` |
| 0008 | Apagado de Bachillerato |
| 0011 | Modelo SAGAC: pensum automático y exclusividad docente por año |
| 0012 | Etapas en columnas, equipo de aula y poda de excepciones |
| 0013 | Vista docente real y flujo unificado de evaluación |
| 0014 | Pulido de UX docente y consolidación automática de lapso |
| 0015 | Boletines PDF con Typst embebido |
| 0016 | Identidad del plantel configurable con caché |
| 0017 | Empaquetado Docker ultraligero |
| 0018 | Directorio con búsqueda en servidor y altas atómicas |
| 0019 | Clave temporal y cambio obligatorio |
| 0020 | Gobernanza estricta de roles y auditoría de notas |
| 0021 | Alcance Preescolar/Primaria y calificaciones consolidadas |
| 0022 | Retiro de aulas y simplificación de horarios |
| 0023 | Lote de boletines PDF acotado y paginado |
| 0024 | Fechas, máscaras y formato canónico de documento/teléfono |
| 0025 | Cierre seguro de año, progresión y promoción en lote |
| 0026 | Clonación de estructura por año escolar |
| 0027 | Promoción masiva de año y rediseño UX de Matrículas |

ADR-0009, 0010, 0028+ no existen: no inventarlos. ADR-0008 y 0012 son
históricos del apagado de Bachillerato; no los revivir.
