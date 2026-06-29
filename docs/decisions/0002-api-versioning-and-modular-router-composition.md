# ADR-0002: Versionado de API bajo `/api/v1` y composición modular de routers

## Status

Accepted

## Date

2026-06-28

## Context

Las rutas actuales del backend se registran manualmente en `main.rs` bajo
`/auth/bootstrap` y `/auth/login`, sin prefijo de versión. El
[`TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md) fija como diseño
objetivo una API pública versionada bajo `/api/v1` y un composition root en
`main.rs` que monta routers de dominio sin enumerar cada endpoint. Hasta ahora no
existía un ADR que fijara el mecanismo de versionado ni la forma de componer los
routers de cada dominio.

El frontend todavía no consume la API y no hay un release público previo, por lo
que no existen consumidores a los que preservar compatibilidad con `/auth/*`.

Axum 0.8 expone `Router::nest` para montar un sub-router bajo un prefijo y exige
que los routers combinados compartan el mismo tipo de estado (`AppState`).

## Decision

1. La API pública se sirve bajo el prefijo `/api/v1`.
2. `main.rs` actúa como composition root: inicializa infraestructura y monta el
   router raíz, pero no enumera cada endpoint.
3. Cada módulo de dominio expone `pub fn router() -> Router<AppState>` desde su
   `mod.rs`, con sus rutas definidas relativas al prefijo del dominio. `mod.rs`
   no contiene reglas de negocio.
4. El router raíz anida el router de API bajo `/api/v1` mediante
   `Router::nest("/api/v1", api)`, donde `api` combina los routers de dominio con
   `Router::merge`.
5. Las rutas `/auth/bootstrap` y `/auth/login` se mueven a
   `/api/v1/auth/bootstrap` y `/api/v1/auth/login`. Al no existir release previo
   ni consumidores, el cambio se trata como incompatible: se elimina `/auth/*`
   sin mantener un alias temporal.
6. Los endpoints operacionales (`/healthz`, `/readyz`) quedan fuera de `/api/v1`
   porque no son API de negocio.

## Alternatives considered

### Mantener `/auth/*` y añadir `/api/v1/auth/*` en paralelo

- Advantages:
  - Conserva cualquier prueba manual o script existente sobre `/auth/*`.
  - Pospone la decisión de compatibilidad.
- Disadvantages:
  - Duplica la superficie de rutas y el mantenimiento.
  - Introduce ambigüedad sobre cuál es la ruta canónica.
  - Requiere lógica adicional para responder a ambos prefijos.
- Reason not chosen:
  - No hay consumidores que preservar y el diseño objetivo fija `/api/v1` como
    única versión pública. Mantener rutas duplicadas contradice ese objetivo sin
    beneficio real.

### Diferir el versionado hasta el segundo dominio

- Advantages:
  - Menos cambios en esta etapa.
- Disadvantages:
  - Introduce el primer dominio de negocio (`academic_calendar`) sin versionado,
    obligando a una migración posterior más costosa.
  - Difiere una decisión ya aprobada en el diseño técnico.
- Reason not chosen:
  - El versionado es más barato antes de tener endpoints publicados y conviene
    establecerlo como base antes de añadir dominios.

## Consequences

### Positive

- La API pública queda versionada desde el primer endpoint de negocio.
- `main.rs` deja de enumerar rutas manualmente y se convierte en composition
  root.
- Cada dominio encapsula sus rutas en `mod.rs`, siguiendo el patrón de cuatro
  archivos ya establecido.
- Future versiones (`/api/v2`) podrán coexistir mediante otro `Router::nest`.

### Negative

- `/auth/*` desaparece; cualquier script o documentación externa que apunte a esa
  ruta debe actualizarse.
- `docs/legacy/api.md` (histórico, antes `backend/doc/api.md`) queda
  desactualizado respecto a las rutas y debe sustituirse por
  `docs/reference/API.md`.

### Risks and mitigations

- Risk: olvidar que `mod.rs` no debe contener reglas de negocio.
  Mitigation: el patrón queda fijado en este ADR y en `MAP.md`; revisión en PR.
- Risk: mezclar endpoints operacionales dentro de `/api/v1`.
  Mitigation: `/healthz` y `/readyz` se registran en el router raíz, fuera del
  nest de API.

## Implementation notes

- `identity::mod.rs` expone `router()` con `POST /auth/bootstrap` y
  `POST /auth/login` (relativos; el prefijo `/api/v1` lo añade `main.rs`).
- `main.rs` construye `api = Router::new().merge(identity::router())` y luego
  `Router::new().nest("/api/v1", api)`.
- `academic_calendar::router()` se añade a `api` al implementar ese dominio.
- `docs/reference/API.md` sustituye a `docs/legacy/api.md` (antes
  `backend/doc/api.md`) como contrato mantenido.

## References

- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md)
- [`docs/architecture/MAP.md`](../architecture/MAP.md)
- [Axum `Router::nest`](https://docs.rs/axum/0.8.9/axum/struct.Router.html#method.nest)
- [Axum `Router::merge`](https://docs.rs/axum/0.8.9/axum/struct.Router.html#method.merge)
