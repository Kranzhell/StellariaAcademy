# ADR-0011 — El docente puede escribir notas y evaluaciones en sus `course_subjects`

- Estado: Accepted
- Fecha: 2026-08-23
- Decisor: Producto + dirección técnica
- Contexto: Cierra la queja operacional "no hay forma de cargar notas como docente" y habilita la superficie del gradebook de Iter 22/23. Sigue las líneas de [ADR-0009](./0009-teacher-scope-model.md) y [ADR-0010](./0010-teacher-scope-revision.md) sin contradecirlas.
- Relación: complementa ADR-0009 (que sólo regulaba el filtro de alcance para *Read*) y ADR-0010 (homeroom-view); la matriz RBAC sigue siendo la misma autoridad, pero la fila del rol `Teacher` gana dos permisos que ya existían.

## Contexto

El cierre de Fase 4 dejó el feature `grading` con tres listas read-only
(evaluaciones / notas / resultados) más tres wizards de creación, todo
ello detonado por la matriz RBAC vigente en
[`backend/src/core/authz.rs`](../../backend/src/core/authz.rs). La
matriz RBAC de Iter 11 (rol `Teacher`) concede solo permisos `*Read`
sobre `Evaluation*`, `Grade*`, `Schedule*`, `Classroom*` y los
recursos del directorio. El resultado, verificado por los specs de
[`backend/tests/teacher_scope.rs`](../../backend/tests/teacher_scope.rs)
(`teacher_attempting_to_create_grade_gets_403_from_matrix`,
`teacher_attempting_to_create_evaluation_gets_403_from_matrix`,
`teacher_attempting_to_create_term_result_gets_403_from_function`),
es que un docente autenticado recibe 403 ante cualquier `POST` o
`PATCH` sobre notas y evaluaciones.

En la práctica esto significa que **la carga de notas no la puede
hacer el docente desde la app**: depende de la administración. Esa
decisión operacional contradice el modelo mental del usuario, que
asume que el dueño de la materia introduce las notas de sus
estudiantes, y choca con el principio de que el docente con `GradeRead`
ve el consolidado (ADR-0009 D5, ADR-0010 D5-bis). La queja de producto
se centra en dos efectos:

1. La UX actual exige 3 pasos + 1 detail para cargar una sola nota
   (wizard 3-step del `GradesListComponent` → detail → Corregir).
   Una matriz por evaluación × estudiante, con autosave por celda, se
   acerca más al modelo mental del docente.
2. La carga de notas no distingue etapa: kinder y media tienen la
   misma UX aunque la escala por defecto difiera
   ([ADR-0007](./0007-academic-calendar-venezuelan-rules.md) §4). El
   gradebook debe renderizar `<input type="number">` cuando
   `course_subjects.grading_scale == quantitative_1_20` y un
   selector de letras cuando es `qualitative_*`. Para que esa UI sea
   correcta, el backend debe **rechazar** envíos inconsistentes.

Este ADR resuelve los dos efectos anteriores con una sola decisión
unificada: el docente con `Role::Teacher` recibe `EvaluationManage` y
`GradeManage` para sus `course_subjects`, sujeto a las restricciones
de status (D3) y scope (D4). `term_subject_results` **no** se concede
al docente: el cierre del lapso sigue siendo potestad de la
administración (Director/Coordinator).

## Decisión

### D1. El rol `Teacher` recibe `EvaluationManage` y `GradeManage`

Se modifican las dos ramas del match del rol `Teacher` en
[`Role::has_permission`](../../backend/src/core/authz.rs) (líneas
94-109) para incluir los dos permisos `Manage` correspondientes a la
superficie D4 de ADR-0009:

| Permiso | Estado previo | Estado nuevo |
|---|---|---|
| `EvaluationManage` | denegado a `Teacher` | **concedido a `Teacher`** |
| `GradeManage` | denegado a `Teacher` | **concedido a `Teacher`** |
| Resto (los 28 marcadores) | sin cambios | sin cambios |

Los 30 `PermissionMarker` declarados en `authz.rs` **no cambian**: la
matriz es invariante, sólo se reasignan dos celdas rol→permiso. Esto
preserva la propiedad "un `PermissionMarker` se mantiene aunque cambie
la política de concesión".

### D2. El alcance de la escritura es la unión del `TeacherScope` con el `evaluation.status`

Un docente con `Role::Teacher` puede escribir (`POST` o `PATCH`) sobre
`evaluations` y `student_evaluation_grades` **si y solo si** se cumplen
las tres condiciones simultáneamente:

