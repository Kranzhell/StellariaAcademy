# Referencia de la API de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-06-28 |
| Última revisión manual | 2026-06-29 |
| Audiencia | Desarrolladores y asistentes de IA |

## Alcance

Contrato mantenido de los endpoints HTTP públicos del backend. Sustituye a
[`docs/legacy/api.md`](../legacy/api.md) (antes `backend/doc/api.md`), que
se considera histórico. Si hay contradicción con el código, prevalece el
código.

## General

- **Base URL:** `http://<SERVER_HOST>:<SERVER_PORT>/api/v1`
- `Content-Type: application/json` en toda petición con cuerpo.
- Las respuestas de error siguen el formato:

```json
{
  "error": "<codigo>",
  "message": "<descripcion legible>"
}
```

### Códigos de error

| HTTP | `error` | Significado |
|---|---|---|
| 400 | `validation_error` | Datos de entrada inválidos (ver `message`) |
| 401 | `invalid_credentials` | Token ausente, expirado o credenciales incorrectas |
| 403 | `forbidden` | El usuario autenticado no tiene el permiso requerido |
| 403 | `inactive_user` | La cuenta existe pero no está activa |
| 404 | `not_found` | Recurso inexistente o bootstrap no disponible |
| 409 | `bootstrap_done` | Ya existe un usuario; bootstrap no disponible |
| 409 | `email_taken` | El correo ya está registrado |
| 409 | `conflict` | Conflicto de invariante de base de datos (ver `message`) |
| 409 | `person_document_taken` | El documento ya está registrado en otra persona activa |
| 409 | `employee_code_taken` | El código de empleado ya existe |
| 409 | `student_code_taken` | El código de estudiante ya existe |
| 409 | `duplicate_primary_guardian` | El estudiante ya tiene un representante principal |
| 409 | `student_guardian_exists` | El representante ya está vinculado a ese estudiante |
| 500 | `internal_error` | Error inesperado del servidor |
| 500 | `config_error` | Error de configuración en el servidor |
| 409 | `subject_code_taken` | Ya existe una materia activa con ese código |
| 409 | `subject_name_taken` | Ya existe una materia activa con ese nombre |
| 409 | `course_year_level_section_taken` | Ya existe un curso activo con esa sección en el mismo año y nivel |
| 409 | `course_subject_already_in_course` | La materia ya está agregada al curso |
| 409 | `teacher_assignment_multiple_primary` | Ya existe un docente `primary` activo para esa materia del curso |
| 409 | `teacher_assignment_duplicate` | Ya existe una asignación activa con el mismo `(course_subject, employee, role)` |
| 409 | `enrollment_already_exists` | El estudiante ya tiene una matrícula activa o promovida en el mismo año o curso |
| 409 | `enrollment_invalid_status_transition` | Transición de estado no permitida (origen terminal o inválida) |
| 409 | `classroom_code_taken` | Ya existe un aula activa con ese código |
| 409 | `schedule_course_overlap` | Solapamiento con otro bloque del mismo curso (mismo día y hora) |
| 409 | `schedule_teacher_overlap` | El docente ya tiene otro bloque solapado |
| 409 | `schedule_classroom_overlap` | El aula ya está reservada en ese horario |
| 409 | `schedule_fk_inconsistent` | `course_subject_id` o `teacher_assignment_id` no son coherentes entre sí o con el resto del payload |
| 409 | `evaluation_number_taken` | Ya existe una evaluación con ese número para la misma materia y lapso |
| 409 | `grade_already_exists` | Ya existe una nota activa para la misma matrícula y evaluación |
| 409 | `grade_already_voided` | Se intentó supersede/void sobre una nota ya anulada |
| 409 | `grade_concurrent_modification` | Otra operación modificó la nota durante la transacción |
| 409 | `term_result_already_exists` | Ya existe un resultado de materia para esa matrícula, materia y lapso |
| 409 | `user_email_taken` | Ya existe un usuario con ese email |
| 409 | `user_employee_already_linked` | El empleado ya tiene un usuario asociado |
| 409 | `user_cannot_remove_self` | Un director no puede bloquearse a sí mismo |
| 409 | `user_already_blocked` | El usuario ya está bloqueado |

## Autenticación y autorización

Todas las rutas protegidas requieren:

```
Authorization: Bearer <token>
```

El token se obtiene en `POST /api/v1/auth/login`. Es un JWT HS256 con claims
`sub`, `email`, `role`, `iss`, `aud`, `iat`, `nbf`, `exp` y `jti`. Expiración
predeterminada de 8 horas (máximo 24, configurable con `JWT_EXPIRATION_HOURS`).

El claim `role` se deriva de `employees.employee_type` en el login y no puede ser
fijado por el cliente. El extractor `RequirePermission` verifica el permiso
asociado a cada endpoint. Para `directory`, los permisos son `PersonManage`,
`PersonRead`, `EmployeeManage`, `EmployeeRead`, `StudentManage`, `StudentRead`,
`GuardianManage` y `GuardianRead`.

## Endpoints operacionales

Estos endpoints quedan fuera de `/api/v1` porque no son API de negocio.

### `GET /healthz`

Liveness. Responde `200` siempre.

### `GET /readyz`

Readiness. Responde `200` si la base de datos responde; `503` si no.

## Identidad

### `POST /api/v1/auth/bootstrap`

Crea el primer usuario del sistema. Solo funciona si no existe ningún usuario.

Si `BOOTSTRAP_TOKEN` no está configurado, responde `404 not_found`. Si está
configurado, exige el header `X-Bootstrap-Token`.

**Headers:**

| Header | Requerido | Descripción |
|---|---|---|
| `X-Bootstrap-Token` | Condicional | Requerido si `BOOTSTRAP_TOKEN` está configurado. |

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `first_names` | string | Sí | 1–100 caracteres |
| `last_names` | string | Sí | 1–100 caracteres |
| `email` | string | Sí | Contiene `@`, máx 254, case-insensitive |
| `password` | string | Sí | 8–128 caracteres |
| `document_type` | string? | No | `"V"`, `"E"`, `"P"` (con `document_number`) |
| `document_number` | string? | No | Máx 30 (con `document_type`) |
| `gender` | string? | No | `"male"`, `"female"`, `"other"`. Default: `"unspecified"` |
| `phone` | string? | No | Libre |
| `address` | string? | No | Libre |
| `position` | string? | No | Cargo del empleado |

**Respuesta `201`:**

```json
{
  "user_id": "uuid",
  "employee_id": "uuid",
  "person_id": "uuid",
  "email": "correo@instituto.edu"
}
```

### `POST /api/v1/auth/login`

Autentica y devuelve un JWT.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `email` | string | Sí | No vacío |
| `password` | string | Sí | Máx 128 caracteres |

**Respuesta `200`:**

```json
{
  "token": "eyJ...",
  "expires_at": "2026-06-28T20:00:00Z",
  "user_id": "uuid",
  "employee_id": "uuid | null",
  "email": "correo@instituto.edu",
  "role": "director"
}
```

`employee_id` se devuelve como `null` cuando el usuario no está
vinculado a un empleado (casos administrativos sin perfil laboral).
El frontend lo usa para filtrar alcances homeroom en `enrollment`
cuando el rol es `Teacher` (Iteración 12).

## Calendario académico

Reglas VE en [`docs/decisions/0007-academic-calendar-venezuelan-rules.md`](../decisions/0007-academic-calendar-venezuelan-rules.md).

### `POST /api/v1/school-years`

Crea un año escolar. Auto-genera `code` y `name` a partir del año natural de
inicio y crea los 3 lapsos oficiales en la misma transacción.
Requiere `AcademicCalendarManage`.

