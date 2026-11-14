# ADR-0001: Alias de acceso `users.username` y login por `identifier`

## Status

Accepted

## Date

2026-11-14

## Context

`users.name` era un nombre libre (`varchar(100) NOT NULL`) sin unicidad ni
formato, validado solo con una longitud mínima. Ese campo mezclaba dos
conceptos distintos:

- la credencial pública de la cuenta, que necesita unicidad y una forma
  estable para iniciar sesión y mostrarse en la UI;
- el nombre de la persona, que ya vive —separado y con propósito propio— en
  `people.first_names` / `people.last_names` y se crea junto con la cuenta en
  el bootstrap del Director.

El login resolvía exclusivamente por email. La ambigüedad de `users.name`
impedía usarlo como identificador de acceso y hacía imposible garantizar
unicidad case-insensitive sin una regla canónica.

## Decision

1. `users.name` se reemplaza por `users.username`, el alias público de acceso.
2. Regla canónica: 3–32 caracteres, empieza por letra ASCII, solo
   `[a-z0-9._]`, sin puntos consecutivos ni punto final. Se normaliza con
   `trim` + `to_lowercase` en Rust antes de validar y persistir.
3. La unicidad es case-insensitive y se protege con
   `CREATE UNIQUE INDEX ux_users_username_lower ON users (LOWER(username))`,
   más un `CHECK` de forma en PostgreSQL. No se usan extensiones.
4. `POST /api/v1/auth/login` recibe un único campo `identifier`. Si contiene
   `@` se resuelve como email; en caso contrario, como `username`.
5. No se agrega `display_name`. La UI muestra el nombre de `people` (creado
   junto con la cuenta en el bootstrap) y cae a `username` si no existiera
   perfil vinculado.
6. El alias puede actualizarse; cada cambio se registra en
   `academic_audit_logs` (sin cooldown en esta fase).
7. Las cuentas existentes se migran de forma determinista desde la parte
   local de su email, resolviendo colisiones con un sufijo numérico estable.

## Alternatives considered

### Conservar `users.name` como nombre para mostrar y agregar `username`

- Advantages: menor cambio en el contrato existente.
- Disadvantages: mantiene dos fuentes de verdad para el nombre de la persona
  (`users.name` y `people`) y prolonga la ambigüedad que motiva el rediseño.
- Reason not chosen: el nombre de la persona ya tiene un hogar canónico en
  `people`.

### Login con campos separados (`email` y `username`)

- Advantages: contrato explícito y sin heurística.
- Disadvantages: obliga al cliente a saber qué tipo de credencial tiene y
  duplica la validación; no simplifica la UX.
- Reason not chosen: un único `identifier` es más simple para la UI y para
  los consumidores de la API.

### Agregar `display_name` independiente

- Advantages: permite un nombre editable distinto del alias.
- Disadvantages: tercera fuente de nombre sin una necesidad de negocio
  demostrada.
- Reason not chosen: YAGNI; `people` cubre el nombre real.

## Consequences

### Positive

- Un solo identificador de acceso con reglas explícitas, único y estable.
- Separación clara entre credencial (`username`) e identidad (`people`).
- El login acepta email o alias sin exponer si una cuenta existe.

### Negative

- Cambio incompatible del contrato HTTP: `bootstrap` recibe `username` (no
  `name`), `login` recibe `identifier` (no `email`) y las respuestas exponen
  `username`.
- Los clientes y el seeder deben actualizarse en el mismo despliegue.

### Risks and mitigations

- Risk: colisiones al generar alias desde emails existentes.
  Mitigation: backfill determinista con `row_number()` y sufijo numérico.
- Risk: enumeración de usuarios por diferencia entre email y alias.
  Mitigation: se conserva la verificación Argon2 de relleno y el error
  genérico `invalid_credentials`.
- Risk: intentos de saltarse la regla desde otros puntos de escritura.
  Mitigation: normalización y validación en el `ActiveModelBehavior` además
  del `CHECK` de base de datos.

## Implementation notes

- Migración `m0003_users_username` (renombrado, backfill, tipo, `CHECK` e
  índice único).
- Entidades regeneradas con `cargo loco db entities` cuando la base esté
  disponible.
- Claims JWT: `sub`, `username`, `email`, `role`, `employee_id`. El claim
  `username` se lee como opcional para no invalidar tokens previos.

## References

- `backend-loco/migration/src/m0003_users_username.rs`
- `backend-loco/src/models/users.rs`
- `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md` §1