1. **`course_subject_id` ∈ `TeacherScope.base_course_subject_ids`**
   del solicitante (es decir, el docente imparte esa materia en el año
   escolar activo — el alcance base de ADR-0009 D5).
2. **`enrollment.status ∈ {active, promoted}`** si la operación es
   sobre `student_evaluation_grades` (no aplica a `evaluations`, que
   no tienen enrollment).
3. **`evaluation.status = 'published'`** para escrituras sobre
   `student_evaluation_grades`. La excepción se describe en D3.

Operaciones explícitamente **fuera** del alcance docente:

- **Homeroom-view** (`TeacherScope.homeroom_only_course_subject_ids`)
  no habilita escritura. El docente que es guía pero no imparte una
  materia puede *ver* notas de esa materia (ADR-0010 D5-bis.1) pero no
  modificarlas. Esto se traduce en backend con un 403 estable:
  `forbidden_homeroom_only`.
- **`term_subject_results`** sigue requiriendo `GradeManage` para
  Director/Coordinator (los únicos que hoy lo tienen junto con
  Administrative); el docente **no** recibe este permiso. La fila de
  "Resultado del lapso" del gradebook es read-only para el docente.

### D3. Estado de la evaluación gobierna la escritura

La transición de status de una evaluación (`evaluations.status`) se
interpreta como un candado operativo:

| Status | Docente con asignación sobre la `course_subject` | `created_by_employee_id` de la fila |
|---|---|---|
| `draft` | puede `PATCH`/`DELETE`/`POST grades` | puede todo |
| `published` | puede `POST grades` y `PATCH` grades existentes; **no** puede `DELETE`/`PATCH evaluation` | puede `PATCH` evaluation; `POST grades` permitido |
| `closed` | ninguna escritura | ninguna escritura |
| `cancelled` | ninguna escritura | ninguna escritura |

`POST /evaluations` siempre crea filas en `draft` (excepto si el
solicitante pide explícitamente `published`, que es válido). Los
endpoints `PATCH /evaluations/{id}` y `DELETE /evaluations/{id}` que
este ADR habilita se entregan en Iter 23 — sólo el control de status
importa en Iter 22.

Reglas resumidas:

- `POST /grades` requiere `evaluation.status = 'published'`. Una
  excepción: si `AuthUser.role == Teacher` y la evaluación está en
  `draft`, **no** puede crear notas (las notas se crean cuando la
  evaluación está abierta al docente). Esta restricción es la que
  refleja el principio "los `draft` son del profesor que los crea; los
  `published` son del docente que los registra".
- `PATCH /grades/{id}` (supersede) sigue la misma regla que `POST`.
- `PATCH /evaluations/{id}` lo puede hacer el `created_by_employee_id`
  si la evaluación está en `draft`. Pasar a `published` lo puede hacer
  cualquiera con `EvaluationManage` que tenga `course_subject_id` en su
  `TeacherScope.base_course_subject_ids`.
- Pasar a `closed` requiere que la suma de pesos de las evaluaciones
  activas del `(course_subject_id, term_id)` sea exactamente 100; esta
  validación ya existía en `services::create_evaluation` y se reutiliza
  aquí sin cambios.

Los errores son estables:

- `403 evaluation_not_published` cuando un docente intenta `POST` o
  `PATCH` nota sobre una evaluación en `draft`/`closed`/`cancelled`.
- `403 forbidden_homeroom_only` cuando un docente intenta escribir
  sobre una materia que sólo entra en su alcance por homeroom-view.
- `400 scale_mismatch` (definido en D5) cuando la nota enviada no
  coincide con `course_subjects.grading_scale`.

### D4. Validación de escala por `course_subject.grading_scale`

`create_grade`, `supersede_grade` y `create_term_result` rechazan
cualquier envío donde el contenido de la nota no coincida con
`course_subjects.grading_scale`:

| `grading_scale` de `course_subject` | `quantitative_grade` aceptado | `qualitative_grade` aceptado |
|---|---|---|
| `quantitative_1_20` | `Some(0.0..=20.0)` | `None` |
| `qualitative_letters_a_e` | `None` | `Some("A"\|"B"\|"C"\|"D"\|"E")` |
| `qualitative_descriptive_ebra` | `None` | `Some("E"\|"B"\|"R"\|"A")` |

El backend mira `course_subjects.grading_scale` desde la base de datos
(no del cliente). Si la nota enviada tiene `quantitative_grade` y la
escala es cualitativa, o viceversa, se devuelve `400 scale_mismatch`.
El frontend nunca envía un payload inconsistente porque la grilla
renderiza `<input>` o `<select>` según la escala, pero el backend es
la autoridad del invariante.

