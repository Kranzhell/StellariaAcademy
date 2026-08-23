# Propuesta 0005 — Gradebook (libro de calificaciones) como superficie de entrada para `grading`

- Estado: Proposed
- Fecha: 2026-08-23
- Autor: Dirección técnica (producto confirma las decisiones D1–D5)
- Iteración de inicio: 22 (esqueleto + nueva ruta + escala enforcement), 23 (componente completo + retire de las 3 listas)

## Contexto

El cierre de Fase 4 dejó el feature `grading` con tres listas
read-only (`evaluations`, `student_evaluation_grades`,
`term_subject_results`) más tres detail pages y tres wizards de
creación. La carga de notas sigue un flujo 3-step + 1 detail + 1
modal de corrección:

1. Docente abre `/grading/grades`, busca la evaluación, hace clic.
2. Abre el detail, ve la nota actual.
3. Si quiere modificarla, abre `<stl-form-dialog>` "Corregir nota"
   con modo toggle (cuantitativa / cualitativa) + observación + reason.
4. Submit → `PATCH /grades/{id}` (supersede).

Este flujo no escala cuando un docente tiene 30 estudiantes × 5
evaluaciones por lapso (150 transacciones). Más grave: no se parece al
modelo mental del docente, que piensa "evaluación X, fila de
estudiantes, voy llenando celda por celda".

Producto pidió dos cosas en la conversación que motiva esta
propuesta:

1. **"Algo como grillas o un excel donde el profe vea la evaluación y
   ahí fuera cargando todo de uno en uno"** — la matriz es la unidad
   natural, no la nota individual.
2. **"No hay diferencias notables si un profesor es de primaria, media
   o kinder"** — la UI actual no refleja que la escala por defecto
   cambia entre etapas.

[ADR-0011](../decisions/0011-teacher-can-write-grades.md) cierra el
permiso necesario: el docente con `Role::Teacher` recibe
`EvaluationManage` y `GradeManage` para sus `course_subjects`,
limitado por `TeacherScope.base_course_subject_ids` y por
`evaluation.status == 'published'`. Esta propuesta describe la UX
que ese ADR habilita.

## Decisión propuesta

### D1. El gradebook reemplaza a las 3 listas como superficie principal

`/grading/grades` (lista de notas), `/grading/evaluations` (lista de
evaluaciones), `/grading/term-results` (lista de consolidados) **se
retiran al cierre de Iter 23**. Sus tres detail pages también. Las
funcionalidades se conservan:

- Ver notas por estudiante → sigue disponible vía el gradebook (filtro
  o navegando al detalle del estudiante).
- Crear evaluación → desde el botón "+ Nueva evaluación" del header
  del gradebook.
- Corregir nota (supersede) → desde el menú kebab de la celda que
  contiene la nota.
- Anular nota (void) → desde el mismo menú kebab con footer custom
  danger.
- Crear resultado del lapso → **no** aplica al docente; sólo lo crea
  Director/Coordinator. El gradebook muestra la fila "Resultado del
  lapso" como read-only para docente.

El retire de las 3 listas es **al final de Iter 23**, no antes. En
Iter 22 las 3 listas siguen existiendo (son la única forma de cargar
notas); el gradebook aparece como superficie adicional con CTA
primario en el home. La retirada se hace cuando el gradebook está
validado manualmente con todos los docentes reales.

### D2. Layout del gradebook

El gradebook es una matriz ortogonal: filas = evaluaciones, columnas
= estudiantes. La unidad atómica de interacción es la celda.

```
┌─────────────────────────────────────────────────────────────────┐
│  Materia: Matemática  ·  Curso: 1° grado A  ·  Lapso 1          │
│  Etapa: Primaria  ·  Escala: Numérica 1-20                     │
│  [+ Nueva evaluación]  [⚙ Configurar]                           │
├──────────────┬──────────────────────────────────────────────────┤
│ Evaluación 1 │ Est_001 │ Est_002 │ Est_003 │ Est_004 │ ...      │
│ P1 · 20%     │  18.50  │  —      │  12.00  │  15.00  │          │
├──────────────┼──────────────────────────────────────────────────┤
│ Evaluación 2 │  —      │  16.00  │  —      │  20.00  │          │
│ P2 · 30%     │         │         │         │         │          │
├──────────────┼──────────────────────────────────────────────────┤
│ ...          │  ...    │  ...    │  ...    │  ...    │          │
├──────────────┼──────────────────────────────────────────────────┤
│ Resultado    │  17.50  │  16.00  │  12.00  │  17.50  │          │
│ del lapso    │ ◐ read-only para docente                        │
└──────────────┴──────────────────────────────────────────────────┘
```