**Body:**

| Campo | Tipo | Requerido | Default | Validaciones |
|---|---|---|---|---|
| `year_start` | i32 | Sí | — | 2010 ≤ year_start ≤ 2100 |
| `start_date` | date? | No | 1 de septiembre de `year_start` | `>= end_date` |
| `end_date` | date? | No | 31 de julio de `year_start + 1` | `>= start_date` |
| `override_is_current` | bool? | No | `null` (auto) | Si se omite, se calcula en función de si hoy cae dentro del rango. Si se pasa `true`, se desmarca el vigente previo en la misma transacción. |

**Generación automática:**
- `name = "{year_start}-{year_start+1}"` (ej. `"2025-2026"`).
- `code = "SY{year_start}"` (ej. `"SY2025"`).
- `is_archived = false`.

**Lapsos auto-creados:**

| `term_number` | `name` | `start_date` | `end_date` | `is_default` |
|---|---|---|---|---|
| 1 | "Primer Lapso" | `{year_start}-09-01` | `{year_start}-12-15` | true |
| 2 | "Segundo Lapso" | `{year_start+1}-01-05` | `{year_start+1}-04-17` | true |
| 3 | "Tercer Lapso" | `{year_start+1}-04-20` | `{year_start+1}-07-31` | true |

**Errores:**
- `400 validation_error` si `year_start` fuera de rango o fechas invertidas.
- `409 school_year_code_taken` si ya existe otro año con ese `code`.
- `409 school_year_overlap` si el rango solapa con otro año no archivado.
- `409 duplicate_current_year` si `override_is_current = true` y ya hay uno vigente.

### `GET /api/v1/school-years`

Lista años escolares. Requiere `AcademicCalendarRead`. Paginación cursor-based.

**Query params:**

| Campo | Tipo | Default | Descripción |
|---|---|---|---|
| `cursor` | string? | — | Cursor opaco de la página anterior. |
| `limit` | u32? | 20 | Elementos por página (máx 100). |

**Respuesta:** `Page<SchoolYearResponse>` con `items: SchoolYearResponse[]` y `next_cursor: string | null`.

### `GET /api/v1/school-years/{id}`

Obtiene un año escolar por su ID. Requiere `AcademicCalendarRead`.

**Respuesta:** `SchoolYearResponse`. Error `404 not_found` si no existe.

### `PATCH /api/v1/school-years/{id}`

Edita fechas y/o flag de vigente de un año escolar. Requiere `AcademicCalendarManage`.

**Body (todos los campos opcionales):**

| Campo | Tipo | Descripción |
|---|---|---|
| `start_date` | date? | Nueva fecha de inicio. |
| `end_date` | date? | Nueva fecha de fin. Debe ser `>= start_date`. |
| `is_current` | bool? | Forzar el flag de vigente. Si se pasa `true` cuando no lo era, se desmarca el previo en la misma transacción. |
| `is_archived` | bool? | Marcar como archivado. `true` con `is_current = true` devuelve `409 current_and_archived`. |

**Errores:**
- `404 not_found` si el año no existe.
- `400 validation_error` si `end_date < start_date`.
- `409 school_year_overlap` si el nuevo rango solapa.
- `409 duplicate_current_year` si `is_current = true` y ya hay uno vigente.
- `409 current_and_archived` si se intenta archivar el vigente.

### `POST /api/v1/school-years/{id}/terms`

Crea un lapse adicional (después de la creación auto). Requiere `AcademicCalendarManage`.

**Body:**

| Campo | Tipo | Requerido | Default | Validaciones |
|---|---|---|---|---|
| `term_number` | i16 | Sí | — | 1–3, único por año |
| `name` | string? | No | "N° Lapso" | Máx 50 |
| `start_date` | date | Sí | — | ISO 8601 |
| `end_date` | date | Sí | — | `>= start_date`, sin solapamiento dentro del año |
| `is_open` | bool? | No | `false` | Lapso abierto para carga de notas. |
| `force_open` | bool? | No | `false` | Forzar apertura aunque esté cerrado. |
| `is_default` | bool? | No | `false` | Marca los 3 lapsos auto-creados. |

### `PATCH /api/v1/school-years/{id}/terms/{termId}`

Edita fechas o flags de un lapse. Requiere `AcademicCalendarManage`.

**Body (todos los campos opcionales):**

| Campo | Tipo | Descripción |
|---|---|---|
| `name` | string? | Nuevo nombre (vacío permitido). |
| `start_date` | date? | Nueva fecha de inicio. |
| `end_date` | date? | Nueva fecha de fin. |
| `is_open` | bool? | Abrir/cerrar para carga de notas. |
| `force_open` | bool? | Forzar apertura aunque el año esté cerrado. |

### `GET /api/v1/school-years/{id}/terms`

Lista lapsos de un año. Requiere `AcademicCalendarRead`. Paginación cursor-based.

**Query params:**

| Campo | Tipo | Default | Descripción |
|---|---|---|---|
| `cursor` | string? | — | Cursor opaco de la página anterior. |
| `limit` | u32? | 20 | Elementos por página (máx 100). |

**Respuesta:** `Page<AcademicTermResponse>` con `items` y `next_cursor`.

### `GET /api/v1/school-years/{id}/terms/{termId}`

Obtiene un lapse específico. Requiere `AcademicCalendarRead`.

**Respuesta:** `AcademicTermResponse`. Error `404 not_found` si no existe o no pertenece al año.

### `POST /api/v1/academic-levels`

Crea un nivel académico (uso administrativo; el flujo normal no crea niveles
— están sembrados canónicamente por la migración). Requiere
`AcademicCalendarManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `level_number` | i16 | Sí | `> 0` |
| `name` | string | Sí | Máx 80 |
| `stage` | string | Sí | `preschool`, `primary`, `high_school` |
| `default_grading_scale` | string | Sí | `quantitative_1_20`, `qualitative_letters_a_e`, `qualitative_descriptive_ebra` |

**Restricciones:** `UNIQUE (stage, level_number)`. Por ejemplo, no puede haber dos `primary` con `level_number = 1`.

### `GET /api/v1/academic-levels`

Lista niveles. Requiere `AcademicCalendarRead`. Paginación cursor-based.

**Query params:**

| Campo | Tipo | Default | Descripción |
|---|---|---|---|
| `cursor` | string? | — | Cursor opaco de la página anterior. |
| `limit` | u32? | 20 | Elementos por página (máx 100). |

**Respuesta:** `Page<AcademicLevelResponse>` con `items` y `next_cursor`.

### `GET /api/v1/academic-levels/{id}`

Obtiene un nivel académico por su ID. Requiere `AcademicCalendarRead`.

**Respuesta:** `AcademicLevelResponse`. Error `404 not_found` si no existe.

## Directorio

> El campo `email` de `PersonInput` y de `PersonResponse` es `citext` en
> PostgreSQL y la entidad `people` lo marca `#[sea_orm(ignore)]`; la respuesta
> siempre devuelve `email: null` aunque el cliente lo haya enviado.

### `POST /api/v1/people`

