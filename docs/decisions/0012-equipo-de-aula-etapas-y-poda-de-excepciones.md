# ADR-0012: Etapas de materia en columnas, equipo de aula y poda de excepciones por curso

## Status

Accepted

## Date

2026-11-16

## Context

La Etapa 7 resolvió el alta de materias y el especialista del año sin tocar el
schema, pero dejó tres deudas:

1. El alcance de una materia se seguía codificando en `subjects.code` con
   sufijos `.PRE`/`.PRI`, lo que obligaba a un parser (`subject_scope.rs`) y a
   filtrar en memoria en `GET /subjects`.
2. El apagado de Bachillerato vivía en `m0002` (niveles activos) y en una
   normalización en memoria de `levels.rs`, de modo que la base y la API
   discrepasen.
3. La Regla A (un Docente Guía por año) solo se validaba en el servicio; dos
   escrituras concurrentes podían saltársela. Además, el curso solo distinguía
   Guía y Especialista, sin Auxiliar ni Suplente.
4. `course-detail` permitía excepciones manuales por curso (prender/apagar
   materias, editar horas, borrar materias) con `propagate_to_siblings`, lo que
   reintroducía el trabajo manual y divergencias entre secciones.

La restricción de cero migraciones de la Etapa 7 se levanta aquí porque la
integridad de estos invariantes sí se puede expresar en PostgreSQL.

## Decision

1. **`m0004_course_team_and_subject_stages`** (no se toca `m0001`–`m0003`):
   - `subjects.applies_to_preschool` (`false` por defecto) y
     `subjects.applies_to_primary` (`true` por defecto). El backfill deriva los
     flags de `.PRE`/`.PRI`, marca las materias globales sin token como
     `true/true` y las exclusivas `BAC*` como `false/false` (inertes hasta
     reactivar Bachillerato). `code` se limpia a su mnemónico con sufijo
     numérico determinista ante colisión.
   - `UPDATE academic_levels SET is_active = false WHERE stage = 'high_school'`
     en la migración; `levels.rs` deja de normalizar en memoria y conserva los
     candados `409 high_school_stage_disabled`.
   - `courses.assistant_teacher_id` y `courses.substitute_teacher_id`
     (`REFERENCES employees(id) ON DELETE RESTRICT`), más los índices únicos
     parciales `ux_courses_one_{homeroom,assistant,substitute}_per_year` sobre
     `(school_year_id, <col>)` con `deleted_at IS NULL`.
2. **Equipo de aula sin acceso a notas.** Guía, Auxiliar y Suplente se eligen
   en el alta/edición del curso y se muestran en su ficha. Auxiliar y Suplente
   **no** crean filas en `teacher_assignments`: no aparecen en `my-scope`,
   gradebook ni evaluaciones. Guía, Auxiliar, Suplente y Especialista son
   mutuamente excluyentes por docente en el mismo año; la validación es
   transaccional con `lock_school_year` y los índices únicos son la última
   defensa. Las violaciones se mapean a `409 teacher_already_assigned_in_year`.
3. **Etapas en columnas, no en el código.** Se elimina `subject_scope.rs`. La
   API expone `applies_to_preschool`/`applies_to_primary` en
   `SubjectResponse`, `CreateSubjectRequest` y `UpdateSubjectRequest`; el
   `code` es un mnemónico limpio y rechaza puntos. `GET /subjects?stage=` filtra
   en SQL; `high_school` responde `400 validation_error`.
4. **Sin excepciones por curso.** Se retira `propagate_to_siblings` de los DTOs
   y servicios de `course_subjects`. `course-detail` es una vista de solo
   lectura (materia, tipo y docente responsable, con enlace a
   `/enrollment/teacher-assignments`). El pensum se gobierna por materia y
   etapa; los endpoints `POST/PATCH/DELETE /courses/{id}/subjects` permanecen
   como API administrativa.

## Alternatives considered

### Mantener el alcance en `subjects.code`

- Advantages: ninguna migración; menos cambios.
- Disadvantages: parser propio, filtrado en memoria, códigos frágiles y una
  segunda fuente de verdad frente a la UI.
- Reason not chosen: el schema puede expresar el invariante directamente.

### Índices únicos para la exclusividad cruzada

- Advantages: la base sería la última defensa de todas las reglas.
- Disadvantages: la exclusividad Guía/Auxiliar/Suplente/Especialista cruza
  columnas y tablas; requeriría `btree_gist`/`EXCLUDE` (prohibidos por AGENTS).
- Reason not chosen: los índices por columna cubren los duplicados del mismo
  cargo y el servicio cubre la exclusividad cruzada.

### Tabla `course_team`

- Advantages: modelaría los roles explícitamente.
- Disadvantages: migración mayor, joins adicionales y dos fuentes para el
  mismo dato que ya vive en `courses`.
- Reason not chosen: tres columnas opcionales cubren el caso sin sobreingeniería.

### Mantener los modales de pensum en `course-detail`

- Advantages: permite excepciones puntuales.
- Disadvantages: cada excepción rompe la promesa de que un curso usa el pensum
  de su etapa y reintroduce `propagate_to_siblings` y sus carreras.
- Reason not chosen: el objetivo de la etapa es eliminar el trabajo manual.

## Consequences

### Positive

- La base impide dos Guías/Auxiliares/Suplentes del mismo docente en un año,
  incluso bajo concurrencia.
- Materias y filtros son consultas SQL simples; la UI no interpreta códigos.
- Bachillerato está apagado de forma consistente en base, servicio y UI.
- Un curso no puede quedar desalineado de su pensum por ediciones manuales.

### Negative

- `SubjectResponse` deja de exponer `scope`: es un cambio de contrato que exige
  actualizar clientes en el mismo despliegue.
- La limpieza de `subjects.code` es irreversible; el `down` solo retira las
  columnas y restaura el estado previo de los niveles.
- Los índices únicos pueden fallar en bases con datos históricos sucios; la
  migración conserva la asignación más antigua y libera las demás antes de
  crearlos.
- Auxiliar y Suplente no tienen acceso a notas por diseño; cualquier necesidad
  futura de escritura exige un rol nuevo y una decisión explícita.

### Risks and mitigations

- Riesgo: carreras al fijar dos cargos del mismo docente en un año.
  Mitigación: `lock_school_year` + validación contra los tres slots y la
  especialidad + índices únicos parciales.
- Riesgo: materias históricas con códigos duplicados al limpiar.
  Mitigación: sufijo numérico determinista ordenado por `created_at, id`.
- Riesgo: clientes que aún envían `preschool`/`primary`.
  Mitigación: los campos se ignoran y `applies_to_primary` queda en `true`; la
  UI se actualizó en la misma rama.

## Implementation notes

- Migración: `backend/migration/src/m0004_course_team_and_subject_stages.rs`.
- Servicios: `services/enrollments/{subjects,courses,course_subjects,specialists}.rs`.
- Vistas: `views/enrollments.rs` (sin `SubjectScopeResponse`).
- Frontend: `utils/subject-stages.ts`; `course-detail` de solo lectura.
- Seed: `DOC-006` (Auxiliar) y `DOC-007` (Suplente) en 4.º Grado A.

## References

- ADR-0006 (secciones y pensum heredado), ADR-0007 (alcance por `code`,
  enmendado), ADR-0008 (Bachillerato apagado, enmendado), ADR-0011 (modelo
  SAGAC).
- `AGENTS.md` §Convenciones, Etapas 6–8.
- `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md` §2 y §Matrícula.