`create_evaluation` y `supersede_grade` se comportan igual: el `course_subject_id`
se valida contra la escala activa.

### D5. La auditoría sigue al pie de la letra

Toda escritura del docente — ya sea `POST /grades`, `PATCH /grades`
(supersede), `DELETE /grades` (void), `POST /evaluations`, o cualquier
`PATCH /evaluations` — emite una entrada en `academic_audit_logs` con:

- `actor_user_id` resuelto desde el JWT.
- `actor_employee_id` resuelto por `find_employee_by_user_id`.
- `entity_table`, `entity_id`, `action` (`create` / `supersede` /
  `void` / `update`), `before_data`, `after_data`, `reason`.

Esta trazabilidad ya existía para `Grade*` y se generaliza a
`Evaluation*` sin cambios en el modelo `AuditEntry`. El log de
auditoría es el mecanismo principal de detección de errores masivos
del docente (ej. un docente que por error tipea 0 en una columna
entera).

### D6. No se introduce un nuevo `PermissionMarker`

Este ADR no añade un marcador nuevo a la matriz. La superficie
`GradeManage` ya existe; sólo se reasigna la fila del rol `Teacher`.
La homogeneidad con el resto del RBAC (un docente que crea notas en
sus `course_subjects` se comporta igual que un Director que crea
notas en cualquier `course_subject`, salvo el filtro de alcance y las
restricciones de D3) es una propiedad explícitamente deseada.

## Alternativas consideradas

### A1. Docente sólo lectura + workflow de "solicitar corrección"

- **Ventajas:** cero cambio en RBAC; el administrativo es el único que
  escribe; auditoría concentrada.
- **Desventajas:** añade una entidad `GradeRequest` con su ciclo de
  vida (pending → approved → rejected → applied), introduce un diálogo
  asíncrono entre docente y administración, no escala cuando un
  docente tiene 30 estudiantes × 5 evaluaciones = 150 transacciones.
- **Razón del rechazo:** alinea con la queja del usuario de que
  cargar notas tiene que ser directo, no un workflow burocrático.

### A2. Docente crea notas sin restricción de status

- **Ventajas:** modelo más simple; el docente puede cargar desde
  `draft`.
- **Desventajas:** el docente puede crear notas sobre una evaluación
  que aún no se ha publicado, lo que choca con el principio de
  "evaluación publicada = notas abiertas". También permite que el
  docente cargue notas y luego nunca publique.
- **Razón del rechazo:** la noción de "evaluación publicada" es
  pedagógica y operacional; saltarla en el backend requeriría un ADR
  adicional sobre cuándo se considera "abierta" una evaluación. D3
  cierra esa pieza.

### A3. Docente crea notas pero no evaluaciones

- **Ventajas:** deja la planificación en manos del Director; sólo
  entrega la carga al docente.
- **Desventajas:** sin evaluaciones, no hay dónde cargar notas. El
  docente dependería de que alguien (Director) publique las
  evaluaciones antes. En la práctica este flujo se rompe cuando el
  año escolar empieza: nadie ha creado evaluaciones todavía.
- **Razón del rechazo:** Iter 22 espera que el docente pueda crear y
  publicar sus evaluaciones (esto es lo que el flujo del gradebook
  muestra). La separación entre "crear evaluación" y "cargar nota"
  se mantiene, pero el docente tiene ambas manos.

### A4. Permisos diferenciados por etapa (DocenteKinder, DocentePrimaria, DocenteMedia)

- **Ventajas:** semánticamente muy preciso; un docente de kinder no
  podría escribir 0–20 ni viceversa.
- **Desventajas:** reintroduce la división que ADR-0009 §D2 descarta
  explícitamente. La escala ya está en el dato (`course_subjects
  .grading_scale`); añadirla también al rol duplica la fuente de
  verdad y rompe la regla "el modelo RBAC no codifica etapas".
- **Razón del rechazo:** D4 ya garantiza el invariante de escala en
  backend sin tocar la matriz. Suficiente.

## Consecuencias

### Positivas

- El docente puede cargar notas en su `course_subject` con la UX del
  gradebook (matriz con autosave por celda). Cierra la queja
  operacional de producto.
- La planificación de evaluaciones (`POST /evaluations`) la puede
  hacer el propio docente; reduce el tiempo entre "definir la
  evaluación" y "cargar la nota" en el flujo real.
- El backend es autoridad de la escala: si un docente de kinder
  intenta enviar `18.5` en una materia cualitativa, recibe
  `400 scale_mismatch`. El frontend nunca envía el payload
  inconsistente, pero el invariante queda protegido a nivel API.