Crea una persona sin perfil específico. Requiere `PersonManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `first_names` | string | Sí | 1–100 caracteres |
| `last_names` | string | Sí | 1–100 caracteres |
| `document_type` | string? | No | `V`, `E`, `P` (junto con `document_number`) |
| `document_number` | string? | No | Máx 30 (junto con `document_type`) |
| `email` | string? | No | Contiene `@`, máx 254; case-insensitive |
| `gender` | string? | No | `male`, `female`, `other`. Default: `unspecified` |
| `birth_date` | date? | No | ISO 8601 |
| `phone` | string? | No | Libre |
| `address` | string? | No | Libre |

`document_type` y `document_number` deben proporcionarse juntos o ninguno.

**Respuesta `201`:** objeto `PersonResponse` (ver esquema más abajo).

### `GET /api/v1/people`

Lista personas activas. Requiere `PersonRead`.

**Query string:**

| Parámetro | Tipo | Validaciones |
|---|---|---|
| `cursor` | string? | Cursor opaco base64-URL-safe. Devuelto en `next_cursor` de la página anterior. Cursor inválido responde `400 validation_error`. |
| `limit` | int? | 1–100. Default `20`. Fuera de rango se acota. |

**Respuesta `200`:** `Page<PersonResponse> { items: PersonResponse[], next_cursor: string | null }`.
Personas soft-deleted no aparecen.

### `GET /api/v1/people/{id}`

Devuelve una persona activa por id. Requiere `PersonRead`. Responde `404
not_found` si el id no existe o la persona está borrada lógicamente.

### `DELETE /api/v1/people/{id}`

Borrado lógico de la persona. Requiere `PersonManage`. Responde `204` en éxito
y `404 not_found` si el id no existe o ya estaba borrada.

### `PATCH /api/v1/people/{id}`

Edita una persona. Requiere `PersonManage`. Todos los campos son opcionales;
el servicio exige al menos uno en el body. Responde `200` con `PersonResponse`,
`400 validation_error` si el body está vacío o algún campo es inválido, y
`404 not_found` si el id no existe. La edición de `document_type` /
`document_number` se difiere a una iteración corta aparte por la complejidad
de UX ante la UNIQUE constraint `ux_people_document_active`.

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `first_names` | string? | 1–100 caracteres si se da |
| `last_names` | string? | 1–100 caracteres si se da |
| `birth_date` | date? | ISO 8601 |
| `gender` | string? | `male`, `female`, `other`, `unspecified` |
| `address` | string? | Libre |
| `phone` | string? | Libre |
| `email` | string? | Contiene `@`, máx 254. `""` (vacío) borra el email. |

### `POST /api/v1/employees`

Crea un empleado. Requiere `EmployeeManage`. Acepta una persona existente
mediante `person_id` o los datos para crear una nueva mediante `person`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `person_id` | uuid? | No | Alternativa a `person`. Debe existir y estar activa. |
| `person` | `PersonInput`? | No | Alternativa a `person_id`. |
| `employee_code` | string? | No | Máx 30, único entre empleados activos |
| `employee_type` | string | Sí | `teacher`, `administrative`, `director`, `coordinator` |
| `position` | string? | No | Máx 100 |
| `specialty` | string? | No | Máx 150 |
| `hired_on` | date? | No | ISO 8601 |

Debe proporcionarse `person_id` o `person`.

**Respuesta `201`:** `EmployeeResponse` con `person` anidado.

### `GET /api/v1/employees`

Lista empleados activos con su persona. Requiere `EmployeeRead`.

**Query string:**

| Parámetro | Tipo | Validaciones |
|---|---|---|
| `cursor` | string? | Cursor opaco (mismo contrato que `/people`). |
| `limit` | int? | 1–100. Default `20`. |
| `employee_type` | string? | `teacher`, `administrative`, `director`, `coordinator` |

**Respuesta `200`:** `Page<EmployeeResponse> { items: EmployeeResponse[], next_cursor: string | null }`.
Filtro inválido responde `400 validation_error`. Empleados soft-deleted no aparecen.

### `GET /api/v1/employees/{id}`

Devuelve un empleado activo con su persona. Requiere `EmployeeRead`. Responde
`404 not_found` si no existe.

### `DELETE /api/v1/employees/{id}`

Borrado lógico del empleado. Requiere `EmployeeManage`. Responde `204` en éxito
y `404 not_found` si no existe.

### `PATCH /api/v1/employees/{id}`

Edita un empleado. Requiere `EmployeeManage`. Todos los campos son opcionales;
el servicio exige al menos uno en el body. Responde `200` con `EmployeeResponse`,
`400 validation_error` si el body está vacío o algún campo es inválido,
`404 not_found` si el id no existe, y `409 employee_code_taken` si
`employee_code` choca con el código de otro empleado activo.

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `employee_code` | string? | Máx 30, único entre empleados activos (excepto el propio) |
| `employee_type` | string? | `teacher`, `administrative`, `director`, `coordinator` |
| `position` | string? | Máx 100 |
| `specialty` | string? | Máx 150 |
| `hired_on` | date? | ISO 8601 |
| `ended_on` | date? | ISO 8601 |

### `POST /api/v1/students`

Crea un estudiante. Requiere `StudentManage`. Acepta `person_id` o `person`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `person_id` | uuid? | No | Alternativa a `person`. |
| `person` | `PersonInput`? | No | Alternativa a `person_id`. |
| `student_code` | string? | No | Máx 50, único entre estudiantes activos |
| `admission_date` | date? | No | ISO 8601 |

Debe proporcionarse `person_id` o `person`.

**Respuesta `201`:** `StudentResponse` con `person` anidado.

### `GET /api/v1/students`

Lista estudiantes activos con su persona. Requiere `StudentRead`.

**Query string:**

| Parámetro | Tipo | Validaciones |
|---|---|---|
| `cursor` | string? | Cursor opaco (mismo contrato que `/people`). |
| `limit` | int? | 1–100. Default `20`. |

**Respuesta `200`:** `Page<StudentResponse> { items: StudentResponse[], next_cursor: string | null }`.
Estudiantes soft-deleted no aparecen.

### `GET /api/v1/students/{id}`

Devuelve un estudiante activo con su persona. Requiere `StudentRead`. Responde
`404 not_found` si no existe.

### `DELETE /api/v1/students/{id}`

Borrado lógico del estudiante. Requiere `StudentManage`. Responde `204` en
éxito y `404 not_found` si no existe.

### `PATCH /api/v1/students/{id}`

Edita un estudiante. Requiere `StudentManage`. Todos los campos son opcionales;
el servicio exige al menos uno en el body. Responde `200` con `StudentResponse`,
`400 validation_error` si el body está vacío o `student_code` excede 50 chars,
`404 not_found` si el id no existe, y `409 student_code_taken` si
`student_code` choca con el código de otro estudiante activo.

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `student_code` | string? | Máx 50, único entre estudiantes activos (excepto el propio) |
| `admission_date` | date? | ISO 8601 |
| `exit_date` | date? | ISO 8601 |

### `POST /api/v1/guardians`

Crea un representante. Requiere `GuardianManage`. Acepta `person_id` o
`person`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `person_id` | uuid? | No | Alternativa a `person`. |
| `person` | `PersonInput`? | No | Alternativa a `person_id`. |
| `occupation` | string? | No | Libre |

Debe proporcionarse `person_id` o `person`.

**Respuesta `201`:** `GuardianResponse` con `person` anidado.

### `GET /api/v1/guardians`

Lista representantes activos con su persona. Requiere `GuardianRead`.

**Query string:**

| Parámetro | Tipo | Validaciones |
|---|---|---|
| `cursor` | string? | Cursor opaco (mismo contrato que `/people`). |
| `limit` | int? | 1–100. Default `20`. |

**Respuesta `200`:** `Page<GuardianResponse> { items: GuardianResponse[], next_cursor: string | null }`.
Representantes soft-deleted no aparecen.

### `GET /api/v1/guardians/{id}`

Devuelve un representante activo con su persona. Requiere `GuardianRead`.
Responde `404 not_found` si no existe.

### `DELETE /api/v1/guardians/{id}`

Borrado lógico del representante. Requiere `GuardianManage`. Responde `204` en
éxito y `404 not_found` si no existe.

### `PATCH /api/v1/guardians/{id}`

Edita un representante. Requiere `GuardianManage`. Todos los campos son
opcionales; el servicio exige al menos uno en el body. Responde `200` con
`GuardianResponse`, `400 validation_error` si el body está vacío o `occupation`
excede 100 chars, y `404 not_found` si el id no existe.

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `occupation` | string? | Máx 100 |

La edición de la persona asociada se hace vía `PATCH /api/v1/people/{id}` con
el `person_id` del representante.

### `POST /api/v1/students/{id}/guardians`

Asocia un representante existente a un estudiante. Requiere `GuardianManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `guardian_id` | uuid | Sí | Debe existir y estar activo |
| `relationship` | string | Sí | 1–50 caracteres |
| `is_primary` | bool | No | Default `false`. El estudiante solo puede tener un representante principal activo. |
| `can_pick_up` | bool | No | Default `false` |
| `receives_notifications` | bool | No | Default `true` |

