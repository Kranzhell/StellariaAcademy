# ADR-0009 — Modelo de alcance para docentes

- Estado: Accepted
- Fecha: 2026-08-10
- Decisor: Producto + dirección técnica
- Contexto: Cierre parcial de las decisiones abiertas arrastradas desde Fase 0 sobre la combinación de roles y permisos, y el modelo RBAC/ABAC.

> **Superseded parcialmente por [ADR-0010](./0010-teacher-scope-revision.md)
> (2026-08-11): D3 se sustituye** (la distinción docente-guía vs
> especialista deja de ser inferible por query y pasa a leerse de la
> columna explícita `courses.homeroom_teacher_id`), **y D5 se
> extiende** con un permiso-de-scope read-only (homeroom-view) sobre
> `student_evaluation_grades` y `term_subject_results` para los
> estudiantes del curso homeroom del guía. Las demás decisiones de
> este ADR (D1, D2, D4, D6, D7) sobreviven intactas.
>
> **Extendido por [ADR-0011](./0011-teacher-can-write-grades.md)
> (2026-08-23):** el rol `Teacher` recibe `EvaluationManage` y
> `GradeManage` para sus `course_subjects`, sujeto a las restricciones
> de `TeacherScope.base_course_subject_ids` y de
> `evaluation.status = 'published'`. La regla del alcance de lectura
> (D5 + D5-bis) no se modifica; ADR-0011 sólo añade la superficie de
> escritura y la validación de `scale_mismatch`.

## Contexto

El modelo RBAC mínimo definido en [ADR-0003](./0003-minimal-rbac-model.md)
(Accepted, 2026-06-28) deriva el rol del usuario autenticado de
`employees.employee_type` y lo incrusta en el JWT. La matriz de permisos
está completamente cubierta por 30 marcadores (15 pares Manage/Read)
declarados en [`backend/src/core/authz.rs`](../../backend/src/core/authz.rs).

Tres hechos del estado actual motivan este ADR:

1. **El permiso no es alcance.** Un usuario con rol `Teacher` y los 13
   permisos `*Read` puede listar todos los estudiantes, todas las
   matrículas, todas las notas, todos los cursos y todos los horarios
   del sistema. No existe filtro por recurso (ABAC). El modelo SAGAC,
   del que se extrajo referencia para esta discusión, sí lo hacía: el
   `LoginResult` de SAGAC incluía `curso_id` y `materia_ids` para que
   cliente y servidor resolvieran el alcance del docente sin
   re-consultar. Stellaria no tiene nada equivalente.

2. **El modelo de datos ya expresa los dos patrones SAGAC sin esquema
   adicional.** La tabla `teacher_assignments`
   ([`backend/migration/src/m20260531_220000_create_schema.rs:527-583`](../../backend/migration/src/m20260531_220000_create_schema.rs))
   relaciona un `employees` (docente) con un `course_subjects` (par
   curso-materia). Un docente es **guía de un curso** si tiene
   asignaciones activas para todos los `course_subjects` de ese curso;
   es **especialista** si tiene asignaciones para un único `subject_id`
   distribuidas en N cursos. Esto cierra la duda de si hace falta
   dividir `EmployeeType`: no hace falta.

3. **El join JWT → employee está ausente.** `users.employee_id` es la
   llave ([`backend/src/entities/users.rs:12-13`](../../backend/src/entities/users.rs)),
   pero ni `Claims`
   ([`backend/src/core/jwt.rs:10-21`](../../backend/src/core/jwt.rs)), ni
   `AuthUser`
   ([`backend/src/core/extraction.rs:7-11`](../../backend/src/core/extraction.rs)),
   ni `LoginResponse`
   ([`backend/src/modules/identity/dto.rs:34-41`](../../backend/src/modules/identity/dto.rs)),
   ni `SessionUser`
   ([`frontend/src/app/core/session/session.service.ts:19-23`](../../frontend/src/app/core/session/session.service.ts))
   la exponen. Cualquier filtro de alcance por docente en el backend
   requiere resolver `user_id → employee_id` por request.

## Decisión

### D1. `Director` y `Coordinator` permanecen idénticos

Ambos roles conservan los 30 permisos como superusuarios. Las dos
ramas en `authz.rs:41-73` son textualmente iguales y se mantienen
así. Si producto pide divergencia futura (p. ej. `Coordinator` como
jefe de departamento con subconjunto de permisos), será un ADR aditivo;
no se rompe compat con esta decisión.

### D2. No se divide `EmployeeType::Teacher`

Se mantiene un único `EmployeeType::Teacher` con un único
`Role::Teacher`. No se introducen `DocenteGuía` ni `Especialista`
como variantes. La cardinalidad y el alcance son **datos del grafo
de asignaciones**, no permisos distintos. Esto preserva la
simplicidad del RBAC y evita una migración destructiva.

