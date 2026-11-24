# ADR-0021: Alcance exclusivo a Educación Inicial y Primaria; Calificaciones en Auditoría y Boletines

## Status

Accepted

## Date

2026-11-23

## Context

El backend soporta hoy tres etapas (`academic_stage`: `preschool`, `primary`,
`high_school`) y tres regímenes (`grading_regime_type`: `descriptive`,
`qualitative_primary`, `quantitative_1_20`). Desde ADR-0008 la etapa de
Bachillerato está apagada: `m0004` dejó sus seis niveles `is_active = false` en
la base, el servicio bloquea `PATCH /academic-levels/{id}` y `POST /courses` con
`409 high_school_stage_disabled`, y la plantilla Typst rechaza el boletín
cuantitativo. El motor de cálculo con pesos y escala 1–20, la reparación
(`apply_remediation`) y los listados de resultados siguen sin embargo en el
código y en el menú de oficina, con cinco ítems bajo *Calificaciones*.

La decisión de producto es definitiva: la plataforma atiende únicamente
Preescolar y Primaria. Mantener ramas inalcanzables añade superficie de error y
ruido en la UI; conservar los listados técnicos de resultados obliga a oficina
a navegar por pantallas que ya no gestionan nada.

## Decision

1. **Retirar todo soporte de Bachillerato y del régimen cuantitativo 1–20** en
   servicios, controladores, DTOs y UI: pesos de evaluación, promedio
   ponderado, `CEIL`, notas `quantitative_grade`, resultados
   `quantitative_final`, `general_average` y los mensajes
   `high_school_stage_disabled`. La escala vigente es EBRA (`E/B/R/A`) en
   Primaria y progreso descriptivo en Preescolar.
2. **Eliminar la reparación anual** (`POST /annual-results/{id}/remediation`, el
   servicio `services/grading/remediation.rs`, el evento de auditoría y los
   estados `in_remediation`/`passed_remediation` del contrato). Primaria usa
   literal `A`–`E`; `E` es aplazo sin reparación.
3. **No modificar las migraciones `m0001`–`m0006` ni añadir `m0007`.** Las
   columnas, los CHECKs y los valores de ENUM que quedan sin uso son legacy
   inofensivo: el contrato se cierra en código (filtro SQL de niveles a
   `preschool`/`primary`, DTOs sin campos cuantitativos y sin camino de
   escritura que produzca filas de ese régimen). Cualquier limpieza de ENUM
   exigiría borrar las filas semilla de `m0002`, regenerar entities y arriesgar
   bases ya desplegadas, sin beneficio operativo.
4. **Consolidar el menú de Calificaciones de oficina en dos ítems**:
   `Auditoría de notas` (`/grading`) y `Boletines` (`/grading/report-card`).
   «Planilla», «Resultados por lapso» y «Resultados anuales» salen del sidebar;
   sus URLs redirigen a `/grading`. La Planilla sigue viva como detalle de la
   auditoría, con breadcrumb `Auditoría de notas › Planilla` y botón
   `← Volver a Auditoría` solo para roles globales.
5. **Reubicar el cierre anual** sin pantalla técnica propia: el cálculo de
   definitivas se dispara automáticamente al cerrar el año escolar (después de
   consolidar los lapsos que se cierran, en la misma transacción) y se expone
   además como `POST /api/v1/school-years/{id}/annual-results/calculate`,
   idempotente y protegido por `AnnualResultManage`, con un botón
   «Consolidar cierre anual» en el detalle del año para Dirección/Coordinación.
6. **`TermResultManage` se elimina**: la consolidación manual de lapso ya no
   tiene pantalla y el cierre de lapso es automático (ADR-0014). La puerta de
   `POST /course-subjects/{id}/terms/{term_id}/results/calculate` sigue siendo
   manual en el controlador para preservar el guardado descriptivo del docente
   de Preescolar en su `TeacherScope` y el `403` a Administración.
   `AnnualResultManage` permanece como permiso de firma de definitivas.

