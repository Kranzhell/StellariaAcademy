# Estrategia de pruebas de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-06-28 |
| Última revisión manual | 2026-06-28 |
| Audiencia | Desarrolladores y asistentes de IA |

## Alcance

Define cómo se prueban el backend y el frontend de Stellaria Academy. La
decisión de fondo está en
[ADR-0004](../decisions/0004-backend-test-strategy.md); este documento fija
convenciones operativas.

## Principios

- Las pruebas verifican **comportamiento** mediante interfaces públicas, no
  implementación.
- Se trabajan en **ciclos verticales** (un test → una implementación → repetir),
  no en bloques horizontales.
- Las pruebas de integración del backend usan PostgreSQL real, no mocks, porque
  las invariantes del esquema (GiST, `citext`, FK compuestas) son el núcleo de
  integridad.
- Cada funcionalidad nueva parte de criterios de aceptación numerados.

## Backend

### Herramientas

| Herramienta | Uso |
|---|---|
| `tower::ServiceExt::oneshot` | Enviar solicitudes HTTP al `Router` real sin abrir un socket. |
| `testcontainers` (imagen `postgres:16`) | Levantar PostgreSQL con las extensiones necesarias por prueba. |
| `migration::Migrator` | Aplicar el esquema completo desde una base vacía. |
| `http-body-util` | Leer el cuerpo de las respuestas en las pruebas. |

### Requisitos

- Docker debe estar disponible en la máquina o runner de CI.
- No se requiere una base de datos externa; testcontainers la provee.

### Layout

```
backend/
  tests/
    common/
      mod.rs        # helper: contenedor, migración, AppState, Router, token
    identity.rs     # pruebas de bootstrap y login
    academic_calendar.rs
```

### Helper común

`tests/common/mod.rs` expone una función que:

1. levanta un contenedor `postgres:16`;
2. aplica `Migrator::up` sobre la base vacía;
3. construye un `AppState` con la conexión del contenedor;
4. monta el `Router` real con ese estado;
5. opcionalmente hace bootstrap y login para obtener un token.

Cada prueba recibe el `Router` y envía solicitudes con `oneshot`.

### Convenciones de nombres

- `behavior_should_result_when_condition`, p. ej.
  `bootstrap_should_return_409_when_user_already_exists`.
- Una aserción principal por prueba cuando sea posible.

### Ejecución

```bash
cargo test                        # todas
cargo test identity               # solo identity
cargo test -- --nocapture         # ver salida
```

### Cobertura

No se fija un porcentaje mínimo. Se priorizan los caminos críticos: éxito,
validación, conflictos de invariantes y autorización.

## Frontend

El frontend usa Vitest con las pruebas generadas por Angular CLI en
`frontend/src/app/app.spec.ts`. No hay pruebas de negocio todavía. Cuando se
implementen, se documentará su convención aquí.

## Criterios de aceptación

Cada funcionalidad nueva registra sus criterios numerados en el PR o en este
documento cuando sean estables. Ejemplo para `academic_calendar`:

1. Crear un año escolar con fechas válidas responde `201`.
2. Solapamiento de fechas entre años responde `409 school_year_overlap`.
3. Marcar un segundo año como `is_current` responde `409 duplicate_current_year`.
4. `term_number` fuera de 1–6 responde `400 validation_error`.
5. Solapamiento de lapsos dentro del mismo año responde `409 term_overlap`.
6. `level_number` duplicado responde `409 level_number_taken`.
7. Un `teacher` autenticado puede listar pero no crear (`403 forbidden`).
8. `GET /api/v1/school-years` devuelve estructura `Page<SchoolYearResponse>` con `items` y `next_cursor: null` cuando no hay resultados.
9. `GET /api/v1/school-years?limit=2` con 3 años devuelve 2 elementos y `next_cursor` no nulo; la página siguiente con ese cursor devuelve el tercero y `next_cursor: null`.
10. `GET /api/v1/school-years/{id}/terms` con año inexistente responde `404`.
11. `GET /api/v1/school-years/{id}/terms` devuelve `Page<AcademicTermResponse>` con `items` y `next_cursor`.
12. `GET /api/v1/academic-levels` devuelve `Page<AcademicLevelResponse>` con `items` y `next_cursor`.
13. `GET /api/v1/school-years/{id}` responde `200` con `SchoolYearResponse`; con id inexistente responde `404`.
14. `GET /api/v1/school-years/{id}/terms/{termId}` responde `200` con `AcademicTermResponse`; con id inexistente o que no pertenece al año responde `404`.
15. `GET /api/v1/academic-levels/{id}` responde `200` con `AcademicLevelResponse`; con id inexistente responde `404`.
16. `GET /api/v1/school-years?cursor=<inválido>` responde `400 validation_error`.