### D3. La distinción docente-guía vs especialista es solo inferible

La distinción **no** se materializa en una columna, flag ni vista
cacheada. Es siempre **derivada por query** sobre
`teacher_assignments` en el momento de la consulta. Esto significa:

- Cero esquema nuevo.
- Cero UI para asignar "este docente es guía".
- Si en una iteración futura la UI necesita mostrar la distinción
  (p. ej. un dashboard "docentes guías de la institución"), se
  calculará al vuelo desde el grafo de asignaciones.

| Patrón | Inferencia desde `teacher_assignments` |
|---|---|
| **Docente-guía de un curso C** | Docente T tiene asignaciones activas con `role = 'primary'` para todos los `course_subjects` de C. |
| **Especialista de una materia S** | Docente T tiene asignaciones activas para `course_subjects` cuyo `subject_id = S`, distribuidas en N cursos. |

El índice parcial `ux_teacher_assignments_one_primary_active`
([`create_schema.rs:571-574`](../../backend/migration/src/m20260531_220000_create_schema.rs))
garantiza un único `primary` por `course_subject_id`, lo que hace la
inferencia inequívoca.

### D4. Superficie del filtro de alcance para `Teacher`

El filtro aplica únicamente a los siguientes recursos:

| Recurso | Endpoints |
|---|---|
| `evaluations` | `grading/controllers.rs:25-54` |
| `student_evaluation_grades` | `grading/controllers.rs:65-119` |
| `term_subject_results` | `grading/controllers.rs:128-137` |
| `schedule_slots` | `scheduling/controllers.rs:62-89` |

`classrooms` queda **fuera** del filtro: las aulas son infraestructura
compartida y todos los usuarios con `ClassroomRead` las ven
completas. El resto de recursos `*Read` (Enrollment, Student, Course,
TeacherAssignment, Subject, Employee, Person, Guardian,
AcademicCalendar, User) **no** se filtran: el docente con `*Read`
correspondiente los sigue viendo en su totalidad.

`Director`, `Coordinator` y `Administrative` **no** se filtran:
conservan visión global por su rol. El filtro aplica solo a
`Role::Teacher`.

### D5. Regla de visibilidad

Un docente con `Role::Teacher` ve, para cada recurso dentro de la
superficie D4, únicamente los registros cuyo `course_subject_id`
pertenezca al conjunto de asignaciones activas del docente en el año
escolar activo.

Formalmente:

```text
visible_resources(T) = { r ∈ resources |
                         r.course_subject_id ∈
                         active_assignments(T, current_school_year) }
```

donde:

- `T` = `employee_id` del docente autenticado, resuelto por
  `find_employee_by_user_id(T_user)` desde el JWT (D7).
- `current_school_year` = el `school_year` con `is_archived = false`
  (en esta iteración se asume un único año activo a la vez; si en
  el futuro se permite más de uno, la regla se ajusta para
  considerar todos los no-archivados o el que la UI seleccione
  explícitamente).
- `active_assignments(T, Y)` = conjunto de `course_subject_id`
  tales que existe `teacher_assignments` con `employee_id = T`,
  `status = 'active'`, `deleted_at IS NULL`, y el `course_subject`
  pertenece a un curso de `school_year_id = Y`.

**No se hace distinción entre docente-guía y especialista en esta
regla.** Ambos ven solo los `course_subjects` donde tienen
asignación activa. La regla es uniforme.

### D6. Capacidades requeridas; estrategia de implementación diferida

La implementación del filtro D4–D5 requiere que el backend disponga
de las siguientes **capacidades** (no se decide aquí la
**estrategia** de implementación):

1. **Resolver `user_id → employee_id`**: para el usuario autenticado,
   obtener su `employee_id` consultando `users.employee_id`.
2. **Listar `course_subject_id` activos**: para un `employee_id` y
   un `school_year_id`, devolver el conjunto de `course_subject_id`
   donde el docente tiene asignación activa (sin N+1).
3. **Filtrar repositorios**: `list_evaluations_paginated`,
   `list_grades_paginated`,
   `list_term_results_paginated` y
   `list_schedule_slots_paginated` deben aceptar una indicación de
   scope y, cuando el `AuthUser.role == Teacher`, aplicar el filtro
   `course_subject_id IN (...)`. Para otros roles, la query queda
   intacta.

La **estrategia concreta** — ¿extractor de Axum que añade un
`Extension<TeacherScope>` al request, ¿middleware que pre-carga el
scope, ¿filtro explícito en cada repositorio, ¿`ScopeQuery` enum
pasado por el handler — se decide en la iteración de implementación
posterior, donde se investigará qué patrón encaja mejor con la
arquitectura actual del backend (testcontainers, N+1, layering de
servicios vs repositorios). Este ADR solo fija el **qué**, no el
**cómo**.

