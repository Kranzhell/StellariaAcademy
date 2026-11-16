# ADR-0006: Secciones automáticas y pensum heredado entre secciones

## Status

Accepted

> **Enmendado por ADR-0012:** `propagate_to_siblings` se retiró; el pensum
> ya no se sincroniza manualmente entre secciones.

## Date

2026-11-16

## Context

Hasta la Etapa 4, `POST /api/v1/courses` exigía `section` como texto libre y la
UI mostraba un input manual. El modelo real es otro: una sección es el mismo
grado/año con otra letra, y el índice único
`ux_courses_year_level_section_active` ya impedía repetir la letra dentro de un
`(school_year_id, academic_level_id)`. Obligar a escribirla producía tres
problemas verificables:

1. el usuario debía recordar qué letras estaban ocupadas;
2. una segunda sección nacía vacía y obligaba a recargar el pensum materia por
   materia, aunque el grado ya tuviera uno definido en la sección hermana o en
   el año anterior;
3. no existía forma de mantener alineadas las horas semanales de las secciones
   hermanas.

La restricción de la etapa es **cero migraciones**: no se pueden añadir
columnas, tablas ni triggers; el esquema sigue siendo `m0001` + sus migraciones
aditivas ya existentes. Toda la lógica vive en servicios.

## Decision

La letra de la sección se calcula dentro de la transacción del alta, bloqueando
primero la fila del año escolar y después los cursos hermanos con `FOR UPDATE`
en orden fijo por `id`:

1. sin hermanos → el curso nace `U` (Única);
2. exactamente un hermano `U` → ese se renombra a `A` (conserva `id`,
   matrículas, asignaciones y horarios) y el nuevo nace `B`;
3. cualquier otro caso → una `U` legada se normaliza a la primera letra libre y
   el nuevo curso toma la siguiente;
4. si no quedan letras libres → `409 course_max_sections_reached`.

La `U` es una letra reservada: las secciones numeradas son `A`–`T` y `V`–`Z`
(25 letras), por lo que un grado admite como máximo 26 secciones contando la
única. Al borrar un curso, si queda una sola sección viva del `(año, nivel)`, se
renumera a `U` en la misma transacción. `PATCH /courses/{id}` deja de aceptar
`section`.

El alta también hereda el pensum: copia `subject_id`, `weekly_hours` y
`report_card_order` de la sección hermana más completa del mismo año; si no hay
fuente en el año, usa el curso del mismo nivel en el año escolar inmediatamente
anterior. La auto-asignación del Docente de Aula corre después y cubre las
materias regulares heredadas.

Opcionalmente, `POST`/`PATCH` de `course_subjects` y `DELETE` (query
`propagate_to_siblings`) replican el alta, la edición de horas/orden o la baja en
las secciones hermanas del mismo año y nivel, bloqueando el año y los hermanos en
orden fijo.

## Alternatives considered

### Mantener la sección manual

- Advantages: ningún cambio de contrato.
- Disadvantages: la UI sigue pidiendo un dato derivable y permite estados
  inconsistentes (una sección "U" conviviendo con "A").
- Reason not chosen: el usuario ya no debe elegir algo que el sistema puede
  derivar.

### Permitir editar la sección en `PATCH /courses`

- Advantages: flexibilidad operativa.
- Disadvantages: rompe la invariante de numeración y obliga a revalidar el
  índice único desde dos caminos.
- Reason not chosen: la numeración es responsabilidad del servicio, no del
  formulario.

### Exponer un endpoint de "copiar pensum" bajo demanda

- Advantages: no copia nada que el usuario no pida.
- Disadvantages: una sección nueva nace incompleta hasta que alguien recuerde
  copiar; dos pasos y una ventana de inconsistencia.
- Reason not chosen: la herencia atómica dentro de la transacción elimina el
  estado intermedio.

### Usar `U` como letra normal después de `T`

- Advantages: 26 letras numeradas.
- Disadvantages: `U` significa «Única»; una sección `U` con 20 hermanas rompe
  la semántica y la etiqueta de la UI.
- Reason not chosen: `U` queda reservada y el máximo baja a 25 secciones
  numeradas.

## Consequences

### Positive

- El formulario de curso solo pide año, nivel, capacidad y docente guía.
- Abrir una sección nueva arranca con el pensum del grado ya cargado.
- La promoción `U → A` y la renumeración al borrar preservan matrículas,
  asignaciones y horarios porque solo cambia `section`.
- El pensum se puede alinear entre secciones con un flag explícito.

### Negative

- El máximo de secciones por grado es 25 numeradas (26 contando la única), no
  26 letras.
- La vista previa del frontend duplica el algoritmo; el backend sigue siendo la
  autoridad y la vista previa es informativa.
- Las escrituras de cursos y de materias con propagación serializan por año
  escolar (operación poco frecuente, pero más gruesa que un lock por fila).

### Risks and mitigations

- Risk: dos altas simultáneas de la primera sección generan una carrera.
  Mitigation: `FOR UPDATE` sobre el año + el índice único como red de seguridad
  (`course_year_level_section_taken` si algo escapa).
- Risk: datos legados con `U` conviviendo con letras.
  Mitigation: normalización a la primera letra libre en el siguiente alta.
- Risk: la herencia desde el año anterior elige un curso con pensum incompleto.
  Mitigation: se elige el curso con más materias activas y el empate se resuelve
  por `id` ascendente.

## Implementation notes

- `backend/src/services/enrollments/sections.rs`: algoritmo puro y unit tests.
- `backend/src/services/enrollments/pensum.rs`: herencia desde hermana o año
  anterior.
- `backend/src/services/enrollments/course_subjects.rs`: propagación y
  auto-asignación por sección.
- `backend/src/models/courses.rs`: `lock_active_for_year_and_level`.
- `CreateCourseRequest` ya no recibe `section`; serde ignora la clave en
  payloads antiguos.
- Frontend: `utils/section-planning.ts` espeja el algoritmo para la vista
  previa; `U` se muestra como «Única».

## References

- `backend/src/services/enrollments/{courses,sections,pensum,course_subjects}.rs`
- `backend/migration/src/m0001_baseline_schema.rs` (`ux_courses_year_level_section_active`)
- `AGENTS.md` (bullets de Enrollments y códigos de error)
- ADR-0007 (alcance de materias por etapa y año)
