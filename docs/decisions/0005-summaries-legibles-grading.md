# ADR-0005: Summaries legibles y detalle por id en calificaciones

## Status

Accepted

## Date

2026-11-15

## Context

La Etapa 4 del rediseño UI/UX exigía eliminar los UUIDs crudos de `/grading` y
hacer fiables las pantallas de detalle. El contrato HTTP de calificaciones tenía
tres problemas verificados:

- `GradeResponse`, `TermResultResponse` y `AnnualResultSummary` solo exponían
  `enrollment_id` y `course_subject_id`; la UI no podía mostrar al estudiante,
  la materia ni el curso sin resolver UUIDs por su cuenta.
- `grade-detail` y `term-result-detail` buscaban su fila dentro de **una** página
  de 50 resultados filtrada por tres query params. Un deep link viejo o un curso
  con más de 50 notas producía un falso «no encontrada».
- El modal «Corregir nota» pedía un motivo que nunca viajaba al backend: la fila
  sustituida se anulaba con el texto fijo `Superseded by a newer grade` y no se
  escribía ninguna traza en `academic_audit_logs`.

Resolver los nombres en el frontend era inviable para el rol `teacher` (no tiene
`employee.read` y `GET /employees` responde `403`) y habría introducido una
petición por entidad. El esquema ya contiene toda la información
(`enrollments.student_id`, `students.person_id`, `course_subjects.subject_id`,
`courses.academic_level_id`, `academic_levels.grading_regime`): no se requiere
migración.

## Decision

1. **Enriquecer las respuestas de forma aditiva** (ningún campo existente cambia
   de nombre ni de tipo):
   - `GradeResponse`: `student` (`EnrollmentStudentSummary`), `subject_name`,
     `grading_regime`, `course` (`EnrollmentCourseSummary`) y `term`
     (`TermEvaluationSummary`).
   - `TermResultResponse`: `student`, `subject_name`, `grading_regime` y `course`.
   - `AnnualResultSummary`: `student`, `subject_name`, `grading_regime` y `course`.
2. **Precargar en lote** matrículas, estudiantes, personas, materias, cursos y
   lapsos con `GradingIdentityLoader` (`services/grading/summaries.rs`),
   reutilizando `PersonLookup` y `CourseLookup` de `services/enrollments`. Las
   respuestas embeben la identidad por fila sin consultas N+1.
3. **Detalle por id**: añadir `GET /api/v1/grades/{id}` y
   `GET /api/v1/term-results/{id}`, espejo de `GET /api/v1/annual-results/{id}`,
   con `access.ensure_read` y `via_homeroom_view`. Los query params de los
   detalles dejan de ser obligatorios.
4. **Motivo de corrección auditado**: `GradeRequest.reason` (opcional, 1–500
   caracteres). Al sustituir una nota, el motivo se persiste en `void_reason` de
   la fila reemplazada y en `academic_audit_logs.reason`; la inserción de la nota
   y la traza (`grade.created` / `grade.replaced`) ocurren en la misma
   transacción.

## Alternatives considered

### Resolver los nombres en el frontend

- Advantages: no tocaba el contrato del backend.
- Disadvantages: `teacher` no puede leer `/employees`; una petición por entidad
  (N+1) por cada listado.
- Reason not chosen: rompe el alcance docente y degrada el rendimiento.

### Paginar en bucle hasta encontrar la fila en los detalles

- Advantages: cambio solo de frontend.
- Disadvantages: latencia impredecible, sigue dependiendo de los tres query
  params y de una búsqueda lineal.
- Reason not chosen: no es fiable ni acotado.

## Consequences

### Positive

- Los listados y detalles de notas, lapso y anuales muestran nombres humanos sin
  depender de permisos de directorio.
- Los detalles cargan una fila exacta por id: no hay falsos «no encontrada».
- Las correcciones dejan un rastro íntegro (motivo en la nota sustituida y en la
  auditoría) dentro de la misma transacción.
- El costo por página es un número constante de consultas, no proporcional a las
  filas.

### Negative

- El contrato HTTP crece con campos nuevos que los clientes deben tolerar
  (`Option` → `null` cuando no hay relación).
- Cada página de listado ejecuta algunas consultas adicionales de precarga.

### Risks and mitigations

- Riesgo: un consumidor antiguo ignoraba los campos nuevos.
  Mitigación: el contrato es aditivo y no cambia tipos existentes.
- Riesgo: divergencia entre la identidad embebida y el directorio si cambia un
  nombre.
  Mitigación: se resuelve por consulta en cada lectura; no se persiste copia.

## Implementation notes

- `grading_regime` se deriva de `academic_levels.grading_regime` con
  `regime_to_str`; no se guarda en la fila de la nota.
- Las respuestas de `GET /gradebook` reutilizan el mismo loader para sus arreglos
  `grades` y `term_results`.
- No hubo migraciones ni cambios de esquema.

## References

- `backend/src/views/grading/grades.rs`
- `backend/src/views/grading/term_results.rs`
- `backend/src/views/grading/annual.rs`
- `backend/src/services/grading/summaries.rs`
- `backend/src/services/grading/grades.rs`
- `backend/src/controllers/grading.rs`
- `docs/decisions/0004-summaries-legibles-matricula-horarios.md`
- `docs/flujos-ui-ux.md` §11 y §15