La implementación se hace con tests de integración (testcontainers)
que cubran: (a) docente sin asignaciones recibe lista vacía; (b)
docente con asignación activa recibe solo sus `course_subjects`;
(c) `Director`/`Coordinator`/`Administrative` siguen viendo todo
sin filtro; (d) docentes concurrentes no se pisan.

### D7. JWT intacto; `employee_id` se consulta por request

El `Claims` actual
([`backend/src/core/jwt.rs:10-21`](../../backend/src/core/jwt.rs))
no se modifica en este ADR ni en la implementación D6. El
`employee_id` se resuelve en cada request mediante una consulta a
`users.employee_id`.

**Razones:**

- Cero impacto sobre tokens ya emitidos: siguen siendo válidos.
- Cero migración de esquema.
- La latencia adicional (1 query por request para docentes) es
  aceptable en esta iteración; se mitiga con caché en memoria
  (mapa `HashMap<user_id, employee_id>` con TTL) si la medición lo
  justifica.
- Si en una iteración futura se decide añadir `employee_id` al JWT,
  el cambio es aditivo: el lookup actúa como fallback mientras
  coexistan tokens viejos y nuevos.

La medición de latencia se documenta en la iteración de
implementación como dato de entrada para una posible decisión
D7-bis futura.

## Queries canónicas

Para referencia (se incluirán como apéndice en la implementación; no
necesitan ser ejecutadas ahora):

**Asignaciones activas de un docente en el año escolar activo:**

```sql
SELECT ta.id, ta.course_subject_id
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

**Detección del patrón docente-guía para un curso C (D3):**

```sql
SELECT
  CASE
    WHEN COUNT(*) FILTER (WHERE ta.employee_id = $1
                            AND ta.role = 'primary'
                            AND ta.status = 'active'
                            AND ta.deleted_at IS NULL) = COUNT(*)
    THEN 'course_guide'
    ELSE 'specialist_or_partial'
  END AS pattern
FROM course_subjects cs
WHERE cs.course_id = $2
  AND cs.deleted_at IS NULL;
```

**Filtro D4 aplicado a `student_evaluation_grades` (ejemplo):**

```sql
SELECT g.*
FROM   student_evaluation_grades g
JOIN   evaluations e ON e.id = g.evaluation_id
WHERE  CASE WHEN $auth_role = 'teacher'
            THEN e.course_subject_id = ANY($scope_course_subject_ids)
            ELSE TRUE
       END
  AND  [otros filtros del endpoint];