Detalles del layout:

- **Header sticky**: materia, curso, lapso, etapa (badge), escala
  (badge), botones globales.
- **Columna sticky a la izquierda**: cada fila es una evaluación
  (título, número, peso, due_on) más una fila final "Resultado del
  lapso" (read-only para docente).
- **Header row sticky**: nombre del estudiante + avatar-pill pequeño +
  badge de status si ≠ active.
- **Celdas**: input numérico (0-20, step 0.01) o select de letras
  según `course_subject.grading_scale`. **No** editable si la fila es
  "Resultado del lapso" y el rol no tiene `GradeManage` para
  `term_subject_results` (siempre el caso para docente).
- **Estados por celda**: idle / dirty / saving / saved / error. Punto
  de color + tooltip describen el estado. Optimistic UI: el valor
  nuevo se muestra inmediatamente con estado `saving`, vira a `saved`
  en 2xx y a `error` en 4xx/5xx.
- **Footer**: leyenda de colores (cuantitativa por rango, cualitativa
  por letra), summary (count graded, count missing, promedio).

### D3. Autosave por celda con tres disparadores

El guardado se dispara en **tres eventos** que el docente percibe como
el mismo gesto ("termino de escribir y avanzo"):

1. `(blur)` — al perder foco la celda (click fuera o Tab). Caso
   natural cuando el docente termina una fila y pasa al menú.
2. `(keydown.enter)` — al presionar Enter. Caso natural cuando el
   docente teclea valor + Enter explícito.
3. `(keydown.escape)` — **no** guarda, revierte al último valor
   persistido. Caso natural cuando el docente decide que el valor
   escrito está mal.

`Tab` / `Shift+Tab` ciclan por celdas en orden fila → columna. Las
flechas de navegación son **opcionales** (no se incluyen en v1; el
docente usa Tab).

El guardado optimista usa el endpoint ya existente:
`POST /grades` (crea) o `PATCH /grades/{id}` (supersede). El
endpoint ya está en producción (Iter 11 + 17). La grilla sólo
decide cuál invocar según exista o no una fila activa para
`(enrollment_id, evaluation_id)`.

### D4. Cero `<table>`; ARIA grid pattern

El gradebook se renderiza con `<div role="grid">` siguiendo el patrón
WAI-ARIA 1.2, **no** con `<table>`. Razones:

- `<table>` con celdas editables inline + sticky header + sticky
  column tiene problemas conocidos de a11y en lectores de pantalla
  y clipping en algunos browsers.
- ARIA grid pattern con `<div role="grid">` + `<div role="row">` +
  `<div role="gridcell">` es lo que WAI-ARIA recomienda para este
  caso (matrices editables con sticky).
- Permite `aria-rowindex`, `aria-colindex`, `aria-readonly`,
  `aria-selected`, `aria-busy` para los estados por celda.

Cada celda tiene:

```html
<div role="gridcell"
     aria-readonly="false"
     aria-rowindex="3"
     aria-colindex="5"
     data-state="idle|saving|saved|error|dirty">
  <input ...>
</div>
```

`data-state` se usa como hook de CSS y como flag para los specs
(`axe-core` lee `aria-readonly` pero el visual lo lee `data-state`).

### D5. Endpoint de matriz agregado

Para evitar N+1 y 3 roundtrips por carga, se introduce un nuevo
endpoint `GET /api/v1/grading/gradebook?course_subject_id=X&term_id=Y`
que devuelve:

```rust
pub struct GradebookResponse {
    pub course_subject: CourseSubjectSummary,    // incluye subject, course, grading_scale, course_stage
    pub term: TermEvalSummary,
    pub evaluations: Vec<EvaluationResponse>,
    pub enrollments: Vec<EnrollmentSummaryForGradebook>,
    pub grades: Vec<GradeResponse>,
    pub term_result: Option<TermResultResponse>,
}

pub struct EnrollmentSummaryForGradebook {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_code: Option<String>,
    pub status: String,
}
```

El endpoint consulta:

1. `course_subject` + `subject` + `course` (JOIN) para
   `grading_scale` + `course_stage` (denormalizado desde
   `academic_levels.stage`).
