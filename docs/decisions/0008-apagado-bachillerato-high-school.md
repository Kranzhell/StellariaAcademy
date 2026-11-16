# ADR-0008: Apagado de la etapa Bachillerato (`high_school`) hasta nuevo aviso

## Status

Accepted

> **Enmendado por ADR-0012:** el apagado de `high_school` se aplica en la base
> con `m0004`; `levels.rs` ya no normaliza `is_active` en memoria.

## Date

2026-11-15

## Context

La Etapa 6 pide dejar operativos únicamente Preescolar (`preschool`) y Primaria
(`primary`) y **cerrar la puerta también en la API**, no solo en la UI. Hoy:

- `m0001_baseline_schema` define el enum `academic_stage` con `preschool`,
  `primary` y `high_school`, y el régimen `quantitative_1_20`.
- `m0002_seed_academic_levels` siembra los 15 niveles: 1.er–5.to Año de
  Bachillerato con `is_active = true` y 6.to Año inactivo.
- `services/grading/` implementa el motor cuantitativo (promedios ponderados,
  cierre anual con `CEIL` y reparación) y sus pruebas HTTP están verdes.
- La etapa exige **cero migraciones** sobre `m0001`/`m0002`: el apagado no puede
  expresarse como un `UPDATE` de migración ni como cambio de enum.

El riesgo real es que un consumidor (script, integración o la propia UI) siga
creando cursos de Bachillerato aunque la sección ya no se ofrezca en pantalla.
Por eso el candado debe vivir en los servicios de dominio, que son la única vía
de escritura de la API.

## Decision

El apagado es una **decisión de aplicación**, reversible y sin cambios de
esquema, con estos candados:

1. **Niveles académicos.** `PATCH /api/v1/academic-levels/{id}` sobre un nivel
   `high_school` responde `409 high_school_stage_disabled`. `GET` (lista y
   detalle) normaliza `is_active = false` para esos niveles aunque `m0002` los
   haya sembrado activos.
2. **Cursos.** `POST /api/v1/courses` valida el nivel antes de abrir la
   transacción: `high_school` → `409 high_school_stage_disabled`; nivel
   inactivo (de cualquier etapa) → `409 academic_level_inactive`.
3. **Alcance de materias.** `SubjectScope::parse` solo admite `PRE` y `PRI`.
   Cualquier sufijo `BAC`, `BAC{n}` o `BAC{n}-{m}` responde
   `400 validation_error`. Las materias legacy ya sembradas conservan su
   estructura `Scoped { high_school: Option<YearSpan> }`, su etiqueta y su
   matching; simplemente no se pueden crear ni editar hacia ese alcance.
4. **Seeder.** La demo solo siembra Preescolar y Primaria: marca en base los
   cinco niveles de Bachillerato como inactivos, retira las materias `HVE`,
   `FIS` y `QUI`, retira los docentes exclusivos de la etapa y traslada la
   demostración de segunda sección (`U` → `A` y `B` con pensum heredado) a
   4.º Grado de Primaria.
5. **Frontend.** Los niveles de Bachillerato se muestran al final con el badge
   «Próximamente (No habilitado)» y sin botón de activación; el selector de
   niveles del alta de cursos los excluye; el constructor de materias solo
   ofrece Preescolar y Primaria; el peso porcentual de evaluaciones solo se
   muestra con régimen `quantitative_1_20`.
6. **Motor de cálculo.** `services/grading/` no se elimina: el cálculo
   cuantitativo y la reparación quedan implementados para cuando la etapa
   vuelva. Los tests HTTP que dependen de ellos se conservan con
   `#[ignore = "TODO: high_school_stage_disabled"]`.

La reactivación futura consiste en retirar los tres candados de servicio
(`levels::update_is_active`, `courses::create`, `subject_scope::parse`),
rehabilitar los niveles y ampliar el seeder/UI; no hay deuda de esquema.

## Alternatives considered

### Borrar el código, los tests y hasta los niveles sembrados