```

## Consecuencias

### Positivas

- Cero migración destructiva. Cero cambio de esquema. Cero cambio de
  permisos en `authz.rs`. La matriz actual se mantiene intacta.
- La UI puede construirse sobre datos existentes; no se necesita
  flag ni columna nueva para distinguir docente-guía de
  especialista.
- Cuando se implemente, el docente verá menos datos sensibles:
  solo las notas y horarios de los `course_subjects` donde enseña.
  Cierra el hueco más agudo del modelo SAGAC-era sin levantar una
  segunda partición de roles.
- El ADR es **totalmente reversible**: añadir un nuevo
  `EmployeeType`, dividir `Teacher`, ampliar el alcance a
  `Enrollment*`/`Student*`, o cambiar D7 a JWT-con-claim son todos
  cambios aditivos.
- Documenta explícitamente la diferencia entre SAGAC y Stellaria:
  SAGAC codificaba la distinción en el JWT; Stellaria la codifica
  en datos de asignación.

### Negativas

- El docente seguirá viendo todos los estudiantes, todas las
  matrículas, todos los cursos y todas las aulas del sistema con
  sus permisos `*Read` (D4). Si se quiere scope sobre esos
  recursos, es un ADR futuro.
- La distinción docente-guía vs especialista no es **observable**
  desde la UI actual de asignación. Un directivo que asigna
  materias no recibe feedback "este docente ahora es guía del
  curso X" porque la UI no agrega ese dato. Se documenta como
  ticket UX para una iteración futura.
- El join `user_id → employee_id` añade una query por request
  para docentes autenticados. Mitigable con caché en memoria; se
  decide en la implementación.
- El filtro cubre `Grade*` y `schedule_slots`; no cubre
  `Enrollment*`, `Student*` ni `Classroom*`. Si producto decide
  que un docente no debe ver matrículas globales, este ADR queda
  corto.

### Riesgos y mitigaciones

- **R1**: la implementación futura del filtro podría romper tests
  de integración existentes que asumen visión global.
  *Mitigación*: los tests existentes usan usuarios con rol
  `Director`/`Coordinator`/`Administrative` y siguen viendo todo;
  los nuevos tests con `Teacher` validan el scope.
- **R2**: si producto decide más adelante que un docente NO debe
  ver matrículas globales, este ADR queda corto.
  *Mitigación*: ADR futuro aditivo; nada se rompe.
- **R3**: el join `user_id → employee_id` añade una query por
  request.
  *Mitigación*: caché en memoria con TTL; medir latencia en la
  iteración de implementación.
- **R4**: la heurística de "año escolar activo" asume un único
  año no archivado. Si se permite más de uno, la regla de
  visibilidad queda ambigua.
  *Mitigación*: la UI debe permitir al docente seleccionar el
  año; el backend acepta `school_year_id` como parámetro
  explícito del filtro (default al activo si no se provee).

## Alcance por módulo

| Módulo | Impacto de este ADR |
|---|---|
| `backend/src/core/authz.rs` | Sin cambios. La matriz de 30 permisos se mantiene. |
| `backend/src/core/extraction.rs` | Sin cambios en esta iteración documental. |
| `backend/src/core/jwt.rs` | Sin cambios (D7: JWT intacto). |
| `backend/src/modules/identity/` | Sin cambios en esta iteración. El helper de capacidad D6.1 se añade cuando se implemente. |
| `backend/src/modules/enrollments/` | Sin cambios. `teacher_assignments` ya soporta ambos patrones (D3). |
| `backend/src/modules/grading/` | Sin cambios en esta iteración. Los repositorios modifican su firma cuando se implemente D4–D5. |
| `backend/src/modules/scheduling/` | Sin cambios en esta iteración. El filtro sobre `schedule_slots` se implementa cuando se implemente D4–D5. |
| `backend/src/modules/directory/`, `academic_calendar/` | Sin cambios. |
| `frontend/src/app/core/auth/permissions.ts` | Sin cambios. |
| `frontend/src/app/core/session/session.service.ts` | Sin cambios. Cuando se implemente D4, `SessionUser` ganará un campo opcional `employeeId`. |
| Frontend features | Sin cambios hasta que se construyan las rutas que consuman el filtro. |

## Pendiente a futuro (no implementar)

- D4 + D5 + D6 + D7 (implementación efectiva del filtro `Grade*` +
  `schedule_slots` para `Teacher`). Iteración posterior; primero
  este ADR debe ser aceptado.
- División del rol `Coordinator` si producto lo pide.
- Cuentas de estudiantes/representantes (sigue cerrado por
  [ADR-0008](./0008-student-guardian-account-model.md)).
- UI/UX para asignar docentes y mostrar la distinción
  docente-guía/especialista al directivo.
- Caché en memoria para `find_employee_by_user_id` (si la
  latencia lo justifica).
- Refresh tokens y revocación (Fase 5–6 del
  [roadmap](../../architecture/ROADMAP.md)).
- `EmployeeManage`/`EmployeeRead` y `UserManage`/`UserRead` para
  `Teacher` (actualmente sin acceso, ADR-0003).
- Eventual adición de `employee_id` al `Claims` (D7-bis) si la
  latencia del lookup lo justifica.

## Referencias

- [ADR-0003 — Modelo RBAC mínimo](./0003-minimal-rbac-model.md) —
  RBAC vigente que este ADR complementa (no sustituye).
- [ADR-0008 — Modelo de cuenta para estudiantes y representantes](./0008-student-guardian-account-model.md)
  — el camino "Reversibilidad" menciona el componente ABAC que
  este ADR concreta parcialmente.
- [`backend/src/core/authz.rs`](../../backend/src/core/authz.rs) —
  la autoridad de la matriz de permisos.
- [`backend/src/core/extraction.rs`](../../backend/src/core/extraction.rs)
  — `AuthUser` actual; sin `employee_id`.
- [`backend/src/core/jwt.rs`](../../backend/src/core/jwt.rs) —
  `Claims` actual; sin `employee_id`.
- [`backend/src/modules/identity/dto.rs`](../../backend/src/modules/identity/dto.rs)
  — `LoginResponse` actual; sin `employee_id`.
- [`backend/migration/src/m20260531_220000_create_schema.rs:527-583`](../../backend/migration/src/m20260531_220000_create_schema.rs)
  — `teacher_assignments`, soporte nativo de ambos patrones (D3).
- [`backend/migration/src/m20260531_220000_create_schema.rs:659-693`](../../backend/migration/src/m20260531_220000_create_schema.rs)
  — `evaluations.teacher_assignment_id`, puente para el filtro
  D4–D5.
- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md),
  sección "Autenticación y autorización" — registra la decisión.
- [`docs/security/hardening.md`](../security/hardening.md),
  sección "Autorización" — actualiza el riesgo "Ausencia de
  autorización".
- [`CONTEXT.md`](../../CONTEXT.md), "Decisiones abiertas" —
  quita "Combinación de roles y permisos".
- Documento histórico `roles-y-permisos.md` (en la raíz del repo)
  — referencia SAGAC; **no** es contrato ni fuente de verdad.
