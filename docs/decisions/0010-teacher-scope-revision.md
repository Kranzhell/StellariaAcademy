# ADR-0010 — Revisión del modelo de alcance para docentes

- Estado: Accepted
- Fecha: 2026-08-11
- Decisor: Producto + dirección técnica
- Contexto: Supersede parcial de [ADR-0009](./0009-teacher-scope-model.md) (D3 se sustituye, D5 se extiende).
- Relación: corrige y amplía ADR-0009; no invalida sus demás decisiones (D1, D2, D4, D6, D7).
- **Extendido por [ADR-0011](./0011-teacher-can-write-grades.md) (2026-08-23):** la regla del homeroom-view (D5-bis.1) se mantiene estrictamente read-only; ADR-0011 D2 lo explicita como `forbidden_homeroom_only`. La matriz RBAC sigue en 30 `PermissionMarker`; la fila del rol `Teacher` en `Role::has_permission` gana `EvaluationManage` + `GradeManage` en `authz.rs`.

## Contexto

ADR-0009 dejó dos piezas que esta iteración revisa:

1. **D3 declaraba la distinción docente-guía vs especialista como "solo
   inferible por query"** sobre `teacher_assignments`: un docente T es
   "guía del curso C" si tiene asignaciones activas con `role = 'primary'`
   para todos los `course_subjects` de C. Tres problemas concretos:

   - **No observable.** Un directivo que asigna materias en la UI nunca
     recibe feedback "este docente ahora es guía del curso X"; la
     inferencia se ejecuta fuera de la transacción y queda invisible para
     el usuario.
   - **No indexable.** La pregunta "¿T es guía de C?" se responde con
     `COUNT(*) FILTER (...)` sobre el grafo de asignaciones en cada
     request. No hay índice que la cubra.
   - **Choca con una columna que ya existe.** La tabla `courses` ya
     tiene `homeroom_teacher_id uuid REFERENCES public.employees(id)`
     (creada en
     [`backend/migration/src/m20260531_220000_create_schema.rs:443`](../../backend/migration/src/m20260531_220000_create_schema.rs)),
     con índice parcial `ix_courses_homeroom_teacher`
     ([`create_schema.rs:473-476`](../../backend/migration/src/m20260531_220000_create_schema.rs)).
     Esa columna significa exactamente "docente-guía del curso" y nunca
     se consultaba con ese rol.

2. **D5 quedó corto en la dimensión pedagógica.** El docente-guía de un
   curso quiere ver cómo van sus estudiantes homeroom en materias que
   él no imparte. ADR-0009 le negaba esa visión por construcción: el
   filtro D5 solo exponía los `course_subjects` donde T tenía
   asignación activa. Esto fuerza al guía a pedir reportes cruzados
   fuera de la app o a recibir la información de manera informal,
   ninguno de los dos alineado con el principio de que el docente con
   `GradeRead` ve el consolidado de notas del docente.

Ninguna de las dos revisiones exige esquema nuevo ni migración. Ambas
se sostienen sobre columnas, índices y tipos ya presentes al cierre de
la migración `m20260531_220000_create_schema`. La revisión es
puramente semántica y documental.

## Decisión

### D3-bis. `courses.homeroom_teacher_id` es la fuente de verdad

La distinción docente-guía vs especialista se materializa en una
columna explícita ya existente, no se deriva por query:

| Patrón | Regla de verdad |
|---|---|
| **Docente-guía del curso C** | `courses.homeroom_teacher_id = T.employee_id` para el curso C en el año escolar activo. |
| **Especialista de los `course_subjects` de S** | Existe `teacher_assignments` activo (no soft-deleted) con `employee_id = T` cuyo `course_subject.subject_id = S`, en el año escolar activo. Sin condición sobre el curso. |

