# ADR-0022: Retiro de aulas y simplificación de horarios

## Status

Accepted

## Date

2026-11-25

## Context

El módulo de Aulas (`classrooms`) expone un CRUD completo en
`backend/src/controllers/scheduling.rs` y en `features/scheduling/classrooms/`,
con permisos `ClassroomRead`/`ClassroomManage` propios, y participa en cada
bloque horario como `schedule_slots.classroom_id` con una tercera validación de
solapamiento. En Preescolar y Primaria el Docente de Aula trabaja por jornada
continua con su grupo (ADR-0021) y la capacidad que importa es la del curso, no
la de un espacio físico: el módulo es redundante y obliga a la oficina a
gestionar una entidad que no aporta a la operación.

Además, la creación de un bloque pide hoy nueve campos en el modal, incluidas
la selección manual de la asignación docente y del aula, con una cascada de
cargas dependientes (año → lapso/cursos → materia → asignaciones → aulas).

Hechos verificados en el repositorio:

* `m0001_baseline_schema.rs:741` declara `classroom_id uuid REFERENCES
  public.classrooms(id) ON DELETE RESTRICT`, **sin `NOT NULL`**; el entity
  generado lo modela como `Option<Uuid>` y existen tests con bloques sin aula.
  No hay `ALTER TABLE ... schedule_slots` en `m0002`–`m0006`.
* `ux_teacher_assignments_one_primary_active` (`m0001:611-614`) garantiza como
  máximo una asignación `primary` activa por `course_subject_id`, y el seed ya
  resuelve el docente con ese criterio (`tasks/seed.rs:891-905`).

## Decision

1. **Retirar el módulo de Aulas de la operación**: endpoints `/classrooms*`,
   servicio, wrapper de modelo, DTOs, permisos `ClassroomRead`/
   `ClassroomManage`, UI `features/scheduling/classrooms/` y entrada del
   sidebar. Las rutas caen en el catch-all JSON 404. La tabla y la columna
   quedan como esquema legado, con el mismo criterio de ADR-0021.
2. **No crear `m0007` ni tocar `m0001`–`m0006`.** No hay que relajar `NOT NULL`
   porque nunca existió. La limpieza física de la columna y del índice
   `idx_schedule_slots_classroom_time` queda descartada: es destructiva para
   datos históricos y sin beneficio operativo.
3. **Conservar íntegras las validaciones de solapamiento por curso y por
   docente** (`course_schedule_conflict`, `teacher_schedule_conflict`), con el
   bloqueo transaccional `FOR UPDATE` sobre curso y empleado. Se retira solo la
   rama de aula (`classroom_schedule_conflict`, `classroom_not_active`,
   `classroom_code_taken`).
4. **Deducir el docente en el backend**: `POST /api/v1/schedule-slots` acepta
   `teacher_assignment_id` opcional por compatibilidad; si no viene, el
   servicio resuelve la asignación `primary` activa del `course_subject_id`. El
   año escolar y el empleado siguen derivándose del curso y de la asignación.
   Sin asignación activa responde `409 teacher_assignment_not_active`.
5. **Simplificar la UI de Horarios**: un único enlace «Horarios» en el sidebar,
   formulario de creación con cuatro campos (Materia del curso, Día, Hora de
   inicio, Hora de fin) y el docente asignado mostrado como texto de solo
   lectura. El año escolar activo y el curso vienen del contexto de la página;
   si no hay curso elegido, el modal ofrece el selector de curso. En
   Preescolar y Primaria el bloque es anual (`term_id = null`): no se ofrece
   «Lapso» en el modal. La vista es una grilla semanal por curso, sin rastro de
   aulas, incluida la vista «Mi Horario» del docente.

## Alternatives considered

### Migración `m0007` de limpieza física

- Advantages: esquema libre de tabla/columna/index muertos.
- Disadvantages: destruye referencias históricas, exige regenerar entities y
  añade riesgo en bases desplegadas.
- Reason not chosen: la columna ya es nullable y el contrato se cierra en código;
  ADR-0021 ya estableció el mismo criterio para el esquema legacy.

### Mantener Aulas como catálogo de solo lectura

- Advantages: no rompe enlaces externos al catálogo.
- Disadvantages: conserva permisos, filtros y ruido visual en la UI sin uso
  pedagógico; la redundancia con la capacidad del curso permanece.
- Reason not chosen: la decisión de producto es retirarlo de la operación; los
  enlaces antiguos redirigen a `/scheduling/schedule-slots`.

### Elegir la asignación docente en el formulario

- Advantages: permite casos hipotéticos con varios docentes en una materia.
- Disadvantages: obliga al usuario a conocer un detalle técnico ya determinado
  por el pensum; multiplica las cargas dependientes del modal.
- Reason not chosen: la exclusividad `primary` por materia hace determinista la
  deducción en el servicio.

## Consequences

### Positive

- Un solo permiso (`ScheduleRead`/`ScheduleManage`) gobierna toda la pantalla.
- Crear un bloque pasa de nueve campos a cuatro y funciona con el curso ya
  seleccionado en la barra de filtros.
- Se eliminan tres validaciones de referencia, un join y dos índices de búsqueda
  del camino caliente de horarios.

### Negative

- Los bloques sembrados con aula conservan el valor en BD, pero ya no se muestra
  ni se puede editar.
- Clientes legacy que envíen `classroom_id` o `teacher_assignment_id` ven el
  primero ignorado y el segundo respetado; el contrato público se reduce.

### Risks and mitigations

- Risk: una materia sin asignación activa deje de poder agendarse.
  Mitigation: aviso inline en el modal indicando que se asigne el docente en
  Matrícula › Asignaciones; el botón sigue habilitado pero no dispara el POST.
- Risk: regresión de solapes al quitar la tercera dimensión.
  Mitigation: se conservan los tests de conflicto por curso y docente y se añade
  uno que comprueba que dos bloques con distinto aula siguen colisionando.

## Implementation notes

- Sin cambios de schema: no ejecutar `cargo loco db entities`.
- Secuencia: ADR → SPA → backend → deducción de docente → UI de horarios →
  regresiones de smoke. Cada etapa deja `cargo test` y `pnpm test` en verde.

## References

- `docs/decisions/0021-alcance-preescolar-primaria-y-calificaciones-consolidadas.md`
- `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md` (§4.2 y §5.3)
- `backend/migration/src/m0001_baseline_schema.rs:708-784`
- `backend/src/services/scheduling/slots.rs`
- `frontend/src/app/features/scheduling/`