`is_primary = true` cuando ya existe un representante principal activo
responde `409 duplicate_primary_guardian`. Una relación duplicada responde
`409 student_guardian_exists`.

**Respuesta `201`:** `StudentGuardianResponse`.

### `GET /api/v1/students/{id}/guardians`

Lista los representantes vinculados a un estudiante. Requiere `GuardianRead`.
Responde `404 not_found` si el estudiante no existe.

**Query string:**

| Parámetro | Tipo | Validaciones |
|---|---|---|
| `cursor` | string? | Cursor opaco (mismo contrato que `/people`). |
| `limit` | int? | 1–100. Default `20`. |

**Respuesta `200`:** `Page<StudentGuardianResponse> { items: StudentGuardianResponse[], next_cursor: string | null }`.

### `DELETE /api/v1/students/{student_id}/guardians/{guardian_id}`

Elimina la relación entre un estudiante y un representante. Requiere
`GuardianManage`. Responde `204` en éxito y `404 not_found` si la relación no
existe.

### Esquemas

**`PersonResponse`:**

| Campo | Tipo | Notas |
|---|---|---|
| `id` | uuid | — |
| `first_names` | string | — |
| `last_names` | string | — |
| `document_type` | string? | `V`, `E`, `P` |
| `document_number` | string? | — |
| `birth_date` | date? | — |
| `gender` | string | `male`, `female`, `other`, `unspecified` |
| `address` | string? | — |
| `phone` | string? | — |
| `email` | string? | Siempre `null` (citext no expuesto en el modelo) |

**`EmployeeResponse`:** `id`, `person_id`, `employee_code?`, `employee_type`,
`position?`, `specialty?`, `hired_on?`, `ended_on?` y `person: PersonResponse`.

**`StudentResponse`:** `id`, `person_id`, `student_code?`, `admission_date?`,
`exit_date?` y `person: PersonResponse`.

**`GuardianResponse`:** `id`, `person_id`, `occupation?` y
`person: PersonResponse`.

**`StudentGuardianResponse`:** `id`, `student_id`, `guardian_id`,
`relationship`, `is_primary`, `can_pick_up`, `receives_notifications`.

## Matrícula (enrollments) — Subjects

### `POST /api/v1/subjects`

Crea una materia del catálogo académico. Requiere permiso `SubjectManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `code` | string? | No | Hasta 30 caracteres; único entre materias activas. |
| `name` | string | Sí | 1–100 caracteres; único entre materias activas. |
| `is_specialty` | bool | No | Default `false`. |
| `report_card_order` | int? | No | Mayor que 0 si está presente. |
| `default_grading_scale` | string? | No | `"quantitative_1_20"`, `"qualitative_letters_a_e"` o `"qualitative_descriptive_ebra"`. Default `quantitative_1_20`. |

**Respuestas:** `201 Created` con `SubjectResponse`. `409 subject_code_taken`
o `subject_name_taken` ante duplicado.

### `GET /api/v1/subjects`

Lista materias con paginación cursor. Requiere `SubjectRead`.

**Query:**

| Parámetro | Tipo | Notas |
|---|---|---|
| `cursor` | string? | Cursor opaco devuelto por una página anterior. |
| `limit` | int? | 1–100, default 20. |
| `is_specialty` | bool? | Filtra por especialidad. |

**Respuesta `200 OK`:**

```json
{
  "items": [SubjectResponse, ...],
  "next_cursor": "base64..." | null
}
```

### `GET /api/v1/subjects/{id}`

Devuelve una materia activa por id. Requiere `SubjectRead`. `404` si no
existe o está borrada lógicamente.

### `DELETE /api/v1/subjects/{id}`

Borrado lógico. Requiere `SubjectManage`. `204 No Content` en éxito; `404`
si la materia no existe o ya estaba borrada.

### `PATCH /api/v1/subjects/{id}`

Edita parcialmente una materia activa. Requiere `SubjectManage`. Todos
los campos son opcionales; el ausente se conserva. `code: null`
explícito (Some(null) en JSON) borra el código; `code: "X"` actualiza
(sujeto a la UNIQUE constraint parcial sobre activos).

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `code` | string? | Trim ≤ 30. Único entre activos (constraint `ux_subjects_code_active`). |
| `name` | string? | Trim no-vacío, ≤ 100. Único entre activos. |
| `is_specialty` | bool? | — |
| `report_card_order` | int? | Mayor que 0 si se da. |
| `default_grading_scale` | string? | `"quantitative_1_20"`, `"qualitative_letters_a_e"` o `"qualitative_descriptive_ebra"`. |

**Respuestas:** `200 OK` con la materia actualizada. `404` si no existe.
`409 subject_code_taken` / `subject_name_taken` en conflict.

**`SubjectResponse`:** `id`, `code?`, `name`, `is_specialty`, `report_card_order?`,
`default_grading_scale` (`"quantitative_1_20"`, `"qualitative_letters_a_e"` o
`"qualitative_descriptive_ebra"`), `created_at`, `updated_at`.

## Matrícula (enrollments) — Courses

### `POST /api/v1/courses`

Crea un curso (sección) para un año escolar y nivel. Requiere `CourseManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `school_year_id` | uuid | Sí | Año escolar activo (no archivado). |
| `academic_level_id` | uuid | Sí | Nivel académico existente. |
| `section` | string | Sí | 1–10 caracteres. Único por `(school_year_id, academic_level_id, section)`. |
| `homeroom_teacher_id` | uuid? | No | Empleado activo si se da. |
| `max_capacity` | int | No | Default 30, debe ser > 0. |

**Respuestas:** `201 Created` con `CourseResponse`. `409 course_year_level_section_taken`
ante duplicado. `400 validation_error` ante FK inválido, `max_capacity <= 0` o
`homeroom_teacher_id` no activo.

### `GET /api/v1/courses`

Lista cursos activos con paginación cursor. Requiere `CourseRead`.

**Query:** `cursor`, `limit`, `school_year_id?`, `academic_level_id?`,
`homeroom_teacher_id?` (UUID del empleado; filtra cursos cuyo
`homeroom_teacher_id` coincide con el valor dado; usado por la UI de
`enrollment` para que el docente vea solo los cursos donde es guía).

### `GET /api/v1/courses/{id}`

Devuelve un curso activo por id. Requiere `CourseRead`. `404` si no existe o
está soft-deleted.

### `DELETE /api/v1/courses/{id}`

Borrado lógico. Requiere `CourseManage`. `204` en éxito; `404` si no existe.

