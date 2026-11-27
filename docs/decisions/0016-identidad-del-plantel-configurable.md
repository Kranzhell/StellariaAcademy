# ADR-0016: Identidad del plantel configurable con caché en memoria

## Status

Accepted

## Date

2026-11-18

## Context

La Etapa 11 dejó el membrete de los boletines Typst como texto neutro fijo en
`backend/assets/templates/boletin.typ` (sin marca de ningún colegio, según lo
acordado al retirar la identidad anterior). Cualquier personalización exigía
tocar código y recompilar, y cada boletín habría tenido que consultar la
configuración en PostgreSQL.

La app ya cuenta con `AppContext::shared_store` (almacén tipado por instancia,
aislado entre `TestApp`) y con `Hooks::after_context` para poblarlo. Los crates
`typst`/`typst-pdf` exponen utilidades raster (`RasterImage::plain`) capaces de
decodificar PNG/JPEG sin añadir dependencias pesadas.

## Decision

- Tabla singleton `school_profile` (`id SMALLINT PRIMARY KEY CHECK (id = 1)`),
  sembrada en la migración `m0005` con el encabezado neutral vigente. El logo se
  guarda como `bytea` junto a su MIME; ambos se limpian a la vez.
- Caché por instancia en `shared_store`: `SchoolProfileCache` envuelve
  `Arc<RwLock<Option<Arc<CachedSchoolProfile>>>>`. El logo es `Option<Arc<[u8]>>`,
  así que clonarlo para Typst o para la respuesta HTTP no copia el buffer.
  `after_context` inserta la caché; en miss hay una sola consulta (doble
  comprobación bajo lock de escritura).
- Las mutaciones confirman en PostgreSQL, auditan en la misma transacción y
  pueblan la caché directamente desde el `Model` recién persistido: no hay un
  `SELECT` extra. No hay helper de invalidación: `replace` tras el commit es la
  única vía de refresco (retirado el `invalidate` sin uso en Fase 2).
- API `/api/v1/school-profile`: lectura abierta a usuarios autenticados;
  `SchoolProfileManage` exclusivo de `director` (Coordinación pierde solo ese
  permiso, tanto en `core/authz.rs` como en el espejo frontend).
- `PUT /school-profile/logo` acepta `multipart/form-data` con campo `file`, exige
  ≤ 1 MB, magic bytes PNG/JPEG y **decodificación real** vía `RasterImage::plain`;
  un archivo truncado nunca llega a persistir ni puede romper un PDF.
- `GET /school-profile/logo` sirve bytes desde la caché con `ETag`
  `"sp-{updated_at_nanos}-{len}"`, `Cache-Control: private, must-revalidate` y
  `304 Not Modified` ante `If-None-Match` coincidente.
- `boletin.typ` pinta el membrete desde `data.institution`: usa dos columnas con
  logo cuando existe y una sola centrada cuando no; `school_name`, `tax_id`
  (prefijo `RIF. `), `dea_code` y `location` se imprimen solo si están presentes.

## Alternatives considered

### Static global de caché

- Advantages: una línea de código, sin tocar `app.rs`.
- Disadvantages: contamina tests paralelos y comparte estado entre bases de
  datos efímeras.
- Reason not chosen: el aislamiento por instancia es un requisito.

### Servir el logo con `<img src="/api/v1/school-profile/logo">`

- Advantages: markup más simple.
- Disadvantages: el navegador no adjunta el JWT Bearer en una petición de imagen
  y devolvería 401 en desarrollo cross-origin.
- Reason not chosen: el frontend descarga el logo como `Blob` con `HttpClient` y
  crea un object URL, revocándolo al cambiar de archivo o al destruir el
  componente.

### Validar solo magic bytes

- Advantages: más rápido.
- Disadvantages: un PNG truncado pasaría y reventaría la compilación Typst en
  el momento de generar el boletín.
- Reason not chosen: se prefiere rechazar en la carga.

## Consequences

### Positive

- Cero consultas repetidas a PostgreSQL en boletines y endpoints de logo.
- La Dirección personaliza el membrete sin tocar el repositorio.
- El PDF no puede romperse por una imagen inválida.

### Negative

- ~1 MB por instancia de logo en RAM, más el crate Typst ya presente.
- Cualquier cambio de texto invalida también el ETag del logo (se comparte
  `updated_at`).
- Cuerpos > 2 MB son rechazados por el límite de axum con `413` antes del
  handler; el límite funcional de 1 MB responde `400 validation_error`.

### Risks and mitigations

- Risk: caché obsoleta tras una escritura. Mitigation: `replace` tras commit,
  siempre desde el `Model` persistido.
- Risk: logo cacheado en el navegador tras un reemplazo. Mitigation: `?v=<updated_at>`
  con `HttpParams` en el frontend y `Cache-Control: must-revalidate`.
- Risk: permiso exclusivo de Dirección rompe flujos de Coordinación.
  Mitigation: matriz RBAC y tests backend/frontend actualizados.

## References

- `backend/migration/src/m0005_school_profile.rs`
- `backend/src/services/school_profile/{mod,cache}.rs`
- `backend/src/controllers/school_profile.rs`
- `backend/src/services/grading/report_pdf/*`, `backend/assets/templates/boletin.typ`
- `frontend/src/app/features/settings/school-profile/*`
- ADR-0015 (boletines Typst)