- La auditoría existente cubre la nueva superficie sin cambios: cada
  escritura del docente deja una fila en `academic_audit_logs`.
- Cero cambio en `authz.rs` para la cantidad de `PermissionMarker` (30
  se mantiene). Sólo se reasignan dos celdas rol→permiso. ADR-0010 §
  D5-bis.1 sigue válido: el homeroom-view no es un permiso nuevo.

### Negativas

- Un docente con credenciales válidas ahora puede escribir sobre sus
  `course_subjects`. Si la cuenta es comprometida, el blast radius
  incluye la posibilidad de alterar notas (mitigado por Argon2 + JWT
  + audit log + workflow de supersede/void que conserva la fila
  original).
- La validación de status añade un nuevo código de error
  (`evaluation_not_published`, 403) y un nuevo código (`forbidden_homeroom_only`,
  403) que los clientes deben manejar. Se documentan en
  [`docs/reference/API.md`](../reference/API.md).
- Si el docente crea evaluaciones y luego se va de la institución, las
  evaluaciones publicadas siguen activas; cualquier docente con
  asignación sobre esa `course_subject` puede agregar notas
  (correcto) pero también podría editarlas (la convención actual no
  distingue autor; Iter 23 introducirá `last_modified_by_employee_id`
  si producto lo pide).
- El docente puede modificar notas existentes vía `PATCH /grades`
  (supersede) pero la corrección queda registrada como `supersede`
  con `before_data` y `after_data`; la fila original queda en
  `voided_at` con `void_reason`. La trazabilidad es completa pero el
  almacenamiento crece monótonamente.

### Riesgos y mitigaciones

- **R1**: un docente introduce notas equivocadas en masa (ej. teclea
  `1` en una columna completa). *Mitigación*: la UI muestra el valor
  pendiente antes del autosave (optimistic UI con estado
  `saving`/`saved`); el docente puede corregir inmediatamente. La
  auditoría permite revertir vía `PATCH supersede`. Iter 23 introduce
  un botón "Deshacer cambios no guardados" para errores de tipeo en
  masa.
- **R2**: un docente publica evaluaciones sin terminar de cargar
  notas. *Mitigación*: `PATCH /evaluations/{id}` permite volver a
  `draft` mientras no haya notas registradas (`course_subject_id`,
  `term_id`) — Iter 23. Una vez que la primera nota se crea, la
  evaluación no vuelve a `draft`.
- **R3**: la superposición entre docente y guía-homeroom abre la
  puerta a confusión ("¿soy guía o soy docente?"). *Mitigación*: el
  frontend usa el badge `via_homeroom_view` que ya existe para
  distinguir notas visibles por homeroom-view de notas modificables
  por alcance base.
- **R4**: la matriz RBAC se hace más permisiva. *Mitigación*: el
  alcance D2 + D3 limita el blast radius a `TeacherScope.base_course_subject_ids`,
  evaluaciones en `published`, y matrículas activas. Cualquier
  escritura fuera de esa frontera devuelve 403 estable. La auditoría
  permite reconstruir cualquier incidente.
- **R5**: la regla de status obliga al docente a publicar antes de
  cargar notas, lo que puede chocar con el flujo "evaluación
  improvisada" (sin planificación previa). *Mitigación*: el docente
  puede `POST /evaluations` con `status = "published"` directamente
  (la API lo permite) — útil para evaluaciones orales, daily checks,
  etc. La condición sigue siendo D3 fila "published".

## Notas de implementación

### Cambios por archivo

| Archivo | Cambio |
|---|---|
| `backend/src/core/authz.rs` | añadir `EvaluationManage` y `GradeManage` al match del rol `Teacher` (líneas 94-109). |
| `backend/src/modules/grading/services.rs` | añadir `validate_scale_match(course_subject_id, ...)` invocado desde `create_grade`, `supersede_grade`, `create_term_result`. Añadir guard de `evaluation.status == Published` para docentes; añadir guard de `TeacherScope.homeroom_only_course_subject_ids` para docentes. |
| `backend/src/modules/grading/repositories.rs` | nueva función `find_course_subject_grading_scale` (helper). |
| `backend/src/modules/grading/dto.rs` | ninguna (campos nuevos opcionales en `CourseSubjectEvalSummary` se añaden en otro commit). |
| `backend/src/modules/grading/controllers.rs` | sin cambios estructurales. |
| `backend/src/modules/grading/mod.rs` | añadir ruta `GET /gradebook` con handler nuevo. |
| `backend/src/modules/grading/repositories.rs` | nuevas funciones para el endpoint gradebook: `find_gradebook_by_course_subject_and_term`. |
| `backend/tests/grades.rs`, `term_subject_results.rs`, `evaluations.rs`, `teacher_scope.rs` | specs nuevas: scale_mismatch ×3, evaluation_not_published ×2, forbidden_homeroom_only ×2, GET /gradebook ×4, RBAC sanity ×1. |

