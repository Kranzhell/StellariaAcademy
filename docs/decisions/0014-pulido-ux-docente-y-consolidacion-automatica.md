# ADR-0014: Pulido de UX docente y consolidación automática de lapso

## Status

Accepted

## Date

2026-11-17

## Context

Tras la Etapa 9 (`ADR-0013`) la Planilla y el Panel del Docente funcionaban, pero
el uso en vivo mostró cuatro fricciones verificadas en el código:

1. **Redundancia**: en el perfil guía cada tarjeta repetía el curso que ya figuraba
   en «Mi Curso Asignado»; en el perfil especialista el alcance de una sola
   materia obligaba a elegir materia en cada curso; `my-scope` no exponía el
   nombre del nivel, así que el selector de Curso docente solo mostraba la letra
   de sección.
2. **Definitiva duplicada**: la Planilla mostraba una columna «Definitiva del
   Lapso» aunque ese dato ya vive en Boletines y en las pantallas administrativas
   de cierre.
3. **Cierre manual**: en Primaria la docente debía pulsar «Consolidar / Cerrar
   Lapso» para que existiera `student_term_results`; Preescolar necesita en
   cambio un texto por estudiante (`descriptive_summary`) y compartía el mismo
   botón. `TermEvaluationSummary` no exponía `is_open`, así que la UI no podía
   reflejar el estado del lapso.
4. **Código manual**: `POST /api/v1/students` aceptaba `student_code` opcional y
   el wizard lo pedía, aunque el índice parcial `ux_students_code_active` ya
   garantiza unicidad entre filas activas.

La Etapa 10 conserva las reglas de la Etapa 9: `TeacherScope`, append-only de
notas, moda EBRA con desempate `E > B > R > A`, y Bachillerato apagado
(`ADR-0008`, `ADR-0012`). No hay migraciones nuevas.

## Decision

1. **Cero redundancia visible.** El Panel del Docente muestra el curso una sola
   vez en el encabezado del guía y la especialidad una sola vez en el del
   especialista; las tarjetas del guía muestran solo la materia y las del
   especialista solo `Nivel «Sección»`. En la Planilla se oculta el selector de
   Curso cuando el docente tiene un único curso escribible (y no activa el
   toggle de solo lectura), y se oculta el de Materia cuando imparte una única
   materia; en ambos casos el valor queda como badge de contexto. Las opciones
   de materia siguen mostrando solo el nombre de la materia.
2. **La definitiva del lapso sale de la Planilla.** La tabla queda reducida a
   `N.º` · `Estudiante` (`Apellidos, Nombres`) · indicadores. El backend ordena
   las matrículas por apellidos y nombres. `term_results` permanece en el
   contrato de `/gradebook` para Boletines y pantallas administrativas.
3. **Consolidación automática en Primaria.** Cada alta, reemplazo o anulación de
   una nota sobre una materia `qualitative_primary` recalcula la moda EBRA y hace
   upsert de `student_term_results` dentro de la misma transacción, sin sellar
   `closed_at`. Si no quedan notas válidas se retira la fila. Al cerrar un lapso
   desde `/academic-calendar/terms` (`is_open: false`) se calculan todas las
   materias de Primaria pendientes del año y se sella el cierre. El endpoint
   `POST …/results/calculate` se conserva para uso administrativo.
4. **Preescolar mantiene su modal.** El único botón de la Planilla es
   «Observaciones del Lapso», visible solo para `descriptive` mientras el lapso
   esté abierto. Un badge indica «Lapso Abierto» o «Lapso Consolidado / Cerrado»;
   con el lapso cerrado se deshabilitan celdas, alta de indicadores, acciones de
   columna y el modal de observaciones. `is_open`/`force_open` se tratan como
   ausentes = abierto para no romper clientes anteriores.
5. **`student_code` autogenerado.** `CreateStudentRequest.student_code` sigue
   siendo opcional (`#[serde(default)]`) y respeta códigos explícitos; cuando
   falta o está vacío se genera `EST-0001`, `EST-0002`, … a partir del máximo
   sufijo numérico activo. Cada intento ante una colisión concurrente usa un
   SAVEPOINT (`DatabaseTransaction::begin()`), porque en PostgreSQL una
   violación de índice único aborta la transacción (`25P02`) y un reintento dentro
   del mismo bloque sería inválido. El alta del wizard deja de pedir el código y
   la ficha lo muestra solo como dato informativo.

