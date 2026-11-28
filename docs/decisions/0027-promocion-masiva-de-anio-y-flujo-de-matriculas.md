# ADR-0027: Promoción masiva de año escolar y rediseño del flujo UX de Matrículas

## Status

Accepted

## Date

2026-11-28

## Context

ADR-0025 implementó la progresión oficial, la resolución automática al cerrar el
año y la promoción en lote **de una sección** (`POST
/api/v1/enrollments/promote-batch`). ADR-0026 implementó la clonación de
estructura (cursos, pensum, equipo y especialistas) del año anterior. Quedó
pendiente el trabajo repetitivo que hoy consume más tiempo al cierre del año:
**matricular sección por sección** y, después, gestionar cada excepción
(retiro, traslado, cancelación, cambio de sección) en varios pasos.

Diagnóstico verificado en el código:

- El cambio de estado solo existe en `PATCH /api/v1/enrollments/{id}`
  (`backend/src/views/enrollments.rs:869-873`,
  `backend/src/services/enrollments/enrollments.rs:238-310`). La UI obliga a
  navegar al detalle, abrir «Cambiar estado», elegir en un `<stl-select>` y
  guardar (`frontend/src/app/features/enrollment/enrollments/detail/enrollment-detail.component.ts:167-209`);
  la tabla no tiene acciones por fila.
- No existe ninguna operación para mover una matrícula viva de sección: el
  payload de actualización no acepta `course_id` y el servicio solo escribe
  `status` y `withdrawal_date`. Las notas y consolidados están anclados a
  `(enrollment_id, course_subject_id)` de la sección original, de modo que un
  cambio de `course_id` sin más dejaría notas huérfanas.
- `promote-batch` eligió libremente la sección destino (ADR-0025) y la
  ampliación de cupo se hacía en la SPA con un `PATCH /courses` previo al
  `POST`, fuera de la transacción y sin exigir `CourseManage` en backend.
- El modal «Crear matrícula» no preselecciona el curso esperado, agrupa mal las
  opciones y muestra la letra cruda `U` y formateos tipo «Nivel 3».

No se requiere migración nueva ni regenerar entities: el esquema ya tiene todas
las columnas. `boletin.typ` queda intacto.

## Decision

### Promoción de año completo

Dos endpoints espejo de ADR-0026, bajo el año **destino**:

- `GET /api/v1/school-years/{id}/promote-year/preview?source_school_year_id=…`
- `POST /api/v1/school-years/{id}/promote-year`

Permiso base `EnrollmentManage` (Dirección, Coordinación y Administración)
para ambos, porque la operación escribe matrículas. El año origen debe estar
`closed`; el destino `planned` o `active`. Si `auto_expand_capacity = true`, el
handler exige además `CourseManage` (Dirección/Coordinación) y responde `403`
en caso contrario.

Ambos comparten una única función pura de planificación, `plan_promote_year`,
que no escribe. La preview la ejecuta sobre la conexión normal; el `POST` la
recalcula dentro de la misma transacción con `lock_school_year(target_id)` y
después aplica. Los datos (cursos por año/nivel/sección, niveles, matrículas
origen, matrículas vivas en destino y cupos) se precargan en consultas agregadas
con builders SeaORM: cero consultas por estudiante y cero SQL crudo.

**Reglas de mapeo:**

| Estado origen | Destino |
|---|---|
| `promoted` | `next_level(stage, level_number)`; misma sección si existe; si no y hay una sola sección destino (`Única`/única), asignación directa; si hay varias, distribución balanceada determinista (estudiantes ordenados por apellidos, *round-robin* sobre las secciones del nivel) editable en la tabla de la preview. |
| `repeating` | mismo nivel, misma sección o única disponible. |
| `graduated`, `withdrawn`, `transferred`, `cancelled` | excluidas. |
| `promoted` de 6.º Grado | anomalía de dato cerrado: se omite y se reporta en `skipped_unresolved`, sin auto-mutarlo. |
| matrícula viva ya existente en el año destino | omitida de forma idempotente. |

El `POST` acepta `mapping_overrides` para respetar los re-mapeados que el usuario
hizo en la tabla de la preview. La matrícula **origen no se modifica**: se crean
matrículas `Active` nuevas en el año destino, como en ADR-0025.