**`CourseResponse`:** `id`, `school_year_id`, `academic_level_id`, `section`,
`homeroom_teacher_id?`, `max_capacity`, `created_at`, `updated_at`,
`school_year: SchoolYearSummary?` (id, code, name) y
`academic_level: AcademicLevelSummary?` (id, level_number, name). Las dos
relaciones se cargan en dos queries batch (`WHERE id = ANY($1)`), no con
N+1.

## Matrícula (enrollments) — Course subjects (sub-recurso de courses)

### `POST /api/v1/courses/{course_id}/subjects`

Agrega una materia a un curso. Requiere `CourseSubjectManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `subject_id` | uuid | Sí | Materia activa. |
| `grading_scale` | string? | No | Default del curso. |
| `weekly_hours` | smallint? | No | Default 0, debe ser ≥ 0. |
| `report_card_order` | int? | No | Mayor que 0 si se da. |

**Respuestas:** `201 Created` con `CourseSubjectResponse`. `409
course_subject_already_in_course` ante duplicado. `400 validation_error`
ante `subject_id` inválido. `404 not_found` si el curso no existe.

### `GET /api/v1/courses/{course_id}/subjects`

Lista las materias del curso con paginación cursor. Requiere
`CourseSubjectRead`. `404` si el curso no existe.

### `DELETE /api/v1/courses/{course_id}/subjects/{subject_id}`

Borrado lógico. Requiere `CourseSubjectManage`. `204` en éxito; `404` si
la materia no está asignada al curso.

### `PATCH /api/v1/courses/{course_id}/subjects/{subject_id}`

Edita parcialmente la asignación de una materia al curso. Requiere
`CourseSubjectManage`. Todos los campos son opcionales.

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `grading_scale` | string? | `"quantitative_1_20"`, `"qualitative_letters_a_e"` o `"qualitative_descriptive_ebra"`. |
| `weekly_hours` | smallint? | Mayor o igual a 0. |
| `report_card_order` | int? | Mayor que 0 si se da. |

**Respuestas:** `200 OK` con el `course_subject` actualizado. `404` si el
pair (course, subject) no existe o está soft-deleted.

**`CourseSubjectResponse`:** `id`, `course_id`, `subject_id`,
`grading_scale` (string), `weekly_hours`, `report_card_order?`,
`created_at`, `updated_at` y `subject: SubjectSummary?` (id, code, name).
El `subject` se carga con un query batch (no N+1).

## Matrícula (enrollments) — Teacher assignments

### `POST /api/v1/teacher-assignments`

Crea una asignación docente a una materia de curso. Requiere
`TeacherAssignmentManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `course_subject_id` | uuid | Sí | `course_subject` activo. |
| `employee_id` | uuid | Sí | Empleado activo. |
| `role` | string? | No | `"primary"`, `"co_teacher"`, `"assistant"` o `"substitute"`. Default `primary`. |
| `status` | string? | No | `"active"` o `"inactive"`. Default `active`. |
| `valid_from` | date? | No | |
| `valid_until` | date? | No | Si se da junto con `valid_from`, debe ser ≥ `valid_from`. |
| `workload_percentage` | number? | No | 0–100, dos decimales. Default 100.00. |

**Respuestas:** `201 Created` con `TeacherAssignmentResponse`. `409
teacher_assignment_multiple_primary` o `teacher_assignment_duplicate`
según el índice violado. `400 validation_error` ante FK inválido,
workload fuera de rango o fechas invertidas.

### `GET /api/v1/teacher-assignments`

Lista asignaciones activas con paginación cursor. Filtros
`?course_subject_id=&employee_id=`. Requiere `TeacherAssignmentRead`.

### `GET /api/v1/teacher-assignments/{id}`

Devuelve la asignación con `course_subject` y `employee` anidados.
Requiere `TeacherAssignmentRead`. `404` si no existe o está borrada.

### `DELETE /api/v1/teacher-assignments/{id}`

Borrado lógico. Requiere `TeacherAssignmentManage`. `204` en éxito;
`404` si no existe.

### `PATCH /api/v1/teacher-assignments/{id}`

Edita parcialmente una asignación activa. Requiere
`TeacherAssignmentManage`. Todos los campos son opcionales.

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `role` | string? | `"primary"`, `"co_teacher"`, `"assistant"` o `"substitute"`. |
| `status` | string? | `"active"` o `"inactive"`. |
| `valid_from` | date? | — |
| `valid_until` | date? | Si se da junto con `valid_from`, debe ser ≥ `valid_from`. |
| `workload_percentage` | float? | 0.0–100.0. |

**Respuestas:** `200 OK` con la asignación actualizada. `404` si no
existe. `409 teacher_assignment_multiple_primary` /
`teacher_assignment_duplicate` si el cambio rompe las UNIQUE constraints
parciales del esquema.

**`TeacherAssignmentResponse`:** `id`, `course_subject_id`, `employee_id`,
`role` (string), `status` (string), `valid_from?`, `valid_until?`,
`workload_percentage` (string, dos decimales), `created_at`,
`updated_at`, `course_subject: CourseSubjectSummary?` y
`employee: EmployeeSummary?`. Las dos relaciones se cargan con dos
queries batch.

## Matrícula (enrollments) — Enrollments

### `POST /api/v1/enrollments`

Crea una matrícula anual. Requiere `EnrollmentManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `student_id` | uuid | Sí | Estudiante activo. |
| `school_year_id` | uuid | Sí | Año escolar activo. |
| `course_id` | uuid | Sí | Curso del año escolar indicado (FK compuesta). |
| `enrollment_date` | date? | No | Default: hoy. |

**Respuestas:** `201 Created` con `EnrollmentResponse` y
`status = "active"`. `409 enrollment_already_exists` si el estudiante ya
tiene una matrícula activa o promovida en el mismo año o curso. `400
validation_error` ante FK inválido.

### `GET /api/v1/enrollments`

Lista matrículas activas con paginación cursor. Filtros
`?student_id=&school_year_id=&course_id=&status=`. Requiere
`EnrollmentRead`.

### `GET /api/v1/enrollments/{id}`

Devuelve la matrícula con `student` y `course` anidados. Requiere
`EnrollmentRead`. `404` si no existe o está soft-deleted.

### `PATCH /api/v1/enrollments/{id}`

Cambia el estado de la matrícula. Requiere `EnrollmentManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `status` | string | Sí | Nuevo estado (ver máquina de estados). |
| `withdrawal_date` | date? | Condicional | Obligatorio si `status = "withdrawn"`. Debe ser ≥ `enrollment_date`. |

**Máquina de estados:**

- Origen: `active`, `repeating`. Destinos válidos: `withdrawn`,
  `transferred`, `promoted`, `repeating`, `graduated`, `cancelled`.
- Estados terminales: `withdrawn`, `transferred`, `graduated`,
  `cancelled`. Cualquier transición desde un estado terminal responde
  `409 enrollment_invalid_status_transition`.
- Mismo estado al actual responde `400 validation_error`.

**Respuestas:** `200 OK` con la matrícula actualizada.

### `DELETE /api/v1/enrollments/{id}`

Borrado lógico. Requiere `EnrollmentManage`. Libera los slots de los
índices únicos parciales (mismo estudiante/año o mismo
estudiante/curso) para nuevas matrículas.

**`EnrollmentResponse`:** `id`, `student_id`, `school_year_id`,
`course_id`, `status` (string), `enrollment_date`, `withdrawal_date?`,
`created_at`, `updated_at`, `student: EnrollmentStudentSummary?` (id,
student_code) y `course: EnrollmentCourseSummary?` (id, section,
school_year_id, academic_level_id). Las dos relaciones se cargan con
queries batch.