- Advantages: la base queda «limpia» y sin ramas inalcanzables.
- Disadvantages: pérdida irreversible del motor cuantitativo, de la reparación y
  de las pruebas de contrato; reactivar exigiría reconstruirlos.
- Reason not chosen: la etapa pide apagar, no eliminar. El costo de volver sería
  alto y la decisión se documenta como temporal.

### Migración que desactive los niveles o quite `high_school` del enum

- Advantages: un único punto de verdad en la base.
- Disadvantages: contradice la regla explícita de cero migraciones sobre
  `m0001`/`m0002`; quitar un valor de enum es destructivo.
- Reason not chosen: prohibido por la etapa.

### Solo ocultar Bachillerato en la UI

- Advantages: cambio mínimo y rápido.
- Disadvantages: la API seguiría aceptando cursos de Bachillerato; cualquier
  script o integración evadiría el apagado.
- Reason not chosen: el requisito es cerrar la puerta también en el backend.

### Rechazar `BAC*` en el parser y reescribir las materias legacy

- Advantages: catálogo homogéneo sin sufijos muertos.
- Disadvantages: reescribir datos sembrados sin migración requiere un script
  aparte y perdería información de alcance si la etapa vuelve.
- Reason not chosen: conservar la estructura legacy es más barato y reversible.

## Consequences

### Positive

- Es imposible crear cursos o activar niveles de Bachillerato por API, aunque el
  cliente no pase por la UI.
- La demo y el catálogo quedan coherentes con la oferta real del colegio.
- La reactivación es un cambio localizado en tres servicios más seeder/UI.

### Negative

- Los niveles de Bachillerato responden `is_active = false` aunque la columna en
  base diga lo contrario hasta que corra el seeder (la normalización es de
  lectura).
- Los tests HTTP del régimen cuantitativo y la reparación dejan de ejecutarse en
  CI mientras la etapa esté apagada.
- El seeder ya no demuestra el flujo cuantitativo ni la reparación.

### Risks and mitigations

- Risk: se olvida reactivar algún punto y queda un candado huérfano.
  Mitigation: los tres candados y su TODO están documentados aquí y en
  `AGENTS.md`; cada uno tiene test de contrato.
- Risk: materias legacy `BAC*` quedan sin uso visible.
  Mitigation: siguen etiquetándose y aparecen como globales/otra etapa en el
  selector; editarlas normaliza el código a `PRE`/`PRI` o global.
- Risk: confundir «apagado» con «borrado» y eliminar el motor.
  Mitigation: `services/grading/` queda intacto y los tests cuantitativos
  permanecen marcados con `#[ignore]`.

## Implementation notes

- `backend/src/errors.rs`: códigos `high_school_stage_disabled` y
  `academic_level_inactive` (409).
- `backend/src/services/academic_calendar/levels.rs`: candado en `PATCH` y
  normalización en `list`/`get`.
- `backend/src/services/enrollments/courses.rs`: validación de nivel en
  `create`.
- `backend/src/services/enrollments/subject_scope.rs`: `BAC*` deshabilitado.
- `backend/src/tasks/seed.rs`: demo solo Preescolar/Primaria.
- `frontend/src/app/features/academic-calendar/academic-levels/`,
  `frontend/src/app/features/enrollment/` y
  `frontend/src/app/features/grading/evaluations/`: badge «Próximamente»,
  selectores y pesos condicionados por etapa/régimen.
- Sin cambios de esquema ni de entidades SeaORM.

## References

- `backend/migration/src/m0001_baseline_schema.rs`
- `backend/migration/src/m0002_seed_academic_levels.rs`
- `backend/src/services/academic_calendar/levels.rs`
- `backend/src/services/enrollments/courses.rs`
- `backend/src/services/enrollments/subject_scope.rs`
- `backend/src/tasks/seed.rs`
- ADR-0006 (secciones automáticas y pensum heredado)
- ADR-0007 (alcance de materias por código)