**Cupo:** si `auto_expand_capacity = false`, un déficit se marca en rojo en la
preview y el `POST` responde `409 course_capacity_exceeded`. Si es `true`, se
amplía `max_capacity` dentro de la transacción y se registra un evento
`course.capacity_changed` por cada curso ampliado, más un evento agregado
`enrollment.promoted_in_year` sobre el año destino.

### Cambio de sección y acciones rápidas

Nuevo `PATCH /api/v1/enrollments/{id}/section` con `EnrollmentManage`: solo en
año abierto, mismo año escolar y mismo nivel académico, curso destino distinto,
con `FOR UPDATE` sobre el año y validación de cupo. Se bloquea siempre con `409
enrollment_has_grades` si existen `student_evaluation_grades`,
`term_subject_results` o `annual_subject_results` asociados a la matrícula en el
curso origen. Se registra `enrollment.section_changed`.

`UpdateEnrollmentRequest` acepta `reason: Option<String>` opcional para
retiro/traslado/cancelación; el motivo se escribe en el evento de auditoría
`enrollment.status_changed`, sin columna nueva ni migración.

La UI de Tanda B moverá estas operaciones a acciones por fila en la tabla de
Matrículas (sin navegar ni perder filtros), preseleccionará el curso esperado en
el alta y unificará los botones de promoción del encabezado.

## Alternatives considered

### Repetir `promote-batch` una vez por sección

- Advantages: reutiliza el endpoint existente sin código nuevo.
- Disadvantages: obliga a una decisión por sección, no descubre el nivel
  siguiente de forma centralizada y no permite reaccionar si una `Única` se
  convierte en `A`/`B`.
- Reason not chosen: es exactamente el trabajo repetitivo que se quiere eliminar.

### Copiar matrículas dentro de `clone-structure`

- Advantages: un solo botón para «año nuevo listo».
- Disadvantages: contradice ADR-0026 y ADR-0025 (cupo, progresión y estado se
  resuelven en dominios distintos).
- Reason not chosen: cada dominio conserva su transacción y sus reglas.

### Re-mapear notas automáticamente al cambiar de sección

- Advantages: permite mover estudiantes ya evaluados.
- Disadvantages: exige igualdad de pensum y reescribe filas append-only de
  calificaciones, con riesgo para boletines ya emitidos.
- Reason not chosen: se prefiere el bloqueo informativo; el re-mapeado queda
  fuera del alcance.

### Ampliar el cupo fuera de la transacción de promoción

- Advantages: implementación trivial en la SPA.
- Disadvantages: el cupo puede haber cambiado entre el `PATCH` y el `POST`, y
  no hay rastro de permiso `CourseManage` en backend.
- Reason not chosen: la ampliación se hace dentro de la transacción y se audita.

## Consequences

### Positive

- Todo el plantel pasa al año nuevo en una sola acción, con preview idéntica a
  la aplicación.
- Los casos ambiguos (múltiples secciones destino, cupo insuficiente, 6.º
  promovido) se ven y se corrigen antes de confirmar.
- Las excepciones diarias se resuelven desde la tabla, sin perder filtros.

### Negative

- La distribución balanceada es una propuesta: el usuario debe revisarla cuando
  una sección única se divide en varias.
- Ampliar cupo automáticamente sigue siendo una decisión privilegiada.

### Risks and mitigations

- Risk: carrera entre dos promociones sobre el mismo destino.
  Mitigation: `FOR UPDATE` sobre el año destino y recálculo del plan dentro de
  la transacción.
- Risk: duplicar matrículas en reintentos.
  Mitigation: `find_any_live_for_student_in_year` en el plan y en la aplicación.
- Risk: notas desligadas de la sección.
  Mitigation: `409 enrollment_has_grades` antes de cualquier movimiento.

## Implementation notes

- Sin migración nueva y sin `cargo loco db entities`.
- Servicios en `backend/src/services/enrollments/year_promotion.rs` y
  `section_change.rs`; controladores finos; DTOs de promoción en
  `views/academic_calendar.rs` y de cambio de sección en `views/enrollments.rs`.
- `boletin.typ` y el diseño del boletín PDF no se modifican.

## References

- `docs/decisions/0025-cierre-seguro-de-año-y-promocion.md`
- `docs/decisions/0026-clonacion-de-estructura-por-anio-escolar.md`
- `docs/decisions/0021-alcance-preescolar-primaria-y-calificaciones-consolidadas.md`
- `backend/src/services/enrollments/{progression,promotion,clone,sections}.rs`
