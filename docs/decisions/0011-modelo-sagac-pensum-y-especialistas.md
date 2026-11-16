# ADR-0011: Modelo SAGAC: pensum automático y exclusividad docente por año

## Status

Accepted

## Date

2026-11-15

## Context

El alta de materias, la carga del pensum en cada curso y la asignación de
especialistas exigían tres flujos manuales que permitían inconsistencias:
cursos que nacían vacíos esperando materias una por una, materias creadas
después de los cursos que nunca llegaban a su pensum, y especialistas repetidos
o docentes con dos cursos guía en el mismo año. La referencia de UX
`docs/flujo-materias-docentes-ux.md` (SAGAC) reduce el formulario de materia a
nombre, tipo (regular/especialidad), etapas y orden de boletín, y concentra la
asignación de especialistas en una pantalla por año escolar.

Restricciones vigentes:

- **Cero migraciones**: `m0001` es la fuente de verdad del schema y no se toca.
- El "especialista del año" no puede tener tabla propia. Tampoco hay índice
  único posible para «un especialista por materia y año» sin una migración.
- La exclusividad debe ser correcta bajo concurrencia; la base no puede
  imponerla con constraints.
- El alcance de materias ya vive en `subjects.code` (ADR-0007), con `PRE`/`PRI`
  como únicos sufijos operativos (ADR-0008).

## Decision

1. **Código de materia generado por el backend.** El formulario ya no recibe
   `code`: recibe `preschool`/`primary` (Primaria por defecto) y el servicio
   compone `MNE.PRE`/`MNE.PRI` a partir de las iniciales del nombre, con sufijo
   numérico ante colisión. `code` sigue aceptándose para la seed y clientes
   legacy. El alcance y `scope` derivado no cambian respecto de ADR-0007.
2. **Pensum automático.** Crear una materia la propaga a los `course_subjects`
   de los cursos activos de años no cerrados que matcheen su etapa; crear un
   curso sin pensum heredado lo puebla con todo el catálogo activo de su etapa.
   La auto-asignación resultante es Docente de Aula (materias regulares) o
   especialista vigente del año (especialidad). Ampliar etapas en una edición
   solo **agrega** cursos; nunca quita pensum automáticamente.
3. **Especialista del año sin tabla nueva.** Es una vista materializada sobre
   `teacher_assignments` (`role='primary'`, `status='active'`) de los
   `course_subjects` de una materia en todos los cursos del año. La API
   `POST/GET/DELETE /api/v1/specialist-assignments` opera por
   `(school_year_id, subject_id, employee_id)` y materializa/retira las filas
   por curso en una sola transacción.
4. **Reglas de exclusividad validadas en el servicio**, con `FOR UPDATE` sobre
   la fila del año (`lock_school_year`) como punto de serialización:
   - **A** — un docente es Docente Guía de un solo curso del año y no puede
     serlo si imparte una materia de especialidad en ese año;
   - **B** — un especialista imparte una sola materia de especialidad y no
     puede ser Docente Guía de ningún curso del año;
   - **C** — una materia de especialidad admite un único especialista titular
     por año.
   Errores estables: `409 teacher_already_assigned_in_year`,
   `409 specialty_already_assigned_in_year` y `409 subject_not_specialty`.
5. **Disponibilidad de docentes.** `GET /api/v1/specialist-assignments/available-teachers`
   devuelve los docentes activos y aptos que no son guías ni especialistas del
   año (`exclude_course_id` conserva al guía actual al editar su curso). Los
   selectores del frontend lo consumen en lugar de listar todo el directorio.

## Alternatives considered

### Tabla `specialist_assignments` por año

- Advantages: la regla C quedaría impuesta por un índice único; consultas más
  simples.
- Disadvantages: exige migración sobre `m0001` (prohibido); duplica el estado
  que ya representan las asignaciones por curso y obliga a sincronizar ambas.
- Reason not chosen: contradice la restricción de cero migraciones y el modelo
  de datos vigente.

### Reglas solo en el frontend

- Advantages: menos cambios de backend.
- Disadvantages: cualquier cliente HTTP, la seed o dos peticiones concurrentes
  pueden violarlas; los datos quedarían inconsistentes sin trazabilidad.
- Reason not chosen: las invariantes pedagógicas pertenecen al servicio de
  dominio (ver AGENTS.md).

### Exclusividad con índices únicos parciales

- Advantages: la base sería la última defensa.
- Disadvantages: no existe una columna `school_year_id` en
  `teacher_assignments` (se deriva del curso) y las reglas A/B dependen de
  `subjects.is_specialty`; forzarlas exigiría columnas o `EXCLUDE` (prohibidos).
- Reason not chosen: requiere migración y no expresa la regla completa.

### Poblar solo con la seed

- Advantages: mínimo impacto.
- Disadvantages: el problema de los cursos vacíos y las materias huérfanas
  seguiría presente para cualquier alta real.
- Reason not chosen: el objetivo es eliminar el trabajo manual, no solo
  maquillar la demo.

## Consequences

### Positive

- Un curso siempre nace con pensum; una materia nueva llega sola a los cursos
  de su etapa.
- El especialista se asigna una vez por año y cubre todas las secciones, con
  alta/baja y disponibilidad explícitas.
- Las reglas A/B/C se cumplen también en la seed, las pruebas y cualquier
  cliente HTTP.

### Negative

- La lista de especialistas del año se deriva de filas por curso: si se
  eliminan todos los `course_subjects` de una materia, el especialista
  desaparece de la vista hasta que se reasigne (la reincorporación del pensum
  lo restaura si la materia sigue vigente en otra sección).
- Todo escritor del dominio debe bloquear el año antes de validar; omitirlo
  abre una carrera que la base no detecta.
- El pensum auto-poblado usa 4 horas semanales por defecto y debe ajustarse a
  mano por excepción.

### Risks and mitigations

- Riesgo: carreras entre `courses::create` y `subjects::create`.
  Mitigación: ambos bloquean el año (`lock_school_year`) antes de leer el
  catálogo o los cursos; los años se bloquean en orden ascendente de id.
- Riesgo: datos legacy (BAC, guías repetidos) que no cumplen las reglas.
  Mitigación: las reglas solo se validan en escrituras nuevas; los tests
  existentes se ajustaron para no crear patrones inválidos.
- Riesgo: duplicar especialistas al reintentar una asignación.
  Mitigación: la operación es idempotente para el mismo
  `(año, materia, docente)` y no duplica titulares.

## Implementation notes

- Servicios: `services/enrollments/specialists.rs` (vista del año, reglas y
  endpoints) y helpers compartidos en `services/enrollments/mod.rs`.
- Seed: `DOC-004` (guía de la segunda sección de 4.º) y `DOC-005`
  (especialista de Educación Física); Inglés y Educación Física quedan
  acotadas a Primaria para conservar el demo.
- Sin migraciones: el schema de `m0001` no cambia.

## References

- `backend/src/services/enrollments/specialists.rs`
- `backend/src/services/enrollments/subjects.rs`
- `backend/src/services/enrollments/courses.rs`
- `backend/src/controllers/enrollments.rs`
- `docs/flujo-materias-docentes-ux.md`
- ADR-0006 (secciones y pensum heredado), ADR-0007 (alcance por `code`),
  ADR-0008 (Bachillerato apagado)