### Cambios por archivo (frontend, Iter 22)

| Archivo | Cambio |
|---|---|
| `frontend/src/app/features/grading/grading.types.ts` | añadir `stage`, `grading_scale` a los summary types relevantes. |
| `frontend/src/app/features/grading/grading.service.ts` | añadir `getGradebook(courseSubjectId, termId)`. |
| `frontend/src/app/features/grading/home/home.component.*` | banner stage-aware + CTA "Abrir libro de calificaciones". |
| `frontend/src/app/features/grading/routes/gradebook/gradebook.component.*` | nueva ruta placeholder (Iter 22) / componente real (Iter 23). |
| `frontend/src/app/features/enrollment/enrollment.types.ts` | añadir `stage` a `AcademicLevelSummary`; `course_stage` a `CourseSubjectSummary`. |

### Compatibilidad y migración

- **Cero breaking change en el wire** para callers existentes: los
  nuevos campos DTO son aditivos, los códigos de error nuevos no se
  solapan con los existentes.
- **Specs viejos que asumen 403 docente-create-grade** quedan
  refactorizados a 201 (docente con scope base y evaluación publicada
  crea la nota). Esto se hace en este mismo PR.
- **Auditoría**: ningún cambio de esquema. El modelo
  `academic_audit_logs` ya tiene las columnas necesarias.

## Referencias

- [ADR-0009 — Modelo de alcance para docentes](./0009-teacher-scope-model.md) —
  sienta las reglas del `TeacherScope` (D4, D5, D7). Este ADR no las
  modifica.
- [ADR-0010 — Revisión del modelo de alcance para docentes](./0010-teacher-scope-revision.md) —
  añade el homeroom-view (D5-bis) y fija la semántica del enum
  `teacher_assignment_role`. Este ADR respeta el homeroom-view como
  sólo-lectura (D2).
- [ADR-0007 — Calendario académico venezolano](./0007-academic-calendar-venezuelan-rules.md) —
  define las tres etapas oficiales (`preschool`, `primary`,
  `high_school`) y los `grading_scale` por nivel. D4 hereda esa
  fuente de verdad.
- [ADR-0003 — Modelo RBAC mínimo](./0003-minimal-rbac-model.md) —
  autoridad sobre la matriz. Este ADR reasigna dos celdas; la matriz
  no crece.
- [`backend/src/core/authz.rs`](../../backend/src/core/authz.rs) —
  la matriz. Las dos líneas que cambian son 107 y 108.
- [`backend/src/core/scope.rs`](../../backend/src/core/scope.rs) —
  `TeacherScope` y los helpers `read_course_subject_ids` /
  `read_course_subject_ids_no_homeroom` / `allows_read` /
  `allows_write` que D2 y D3 invocan.
- [`backend/src/modules/grading/services.rs`](../../backend/src/modules/grading/services.rs) —
  los tres servicios `create_grade`, `supersede_grade`,
  `create_term_result` reciben la validación de escala y el guard de
  status / homeroom.
- [`backend/src/modules/grading/repositories.rs`](../../backend/src/modules/grading/repositories.rs) —
  los helpers de filtro. Se añade `find_course_subject_grading_scale`
  para no romper el principio de no-leer-directo-del-entity-en-service.
- [`backend/tests/teacher_scope.rs`](../../backend/tests/teacher_scope.rs) —
  los specs que documentan el comportamiento previo (`*_gets_403_from_matrix`).
  Esos specs se renombran o se complementan con los nuevos
  `*_succeeds_for_teacher_in_scope` y `*_fails_with_403_for_teacher_in_homeroom_only`.
- [`docs/architecture/MAP.md`](../architecture/MAP.md) — actualiza
  rutas (nuevo `/gradebook`) y responsabilidades.
- [`docs/reference/API.md`](../reference/API.md) — añade la
  documentación del nuevo endpoint y de los nuevos códigos de error.
- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md) —
  registra el cambio en la sección de autorización.
- [`docs/security/hardening.md`](../security/hardening.md) — actualiza
  la matriz de permisos acumulados y la nota de blast radius.
- [`docs/proposals/0005-gradebook-entry-surface.md`](../proposals/0005-gradebook-entry-surface.md) —
  describe la UX que este ADR habilita.