2. `academic_term` para `term_label`.
3. `evaluations` filtradas por `(course_subject_id, term_id)` y status
   ∈ `{draft, published, closed}` (no cancelled). El docente puede
   ver drafts propios pero no los de otros docentes — el filtro es
   `TeacherScope.base_course_subject_ids` + `created_by_employee_id =
   me OR status != draft`.
4. `enrollments` con status ∈ `{active, promoted}` y `course_id` del
   course_subject.
5. `student_evaluation_grades` para todas las
   `(evaluation_id, enrollment_id)` posibles, una sola query batch.
6. `term_subject_results` para `(course_subject_id, term_id, enrollment_id)`,
   una sola query batch.

Total: 6 queries (algunas con JOINs). N+1 está descartado por
construcción. Validado con tests de integración que cuentan queries
contra un Postgres real.

### D6. Diferenciación por etapa: cell-level + banner

El gradebook hace **dos** distinciones visibles:

1. **Cell-level**: el tipo de editor (`<input type="number">` o
   `<select>` de letras) se decide una vez por
   `course_subject.grading_scale`. Una docente de kinder que imparte
   Matemática (cuantitativa) **ve inputs numéricos** en sus celdas
   aunque su etapa sea `preschool`. Una docente de kinder que imparte
   Castellano (cualitativa) **ve selects de letras**. La distinción
   es por materia, no por etapa.

2. **Banner del home**: el home del feature muestra un banner
   contextual con la(s) etapa(s) que el docente tiene en su alcance:
   - Sólo `preschool`: "Estás en Educación Inicial — escala A–E".
   - Sólo `primary`: "Estás en Primaria — escala A–E".
   - Sólo `high_school`: "Estás en Bachillerato — escala 1–20".
   - Mixto: lista las etapas separadas por coma.

El banner es informativo y persistente; no cambia el gradebook.

### D7. Sin autosave en fila "Resultado del lapso"

La fila "Resultado del lapso" del gradebook es **read-only** para el
docente, en línea con [ADR-0011](../decisions/0011-teacher-can-write-grades.md) §D2
("`term_subject_results` sigue requiriendo `GradeManage` para
Director/Coordinator"). El docente ve el consolidado (letra o número
cerrado por administración) pero no lo edita. La creación / cierre
del resultado sigue siendo responsabilidad de Director/Coordinator
vía el flujo administrativo (Iter 23 introduce `PATCH /term-results/{id}`
para actualizar el valor).

## Alternativas consideradas

### A1. Gradebook coexiste con las 3 listas

- **Ventajas:** rollback trivial si el gradebook no cumple
  expectativas.
- **Desventajas:** superficie redundante. Dos formas de hacer lo
  mismo confunde al usuario y duplica el código de carga de notas.
  El componente `<stl-form-dialog>` "Corregir nota" que sigue en
  `grade-detail` se quedaría sin uso real.
- **Razón del rechazo:** el usuario explícitamente pidió que la nueva
  superficie **reemplace** la anterior. La coexistencia fue
  descartada en la sesión de preguntas de Iter 22.

### A2. Batch save por fila con "Guardar fila"

- **Ventajas:** menos requests; menos complejidad de optimistic UI;
  mejor para concurrencia (el docente ve qué cambió antes de
  commit).
- **Desventajas:** menos feel de spreadsheet. El docente tiene que
  pensar "estoy editando 8 celdas en memoria" antes de presionar
  "Guardar fila". El modelo mental de "lleno una celda y avanzo" se
  rompe.
- **Razón del rechazo:** explícitamente descartado por el usuario en
  la sesión de preguntas.

### A3. Layout transpuesto (filas = estudiantes, columnas = evaluaciones)

- **Ventajas:** más natural cuando el docente piensa "estudiante X,
  ¿cómo va en todas las evaluaciones?".
- **Desventajas:** menos natural cuando la unidad de carga es la
  evaluación ("tengo 5 evaluaciones, voy llenando cada una"). El
  usuario dijo "el profe vea la evaluación" — la evaluación es la fila.
- **Razón del rechazo:** la dirección filas=evaluaciones /
  columnas=estudiantes se alinea con el pedido explícito.

### A4. Gradebook como `<table>` HTML

- **Ventajas:** el patrón histórico de los libros de calificaciones
  en Excel.
