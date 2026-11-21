# ADR-0018: Directorio con búsqueda en servidor y altas atómicas

## Status

Accepted

## Date

2026-11-21

## Context

El directorio (`people`, `employees`, `students`, `guardians`,
`student_guardians`) exponía listados paginados sin filtros de búsqueda: los
componentes Angular filtraban localmente sobre la página cargada, de modo que
no podían encontrar a una persona fuera de la primera página. Tampoco existía
una forma de dar de alta a un estudiante con sus representantes y su matrícula
en un solo paso: el flujo encadenaba cuatro peticiones HTTP independientes y,
si fallaba la última (por ejemplo, cupo agotado o cuenta duplicada), quedaban
personas, estudiantes y vínculos huérfanos.

La migración de la base es la fuente de verdad del schema y no se introduce
ninguna tabla ni columna nueva en este bloque. Los índices parciales ya
existentes (`ux_people_document_active`, `ux_students_code_active`,
`ux_student_guardian`, `ux_student_primary_guardian`,
`ux_enrollments_one_current_per_student_year`, `ux_users_username_lower`,
`ux_users_email_lower`) siguen siendo el backstop de las invariantes que se
validan en los servicios.

## Decision

### Búsqueda en servidor

- `GET /people/search` recibe **documento exacto** (`document_type` +
  `document_number`, normalizado con `normalize_document`) o `q` (mínimo 3
  caracteres) de forma excluyente. Devuelve hasta 10 `PersonSearchHit` con los
  datos de la persona aplanados, sus perfiles activos (chips de
  empleado/estudiante/representante) y `linked_students_count` solo cuando el
  perfil de representante existe. El orden prioriza coincidencia exacta de
  documento, prefijo de apellido y apellido/nombre ascendente.
- `GET /students`, `GET /employees`, `GET /guardians` aceptan `q` con `ILIKE`
  sobre nombre, apellido y documento; los estudiantes además filtran por
  `student_code`, `school_year_id`, `course_id` y `enrollment_status`
  (`enrolled`/`unenrolled`) y empleados por `employee_type`.
- `GET /courses` informa `enrolled_count` con un `GROUP BY course_id` en lote,
  y `GET /school-years` acepta `?status=` validado con `parse_status`.
- Los campos nuevos de los listados (`current_course`, `primary_guardian`,
  `enrolled_count`) son `Option` con `skip_serializing_if` para no alterar los
  contratos de `GET /students/{id}` y `GET /courses/{id}`. Los badges de acceso
  (`has_user`, `user_active`) se resuelven con un lookup batch de `users` por
  `employee_id`. Todos los enriquecimientos usan consultas por lote, sin N+1.

### Altas compuestas atómicas

- `POST /students/full` y `POST /employees/full` abren **una sola transacción**
  y revierten todo ante cualquier error (`drop` de la transacción = ROLLBACK).
  No hay endpoints nuevos para las piezas: se extraen helpers
  `create_in_txn` de `students`, `employees` y `enrollments` y se reutilizan
  desde los servicios compuestos sin tocar los endpoints sueltos.
- El código de la matrícula y del estudiante sigue derivándose en el servicio;
  el SAVEPOINT de `EST-####` se conserva dentro de la transacción mayor.
- Los códigos de conflicto distinguen el bloque que falló:
  `person_document_taken` para la persona del estudiante/empleado y
  `guardian_document_taken` para un representante nuevo. Para ello
  `people::create_in_txn_with_code` parametriza el código del índice único
  `ux_people_document_active`.
- Los permisos son condicionales y se comprueban **antes de abrir la
  transacción**: `StudentManage`/`EmployeeManage` siempre, `GuardianManage` si
  hay representantes, `EnrollmentManage` si hay matrícula y `UserManage` si
  hay cuenta. Ante falta de permiso responden `403 forbidden`.
- No se crean migraciones ni se regeneran entidades de `_entities/`. Las
  validaciones de forma siguen en `views/`, la orquestación en `services/` y
  los handlers siguen finos.

## Consequences

- Las altas compuestas son todo-o-nada: un cupo agotado, dos representantes
  primarios o un alias de usuario tomado no dejan rastros parciales. Los tests
  lo verifican contando filas en seis tablas antes y después de cada fallo.
- Los listados siguen siendo paginados por Loco; los filtros se aplican en SQL
  antes de la paginación, de modo que `total_items` refleja el conjunto filtrado.
- `current_course` se resuelve contra el año escolar indicado o, en su defecto,
  el año activo; sin año activo, `enrolled` devuelve vacío y `unenrolled`
  devuelve todos (no hay año contra el que evaluar la matrícula).
- Los DTOs aditivos usan `skip_serializing_if`, por lo que los clientes actuales
  que no los conocen no ven cambios en el detalle ni en las altas sueltas.
- El RBAC condicional se cubre con tests unitarios del helper del controlador
  porque ningún rol del sistema tiene, a la vez, el permiso base y solo una
  parte de los permisos condicionales; los tests HTTP comprueban los casos
  alcanzables (docente sin `StudentManage`, administrativo sin `EmployeeManage`).
