# ADR-0024: Fechas, máscaras de entrada y formato canónico de documento y teléfono

## Status

Accepted

## Date

2026-11-26

## Context

El barrido de formularios detectó tres familias de problemas verificados en el
código:

- `frontend/src/app/shared/date-input/date-input.component.ts` ya implementa un
  CVA con formato `DD/MM/AAAA`, validación de fecha real, `min`/`max`,
  drill-down días → meses → años y navegación por teclado; sin embargo
  `school-year-detail.component.html:20,30,167,176` y
  `school-years-list.component.html:233,243` siguen usando `<input type="date">`
  nativo, con UX inconsistente y sin los mismos límites.
- `people.document_number` se normaliza en
  `backend/src/models/people.rs:37-43`: `V`/`E` guardan solo dígitos y `P`
  mayúsculas. La UI/showcase formatea con puntos (`identity/account/account.component.ts:41-50`)
  pero algunos formularios enviaban el texto con separadores, haciendo
  inconsistente la búsqueda exacta (`people.rs:66-72`). El teléfono, en cambio,
  se guarda tal cual tras `trim` (`services/directory/people.rs:99,306`) y los
  tests de integración esperan literales como `0424-1234567`.
- Los años escolares y los lapsos validan `end >= start`
  (`views/academic_calendar.rs:156-162`), sin límite de edad en `birth_date`,
  `hired_on` ni `admission_date`, y el selector de niveles de Cursos ordena
  solo por `level_number`, intercalando las etapas
  (`courses-list.component.ts:343-357`).

La SPA corre en una LAN con CSP `script-src 'self'` y Angular 22 + CDK ya están
en `frontend/package.json`. `stl-select` no soporta `<optgroup>`
(`select.component.html:13-25`).

## Decision

- **Fechas:** extender `stl-date-input` sin añadir librerías externas
  (máscara `DD/MM/AAAA` con barras automáticas, `min`/`max`, año/més de salto
  rápido y accesibilidad) y migrar los seis `<input type="date">` nativos de
  Años escolares y Lapsos al componente compartido.
- **Documento:** `document_number` es canónico en base de datos **y en el
  `FormControl`**: solo dígitos para `V`/`E`, mayúsculas para `P`. La directiva
  de máscara formatea **solo la presentación** (`1.234.567`, `14.820.310`) y
  nunca altera el valor del control ni del payload.
- **Teléfono:** formato visual venezolano `0414-123.1234`, o
  `+58 414-123.1234` con prefijo internacional. En backend se guarda `trim`
  validando la estructura y admitiendo `-`, `.` y espacio como separadores para
  mantener compatibilidad con datos y tests existentes (`0424-1234567`).
- **Orden de cursos y niveles:** el backend ordena cursos por
  `stage ASC, level_number ASC, section ASC` usando SeaORM (sin SQL crudo); los
  selectores agrupan por etapa con `<optgroup>` (`Preescolar` 1–3, `Primaria`
  1–6) y `courses-list` agrupa visualmente por etapa con `Única` primero y
  después `A → Z`.
- **Fechas y edades:** `birth_date` nunca futura; estudiantes de **2 a 18
  años** (para no bloquear los ingresos a 1.er Nivel a los 2 años); empleados
  **≥ 18 años** en `hired_on`, o respecto a hoy si no hay `hired_on`.
  `admission_date` y `hired_on` no pueden superar `hoy + 1 año`. Años escolares
  y lapsos exigen `end_date > start_date` estricto en la API, con
  `year_start` entre 2010 y 2100. Los `CHECK (end_date >= start_date)` de
  `m0001` permanecen como red de seguridad para datos históricos.

## Alternatives considered

### Adoptar una librería de datepicker

- Advantages: calendar y localización listos.
- Disadvantages: nueva dependencia, CSS propio, riesgo con CSP estricto y con
  el reparentado de overlays dentro de `<dialog>`; duplica un componente que ya
  cubre el caso.
- Reason not chosen: el coste de reversión es alto y no aporta capacidades que
  falten.

### Normalizar el teléfono en backend a un único formato canónico

- Advantages: búsquedas y comparaciones más simples.
- Disadvantages: obliga a migrar datos históricos y rompe contratos y tests
  que hoy esperan el literal escrito por el usuario.
- Reason not chosen: la compatibilidad con la base desplegada manda; se valida
  la forma y se conserva el `trim`.

### Agrupar cursos solo en el cliente

- Advantages: cambio mínimo, sin tocar el backend.
- Disadvantages: el listado pagina, por lo que los grupos quedarían mal
  formados al cambiar de página.
- Reason not chosen: el orden debe ser del servidor para ser estable entre
  páginas; el cliente solo añade las cabeceras visuales.

## Consequences

### Positive

- Un único componente de fecha para toda la SPA, con el mismo contrato ISO en
  el FormControl.
- Documento y teléfono coherentes entre lo que ve el usuario, lo que envía el
  formulario y lo que guarda PostgreSQL.
- Orden de cursos determinista y consistente con el catálogo de niveles.

### Negative

- Los formularios de años/lapsos usan signals en lugar de `FormGroup`, así que
  la migración a `stl-date-input` requiere adaptar sus `draft` sin perder el
  guardado condicional por `dirty`.
- Las reglas de edad son nuevas restricciones de negocio: altas históricas con
  fechas fuera de rango no se reescriben, solo se bloquean las nuevas.

### Risks and mitigations

- Risk: el popover CDK queda fuera del `<dialog>` nativo de
  `school-years-list`. Mitigation: usar `OverlayHostService` o migrar ese
  diálogo a `stl-form-dialog` en la misma tarea.
- Risk: una máscara que reemplace el valor del control rompa la búsqueda por
  documento. Mitigation: la directiva escribe texto formateado solo en el DOM
  y mantiene el valor canónico en el `FormControl`; tests de payload y de
  `searchPeople`.

## Implementation notes

- La directiva de documento y la de teléfono se implementan en la tanda
  posterior a este ADR; aquí se fija solo el contrato de formato.
- Sin migraciones de base de datos: las reglas se aplican en DTOs y servicios.
- La exclusión de `high_school` en selectores y listados sigue gobernada por
  ADR-0021.

## References

- `backend/src/models/people.rs`, `backend/src/views/directory.rs`
- `backend/src/services/directory/people.rs`, `backend/src/views/academic_calendar.rs`
- `frontend/src/app/shared/date-input/date-input.component.ts`
- `frontend/src/app/shared/select/select.component.html`
- `frontend/src/app/features/enrollment/courses/list/courses-list.component.ts`
- ADR-0006, ADR-0012, ADR-0021
