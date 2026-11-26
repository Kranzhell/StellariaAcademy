# ADR-0015: Boletines PDF con Typst embebido

## Status

Accepted

## Date

2026-11-17

## Context

El sistema legado (SAGAC, documentado en `docs/REPORTE_PDF.md`) generaba boletines
con Tera + Printwell en un subproceso y fusionaba los PDF del lote con `lopdf`.
Ese flujo no tiene control de acceso, silencia fallos individuales en el lote,
pierde los errores del backend en el frontend con `responseType: 'blob'` y
depende de un motor Blink propenso a *segfault*.

El backend Loco actual ya expone el boletín integral como JSON
(`GET /enrollments/{id}/report-card`) y resuelve el literal de Primaria con
`services/grading/calc.rs` (`ebra_rank` + `simple_average` +
`final_letter_from_score`). La Etapa 6 mantuvo Bachillerato apagado con
`409 high_school_stage_disabled`; no existe formato de boleta numérica en el
árbol.

## Decision

- Generar los boletines con los crates `typst` y `typst-pdf` **en memoria**,
  dentro del proceso Loco. Un `World` determinista sirve desde bytes embebidos
  la plantilla (`assets/templates/boletin.typ`), las fuentes Carlito (OFL,
  métricamente compatibles con Calibri). El JSON del
  contexto se sirve como archivo virtual `/data.json` y se lee con
  `json("/data.json")`: no hay escapado de literales ni acceso a disco en caliente.
- Una sola plantilla Typst reproduce las dos plantillas HTML históricas:
  momento 1/2 y momento 3 con resumen final, escala, modos compactos (≥7 y ≥10
  materias), saltos controlados y firmas Representante/Docente/Dirección. El
  lote se compila como un único documento con `#pagebreak(weak: true)`, sin
  fusión posterior.
- Dos endpoints: `GET /enrollments/{id}/report-card/pdf?term_id=` y
  `GET /courses/{id}/report-cards/pdf?term_id=`, ambos bajo
  `RequirePermission<GradeRead>` y la misma regla del boletín integral: roles
  globales y, entre docentes, **solo** el Docente Guía del curso (`403` para
  especialistas, auxiliares, suplentes y guías de otros cursos).
- Bachillerato se rechaza con `409 high_school_stage_disabled`: no se genera
  render numérico *best-effort*. El formato de boleta de esa etapa se abordará
  si se reactiva.
- El lote es **fail-fast**: sin matrículas activas responde
  `409 course_no_active_enrollments`; si un registro no se puede construir,
  falla la petición antes que entregar un PDF incompleto.
- El literal final del 3.er Momento se calcula al vuelo con el mismo helper que
  el boletín JSON (`report_card.rs`), sobre las notas EBRA válidas de los 3
  lapsos. Se descarta el algoritmo del 70 % de `REPORTE_PDF.md`: su escala dual
  (C/D sin notas individuales) nunca se documentó al usuario y ya no es la
  semántica vigente. El PDF no exige resultados anuales precalculados.
- El frontend decodifica el Blob de error del backend para mostrar el mensaje
  real; `errorInterceptor` preserva el cuerpo crudo en `raw`.

## Alternatives considered

### Tera + Printwell + lopdf (legado)

- Advantages: plantillas HTML conocidas y reutilizables.
- Disadvantages: subproceso Blink, riesgo de *segfault*, fusión costosa, sin
  autorización y errores silenciosos.
- Reason not chosen: se quiere determinismo, cero procesos y una sola pasada.

### HTML → PDF en el navegador (frontend)

- Advantages: no añade dependencias al backend.
- Disadvantages: no determinista, depende del navegador del usuario, imposible
  de testear en servidor y rompe el contrato de autorización centralizada.
- Reason not chosen: el boletín es un artefacto del servidor.

### Mantener el algoritmo del 70 % para el literal final

- Advantages: coincide con el documento histórico SAGAC.
- Disadvantages: contradice el boletín JSON y los resultados anuales vigentes.
- Reason not chosen: un mismo estudiante tendría dos literales distintos.

## Consequences

### Positive

- PDF reproducible y sin dependencias externas en runtime; una sola compilación
  para individual y lote.
- Literal final idéntico en pantalla y en PDF, sin pasos manuales previos.
- Errores tipados y visibles en la UI, con autorización centralizada.

### Negative

- Binario más grande por las fuentes embebidas (~2.7 MB) y el compilador Typst.
- La compilación es CPU-bound: se ejecuta en `spawn_blocking` para no bloquear
  el runtime async.
- Preescolar y Primaria comparten plantilla; cualquier cambio de layout afecta
  a ambos (el bloque de indicadores es condicional).

### Risks and mitigations

- Risk: cambios de API entre versiones de Typst (el trait `World` cambió entre
  0.13 y 0.15). Mitigation: versión fijada `0.15` y tests de compilación.
- Risk: nombres de archivo con caracteres no ASCII. Mitigation: `safe_name` y
  `Content-Disposition` ASCII.
- Risk: un PDF de lote grande consuma memoria. Mitigation: una sola compilación
  y `spawn_blocking`; ADR-0023 acota el lote a 500 boletines con paginación.

## Implementation notes

- Assets y plantilla: `backend/assets/{fonts,templates}/`, embebidos con
  `include_bytes!`/`include_str!` anclados en `CARGO_MANIFEST_DIR`.
- Servicio: `backend/src/services/grading/report_pdf/{context,engine}.rs`;
  controlador fino en `backend/src/controllers/grading.rs`.
- UI: `/grading/report-card` y el botón del panel del Docente Guía.

## References

- `docs/REPORTE_PDF.md` (comportamiento legado, histórico).
- `docs/pdf/plantilla-reporte.html`, `docs/pdf/planilla-reporte-final.html`.
- `backend/src/services/grading/{calc,report_card}.rs`.
- ADR-0008 (Bachillerato apagado), ADR-0013 y ADR-0014 (flujo docente).