### Subjects (`enrollments`)

1. `POST /api/v1/subjects` con `code` + `name` + `default_grading_scale` válidos
   responde `201` con `id`, `name` y `default_grading_scale` correctos.
2. `POST` con `code` ya usado por otra materia activa responde
   `409 subject_code_taken`.
3. `POST` con `name` ya usado por otra materia activa responde
   `409 subject_name_taken`.
4. `POST` con `report_card_order = 0` responde `400 validation_error`.
5. `POST` con `name` vacío o solo espacios responde `400 validation_error`.
6. `GET /api/v1/subjects` devuelve estructura `Page<T>` con `items` y
   `next_cursor`.
7. `GET /api/v1/subjects?limit=2` con 3 materias devuelve 2 elementos y un
   `next_cursor`; la página siguiente con ese cursor devuelve el resto.
8. `GET /api/v1/subjects/{id}` con id existente responde `200` con la materia.
9. `GET /api/v1/subjects/{id}` con id inexistente responde `404 not_found`.
10. `GET /api/v1/subjects/{id}` con id soft-deleted responde `404 not_found`.
11. `DELETE /api/v1/subjects/{id}` responde `204`; `GET` posterior responde
    `404`.
12. `DELETE /api/v1/subjects/{id}` con id inexistente responde `404`.
13. Un token con `role=teacher` recibe `200` en `GET`, `403` en `POST` y
    `403` en `DELETE`.
14. Un token con `role=director` recibe `201` en `POST`.
15. Tras un `DELETE`, se puede volver a crear una materia con el mismo
    `code` (la unicidad es parcial sobre filas activas).
16. `GET /api/v1/subjects?is_specialty=true` devuelve solo las materias
    marcadas como especialidad.

### Courses (`enrollments`)

1. `POST /api/v1/courses` con `school_year_id`, `academic_level_id`,
   `section` y `max_capacity` válidos responde `201` con `school_year` y
   `academic_level` anidados.
2. Repetir el POST con la misma `(school_year_id, academic_level_id,
   section)` responde `409 course_year_level_section_taken`.
3. `POST` con `school_year_id` inexistente o archivado responde `400
   validation_error`.
4. `POST` con `homeroom_teacher_id` que no es empleado activo responde
   `400 validation_error`.
5. `POST` con `max_capacity = 0` o negativo responde `400
   validation_error`.
6. `GET /api/v1/courses?school_year_id=…` filtra correctamente.
7. `GET /api/v1/courses?academic_level_id=…` filtra correctamente.
12. `GET /api/v1/courses?homeroom_teacher_id=<uuid>` filtra cursos cuyo
    `homeroom_teacher_id` coincide con el UUID; sin filtro se devuelven
    todos los cursos activos (incluyendo cursos sin guía asignado).
8. `GET /api/v1/courses/{id}` con id existente responde `200` con
   `school_year` y `academic_level` poblados.
9. `DELETE /api/v1/courses/{id}` responde `204`; `GET` posterior
   responde `404`.
10. Un token con `role=teacher` recibe `200` en `GET` y `403` en `POST`.
11. `POST` con `homeroom_teacher_id` válido persiste el campo en la
    respuesta.

12. `PATCH /api/v1/courses/{id}` con section/max_capacity/
    homeroom_teacher_id actualiza los campos provistos;
    `homeroom_teacher_id=null` desvincula.
