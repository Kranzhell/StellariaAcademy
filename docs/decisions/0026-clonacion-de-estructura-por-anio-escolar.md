# ADR-0026: Clonación de estructura por año escolar

## Status

Accepted

## Date

2026-11-28

## Context

ADR-0025 cerró la progresión, la resolución de matrículas y la promoción en
lote, y dejó explícitamente fuera la clonación de cursos, equipo de aula y
especialistas para la siguiente iteración
(`docs/decisions/0025-cierre-seguro-de-año-y-promocion.md:30-31,125-130`).

Hoy la apertura de un año nuevo es manual: los cursos se crean uno por uno y la
secuencia de secciones se deriva de los hermanos del mismo `(año, nivel)`
(`services/enrollments/sections.rs:55-107`). El pensum se hereda de la sección
hermana más completa o del mismo nivel del año inmediatamente anterior
(`services/enrollments/pensum.rs:38-81`); si no hay fuente, se puebla con el
catálogo activo de la etapa (`services/enrollments/courses.rs:172-193`). El
equipo de aula vive en columnas de `courses`
(`migration/src/m0004_course_team_and_subject_stages.rs:151-170`) y el
especialista del año es una vista sobre `teacher_assignments`
(`services/enrollments/specialists.rs:91-153`), con reglas B/C y exclusividad
por año (`specialists.rs:172-250`).

El esquema ya contiene todas las columnas necesarias: no se requiere migración.
Tampoco se debe tocar el boletín PDF (`boletin.typ` queda intacto, ADR-0025:
132-137), ni copiar horarios (ADR-0022) ni matrículas (ADR-0025).

## Decision

Agregar `POST /api/v1/school-years/{id}/clone-structure` y
`GET /api/v1/school-years/{id}/clone-structure/preview`, donde `{id}` es el año
destino. Permiso `AcademicCalendarManage` (Dirección y Coordinación), el mismo
que el resto de escrituras y vistas previas de calendario. El año destino debe
estar `planned`; `active` y `closed` se rechazan con `409 school_year_closed`.
El año origen puede estar `closed` porque solo se lee.

Ambos endpoints comparten una única función de proyección `plan_clone`, que no
escribe: la preview la consulta sobre `ctx.db` y el `POST` la ejecuta dentro de
la misma transacción antes de aplicar. Así lo anunciado es lo aplicado.

El clon copia **todo** el año origen activo (sin selección parcial en esta
iteración): cursos con su letra de sección exacta y su `max_capacity`, pensum
**verbatim** (`subject_id`, `weekly_hours`, `report_card_order`, incluidos
ajustes manuales), opcionalmente el equipo de aula y opcionalmente los
especialistas del año. Si el curso origen no tiene materias, se aplica el
fallback existente al catálogo activo de su etapa. La letra de sección se
preserva para conservar la clave de idempotencia `(academic_level_id, section)`
entre corridas; solo se normaliza una `U` legada del destino cuando convive con
letras `A`/`B`, según la regla ya vigente en `sections.rs:86-97`.

La operación es idempotente y transaccional:

- Un curso destino que ya existe por `(nivel, sección)` se omite y se contabiliza
  en `skipped_existing_courses`; no se sobrescribe su pensum ni su equipo.
- Un docente inactivo (`deleted_at`), no apto para docencia, o que ya ocupa un
  cargo/especialidad en el año destino se omite y se reporta en
  `skipped_inactive_teachers` / `skipped_conflicting_teachers` sin abortar.
- Un nivel legacy inactivo (por ejemplo `high_school`, ADR-0021) se omite y se
  reporta en `skipped_inactive_levels`.
- Un especialista que ya pertenece a la misma materia con el **mismo docente**
  se trata como omitido por ya existir, sin `409` ni falso conflicto; si
  pertenece a otro docente, se reporta como conflicto.
- No se escriben `schedule_slots` ni `enrollments`. Se registra un evento de
  auditoría agregado sobre el año destino.

## Alternatives considered

### Reutilizar `courses::create` para cada curso origen

- Advantages: no escribir lógica nueva de secciones ni de pensum.
- Disadvantages: abre su propia transacción (imposible dentro del clon),
  reordena secciones y vuelve a poblar desde el catálogo, perdiendo los ajustes
  manuales de `weekly_hours`/`report_card_order`.
- Reason not chosen: rompe la transacción única y la copia literal.

### Calcular la vista previa en el frontend con los listados existentes

- Advantages: cero código nuevo en backend.
- Disadvantages: duplica reglas de inactividad, exclusividad, etapas y pensum;
  la preview puede divergir de lo que luego aplica el `POST`.
- Reason not chosen: la proyección debe ser la misma que aplica la escritura.

### Copiar horarios y matrículas junto con la estructura

- Advantages: "año nuevo listo" en una sola acción.
- Disadvantages: contradice ADR-0022 (horarios derivados) y ADR-0025
  (promoción en lote con validación de cupo).
- Reason not chosen: cada dominio conserva su transacción y sus reglas.

### Permitir `active` como año destino

- Advantages: permite completar un año ya iniciado.
- Disadvantages: inserta estructura mientras hay matrículas y calificaciones en
  curso, sin validación de dotación.
- Reason not chosen: el alcance se limita a años `planned`.

## Consequences

### Positive

- Apertura del año siguiente en una sola operación, auditable y repetible.
- El pensum conserva las decisiones pedagógicas ya tomadas en el año origen.
- La omisión informada evita que un docente dado de baja bloquee la apertura.

### Negative

- La estructura destino queda tan ajustada como la origen, incluidos posibles
  pensums heredados con horas atípicas.
- Un docente omitido por conflicto requiere intervención manual posterior.

### Risks and mitigations

- Risk: carrera entre dos clonaciones simultáneas sobre el mismo destino.
  Mitigation: `FOR UPDATE` sobre el año destino y la unicidad de
  `(año, nivel, sección)` con índice parcial.
- Risk: falsos conflictos de especialistas en una segunda corrida.
  Mitigation: comparar el docente existente antes de reportar; el mismo docente
  se cuenta como omitido, no como conflicto.

## Implementation notes

- Sin migración nueva: se usan las columnas y los índices ya presentes en
  `m0001` y `m0004`.
- Servicio de dominio nuevo bajo `services/enrollments/`, controlador fino en
  `controllers/academic_calendar.rs`, DTOs en `views/academic_calendar.rs`.
- No se regeneran entities (`cargo loco db entities`).
- `boletin.typ` y el diseño del boletín PDF no se modifican.

## References

- `docs/decisions/0025-cierre-seguro-de-año-y-promocion.md`
- `docs/decisions/0022-retiro-aulas-y-simplificacion-horarios.md`
- `docs/decisions/0021-alcance-preescolar-primaria-y-calificaciones-consolidadas.md`
- `backend/src/services/enrollments/{pensum,sections,specialists}.rs`
- `backend/src/services/enrollments/mod.rs`
- `backend/migration/src/m0001_baseline_schema.rs`
- `backend/migration/src/m0004_course_team_and_subject_stages.rs`
