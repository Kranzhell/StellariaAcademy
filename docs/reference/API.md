# Referencia de la API de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-06-28 |
| Última revisión manual | 2026-06-28 |
| Audiencia | Desarrolladores y asistentes de IA |

## Alcance

Contrato mantenido de los endpoints HTTP públicos del backend. Sustituye a
`backend/doc/api.md`, que se considera histórico. Si hay contradicción con el
código, prevalece el código.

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
| 409 | `document_taken` | El documento ya está registrado |
| 409 | `employee_code_taken` | El código de empleado ya existe |
| 409 | `student_code_taken` | El código de estudiante ya existe |
| 409 | `primary_guardian_exists` | El estudiante ya tiene un representante principal |
| 409 | `guardian_link_exists` | El representante ya está vinculado a ese estudiante |
| 500 | `internal_error` | Error inesperado del servidor |
| 500 | `config_error` | Error de configuración en el servidor |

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
| `password` | string | Sí | 15–128 caracteres |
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
  "email": "correo@instituto.edu",
  "role": "director"
}
```

## Calendario académico

> Pendiente de implementación. Los endpoints siguientes reflejan el diseño
> objetivo de la primera iteración del dominio.

### `POST /api/v1/school-years`

Crea un año escolar. Requiere `AcademicCalendarManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `code` | string | Sí | Máx 20, único entre activos |
| `name` | string | Sí | Máx 100 |
| `start_date` | date | Sí | ISO 8601 |
| `end_date` | date | Sí | `>= start_date` |
| `is_current` | bool | No | Default `false`. Solo puede haber uno. |

### `GET /api/v1/school-years`

Lista años escolares. Requiere `AcademicCalendarRead`. Paginación por cursor.

### `POST /api/v1/school-years/{id}/terms`

Crea un lapso dentro de un año escolar. Requiere `AcademicCalendarManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `term_number` | i16 | Sí | 1–6, único por año |
| `name` | string? | No | Máx 50 |
| `start_date` | date | Sí | ISO 8601 |
| `end_date` | date | Sí | `>= start_date`, sin solapamiento dentro del año |

### `GET /api/v1/school-years/{id}/terms`

Lista lapsos de un año. Requiere `AcademicCalendarRead`.

### `POST /api/v1/academic-levels`

Crea un nivel académico. Requiere `AcademicCalendarManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `level_number` | i16 | Sí | `> 0`, único |
| `name` | string | Sí | Máx 80 |
| `stage` | string | Sí | `primary`, `middle_general`, `high_school`, `other` |
| `default_grading_scale` | string | Sí | `quantitative_0_20`, `qualitative_letters` |

### `GET /api/v1/academic-levels`

Lista niveles. Requiere `AcademicCalendarRead`.

## Directorio

### `POST /api/v1/people`

Crea una persona sin perfil específico. Requiere `PersonManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `document_type` | string | Sí | `V`, `E`, `P` |
| `document` | string | Sí | Máx 20, único |
| `first_name` | string | Sí | Máx 80 |
| `last_name` | string | Sí | Máx 80 |
| `email` | string | Sí | email válido |
| `gender` | string | Sí | `male`, `female`, `non_binary`, `unspecified` |
| `birth_date` | date | No | ISO 8601 |
| `phone` | string | No | Máx 20 |
| `address` | string | No | Máx 255 |

### `GET /api/v1/people`

Lista personas activas. Requiere `PersonRead`.

### `POST /api/v1/employees`

Crea una persona y su perfil de empleado. Requiere `EmployeeManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `person` | `PersonInput` | Sí | Ver `POST /api/v1/people` |
| `employee_code` | string | Sí | Máx 30, único |
| `employee_type` | string | Sí | `teacher`, `director`, `admin`, `coordinator`, `staff`, `other` |
| `hire_date` | date | Sí | ISO 8601 |
| `termination_date` | date | No | ISO 8601, posterior a `hire_date` |

### `GET /api/v1/employees`

Lista empleados activos con persona. Requiere `EmployeeRead`.

### `POST /api/v1/students`

Crea una persona y su perfil de estudiante. Requiere `StudentManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `person` | `PersonInput` | Sí | Ver `POST /api/v1/people` |
| `student_code` | string | Sí | Máx 30, único |
| `academic_level_id` | integer | Sí | Debe existir |
| `entry_date` | date | Sí | ISO 8601 |

### `GET /api/v1/students`

Lista estudiantes activos con persona. Requiere `StudentRead`.

### `POST /api/v1/guardians`

Crea una persona y su perfil de representante. Requiere `GuardianManage`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `person` | `PersonInput` | Sí | Ver `POST /api/v1/people` |
| `relationship` | string | Sí | Máx 30 |
| `is_primary` | bool | Sí | — |
| `is_authorized_pickup` | bool | Sí | — |
| `is_emergency_contact` | bool | Sí | — |

### `GET /api/v1/guardians`

Lista representantes activos con persona. Requiere `GuardianRead`.

### `POST /api/v1/students/{id}/guardians`

Asocia un representante existente a un estudiante. Requiere `StudentManage` y
`GuardianRead`.

**Body:**

| Campo | Tipo | Requerido | Validaciones |
|---|---|---|---|
| `guardian_id` | integer | Sí | Debe existir |
| `relationship` | string | Sí | Máx 30 |
| `is_primary` | bool | Sí | Un estudiante solo puede tener un representante principal |
| `is_authorized_pickup` | bool | Sí | — |
| `is_emergency_contact` | bool | Sí | — |

## Referencias

- [`backend/doc/api.md`](../../backend/doc/api.md) (histórico, sustituido)
- [`docs/reference/ENVIRONMENT.md`](ENVIRONMENT.md)
- [`docs/decisions/0002-api-versioning-and-modular-router-composition.md`](../decisions/0002-api-versioning-and-modular-router-composition.md)
- [`docs/decisions/0003-minimal-rbac-model.md`](../decisions/0003-minimal-rbac-model.md)