13. `PATCH` con `max_capacity<=0` responde `400 validation_error`.
14. `PATCH` con `homeroom_teacher_id` que no es empleado activo
    responde `400 validation_error`.

### Course subjects (`enrollments`, sub-recurso de courses)

1. `POST /api/v1/courses/{id}/subjects` con `subject_id` válido responde
   `201` con `subject` anidado.
2. `POST` con `subject_id` inexistente o borrado responde `400
   validation_error`.
3. Repetir `POST` con la misma pareja `(course_id, subject_id)` responde
   `409 course_subject_already_in_course`.
4. `POST` sobre un curso inexistente responde `404 not_found`.
5. `GET /api/v1/courses/{id}/subjects` devuelve solo las materias
   asignadas a ese curso, con `subject` anidado.
6. `DELETE /api/v1/courses/{id}/subjects/{subject_id}` responde `204`;
   `GET` posterior no incluye esa materia.
7. `DELETE` con pareja inexistente responde `404 not_found`.
8. Un token con `role=teacher` recibe `200` en `GET` y `403` en
   `POST`.

9. `PATCH /api/v1/courses/{course_id}/subjects/{subject_id}` con
   weekly_hours/grading_scale/report_card_order actualiza los campos.
10. `PATCH` con `weekly_hours<0` responde `400 validation_error`.
11. `PATCH` con `grading_scale` inválido responde `400`.

### Users (`identity`)

1. `POST /api/v1/users` con `employee_id`, `email` y `password`
   válidos responde `201` con `status = "active"` y `employee` anidado.
2. Repetir `email` con otro empleado responde `409 user_email_taken`.
3. Repetir `employee_id` con otro email responde `409
   user_employee_already_linked`.
4. `GET /api/v1/users?limit=N` pagina con `next_cursor` cuando hay más
   resultados.
5. `GET /api/v1/users/{id}` responde `200` con el `employee` anidado.
6. `PATCH /api/v1/users/{id}` con `{"status": "inactive"}` responde
   `200` con el nuevo status.
7. `DELETE /api/v1/users/{id}` sobre el propio director responde
   `409 user_cannot_remove_self`.
8. `DELETE /api/v1/users/{id}` sobre otro usuario responde `204`;
   `GET` posterior muestra `status = "blocked"`.
9. `POST /api/v1/users/{id}/password` con `new_password` válido
   responde `204`.
10. Un token con `role=teacher` recibe `403` en `POST /api/v1/users`.

### Teacher assignments (`enrollments`)

1. `POST /api/v1/teacher-assignments` con `course_subject_id`,
   `employee_id` y `role` válidos responde `201` con
   `course_subject` y `employee` anidados.
2. Crear un segundo `primary` activo sobre el mismo
   `course_subject_id` responde `409
   teacher_assignment_multiple_primary`.
3. Repetir `(course_subject_id, employee_id, role)` activo responde
   `409 teacher_assignment_duplicate`.
4. `workload_percentage` fuera de `[0, 100]` responde `400
   validation_error`.
5. `valid_until < valid_from` responde `400 validation_error`.
6. `GET /api/v1/teacher-assignments?employee_id=…` filtra
   correctamente.
7. `GET /api/v1/teacher-assignments/{id}` responde `200` con las
   relaciones pobladas.
8. `DELETE /api/v1/teacher-assignments/{id}` responde `204`.
9. Un token con `role=teacher` recibe `200` en `GET` y `403` en
    `POST`.

10. `PATCH /api/v1/teacher-assignments/{id}` con role/status/
    workload_percentage actualiza solo los campos provistos.
11. `PATCH` con `role` inválido responde `400 validation_error`.
12. `PATCH` con `workload_percentage=150` responde `400 validation_error`.

### Enrollments (`enrollments`)

1. `POST /api/v1/enrollments` con `student_id`, `school_year_id` y
   `course_id` válidos responde `201` con `status = "active"`,
   `student` y `course` anidados.
2. `POST` con `student_id` inexistente responde `400
   validation_error`.
3. `POST` con `(course_id, school_year_id)` que no se corresponden
   responde `400 validation_error`.