- **Desventajas:** `<table>` con celdas editables inline + sticky
  header / column tiene problemas conocidos de a11y y clipping.
  WAI-ARIA 1.2 recomienda `<div role="grid">` para matrices
  editables.
- **Razón del rechazo:** patrón de a11y establecido.

## Consecuencias

### Positivas

- El docente carga notas en su flujo natural ("evaluación X, voy
  llenando") con la inmediatez del spreadsheet.
- El backend es autoridad de la escala: si el docente envía un valor
  inconsistente, recibe `400 scale_mismatch`. El frontend nunca
  envía el payload incorrecto porque la grilla decide el tipo de
  editor por `grading_scale`.
- El home muestra la etapa como contexto; el docente entiende por
  qué su grilla tiene inputs vs selects de letras.
- El endpoint `/gradebook` resuelve N+1 por construcción: una sola
  carga da todo lo necesario para renderizar la matriz.

### Negativas

- Componente grande y nuevo (`<stl-gradebook>`). ~600-800 LOC TS +
  ~300 LOC SCSS + ~400 LOC specs. Es la mayor superficie nueva
  desde Iter 8c.
- Requiere tests visuales (axe-core, layout 320 / 375 / 414 / 768 px)
  para validar la grilla en mobile.
- El autosave optimista requiere cuidado en el manejo de errores:
  un 403 stable (`evaluation_not_published`,
  `forbidden_homeroom_only`, `scale_mismatch`) debe mostrar un
  mensaje claro y permitir reintentar.
- La retirada de las 3 listas en Iter 23 implica borrar ~12 archivos
  del frontend. Si el usuario decide conservar las listas, se hace
  rollback a la versión pre-Iter-23.

### Riesgos y mitigaciones

- **R1**: dos docentes con asignación sobre la misma materia editan la
  misma evaluación simultáneamente. *Mitigación*: la fila activa
  `(enrollment_id, evaluation_id)` se protege con el constraint
  `ux_grades_current_per_enrollment_evaluation` (Iter 11). El segundo
  docente recibe 409 `grade_already_exists` y la UI re-fetchea la
  fila real.
- **R2**: el docente abandona la pestaña a media carga. *Mitigación*:
  las celdas en estado `dirty` o `saving` se pierden; las `saved`
  persisten. Una nota visible en el home indica "tienes N celdas sin
  guardar".
- **R3**: la grilla tiene 30 columnas en una pantalla de 1366 px.
  *Mitigación*: scroll horizontal del body con sticky header y
  sticky left column. Si la lista de estudiantes excede ~50, se
  introduce paginación por letra alfabética (Iter 24+).
- **R4**: accesibilidad de la grilla para usuarios con teclado.
  *Mitigación*: patrón WAI-ARIA 1.2 + tests con axe-core + flujo de
  teclado explícito en el spec del componente.

## Plan de entrega

| Iteración | Alcance |
|---|---|
| Iter 22 | Backend: DTOs aditivos + validación de escala + RBAC docente-write + nuevo endpoint `/gradebook` + tests. Frontend: home stage-aware + ruta placeholder `/grading/gradebook` + servicio `getGradebook`. |
| Iter 23 | Frontend: componente `<stl-gradebook>` con matriz, autosave, sticky, ARIA grid pattern. Backend: `PATCH /evaluations/{id}` + `PATCH /term-results/{id}`. Retire de las 6 components de listas y details. Tests visuales (axe-core, responsive). |

## Referencias

- [ADR-0011 — El docente puede escribir notas y evaluaciones](../decisions/0011-teacher-can-write-grades.md)
- [ADR-0009 — Modelo de alcance para docentes](../decisions/0009-teacher-scope-model.md) (D4, D5, D7)
- [ADR-0010 — Revisión del modelo de alcance para docentes](../decisions/0010-teacher-scope-revision.md) (D5-bis, homeroom-view)
- [ADR-0007 — Calendario académico venezolano](../decisions/0007-academic-calendar-venezuelan-rules.md) (escalas, etapas)
- [`docs/architecture/MAP.md`](../architecture/MAP.md) — mapa de rutas
- [`docs/reference/API.md`](../reference/API.md) — contrato HTTP
- [`docs/debt/0004-grading-venezuelan-100-per-lapse.md`](../debt/0004-grading-venezuelan-100-per-lapse.md) — pendiente a futuro sobre el cálculo automático del consolidado