## Alternatives considered

### Migración `m0007` de limpieza de columnas y ENUMs

- Advantages: esquema libre de columnas muertas y CHECKs sin uso.
- Disadvantages: exige `DELETE` de las filas `high_school` sembradas en `m0002`,
  `ALTER TYPE … DROP VALUE`, regeneración de entities y reescritura de todos los
  `ActiveModel`; rompe la regla de que la migración es la fuente de verdad
  inmutable y añade riesgo en despliegues existentes.
- Reason not chosen: el coste de reversión es alto y el beneficio en runtime,
  nulo. El contrato en código basta para que ninguna fila cuantitativa se
  produzca.

### Mantener una pantalla «Resultados anuales» como herramienta de oficina

- Advantages: no hay que mover el botón de consolidación.
- Disadvantages: conserva una vista técnica sin gestión real, contradice la
  simplificación acordada y deja dos caminos para la misma acción.
- Reason not chosen: el cierre anual pertenece al ciclo del año escolar y el
  boletín, no a un listado separado.

### Quitar también los `GET` de resultados de lapso/anual del backend

- Advantages: contrato HTTP más pequeño.
- Disadvantages: son lecturas puras de Preescolar/Primaria usadas por las
  pruebas de invariantes y por futuras auditorías; borrarlas obliga a reescribir
  helpers de test sin ganancia funcional.
- Reason not chosen: se conservan como lecturas sin UI.

## Consequences

### Positive

- No queda código alcanzable que produzca una nota 1–20 ni una reparación.
- La navegación de oficina queda reducida a las dos acciones que realmente
  ejecuta: auditar cargas y emitir boletines.
- El cierre anual deja de depender de que alguien recuerde pulsar un botón en
  una pantalla de resultados.

### Negative

- El esquema conserva columnas y valores de ENUM legacy; los `ActiveModel`
  generados siguen teniendo esos campos (siempre `None`).
- Las URLs `/grading/term-results*` y `/grading/annual-results*` dejan de
  resolverse a componentes (redirigen a `/grading`).

### Risks and mitigations

- Riesgo: si el año se cierra con lapsos abiertos, la consolidación anual podría
  leer definitivas incompletas.
  Mitigación: en `services/academic_calendar/years.rs`, dentro de la misma
  transacción, primero `ensure_primary_results_for_term` para cada lapso que se
  cierra y después `ensure_annual_results_for_year`.
  Mitigación adicional: `cargo test` cubre el cierre de año con lapsos abiertos.
- Riesgo: eliminar `TermResultManage` rompa el guardado descriptivo de
  Preescolar. Mitigación: el controlador mantiene su puerta manual explícita y
  los tests HTTP cubren docente Preescolar (200), docente Primaria (403),
  Administración (403) y Dirección/Coordinación.
- Riesgo: `smoke.sh` deje de ser idempotente si cierra el año demo.
  Mitigación: el smoke solo invoca el endpoint de consolidación anual
  (idempotente) y se ejecuta dos veces consecutivas; el cierre real se prueba
  en `cargo test`.

## References

- ADR-0008: apagado de Bachillerato (`high_school_stage_disabled`).
- ADR-0012: equipo de aula y etapas en columnas.
- ADR-0014: consolidación automática de definitivas de Primaria al escribir
  nota y al cerrar lapso.
- ADR-0020: gobernanza de roles y auditoría de notas (`TermResultManage`,
  `AnnualResultManage`).
- `backend/migration/src/m0001_baseline_schema.rs`,
  `backend/migration/src/m0002_seed_academic_levels.rs`,
  `backend/migration/src/m0004_course_team_and_subject_stages.rs`.
- `backend/src/services/grading/{annual,term_results}.rs`,
  `backend/src/services/academic_calendar/years.rs`.
- `frontend/src/app/layout/shell/shell-nav.config.ts`,
  `frontend/src/app/features/grading/grading.routes.ts`.
