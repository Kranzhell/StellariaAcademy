# ADR-0019: Clave temporal generada por el sistema y cambio obligatorio

## Status

Accepted

## Date

2026-11-23

> Nota de numeración: el ADR-0018 ya está ocupado por «Directorio con búsqueda
> en servidor y altas atómicas». Esta decisión se registra como ADR-0019 para
> no reutilizar un número asignado.

## Context

Las altas de cuentas (`POST /api/v1/users`, `POST /api/v1/employees/full` con
bloque `account`) y el restablecimiento administrativo
(`POST /api/v1/users/{id}/reset-password`) exigían que Dirección o Coordinación
escribieran una contraseña elegida por ellas y se la transmitieran al usuario.
En una red escolar sin correo, eso obligaba al administrador a conocer —y
normalmente reutilizar— la contraseña definitiva de terceros.

El extractor `CurrentUser` solo decodificaba el JWT firmado
(`backend/src/auth.rs`): no consultaba la base de datos en cada petición. Por sí
solo no podía reflejar un reset administrativo ocurrido después de emitir el
token, de modo que una pestaña abierta seguiría teniendo acceso con una clave ya
invalidada.

La SPA persistía la sesión en `sessionStorage` y no tenía ningún estado de
«cambio pendiente», ni pantalla dedicada ni guard que impidiera navegar al
resto de módulos.

## Decision

- **Clave temporal legible generada por el backend**: `Stellaria` + cuatro
  dígitos derivados de la entropía de un UUID v4 (sin dependencias nuevas). Se
  devuelve una sola vez en la respuesta de alta y de reset; nunca en `GET
  /users`, `GET /users/{id}`, logs ni correos.
- **`users.must_change_password boolean NOT NULL DEFAULT false`** (migración
  `m0006`). Solo las altas gestionadas y los resets administrativos la ponen en
  `true`; las cuentas existentes, la seed y el bootstrap del Director nacen en
  `false`. `change_password` limpia el flag en el mismo `UPDATE` que re-hashea
  la contraseña.
- **Bloqueo real en BD, no en el JWT**: `CurrentUser::from_request_parts`
  consulta el flag en cada petición autenticada y rechaza con `403
  password_change_required` todo excepto la whitelist exacta de método + ruta:
  `POST /api/v1/auth/change-password` y `GET /api/v1/auth/current`. No existe
  `/auth/logout` en el backend: el cierre de sesión es únicamente del cliente.
- **Sin re-login**: el JWT no lleva el flag, así que al completar el cambio con
  el mismo token la sesión queda habilitada de inmediato.
- **Autoprotección del administrador**: resetear la propia cuenta responde
  `400 cannot_reset_own_password`; el cambio propio se hace desde «Mi cuenta».
- **Frontend**: el flag viaja en `LoginResponse` y `CurrentResponse`, se
  persiste con la sesión, un guard fuera del Shell fuerza la pantalla de cambio
  y el interceptor redirige ante un `403 password_change_required` (caso
  «otra pestaña»). Las tres altas/resets muestran la clave en un diálogo de un
  solo uso con botón Copiar (fallback `execCommand` para HTTP LAN) y aviso de
  entrega; el alta de empleado no navega a la ficha hasta que el usuario pulsa
  el CTA explícito.

## Alternatives considered

### Contraseña fija `Stellaria2026` por configuración

- Advantages: determinista y fácil de documentar.
- Disadvantages: la misma clave para todas las cuentas nuevas; quien conozca el
  valor puede entrar a cualquier alta reciente durante la ventana de cambio.
- Reason not chosen: la opción elegida mantiene la legibilidad sin compartir un
  secreto único entre cuentas.

### Flag dentro de los claims del JWT

- Advantages: cero consultas a BD por petición.
- Disadvantages: un reset administrativo no invalidaría los tokens ya emitidos;
  haría falta invalidación por versión/denylist, y el interceptor no podría
  detectar el cambio desde otra pestaña.
- Reason not chosen: prioridad a la revocación inmediata en una LAN donde el
  volumen de peticiones es bajo.

### Middleware global separado del extractor

- Advantages: whitelist declarada en un solo lugar de la capa HTTP.
- Disadvantages: Loco registra las rutas con el prefijo completo directamente
  en axum y los handler mezclan `CurrentUser` con `RequirePermission`; un
  middleware adicional podría dejar sin cubrir rutas que solo usan el
  extractor de permisos (que delega en `CurrentUser`).
- Reason not chosen: el extractor es el único punto de autenticación del
  proyecto y cubre ambos casos.

## Consequences

### Positive

- Dirección/Coordinación nunca conoce la contraseña definitiva del usuario.
- Un reset administrativo bloquea de inmediato las sesiones abiertas.
- El cambio surte efecto sin forzar un nuevo login.

### Negative

- Una consulta de clave primaria por petición autenticada (aceptable en la
  escala LAN del plantel).
- La clave temporal aparece en la respuesta HTTP: debe mostrarse y copiarse
  antes de cerrar el diálogo; no se puede recuperar después.
- La seed y el bootstrap mantienen su contraseña conocida de demostración; esa
  decisión queda fuera de este ADR.

### Risks and mitigations

- Risk: la whitelist acepte una ruta equivalente por otro método o sin prefijo.
  Mitigation: comparación exacta de `parts.method` y `parts.uri.path()`, con
  tests unitarios de la función y tests HTTP del flujo completo.
- Risk: un administrador se bloquee a sí mismo al cambiar su propia clave.
  Mitigation: `400 cannot_reset_own_password` y guía hacia «Mi cuenta».
- Risk: el botón Copiar falle en HTTP no seguro.
  Mitigation: fallback con textarea + `execCommand('copy')` y aviso para copiar
  manualmente.

## Implementation notes

- Migración `m0006_users_must_change_password`; regenerar entities con
  `cargo loco db entities` (skill `sea-orm-cli`).
- `tests/common/mod.rs` incluye el hash de todas las migraciones para recrear
  la plantilla efímera: añadir cada migración nueva a esa lista.
- `tools/scripts/smoke.sh` reutiliza la cuenta sembrada `docente.preescolar`,
  la resetea, completa el cambio con una contraseña final fija y devuelve el
  token de dirección: el paso es idempotente y no crea usuarios.
- Rollback: bajar la migración elimina la columna y, por tanto, el bloqueo; el
  código de la aplicación debe revertirse en el mismo despliegue.

## References

- `backend/migration/src/m0006_users_must_change_password.rs`
- `backend/src/auth.rs`, `backend/src/models/users.rs`, `backend/src/services/identity/{auth,users}.rs`
- `backend/src/views/{auth,users,directory}.rs`
- `frontend/src/app/core/{auth/password-change.guard.ts,http/error.interceptor.ts,session/session.service.ts}`
- `frontend/src/app/features/identity/change-password/`
- `frontend/src/app/shared/temporary-password-dialog/`
- ADR-0001 (alias de acceso), ADR-0003 (administración de cuentas), ADR-0018 (altas atómicas)