La inferencia anterior de ADR-0009 D3 ("primary en todos los
`course_subjects` del curso implica guía") **se descarta por
completo**. El enum `public.teacher_assignment_role` (`'primary'`,
`'co_teacher'`, `'assistant'`, `'substitute'`) conserva su semántica
operativa original: describe la responsabilidad del docente sobre esa
`course_subject` concreta (responsable principal, co-docente,
asistente, sustituto), no la distinción guía/especialista del curso.
Esto preserva la información de co-docencia sin reasignarle un rol de
alcance.

Consecuencias prácticas:

- **O(1) para "¿T es guía de C?"**: una lectura indexada por
  `ix_courses_homeroom_teacher` en lugar de un `COUNT(*) FILTER`
  sobre el grafo de asignaciones.
- **Observable en la UI**: la pantalla de detalle de un curso muestra
  el guía sin cálculo diferido; la pantalla de detalle de un empleado
  puede listar sus cursos donde figura como guía con un join directo.
- **Transaccional**: cuando se asigna el guía, se hace en la misma
  transacción que el resto de los datos del curso; no se necesita
  recálculo posterior.
- **Reversible**: vaciar `homeroom_teacher_id` de un curso elimina la
  condición de guía sin tocar `teacher_assignments`.

### D5-bis. Homeroom-view (read-only) sobre notas del curso homeroom

D5 base de ADR-0009 decía: el docente con `Role::Teacher` ve, para
los recursos de la superficie D4, los registros cuyo `course_subject_id`
pertenezca a sus `teacher_assignments` activas. **D5 base se conserva
tal cual** y se le suma una segunda fuente de visibilidad, no
sustitutiva:

> Si T es `homeroom_teacher_id` del curso C en el año escolar activo,
> T ve también, **en modo lectura**, los siguientes recursos para
> cualquier estudiante E con `enrollments` activa en C
> (`enrollments.status IN ('active', 'promoted')`,
> `enrollments.school_year_id` = año activo,
> `enrollments.deleted_at IS NULL`):

| Recurso | Condición sobre la fila | Alcance |
|---|---|---|
| `student_evaluation_grades` | `evaluation.course_subject_id` pertenece a un `course_subject` de C. | Read-only. Sin POST/PATCH/DELETE. |
| `term_subject_results` | `course_subject_id` pertenece a un `course_subject` de C. | Read-only. Sin POST/PATCH/DELETE. |

Quedan **fuera** del homeroom-view:

- `evaluations` (la planificación de evaluaciones): no se exponen al
  guía las planificaciones de materias que no imparte. Si producto lo
  pide, es un ADR futuro.
- `schedule_slots`: mismo razonamiento; queda para ADR futuro si
  producto decide que el guía vea horarios de materias que no enseña.
- `enrollments` y `students` per-se: no se exponen filas adicionales;
  el guía ve los estudiantes homeroom **a través** de las notas y
  consolidados, no como recurso navegable independiente.
- `classrooms`: ADR-0009 ya las dejó fuera del filtro D5; se
  mantienen fuera.

### D5-bis.1. No se introduce un nuevo `PermissionMarker`

La matriz RBAC de [`backend/src/core/authz.rs`](../../backend/src/core/authz.rs)
queda en sus 30 marcadores (15 pares Manage/Read). El homeroom-view
**no es un permiso nuevo**: es un **filtro de scope adicional** que se
suma al filtro D5 base, sobre el mismo `GradeRead` que ya posee el
docente. La autoridad sigue siendo `authz.rs`; el alcance se ensancha
en una capa superior. Esto evita que el conteo de permisos crezca
indefinidamente por cada variación de alcance.

### D5-bis.2. La visibilidad rastrea el valor actual

La regla D5-bis lee `courses.homeroom_teacher_id` **en el momento de
la consulta**. Sin snapshot histórico en esta iteración:

- Si T deja de ser guía del curso C (se vacía la columna o se cambia
  a otro empleado), T pierde inmediatamente el homeroom-view sobre
  los estudiantes de C.
- Si T pasa a ser guía de C, gana inmediatamente el homeroom-view.
- Si un estudiante se retira de C y se matricula en C', la visibilidad
  del guía de C desaparece y aparece la del guía de C' sin código
  especial.

Si producto decide que las notas ya cerradas deben seguir visibles
para quien ERA guía al cierre del lapso, eso exige un snapshot (por
ejemplo, una columna `closed_by_homeroom_teacher_id` en
`term_subject_results` o un evento de cierre que registre el guía
vigente). Queda como **Pendiente a futuro**, no se implementa aquí.

### D5-bis.3. Coexistencia con D5 base

Un docente T que es a la vez guía del curso C y especialista de la
materia S dentro de C ve la **unión** de las dos visibilidades, sin
duplicados. La query canónica usa `UNION` (no `UNION ALL`) entre el
conjunto base y el conjunto homeroom-view; cualquier intersección
(coincidir en un `course_subject_id` por ambos caminos) se deduplica.

## Consecuencias

### Positivas

- Cero esquema nuevo, cero migración, cero cambio en `authz.rs`. La
  columna y el índice ya existían desde la migración inicial.
- La distinción guía/especialista pasa de **derivada** a **explícita
  en la DB**, alineada con el principio "PostgreSQL como autoridad
  final de integridad" (`TECHNICAL_DESIGN.md`).
- La pregunta "¿T es guía de C?" pasa de O(`course_subjects × assignments`)
  a O(log n) con el índice `ix_courses_homeroom_teacher`.
- El homeroom-view cubre un hueco pedagógico real sin romper el
  principio de que el docente sigue sin permisos sobre matrículas
  globales o aulas (D4 base).
- ADR-0010 sigue siendo totalmente aditivo respecto a ADR-0009: las
  cinco decisiones restantes (D1, D2, D4, D6, D7) sobreviven
  inalteradas. Si en una iteración futura se divide `Coordinator`,
  se introduce `employee_id` al JWT (D7-bis) o se amplía D4 a
  `Enrollment*`/`Student*`, este ADR no se rompe.

### Negativas

- El enum `teacher_assignment_role` ya no se usa para discriminar
  guía/especialista. Si alguien lo lee esperando ese significado,
  obtendrá un resultado incorrecto. Mitigación: este ADR documenta
  explícitamente la nueva semántica del enum y `DATABASE.md` se
  actualiza para reflejarlo.
- Un docente puede ser `homeroom_teacher_id` de un curso sin tener
  ninguna `teacher_assignments` activa sobre los `course_subjects`
  de ese curso (caso límite: guía de un curso recién creado al que
  aún no se le asignaron docentes por materia). Esta iteración no
  añade un CHECK constraint que lo impida; la validación queda como
  **Pendiente a futuro** para una iteración de implementación con
  código de servicio.
- Sin snapshot histórico (D5-bis.2), un cambio de guía a mitad de año
  modifica retroactivamente la visibilidad sobre notas ya cerradas
  para el guía saliente. Si producto pide preservar la visibilidad
  histórica, será un ADR aditivo.

### Riesgos y mitigaciones

- **R1**: cambio de semántica del enum `teacher_assignment_role` puede
  sorprender a quien lo leyera como discriminador de guía.
  *Mitigación*: este ADR actualiza `DATABASE.md` y `TECHNICAL_DESIGN.md`
  para que la lectura sea coherente.
- **R2**: guía "sin horas" (homeroom_teacher_id sin teacher_assignments).
  *Mitigación*: validación cruzada listada en "Pendiente a futuro";
  no se añade constraint en esta iteración documental.
- **R3**: cambio de guía a mitad de año afecta visibilidad histórica.
  *Mitigación*: snapshot histórico listado en "Pendiente a futuro"
  si producto lo requiere.
- **R4**: lectura cruzada del homeroom-view como "bypass" de la matriz
  de permisos. *Mitigación*: ADR-0010 D5-bis.1 explica explícitamente
  que el filtro opera sobre `GradeRead`, no introduce un permiso
  nuevo; la autoridad sigue siendo `authz.rs`.

## Queries canónicas

Reemplazan a las del apéndice de ADR-0009.

**¿T es guía del curso C?**

```sql
SELECT 1
FROM   courses c
WHERE  c.id = $course_id
  AND  c.homeroom_teacher_id = $employee_id
  AND  c.deleted_at IS NULL;
```

(O equivalente: `SELECT homeroom_teacher_id FROM courses WHERE id = $course_id AND deleted_at IS NULL;` y comparación en servicio.)

**Asignaciones activas de un docente en el año escolar activo**
(sigue siendo útil para D5 base):

```sql
SELECT ta.course_subject_id
FROM   teacher_assignments ta
JOIN   course_subjects cs ON cs.id = ta.course_subject_id
JOIN   courses c          ON c.id  = cs.course_id
WHERE  ta.employee_id = $1
  AND  ta.deleted_at IS NULL
  AND  ta.status = 'active'
  AND  c.school_year_id = (
         SELECT id FROM school_years
         WHERE  is_archived = false
         ORDER  BY start_date DESC
         LIMIT  1
       );
```

**Filtro D5 + D5-bis sobre `student_evaluation_grades` (ejemplo):**

```sql
WITH base_scope AS (
  SELECT DISTINCT ta.course_subject_id
  FROM   teacher_assignments ta
  JOIN   course_subjects cs ON cs.id = ta.course_subject_id
  JOIN   courses c          ON c.id  = cs.course_id
  WHERE  ta.employee_id = $teacher_employee_id
    AND  ta.deleted_at IS NULL
    AND  ta.status = 'active'
    AND  c.school_year_id = (
           SELECT id FROM school_years
           WHERE  is_archived = false
           ORDER  BY start_date DESC
           LIMIT  1
         )
),
homeroom_scope AS (
  SELECT cs.id AS course_subject_id
  FROM   courses c
  JOIN   course_subjects cs ON cs.course_id = c.id
  WHERE  c.homeroom_teacher_id = $teacher_employee_id
    AND  c.deleted_at IS NULL
    AND  c.school_year_id = (
           SELECT id FROM school_years
           WHERE  is_archived = false
           ORDER  BY start_date DESC
           LIMIT  1
         )
),
scope AS (
  SELECT course_subject_id FROM base_scope
  UNION
  SELECT course_subject_id FROM homeroom_scope
)
SELECT g.*
FROM   student_evaluation_grades g
JOIN   evaluations e ON e.id = g.evaluation_id
WHERE  e.course_subject_id IN (SELECT course_subject_id FROM scope)
  AND  [otros filtros del endpoint];
```

La lectura sobre `term_subject_results` es análoga, usando
`course_subject_id` directamente. El flag `homeroom_view_only` (true
para guía sin asignación sobre esa `course_subject`) se calcula
en servicio para que el handler rechace POST/PATCH/DELETE con 403
sobre filas que entran solo por el camino homeroom.

## Alcance por módulo

| Módulo / archivo | Impacto de este ADR |
|---|---|
| `backend/src/core/authz.rs` | Sin cambios. La matriz de 30 permisos se mantiene. |
| `backend/src/core/extraction.rs` | Sin cambios en esta iteración. |
| `backend/src/core/jwt.rs` | Sin cambios (D7 de ADR-0009 sigue intacto). |
| `backend/src/modules/identity/` | Sin cambios en esta iteración. |
| `backend/src/modules/enrollments/` | Sin cambios. `courses.homeroom_teacher_id` ya soporta el nuevo modelo (D3-bis). |
| `backend/src/modules/grading/` | Sin cambios en esta iteración. Los repositorios modifican su firma cuando se implemente D4 + D5 + D5-bis. |
| `backend/src/modules/scheduling/` | Sin cambios. |
| `backend/src/modules/directory/`, `academic_calendar/` | Sin cambios. |
| `frontend/src/app/core/auth/permissions.ts` | Sin cambios. |
| `frontend/src/app/core/session/session.service.ts` | Sin cambios. |
| Frontend features | Sin cambios hasta que se construyan las rutas que consuman el filtro. |

## Pendiente a futuro (no implementar)

- Implementación efectiva de D4 + D5 + D5-bis (filtro base + filtro
  homeroom-view) en los repositorios de `grading`. Iteración
  posterior; primero este ADR debe ser aceptado.
- Validación cruzada "docente con `homeroom_teacher_id` debe tener al
  menos una `teacher_assignments` activa en un `course_subject` del
  curso" (CHECK constraint o validación de servicio).
- Snapshot histórico del guía en `term_subject_results` (columna
  `closed_by_homeroom_teacher_id` o equivalente) si producto decide
  preservar visibilidad sobre notas ya cerradas tras un cambio de
  guía.
- Tests de integración (testcontainers) con `Teacher` que cubran los
  casos:
  - (a) docente sin asignaciones recibe lista vacía en D5 base.
  - (b) docente con asignación activa recibe solo sus `course_subjects`.
  - (c) `Director`/`Coordinator`/`Administrative` siguen viendo todo
    sin filtro.
  - (d) docentes concurrentes no se pisan.
  - **(e) guía del curso C ve notas de sus homeroom-students en
    materias que no enseña** (D5-bis).
  - **(f) ex-guía pierde el homeroom-view tras desvincularse** (D5-bis.2).
  - **(g) cambio de curso del estudiante transfiere la visibilidad al
    nuevo guía** (D5-bis.2).
  - **(h) guía sin asignación activa sobre una `course_subject`
    recibe 403 al intentar POST/PATCH/DELETE en ese recurso** (D5-bis.1).
- Ampliación futura de D5-bis a `evaluations` y/o `schedule_slots`
  si producto lo pide (ADR aditivo).
- División del rol `Coordinator` si producto lo pide.
- Cuentas de estudiantes/representantes (sigue cerrado por
  [ADR-0008](./0008-student-guardian-account-model.md)).
- Caché en memoria para `find_employee_by_user_id` (ADR-0009 D7) si
  la latencia del lookup lo justifica.
- Refresh tokens y revocación (Fase 5–6 del
  [roadmap](../architecture/ROADMAP.md)).
- `EmployeeManage`/`EmployeeRead` y `UserManage`/`UserRead` para
  `Teacher` (actualmente sin acceso, ADR-0003).
- Eventual adición de `employee_id` al `Claims` (ADR-0009 D7-bis) si
  la latencia del lookup lo justifica.

## Referencias

- [ADR-0009 — Modelo de alcance para docentes](./0009-teacher-scope-model.md)
  — superseded parcialmente por este ADR (D3 se sustituye, D5 se
  extiende; el resto sobrevive).
- [ADR-0003 — Modelo RBAC mínimo](./0003-minimal-rbac-model.md) —
  RBAC vigente; este ADR no modifica la matriz.
- [ADR-0008 — Modelo de cuenta para estudiantes y representantes](./0008-student-guardian-account-model.md)
  — menciona el componente ABAC que este ADR concreta parcialmente.
- [`backend/src/core/authz.rs`](../../backend/src/core/authz.rs) —
  autoridad de la matriz de permisos (sin cambios en esta iteración).
- [`backend/src/core/extraction.rs`](../../backend/src/core/extraction.rs)
  — `AuthUser` actual; sin `employee_id` (D7 de ADR-0009 sobrevive).
- [`backend/migration/src/m20260531_220000_create_schema.rs:443`](../../backend/migration/src/m20260531_220000_create_schema.rs)
  — `courses.homeroom_teacher_id`, la columna que este ADR promueve
  a fuente de verdad.
- [`backend/migration/src/m20260531_220000_create_schema.rs:473-476`](../../backend/migration/src/m20260531_220000_create_schema.rs)
  — `ix_courses_homeroom_teacher`, índice parcial sobre la columna.
- [`backend/migration/src/m20260531_220000_create_schema.rs:527-583`](../../backend/migration/src/m20260531_220000_create_schema.rs)
  — `teacher_assignments`; el enum `teacher_assignment_role` conserva
  su semántica operativa original (responsabilidad sobre la materia),
  no la distinción guía/especialista.
- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md),
  sección "Autenticación y autorización" — actualiza la nota.
- [`docs/security/hardening.md`](../security/hardening.md),
  sección "Autorización" — actualiza la nota sobre ABAC parcial.
- [`CONTEXT.md`](../../CONTEXT.md), "Decisiones abiertas" — actualiza
  la entrada sobre el alcance del modelo.
- [`docs/architecture/ROADMAP.md`](../architecture/ROADMAP.md),
  Iteración 9b — registra este ADR.