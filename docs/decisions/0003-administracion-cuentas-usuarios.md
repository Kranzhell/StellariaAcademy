# ADR-0003: Administración de cuentas de usuario y limpieza de fechas opcionales

## Status

Accepted

## Date

2026-11-15

## Context

El contrato HTTP de identidad solo exponía `bootstrap`, `login`, `forgot`, `reset`
y `current`. Los permisos `UserManage`/`UserRead` ya existían en
`core/authz.rs` y en su espejo del frontend, pero ningún endpoint los usaba.
Consecuencias verificadas:

- un empleado creado desde `/directory/employees` quedaba **sin cuenta de
  acceso** y no había forma de habilitarla desde la interfaz (Journey 12.5 de
  `docs/flujos-ui-ux.md`);
- `tasks/seed.rs` creaba cuentas con un rodeo de dos pasos
  (`create_with_password` + parche manual de `employee_id`), señal de que faltaba
  el caso de uso de dominio;
- `users.employee_id` es `UNIQUE` en `m0001`, con índices únicos funcionales
  para `LOWER(email)` y `LOWER(username)`, y `login` ya respeta `status`
  (`active`/`inactive`/`blocked`);
- los `PATCH` del directorio usaban `Option<NaiveDate>` donde `None` significa
  “no tocar”, de modo que **era imposible limpiar** `birth_date`, `ended_on`,
  `exit_date` o `admission_date` por HTTP;
- `GET /people/{id}` no decía a qué perfil (empleado/estudiante/representante)
  pertenecía la persona, y el detalle de persona era un callejón sin salida.

## Decision

1. **Recurso `/api/v1/users`** (Director/Coordinador), reutilizando los permisos
   existentes:
   - `GET /users?page&page_size&employee_id` y `GET /users/{id}` con `UserRead`;
   - `POST /users` con `UserManage`: `{ employee_id, username, email, password }`
     crea la cuenta de un empleado **activo** y la vincula por `employee_id` en
     la misma transacción. El rol no se elige: se deriva de
     `employees.employee_type` en el login.
   - `POST /users/{id}/reset-password` con `UserManage`: reset administrativo
     directo, sin depender del mailer.
   - El alta normaliza `username`/`email` y valida alias y contraseña con las
     **mismas reglas que `/auth/bootstrap`** (`validate_register_params`).
   - Códigos estables nuevos: `employee_already_has_user` (409) y
     `username_taken` (409); se reutiliza `email_taken` (409). Empleado
     inexistente o borrado responde `404 not_found`.
2. **Fechas opcionales tri-state en los `PATCH`**: campo ausente = conservar,
   `null` = limpiar, fecha = fijar. Se aplica a `birth_date`, `ended_on`,
   `exit_date` y `admission_date` con un deserializador `Option<Option<NaiveDate>>`.
   Las reglas de rango (`ended_on >= hired_on`, `exit_date >= admission_date`)
   solo aplican cuando ambas fechas quedan presentes.
3. **`GET /people/{id}/profiles`** con `PersonRead` (el mismo permiso que
   `GET /people/{id}`): devuelve los perfiles activos de la persona
   (`employee`, `student`, `guardian`, cada uno opcional) para que el detalle de
   persona enlace a sus fichas en lugar de ser un callejón sin salida.

## Alternatives considered

### Endpoints anidados por empleado (`/employees/{id}/account`)

- Advantages: la ruta expresa la pertenencia.
- Disadvantages: duplica la semántica de una tabla `users` que ya es un recurso
  con id propio y complica el listado/reset por cuenta.
- Reason not chosen: `/users` es el recurso natural (Rails-like), coincide con la
  tabla y con los permisos ya definidos.

### Reset administrativo vía `forgot` (correo)

- Advantages: no expone una contraseña nueva al operador.
- Disadvantages: depende del mailer (stub en dev/test) y no resuelve el caso de
  un empleado sin email válido; el director necesita entregar la credencial.
- Reason not chosen: el reset directo con validación de contraseña es suficiente
  para el alta asistida; `forgot/reset` sigue disponible para el usuario final.

### Limpiar fechas enviando cadena vacía o `undefined`

- Advantages: no requiere cambiar el DTO.
- Disadvantages: `""` no deserializa a `NaiveDate` y `undefined`/ausente ya
  significa “no tocar”; la ambigüedad impedía reactivar empleados o estudiantes.
- Reason not chosen: el tri-state con `null` explícito es inequívoco y
  retrocompatible (los clientes que omiten el campo no cambian de comportamiento).

### Mostrar el perfil vinculado con query params (`?from=employee`)

- Advantages: cero cambios de backend.
- Disadvantages: muestra solo el perfil de origen; una persona puede ser empleado
  y representante a la vez, así que la UI mentiría por omisión.
- Reason not chosen: el endpoint de perfiles refleja la verdad del modelo.

## Consequences

### Positive

- El alta de personal desde Directorio puede completarse con su acceso al
  sistema sin salir de la ficha del empleado.
- Una sola ruta de normalización/validación de credenciales (bootstrap y alta
  administrativa) evita divergencias.
- Empleados y estudiantes se pueden “reactivar” limpiando su fecha de egreso.
- El detalle de persona explica su rol y navega a la ficha correspondiente.

### Negative

- El reset administrativo permite fijar una contraseña sin correo; el operador
  debe entregarla por un canal seguro.
- `POST /users` no crea empleados: el empleado debe existir antes (el flujo
  correcto sigue siendo Directorio → Empleado → Acceso).
- El tri-state añade un tipo `Option<Option<T>>` en los DTOs y obliga a los
  clientes nuevos a distinguir “omitir” de “null”.

### Risks and mitigations

- Risk: dos altas concurrentes para el mismo empleado o alias.
  Mitigation: pre-chequeos dentro de la transacción y traducción de las
  violaciones de `ux_users_username_lower`, `ux_users_email_lower` y
  `users_employee_id_key` a `409` estables.
- Risk: un cliente antiguo envía `birth_date` como fecha y espera conservar el
  valor al limpiar el input; ahora debe enviar `null`.
  Mitigation: el frontend de la Etapa 2 ya envía `null` al vaciar el campo y los
  tests HTTP cubren ambos comportamientos.
- Risk: escalar privilegios creando una cuenta para un empleado con
  `employee_type` alto.
  Mitigation: `UserManage` sigue restringido a Director/Coordinador y el rol se
  deriva del empleado, no del payload.

## Implementation notes

- `backend/src/controllers/users.rs`, `services/identity/users.rs`,
  `views/users.rs`; helpers `find_by_employee_id` y `paginate` en
  `models/users.rs`.
- `views/directory.rs`: módulo `serde_optional_date` + `PersonProfilesResponse`;
  `services/directory/{people,employees,students}.rs` y
  `models/{employees,students,guardians}.rs`.
- Sin migraciones: todo el esquema proviene de `m0001`/`m0003`.
- Frontend: `features/identity/identity.service.ts`, tarjeta “Acceso al sistema”
  en `features/directory/employees/detail/`, perfiles vinculados en
  `features/directory/people/detail/`.

## References

- `docs/decisions/0001-users-username-login-identifier.md`
- `docs/flujos-ui-ux.md` (§7, §8, §12.5 y §14)
- `backend/migration/src/m0001_baseline_schema.rs`
- `backend/migration/src/m0003_users_username.rs`
- `backend/tests/requests/users.rs`
- `backend/tests/requests/directory.rs`