4. Repetir `POST` con un estudiante que ya tiene matrícula activa o
   promovida en el mismo año o curso responde `409
   enrollment_already_exists`.
5. `GET /api/v1/enrollments?student_id=…` filtra correctamente.
6. `GET /api/v1/enrollments?status=…` filtra por estado.
7. `GET /api/v1/enrollments/{id}` responde `200` con relaciones
   pobladas.
8. `PATCH` a `withdrawn` con `withdrawal_date ≥ enrollment_date`
   responde `200` y actualiza el estado.
9. `PATCH` a `withdrawn` sin `withdrawal_date` responde `400
   validation_error`.
10. `PATCH` a `withdrawn` con `withdrawal_date < enrollment_date`
    responde `400 validation_error`.
11. `PATCH` desde un estado terminal (e.g. `withdrawn`) hacia
    cualquier estado responde `409
    enrollment_invalid_status_transition`.
12. `PATCH` de `active` a `promoted` responde `200` y libera el slot
    único del año.
13. `DELETE` responde `204`; un `POST` posterior para la misma
    pareja responde `201` (soft delete libera el slot único).
14. Un token con `role=teacher` recibe `200` en `GET` y `403` en
    `POST`.

### Classrooms (`scheduling`)

1. `POST /api/v1/classrooms` con `code` y opcionalmente `name` y
   `capacity` válidos responde `201` con `id`.
2. Repetir el `code` responde `409 classroom_code_taken`.
3. `capacity <= 0` responde `400 validation_error`.
4. `code` de más de 30 caracteres responde `400 validation_error`.
5. `code` vacío o solo espacios responde `400 validation_error`.
6. `GET /api/v1/classrooms` devuelve estructura `Page<T>` con
   `items` y `next_cursor`.
7. `GET /api/v1/classrooms?limit=2` con 3 aulas devuelve 2 elementos y
   un `next_cursor`; la página siguiente con ese cursor devuelve el
   resto.
8. `GET /api/v1/classrooms/{id}` con id existente responde `200`.
9. `GET /api/v1/classrooms/{id}` con id inexistente responde `404`.
10. `DELETE /api/v1/classrooms/{id}` responde `204`; `GET` posterior
    responde `404`. Crear con el mismo `code` después del delete
    responde `409` (la unicidad de `code` es global, no parcial).
11. Un token con `role=teacher` recibe `200` en `GET`, `403` en `POST`
    y `403` en `DELETE`.

### PATCH edición classrooms (`scheduling`, Iteración 16)

12. `PATCH /api/v1/classrooms/{id}` con `code` válido y único responde
    `200` con el aula actualizada; los campos no enviados permanecen
    iguales.
13. `PATCH /api/v1/classrooms/{id}` con body `{}` responde `400
    validation_error` ("at least one field must be provided").
14. `PATCH /api/v1/classrooms/{id}` con `capacity: 0` o negativo
    responde `400 validation_error`.
15. `PATCH /api/v1/classrooms/{id}` con `code` que choca con el de otro
    aula activa responde `409 classroom_code_taken`.
16. `PATCH /api/v1/classrooms/{id}` con `name: ""` o `name: null`
    responde `200` y limpia el nombre (`set_classroom_name(None)`).
17. `PATCH /api/v1/classrooms/{id}` sobre id inexistente responde `404
    not_found`.

### Schedule slots (`scheduling`)

1. `POST /api/v1/schedule-slots` con `school_year_id`, `term_id`,
   `course_id`, `course_subject_id`, `teacher_assignment_id`,
   `classroom_id`, `day_of_week`, `starts_at` y `ends_at` válidos
   responde `201` con las seis relaciones anidadas.
2. `term_id` que no pertenece al `school_year_id` responde `400
   validation_error`.
3. `teacher_assignment_id` cuyo `course_subject_id` no coincide con
   el del payload responde `409 schedule_fk_inconsistent`.