Los contratos se enriquecen de forma **aditiva**: `my-scope` gana `level_name` y
`TermEvaluationSummary` gana `is_open`/`force_open` (opcionales en TypeScript).

## Alternatives considered

### Mantener el botón de consolidación condicionado por régimen

- Advantages: cambio mínimo en la UI; ningún servicio nuevo.
- Disadvantages: deja definitivas dependientes de que alguien pulse el botón y
  mezcla escritura de notas con cierre de lapso en dos transacciones.
- Reason not chosen: el objetivo era que la definitiva nunca quede desactualizada
  respecto de las notas vigentes.

### Generar `student_code` en el frontend o con una secuencia de base de datos

- Advantages: el frontend controla el formato / la BD garantiza unicidad.
- Disadvantages: el cliente puede enviar códigos duplicados; las secuencias
  existen fuera del alcance del índice parcial y las reglas del repo prohíben
  extensiones y objetos de esquema adicionales.
- Reason not chosen: el código es una responsabilidad del servicio de dominio,
  donde ya vive la traducción de `ux_students_code_active`.

### Borrar y reinsertar la fila de resultado en cada recálculo

- Advantages: implementación trivial.
- Disadvantages: pierde `closed_at`/`closed_by` y el historial de cálculo.
- Reason not chosen: el cierre administrativo debe seguir siendo un hecho
  registrado; el recálculo por nota solo actualiza valor y `calculated_at`.

## Consequences

### Positive

- La Planilla deja de competir con los Boletines y las pantallas de cierre.
- Las definitivas de Primaria son correctas incluso si nadie pulsa la Planilla.
- Docente guía y especialista ven solo la información que necesitan para elegir
  la celda que van a calificar.
- Alta de estudiantes en un solo paso: no se pide un dato que el sistema ya sabe
  generar sin colisión.

### Negative

- Cada escritura de nota en Primaria añade una consulta y un upsert dentro de la
  transacción.
- El cierre de lapso recorre todas las materias de Primaria del año; con
  volúmenes grandes es una operación más costosa.
- Los clientes que mostraban «Definitiva del Lapso» en la Planilla deben migrar a
  Boletines o a las pantallas administrativas.

### Risks and mitigations

- Risk: colisión concurrente de `EST-####`.
  Mitigation: reintento acotado con SAVEPOINT; si se agotan los intentos,
  `409 student_code_taken`.
- Risk: un `is_open` ausente en respuestas cacheadas marque el lapso como abierto.
  Mitigation: ausente = abierto, coherente con el comportamiento anterior; el
  backend sigue siendo la autoridad que rechaza escrituras fuera de ventana.
- Risk: borrar la definitiva al anular la última nota deje un Boletín incompleto.
  Mitigation: es el estado correcto (sin notas válidas no hay definitiva); el
  Boletín ya reporta `report_card_incomplete` cuando falta un lapso.

## Implementation notes

- Sin migraciones: solo DTOs, SeaORM tipado y componentes Angular.
- Verificado con `cargo fmt --all --check`, `cargo clippy --all-targets --
  -D warnings`, `cargo test`, `pnpm test`, `pnpm build` y `tools/scripts/smoke.sh`.
- La canalización de cierre de año (`close_open_in_year`) no dispara esta
  consolidación; queda como deuda menor documentada.

## References

- `backend/src/services/grading/{grades,term_results,scope,gradebook}.rs`
- `backend/src/services/academic_calendar/terms.rs`
- `backend/src/services/directory/students.rs`
- `backend/src/views/grading/{mod,scope}.rs`, `backend/src/views/directory.rs`
- `frontend/src/app/features/grading/gradebook/`
- `frontend/src/app/features/dashboard/teacher-panel/`
- `frontend/src/app/features/directory/students/`
- `ADR-0013` (punto 5, matizado por esta decisión), `ADR-0008`, `ADR-0012`
