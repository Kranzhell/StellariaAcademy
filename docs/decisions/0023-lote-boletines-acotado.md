# ADR-0023: Lote de boletines PDF acotado y paginado

## Status

Accepted

## Date

2026-11-25

## Context

`GET /api/v1/courses/{id}/report-cards/pdf` construía todos los boletines de una
sección en una sola respuesta. Verificado en el código y en una prueba de carga:

- `list_active_for_course_with_student()` cargaba las personas con
  `is_in(person_ids)`, un parámetro bind por matrícula. Con 1.000.003
  matrículas Postgres respondió `too many arguments for query: 1000003`
  (límite de 65.535 parámetros de SQLx/Postgres) → HTTP 500.
- `build_report()` se ejecutaba por estudiante y, por cada materia, consultaba
  todas las notas válidas del lapso para filtrarlas en Rust. El coste crecía
  con el cuadrado de la matrícula: con 2.000 alumnos la petición no terminaba.
- Typst ya embede plantilla y fuentes (`include_str!`/`include_bytes!`) y
  compila en `spawn_blocking`, pero reconstruía `Library`, `FontBook` y el
  `Source` de la plantilla en cada request.

La prueba de carga se hizo sobre la base de desarrollo con 1 M y después
2.000 estudiantes en 4.º Grado A. La seed y el esquema no cambiaron.

## Decision

- Cargar matrículas, estudiantes y personas con un join de tres tablas de
  SeaORM (`and_also_related`), sin `is_in` y sin SQL crudo, con orden
  determinista por apellidos, nombres e `id` y `offset`/`limit` aplicados en SQL.
- Precargar notas, resultados de lapso y definitivas en un número fijo de
  consultas filtradas por los `enrollment_id` del bloque (≤ 500) y por las
  materias del curso. Ensamblar cada boletín con una función pura compartida
  por la descarga individual y el lote, de modo que el contexto sea idéntico
  por construcción.
- Cachear en `LazyLock` los recursos inmutables de Typst (biblioteca, fuentes,
  libro de fuentes y plantilla parseada).
- Limitar el lote a `MAX_BATCH_REPORT_CARDS = 500`. `offset` exige `limit`;
  `limit == 0` y `limit > 500` se rechazan con `400 validation_error`. Sin
  `limit`, un `COUNT` temprano rechaza cursos por encima del tope con
  `400 too_many_enrollments` y una descripción en español que sugiere paginar.

## Alternatives considered

### Segmentar el `is_in` en bloques de 65.535 ids

- Advantages: cambio mínimo; elimina el 500 original.
- Disadvantages: mantiene el N+1 y el coste cuadrático; un curso grande sigue
  siendo inviable y no acota el tamaño del PDF.
- Reason not chosen: no resuelve la causa real del tiempo de respuesta.

### Emitir un PDF por estudiante y comprimirlos después

- Advantages: memoria acotada por boletín.
- Disadvantages: cambia el contrato (un archivo por alumno) y la UX; añade un
  paso de empaquetado y no evita leer todas las notas del curso.
- Reason not chosen: coste de reversión alto y no requerido por el flujo docente.

### Aplicar el tope solo en el frontend

- Advantages: cero cambios en el backend.
- Disadvantages: la API sigue expuesta a una petición que no termina; cualquier
  otro cliente puede evadir el límite.
- Reason not chosen: la protección debe estar en el servicio.

## Consequences

### Positive

- El límite de parámetros de Postgres desaparece y el coste deja de depender
  del cuadrado de la matrícula.
- Un `limit=500` sobre un curso de cualquier tamaño lee solo notas de esos 500
  alumnos; el rechazo del curso completo ocurre antes de precargar notas.
- Individual y lote comparten el ensamblado, por lo que no pueden divergir.

### Negative

- Las descargas de más de 500 alumnos requieren varias peticiones con
  `offset`/`limit` y orden estable por parte del cliente.
- Se introduce un código de error público nuevo (`too_many_enrollments`).

### Risks and mitigations

- Risk: páginas repetidas o saltadas al paginar. Mitigation: desempate por
  `enrollments.id` y orden aplicado en la misma consulta SQL que el `LIMIT`.
- Risk: regresión en el boletín individual. Mitigation: usa el mismo
  `BatchData` y `assemble_report`; test de equivalencia byte a byte.
- Risk: lote de 500 páginas demasiado pesado para Typst. Mitigation: tope de
  500 y benchmark local con el curso de prueba; la compilación sigue en
  `spawn_blocking`.

## Implementation notes

- Modelo: `backend/src/models/enrollments.rs`.
- Contexto y ensamblado: `backend/src/services/grading/report_pdf/{mod,context}.rs`.
- Motor: `backend/src/services/grading/report_pdf/engine.rs`.
- Contrato: `backend/src/views/grading/report_card.rs`,
  `backend/src/errors.rs` y `backend/src/controllers/grading.rs`.
- Tests: `backend/tests/requests/grading.rs` (equivalencia, rangos inválidos y
  corte temprano por `COUNT`).

## References

- ADR-0015 (boletines PDF con Typst): se mantiene vigente; esta decisión acota
  su riesgo de lote grande.
- `backend/assets/templates/boletin.typ`.
- `backend/migration/src/m0001_baseline_schema.rs` (índices de matrículas y notas).