## Scheduling — Classrooms

### `POST /api/v1/classrooms`

Crea un aula. Requiere `ClassroomManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `code` | string | Sí | 1–30 caracteres; único en la tabla (no admite reutilización tras soft delete). |
| `name` | string? | No | Hasta 100 caracteres. |
| `capacity` | int? | No | Mayor que 0 si se da. |

**Respuestas:** `201 Created` con `ClassroomResponse`. `409
classroom_code_taken` si el código ya existe.

### `GET /api/v1/classrooms`

Lista aulas con paginación cursor. Requiere `ClassroomRead`.

### `GET /api/v1/classrooms/{id}`

Devuelve un aula activa por id. Requiere `ClassroomRead`. `404` si no
existe o está soft-deleted.

### `DELETE /api/v1/classrooms/{id}`

Borrado lógico. Requiere `ClassroomManage`. `204` en éxito; `404` si no
existe.

### `PATCH /api/v1/classrooms/{id}`

Edita parcialmente un aula activa. Requiere `ClassroomManage`. Todos
los campos son opcionales; el ausente se conserva. `name: null` y
`capacity: null` explícitos borran el campo.

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `code` | string? | Trim no-vacío, ≤ 30 caracteres. Único entre activos. |
| `name` | string? | Trim ≤ 100 caracteres. Null borra. |
| `capacity` | int? | Mayor que 0. Null borra. |

**Respuestas:** `200 OK` con `ClassroomResponse` actualizada. `404` si no
existe. `409 classroom_code_taken` si el `code` choca con UNIQUE
constraint.

**`ClassroomResponse`:** `id`, `code`, `name?`, `capacity?`, `created_at`,
`updated_at`.

## Scheduling — Schedule slots

### `POST /api/v1/schedule-slots`

Crea un bloque horario. Requiere `ScheduleManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `school_year_id` | uuid | Sí | Año escolar activo. |
| `term_id` | uuid? | No | Si se da, debe pertenecer al `school_year_id`. |
| `course_id` | uuid | Sí | Curso del `school_year_id` dado. |
| `course_subject_id` | uuid | Sí | `course_subject` activo del `course_id` dado. |
| `teacher_assignment_id` | uuid | Sí | Asignación activa del `course_subject_id` dado. |
| `classroom_id` | uuid? | No | Aula activa. |
| `day_of_week` | smallint | Sí | 1 (lunes) – 7 (domingo). |
| `starts_at` | time | Sí | `HH:MM:SS`. |
| `ends_at` | time | Sí | Mayor que `starts_at`. |

**Errores anticipados:**

- `400 validation_error` si `day_of_week` está fuera de `[1,7]`, si
  `ends_at <= starts_at`, si `term_id` no pertenece al `school_year_id`,
  si `course_id` no es del `school_year_id`, o si `teacher_assignment_id`
  no existe.
- `409 schedule_fk_inconsistent` si `teacher_assignment_id` no corresponde
  al `course_subject_id`.
- `409 schedule_course_overlap` / `schedule_teacher_overlap` /
  `schedule_classroom_overlap` si el `EXCLUDE USING gist` correspondiente
  rechaza la fila (ver tests de concurrencia en `TESTING.md`).

### `GET /api/v1/schedule-slots`

Lista bloques activos con paginación cursor. Filtros opcionales:
`school_year_id`, `term_id`, `course_id`, `teacher_employee_id`,
`classroom_id`, `day_of_week`. Requiere `ScheduleRead`.

### `GET /api/v1/schedule-slots/{id}`

Devuelve un bloque por id con `school_year`, `term`, `course`,
`course_subject`, `teacher_assignment` y `classroom` anidados. Las seis
relaciones se cargan con un query batch cada una (no N+1).
`ScheduleRead`. `404` si no existe o está soft-deleted.

### `DELETE /api/v1/schedule-slots/{id}`

Borrado lógico. `ScheduleManage`. `204` en éxito; `404` si no existe.

### `PATCH /api/v1/schedule-slots/{id}`

Edita parcialmente un bloque horario activo. Requiere `ScheduleManage`.
Todos los campos son opcionales; el ausente se conserva. Cambiar
`starts_at`/`ends_at`/`day_of_week` revalida las `EXCLUDE USING gist`
del esquema (mismas reglas que en POST).

**Body:**

| Campo | Tipo | Validaciones |
|---|---|---|
| `term_id` | uuid? | Debe pertenecer al `school_year_id` del slot si se da. Null desvincula. |
| `classroom_id` | uuid? | Aula activa. Null desvincula. |
| `day_of_week` | smallint? | 1 (lunes) – 7 (domingo). |
| `starts_at` | time? | `HH:MM:SS`. Si llega junto con `ends_at`, debe ser menor. |
| `ends_at` | time? | `HH:MM:SS`. Mayor que `starts_at` si llega junto. |

**Errores anticipados:** `400` por validaciones (ver `POST`),
`404` si no existe, `409 schedule_course_overlap` /
`schedule_teacher_overlap` / `schedule_classroom_overlap` si el cambio
rompe alguna de las `EXCLUDE USING gist`.

**`ScheduleSlotResponse`:** `id`, `school_year_id`, `term_id?`,
`course_id`, `course_subject_id`, `teacher_assignment_id`, `classroom_id?`,
`day_of_week`, `starts_at`, `ends_at`, `created_at`, `updated_at`,
`school_year: SchoolYearSlotSummary?`, `term: TermSlotSummary?`,
`course: CourseSlotSummary?`, `course_subject: CourseSubjectSlotSummary?`,
`teacher_assignment: TeacherAssignmentSlotSummary?`,
`classroom: ClassroomSlotSummary?`.

**Restricciones declarativas (`EXCLUDE USING gist`):**

- `ex_schedule_no_course_overlap`: impide que el mismo curso tenga dos
  bloques solapados en el mismo `school_year` y día.
- `ex_schedule_no_teacher_overlap`: lo mismo sobre `teacher_employee_id`.
- `ex_schedule_no_classroom_overlap`: lo mismo sobre `classroom_id`
  (cuando no es `NULL`).

## Grading — Evaluations

### `POST /api/v1/evaluations`