4. `day_of_week` fuera de `[1, 7]` responde `400 validation_error`.
5. `ends_at <= starts_at` responde `400 validation_error`.
6. `GET /api/v1/schedule-slots?day_of_week=…` filtra correctamente.
7. `GET /api/v1/schedule-slots/{id}` responde `200` con las seis
   relaciones pobladas.
8. `DELETE /api/v1/schedule-slots/{id}` responde `204`.
9. Un token con `role=teacher` recibe `200` en `GET` y `403` en `POST`.
10. **Concurrencia (course):** dos inserciones simultáneas con el mismo
    `(school_year_id, course_id, day_of_week, time_minutes)` resuelven
    en exactamente una respuesta `201 Created` y una `409
    schedule_course_overlap`.
11. **Concurrencia (teacher):** análogo a (10) sobre
    `teacher_employee_id`, esperando `409 schedule_teacher_overlap`.
12. **Concurrencia (classroom):** análogo a (10) sobre `classroom_id`,
    esperando `409 schedule_classroom_overlap`.

### PATCH edición schedule slots (`scheduling`, Iteración 16)

13. `PATCH /api/v1/schedule-slots/{id}` con `day_of_week` y `starts_at`/
    `ends_at` válidos responde `200` con el bloque actualizado; los
    campos no enviados permanecen iguales.
14. `PATCH /api/v1/schedule-slots/{id}` con body `{}` responde `400
    validation_error` ("at least one field must be provided").
15. `PATCH /api/v1/schedule-slots/{id}` con `day_of_week` fuera de
    `[1, 7]` responde `400 validation_error`.
16. `PATCH /api/v1/schedule-slots/{id}` con `ends_at <= starts_at`
    responde `400 validation_error`.
17. `PATCH /api/v1/schedule-slots/{id}` con `term_id: null` o
    `classroom_id: null` responde `200` y limpia el campo
    correspondiente.
18. `PATCH /api/v1/schedule-slots/{id}` que genera solape contra el
    EXCLUDE GIST responde `409` con código `schedule_*_overlap`; los
    cuatro códigos estables (`schedule_course_overlap`,
    `schedule_teacher_overlap`, `schedule_classroom_overlap`,
    `schedule_conflict`) se mapean en el frontend via
    `scheduleOverlapCopy()` en `scheduling.types.ts`.
19. `PATCH /api/v1/schedule-slots/{id}` sobre id inexistente responde
    `404 not_found`.

### People (`directory`, paginación cursor-based — propuesta 0004)

1. `GET /api/v1/people` con menos de `DEFAULT_LIMIT` (20) personas
   activas responde `200` con `{ items: [...], next_cursor: null }`.
2. `GET /api/v1/people` con 21+ personas activas responde `200` con
   `items.length === 20` y `next_cursor` no nulo.
3. `GET /api/v1/people?cursor=<next_cursor>` devuelve la página
   siguiente (filas cuyo `(created_at, id)` es estrictamente menor
   que el cursor, según el orden `created_at DESC, id DESC`).
4. `GET /api/v1/people?limit=2` con 3 personas devuelve 2 elementos y
   `next_cursor`; la página siguiente con ese cursor devuelve la
   tercera.
5. `GET /api/v1/people?limit=2` con 2 personas devuelve 2 elementos y
   `next_cursor: null`.
6. `GET /api/v1/people?cursor=<inválido>` responde `400
   validation_error`.
7. Personas soft-deleted no aparecen en ningún listado.

### Employees (`directory`, paginación cursor-based + filtro)

8. `GET /api/v1/employees?employee_type=teacher` filtra por tipo y
   pagina con el mismo patrón 1–7.
9. `GET /api/v1/employees?employee_type=invalid` responde `400
   validation_error`.

### Students, guardians y link anidado (`directory`)

10. `GET /api/v1/students` y `GET /api/v1/guardians` siguen el mismo
    patrón 1–7 que `/people`.
11. `GET /api/v1/students/{id}/guardians` (anidado) devuelve
    `Page<StudentGuardianResponse>` con los representantes vinculados
    al estudiante y soporta el mismo patrón 1–7.

### PATCH edición (`directory`, Iteración 7)