Crea una evaluación. Requiere `EvaluationManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `course_subject_id` | uuid | Sí | `course_subject` activo. |
| `term_id` | uuid | Sí | Lapso existente. |
| `teacher_assignment_id` | uuid? | No | Asignación activa. |
| `evaluation_number` | int | Sí | Mayor que 0; único por `(course_subject_id, term_id)`. |
| `title` | string | Sí | 1–150 caracteres. |
| `description` | string? | No | |
| `weight_percentage` | number? | No | 0–100. Suma por `(course_subject_id, term_id)` ≤ 100 (validación de servicio, best-effort; ver `docs/proposals/0002-grading-pre-work.md`). |
| `due_on` | date? | No | |
| `status` | string? | No | `draft` (default), `published`, `closed`, `cancelled`. |

**Respuestas:** `201 Created` con `EvaluationResponse`. `409
evaluation_number_taken` si el número ya está usado en el mismo
`(course_subject_id, term_id)`. `400 validation_error` ante FK inválida
o suma de pesos excedida.

### `GET /api/v1/evaluations`

Lista evaluaciones activas con paginación cursor. Filtros opcionales:
`course_subject_id`, `term_id`, `status`. Requiere `EvaluationRead`.

### `GET /api/v1/evaluations/{id}`

Devuelve una evaluación con `course_subject` y `term` anidados. Requiere
`EvaluationRead`. `404` si no existe o está soft-deleted.

### `DELETE /api/v1/evaluations/{id}`

Borrado lógico. Requiere `EvaluationManage`. `204` en éxito; `404` si no
existe.

**`EvaluationResponse`:** `id`, `course_subject_id`, `term_id`,
`teacher_assignment_id?`, `evaluation_number`, `title`, `description?`,
`status` (string), `weight_percentage?` (string, dos decimales), `due_on?`,
`published_at?`, `closed_at?`, `created_at`, `updated_at`,
`course_subject: CourseSubjectEvalSummary?` (id, course_id, subject_id),
`term: TermEvalSummary?` (id, term_number, name).

## Grading — Student evaluation grades

### `POST /api/v1/grades`

Crea una nota activa. Requiere `GradeManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `enrollment_id` | uuid | Sí | Matrícula activa. |
| `course_subject_id` | uuid | Sí | Debe coincidir con el `course_subject_id` de la evaluación. |
| `evaluation_id` | uuid | Sí | Evaluación existente. |
| `graded_by_employee_id` | uuid? | No | Empleado activo. |
| `quantitative_grade` | number? | No | 0–20. Exacto uno de `quantitative_grade` o `qualitative_grade`. |
| `qualitative_grade` | string? | No | `"E"`, `"B"`, `"R"`, `"A"`, `"C"` o `"D"`. |
| `observation` | string? | No | |

**Respuestas:** `201 Created` con `GradeResponse`. `409 grade_already_exists`
si ya hay nota activa para la misma pareja (usar PATCH para supersede).
`400 scale_mismatch` si `course_subjects.grading_scale` no coincide
con el contenido enviado (`quantitative_grade` para una escala
cualitativa, o viceversa). `403 evaluation_not_published` si la
evaluación está en `draft`, `closed` o `cancelled` y el solicitante
es un docente que sólo puede escribir sobre evaluaciones `published`.
`403 forbidden_homeroom_only` si el solicitante es un docente y la
materia sólo entra en su alcance por homeroom-view (no por
asignación directa).

### `GET /api/v1/grades`

Lista notas activas con paginación cursor. Filtros: `enrollment_id`,
`evaluation_id`, `course_subject_id`. Requiere `GradeRead`.

### `GET /api/v1/grades/{id}`

Devuelve una nota por id con la evaluación anidada. Requiere `GradeRead`.

### `PATCH /api/v1/grades/{id}`

**Corrección append-only.** Anula la nota vigente (`voided_at`,
`voided_by_employee_id`, `void_reason`) y crea una nueva fila
enlazada por `supersedes_grade_id`. Operación transaccional con
auditoría `action = "supersede"`. Requiere `GradeManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `quantitative_grade` | number? | No | 0–20. Exacto uno de los dos. |
| `qualitative_grade` | string? | No | Mismas letras que en POST. |
| `observation` | string? | No | |
| `graded_by_employee_id` | uuid? | No | |
| `reason` | string | Sí | Motivo no vacío. Se registra en `void_reason` y en `academic_audit_logs.reason`. |

**Errores:** `400 validation_error` si falta `reason` o si el payload no
incluye un valor cuantitativo o cualitativo. `400 scale_mismatch` si
el contenido de la corrección no coincide con
`course_subjects.grading_scale`. `409 grade_already_voided`
si la nota ya está anulada. `409 grade_concurrent_modification` si otra
operación la modificó. `403 evaluation_not_published` /
`403 forbidden_homeroom_only` análogos al `POST /grades`.

### `DELETE /api/v1/grades/{id}`

**Anulación (void).** Marca la nota como anulada. No crea una nueva fila.
Operación transaccional con auditoría `action = "void"`. Requiere
`GradeManage`.

**Body:** `{"reason": "..."}`. `reason` es obligatorio.

**`GradeResponse`:** `id`, `enrollment_id`, `course_subject_id`,
`evaluation_id`, `graded_by_employee_id?`, `quantitative_grade?`
(string), `qualitative_grade?` (string), `observation?`, `graded_at`,
`voided_at?`, `voided_by_employee_id?`, `void_reason?`,
`supersedes_grade_id?`, `evaluation: EvaluationSummaryForGrade?` (id,
title, evaluation_number), `via_homeroom_view` (bool — `true` cuando la
nota es visible para el solicitante únicamente porque es docente-guía
del curso del estudiante; ver [ADR-0010](../decisions/0010-teacher-scope-revision.md)
§D5-bis.3).

**Auditoría (transaccional):** cada `create`, `supersede` y `void`
inserta una fila en `academic_audit_logs` con
`entity_table = "student_evaluation_grade"`,
`action ∈ {"create", "supersede", "void"}`, `before_data` y
`after_data` con la representación JSON de la fila afectada.
Justificación y referencias en
[`docs/proposals/0002-grading-pre-work.md`](../proposals/0002-grading-pre-work.md).

## Grading — Term subject results

### `POST /api/v1/term-results`

Crea un resultado de materia por lapso. Requiere `GradeManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `enrollment_id` | uuid | Sí | Matrícula activa. |
| `course_subject_id` | uuid | Sí | `course_subject` activo. |
| `term_id` | uuid | Sí | Lapso existente. |
| `quantitative_final` | number? | No | 0–20. Exacto uno de los dos. |
| `qualitative_final` | string? | No | Mismas letras que en `student_evaluation_grades`. |
| `closed_by_employee_id` | uuid? | No | Empleado activo (opcional, si se quiere registrar quién cierra). |

**Respuestas:** `201 Created` con `TermResultResponse`. `409
term_result_already_exists` si ya existe un resultado para la misma
triple `(enrollment_id, course_subject_id, term_id)`. `400
scale_mismatch` si el contenido enviado no coincide con
`course_subjects.grading_scale`. **Nota de RBAC**: el rol `Teacher`
no recibe `GradeManage` sobre `term_subject_results`; sólo
`Director`/`Coordinator` (que ya lo poseían) pueden crear este
recurso.

### `GET /api/v1/term-results`

Lista resultados abiertos con paginación cursor. Filtros: `enrollment_id`,
`course_subject_id`, `term_id`. Requiere `GradeRead`.

### `GET /api/v1/term-results/{id}`

Devuelve un resultado con `enrollment`, `course_subject` y `term` anidados.
Requiere `GradeRead`. `404` si no existe.

**`TermResultResponse`:** `id`, `enrollment_id`, `course_subject_id`,
`term_id`, `quantitative_final?` (string), `qualitative_final?` (string),
`calculated_at`, `closed_at?`, `closed_by_employee_id?`,
`enrollment: EnrollmentSummaryForResult?` (id, student_id),
`course_subject: CourseSubjectEvalSummary?`, `term: TermEvalSummary?`,
`via_homeroom_view` (bool — mismo contrato que `GradeResponse`; ver
[ADR-0010](../decisions/0010-teacher-scope-revision.md) §D5-bis.3).

**Auditoría:** cada `create` en `term_subject_results` inserta una fila
en `academic_audit_logs` con `entity_table = "term_subject_result"` y
`action = "create"`. La decisión de extender `academic_audit_logs` (vs.
una tabla nueva) está justificada en
[`docs/proposals/0002-grading-pre-work.md`](../proposals/0002-grading-pre-work.md).

## Grading — Gradebook (matriz para carga de notas)

Endpoint agregado en Iteración 22 que devuelve en una sola carga
toda la información necesaria para renderizar la matriz del
[`<stl-gradebook>`](../architecture/MAP.md#featuresgrading--implementada-write-mvp-iteración-17--gradebook-iteración-22)
del frontend (estudiantes × evaluaciones × notas + el resultado del
lapso si existe). Cierra el N+1 que el cliente tendría si
compusiera la matriz con tres llamadas separadas.

### `GET /api/v1/grading/gradebook`

Devuelve la vista agregada del `course_subject` en el `term`
indicado. Requiere `GradeRead`. El docente sólo ve datos cuyo
`course_subject_id` esté en su `TeacherScope.base_course_subject_ids`;
si el `course_subject_id` solicitado no está en su alcance, devuelve
`404 not_found` (mismo patrón que `GET /evaluations/{id}`).

**Query params:**

| Param | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `course_subject_id` | uuid | Sí | `course_subject` activo. |
| `term_id` | uuid | Sí | Lapso existente. |

**Respuestas:** `200 OK` con `GradebookResponse` (ver forma abajo).
`404 not_found` si el `course_subject_id` no está en el alcance del
solicitante (en el caso de `Teacher`) o no existe.

**Forma de `GradebookResponse`:**

```json
{
  "course_subject": {
    "id": "…",
    "course_id": "…",
    "subject_id": "…",
    "course_section": "A",
    "subject_name": "Matemática",
    "grading_scale": "quantitative_1_20",
    "course_stage": "primary"
  },
  "term": { "id": "…", "term_number": 1, "name": "Primer lapso" },
  "evaluations": [
    {
      "id": "…",
      "course_subject_id": "…",
      "term_id": "…",
      "evaluation_number": 1,
      "title": "Examen 1",
      "status": "published",
      "weight_percentage": "20.00",
      "due_on": "2026-09-15",
      "created_at": "…",
      "updated_at": "…"
    }
  ],
  "enrollments": [
    {
      "id": "…",
      "student_id": "…",
      "student_code": "EST-001",
      "status": "active"
    }
  ],
  "grades": [
    {
      "id": "…",
      "enrollment_id": "…",
      "course_subject_id": "…",
      "evaluation_id": "…",
      "quantitative_grade": "15.50",
      "qualitative_grade": null,
      "observation": null,
      "graded_at": "…",
      "voided_at": null,
      "voided_by_employee_id": null,
      "void_reason": null,
      "supersedes_grade_id": null,
      "evaluation": { "id": "…", "title": "Examen 1", "evaluation_number": 1 },
      "via_homeroom_view": false
    }
  ],
  "term_result": null
}
```

**Filtros aplicados:**

- `evaluations`: filtra `deleted_at IS NULL` y los status
  `cancelled` se excluyen; `draft` sólo se incluyen si
  `created_by_employee_id = me` y el solicitante es `Teacher` (los
  drafts propios del docente; los drafts ajenos quedan ocultos).
- `enrollments`: filtra `status IN ('active', 'promoted')` y
  `deleted_at IS NULL`. El docente que ve la materia sólo por
  homeroom-view ve el mismo conjunto (el filtrado por
  `homeroom_only_course_subject_ids` ya ocurrió antes — si no entra
  en el alcance, el endpoint devuelve 404).
- `grades`: una sola query batch que devuelve todas las notas
  activas para `(course_subject_id, term_id, enrollment_id IN
  enrollments)`. Las notas se exponen con `via_homeroom_view`
  calculado por el helper existente `compute_via_homeroom_view`.
- `term_result`: opcional; presente sólo si existe fila en
  `term_subject_results` para `(course_subject_id, term_id)`. Para
  docente es read-only.

**Auditoría:** el endpoint es de lectura; no genera entradas en
`academic_audit_logs`. La auditoría sigue aplicándose a las
operaciones de escritura (`POST /grades`, `PATCH /grades`,
`DELETE /grades`, `POST /evaluations`).

## Identity — Users (gestión administrativa)

CRUD sobre la tabla `users` que ya existía. Pensado para uso
administrativo: crear cuentas para empleados existentes, listar,
cambiar status o email, y resetear contraseñas. La auto-gestión
(self change password, `/me`) queda fuera de este backfill y se reabre
en Fase 4/5 si el frontend lo requiere.

### `POST /api/v1/users`

Crea un usuario para un empleado existente. Requiere `UserManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `employee_id` | uuid | Sí | Empleado activo y sin usuario asociado. |
| `email` | string | Sí | Formato válido, único. |
| `password` | string | Sí | 8–128 caracteres (mismo mínimo que el bootstrap). |
| `status` | string? | No | `active` (default), `inactive` o `blocked`. |

**Respuestas:** `201 Created` con `UserResponse`. `409 user_email_taken` o
`409 user_employee_already_linked`. `400 validation_error` ante email
inválido, contraseña fuera de rango o empleado inexistente.

### `GET /api/v1/users`

Lista usuarios con paginación cursor. Filtros: `status`, `email`,
`employee_id`. Requiere `UserRead`.

### `GET /api/v1/users/{id}`

Devuelve un usuario con el `employee` anidado (id, employee_code,
employee_type). Requiere `UserRead`. `404` si no existe.

### `PATCH /api/v1/users/{id}`

Cambia `email` y/o `status`. Requiere `UserManage`. Al menos uno de los
dos campos debe estar presente. `409 user_email_taken` si el nuevo
email ya existe para otro usuario.

### `DELETE /api/v1/users/{id}`

Soft delete: cambia `status` a `blocked`. Requiere `UserManage`. Un
director no puede bloquearse a sí mismo (`409
user_cannot_remove_self`). `404` si no existe.

### `POST /api/v1/users/{id}/password`

Reset administrativo de contraseña. Requiere `UserManage`. Body:
`{"new_password": "..."}`. Audita `action = "password_reset"` en
`academic_audit_logs`. `204` en éxito.

**`UserResponse`:** `id`, `employee_id?`, `email` (string), `status`
(string), `created_at`, `updated_at`, `employee:
UserEmployeeSummary?` (id, employee_code?, employee_type como
string).

## Auditoría académica (`academic_audit_logs`)

`academic_audit_logs` se alimenta desde los servicios de `grading` (y
futuros módulos académicos). Para cada mutación sensible, el servicio
inserta una fila dentro de la misma transacción que la mutación, de modo
que un fallo de constraint entre ambos pasos hace rollback completo.

| `entity_table` | `action` | Cuándo |
|---|---|---|
| `evaluation` | `create` / `update` / `soft_delete` | CRUD de `evaluations`. |
| `student_evaluation_grade` | `create` | `POST /api/v1/grades`. |
| `student_evaluation_grade` | `supersede` | `PATCH /api/v1/grades/{id}`. Incluye `before_data` (nota anulada) y `after_data` (nueva fila). |
| `student_evaluation_grade` | `void` | `DELETE /api/v1/grades/{id}`. |
| `term_subject_result` | `create` | `POST /api/v1/term-results`. |
| `user` | `create` | `POST /api/v1/users`. |
| `user` | `update` | `PATCH /api/v1/users/{id}`. |
| `user` | `block` | `DELETE /api/v1/users/{id}` (soft block). |
| `user` | `password_reset` | `POST /api/v1/users/{id}/password`. |

El campo `entity_table` es `varchar(100)` libre, lo que permite
extender el catálogo sin migración.

## Referencias

- [`docs/legacy/eduapi.md`](../legacy/eduapi.md) (histórico, sustituido)
- [`docs/reference/ENVIRONMENT.md`](ENVIRONMENT.md)
- [`docs/decisions/0002-api-versioning-and-modular-router-composition.md`](../decisions/0002-api-versioning-and-modular-router-composition.md)
- [`docs/decisions/0003-minimal-rbac-model.md`](../decisions/0003-minimal-rbac-model.md)