12. `PATCH /api/v1/people/{id}` con `first_names` y `phone` válidos
    responde `200` con los campos actualizados; los no enviados
    permanecen iguales.
13. `PATCH /api/v1/people/{id}` con body `{}` responde `400
    validation_error` ("at least one field must be provided").
14. `PATCH /api/v1/people/{id}` con `email` inválido (sin `@`)
    responde `400 validation_error`.
15. `PATCH /api/v1/people/{id}` con `email: ""` responde `200` y borra
    el email (`set_person_email(None)`).
16. `PATCH /api/v1/people/{id}` sobre id inexistente responde `404
    not_found`.
17. `PATCH /api/v1/employees/{id}` con `position` y `specialty`
    válidos responde `200` con los campos actualizados.
18. `PATCH /api/v1/employees/{id}` con `employee_code` que choca con
    el código de otro empleado activo responde `409
    employee_code_taken`.
19. `PATCH /api/v1/employees/{id}` con el mismo `employee_code` que
    ya tiene responde `200` (no choca contra sí mismo).
20. `PATCH /api/v1/students/{id}` con `admission_date` válido
    responde `200`; id inexistente responde `404`.
21. `PATCH /api/v1/students/{id}` con `student_code` que choca con el
    código de otro estudiante activo responde `409 student_code_taken`.
22. `PATCH /api/v1/guardians/{id}` con `occupation` válida responde
    `200`; body vacío responde `400 validation_error`.

### Evaluations (`grading`)

1. `POST /api/v1/evaluations` con `course_subject_id`, `term_id`,
   `evaluation_number`, `title` y opcionalmente `weight_percentage`
   válidos responde `201` con `course_subject` y `term` anidados.
2. Repetir `(course_subject_id, term_id, evaluation_number)` activo
   responde `409 evaluation_number_taken`.
3. `weight_percentage` fuera de `[0, 100]` responde `400
   validation_error`.
4. Suma de `weight_percentage` para el mismo `(course_subject_id,
   term_id)` que supera 100 responde `400 validation_error`.
5. `course_subject_id` inexistente o borrado responde `400
   validation_error`.
6. `GET /api/v1/evaluations?course_subject_id=…` filtra
   correctamente.
7. `GET /api/v1/evaluations/{id}` responde `200` con `course_subject`
   y `term` poblados.
8. `DELETE /api/v1/evaluations/{id}` responde `204`; un `POST`
   posterior con el mismo `(course_subject_id, term_id,
   evaluation_number)` responde `201` (soft delete libera el slot
   único parcial).
 9. Un token con `role=teacher` recibe `200` en `GET` y `403` en `POST`.

### Write UI grading (`grading`, Iteración 17)

10. Wizard de creación de evaluación (frontend) cubre los 3 pasos
    vía `<stl-wizard-form-dialog>`: año+curso → materia+docente+lapso →
    detalles (title + evaluation_number + weight + due_on + status +
    description). `currentStep` no avanza si los required del step
    están vacíos.
11. Wizard de creación de nota (frontend) en `GradesListComponent`:
    año+curso → materia → estudiante+evaluación+nota. El cliente
    exige al menos `quantitative_grade` (0–20) o `qualitative_grade`
    (A–E) antes de emitir POST; ambos vacíos producen un
    `errorMessage` localized en el banner del dialog.
12. Wizard de creación de resultado por lapso (frontend) en
    `TermResultsListComponent`: año+lapso+curso → materia+estudiante+nota
    final. Misma validación al menos-uno entre cuantitativa y
    cualitativa. El campo `enrollment_id` se filtra client-side por
    `course_id` activo (sin pasar el id en el payload).
13. Las 3 listas (`evaluations`, `grades`, `term-results`) muestran
    el badge `data-testid="homeroom-badge"` cuando el ítem trae
    `via_homeroom_view: true` (ADR-0010 §D5-bis.3); las 3 lo ocultan
    en caso contrario.

## Referencias

- [ADR-0004](../decisions/0004-backend-test-strategy.md)
- [testcontainers-rs](https://rust.testcontainers.org/)
- Skill TDD (`.agents/skills/tdd/SKILL.md`)
