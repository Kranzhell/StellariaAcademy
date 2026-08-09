# ADR-0007 — Reglas del sistema educativo venezolano aplicadas al calendario académico

- Estado: Aceptado
- Fecha: 2026-08-08
- Decisor: Director técnico + producto
- Contexto: Iteración 6 de Fase 4 (`academic-calendar`)

## Contexto

`academic-calendar` se cerró como read-only MVP en la Iteración 5 con un
contrato genérico (`code`/`name`/`stage`/`grading_scale_type` como inputs del
usuario). La app está enfocada al sistema educativo venezolano y la UX de los
forms resultantes es ruidosa e invita a errores: el docente-director tiene que
inventar `code`/`name` para el año, elegir manualmente los 3 lapsos, decidir el
número de etapa, etc.

Investigamos las reglas oficiales VE (LOE 2009, G.O. 5.929 Ext.; G.O. 5.428
Ext. 2000; G.O. 5.662 Ext. 2003; Calendario MPPE) y las decisiones de negocio
del producto:

1. **Año escolar**: septiembre → julio; nombre humano `YYYY-ZZZZ`; no hay
   código oficial. Default: 1 sep / 31 jul.
2. **Lapsos**: siempre 3 (cierre en diciembre, abril y julio). Las instituciones
   no los inventan.
3. **Etapas oficiales (LOE Art. 25)**: Preescolar, Primaria, Bachillerato.
   No existe "Educación Media" ni "Educación Temprana" como términos separados.
4. **Escalas**: dos oficiales — cuantitativa 1–20 (Media + 3ª etapa Básica) y
   cualitativa A–E (Inicial + 1ª/2ª etapa Básica). En la práctica, las aulas
   usan además la cualitativa descriptiva E/B/R/A (Excelente/Bueno/Regular/
   Aceptable) para evaluaciones individuales. Soportamos las tres.
5. **Total 100 por lapso** (regla de evaluaciones, ver
   [`docs/debt/0004-grading-venezuelan-100-per-lapse.md`](../debt/0004-grading-venezuelan-100-per-lapse.md)):
   el docente diseña su plan de evaluación con pesos que suman 100; la nota
   final del lapso (sobre 20 si cuantitativa, sobre A–E si cualitativa) se
   calcula como el porcentaje redondeado a la unidad más cercana. Esto vive
   en el feature `grading`, no en `academic-calendar`.
6. **Boletín final A–E** (regla de evaluaciones, ver mismo debt): al cierre
   de los 3 lapsos, el boletín final muestra una letra A–E calculada a partir
   del % de "E" (Excelente) en las evaluaciones individuales. (>90% E → A;
   A se usa solo en el boletín final, no en aula.) Vive en `grading`.

## Decisión

Alineamos el dominio `academic-calendar` con estas reglas y dejamos el resto
para iteraciones futuras (`grading` implementa las reglas 5 y 6).

### Schema

1. **Enum `academic_stage`** se reduce a los 3 valores oficiales VE:
   `preschool`, `primary`, `high_school`. La migración recrea el tipo vía
   `ALTER TYPE … RENAME` + `CREATE TYPE` (PostgreSQL no soporta `DROP VALUE`).

2. **Enum `grading_scale_type`** se renombra y amplía:
   - `quantitative_0_20` → `quantitative_1_20` (alineado con la G.O. 5.662
     Ext. 2003).
   - `qualitative_letters` → `qualitative_letters_a_e` (oficial A–E).
   - Se añade `qualitative_descriptive_ebra` (práctica E/B/R/A).

3. **`academic_terms.term_number`** se restringe a `1..=3` (siempre 3 lapsos).
   Se añade columna `is_default BOOLEAN NOT NULL DEFAULT false` que marca los
   3 lapsos auto-creados.

4. **`academic_levels`**: UNIQUE pasa a `(stage, level_number)` (no sobre
   `level_number` solo, para que coexistan Preescolar 1°, Primaria 1°,
   Bachillerato 1°). Se añaden `is_active BOOLEAN` (override institucional)
   y `stage_order SMALLINT` (orden pedagógico).

5. **Seed canónico de 14 niveles** en la misma migración: 3 Preescolar + 6
   Primaria + 5 Bachillerato. Las instituciones pueden inactivar niveles vía
   override admin (futuro).

6. **`school_years`** no cambia su esquema; solo cambia el contrato de
   creación.

### Backend

- `CreateSchoolYearRequest { year_start: i32, start_date?: NaiveDate,
  end_date?: NaiveDate, override_is_current?: bool }`. El servicio genera
  `code = "SY{year_start}"`, `name = "{year_start}-{year_start+1}"`, deriva
  `is_current` de la fecha actual si no se pasa override, y crea los 3
  lapsos en la misma transacción con defaults VE (1 sep → 15 dic; 5 ene →
  17 abr; 20 abr → 31 jul).
- `is_current` se conserva como flag manual con default auto. El
  partial unique index y la transacción atómica se mantienen (decisión
  tomada con el usuario: "manual con default auto" en lugar de derivado).
- Nuevos endpoints `PATCH /api/v1/school-years/{id}` y
  `PATCH /api/v1/school-years/{id}/terms/{termId}` para edición inline de
  fechas sin recrear.
- Se elimina el handler `POST /academic-levels` del flujo normal; el
  endpoint queda disponible para override administrativo futuro. Los
  niveles se siembran canónicamente.

### Frontend

- Modal de creación de año escolar guiado por selector de año (chips `actual /
  +1 / +2`); `code`/`name` aparecen como inputs readonly pre-llenados;
  fechas por defecto editables; preview de los 3 lapsos que se crearán.
- Detalle del año con edición inline de fechas del año (PATCH) y de cada
  lapso (PATCH). Botón "Marcar/Quitar como vigente" para alternar el flag.
- Listado de niveles read-only, agrupado por etapa (Preescolar → Primaria
  → Bachillerato), con etiqueta humana de la escala (no el enum crudo).
  Sin form de creación.

### Datos

La migración `m20260808_120000_venezuelan_academic_calendar` es destructiva
(TRUNCATE en cascada de las tablas del calendario académico). Esto es
aceptado por estar la app en desarrollo; documentado explícitamente en
[`../debt/0003-academic-levels-form-mismatch-frontend-backend.md`](../debt/0003-academic-levels-form-mismatch-frontend-backend.md)
y en el comentario cabecera de la migración.

## Consecuencias

### Positivas

- UX del calendario se reduce de ~6 inputs a 2 (año, override vigente).
  El docente-director no tiene que conocer la nomenclatura interna.
- Una sola fuente de verdad para "cuántos lapsos hay" y "qué etapas
  existen": la migración + el seed canónico.
- La lógica de los 3 lapsos vive en el backend (`default_lapso_dates`);
  el frontend solo muestra el preview, no la replica.
- El override `is_current` permite cubrir tanto el flujo automático (hoy
  cae dentro del rango) como el caso manual (admin fuerza vigente un año
  con fechas custom).

### Negativas

- La migración es destructiva — cualquier school_year/term/level creado
  manualmente se pierde. Aceptado por estar en desarrollo, pero es una
  restricción importante si la app tuviera datos en producción.
- Renombrar `quantitative_0_20` → `quantitative_1_20` cambia el contrato
  serializado en el body del cliente. El frontend debe actualizar el enum
  en sincronía (validado por spec).
- Las decisiones 5 (100 por lapso) y 6 (boletín final A–E) siguen sin
  implementarse — viven en `docs/debt/0004-grading-venezuelan-100-per-lapse.md`
  y se abordarán cuando se implemente el feature `grading`.

## Reglas de VE que aplican a `grading` (deuda futura)

- **Regla 5**: el total de evaluaciones en un lapso suma 100 puntos; la nota
  final del boletín del lapso se calcula como `round(total_alumno / 100 * 20)`
  para cuantitativa, o el equivalente A–E / E-B-R-A para cualitativa. La
  carga por evaluación la decide el docente.
- **Regla 6**: al cierre del año, el boletín final muestra una sola letra A–E
  calculada en función del porcentaje de "E" en las evaluaciones individuales
  (>90% E → A; el resto de rangos queda por definir). Esta letra es exclusiva
  del boletín final, no se usa en evaluaciones individuales.

Documentadas en [`../debt/0004-grading-venezuelan-100-per-lapse.md`](../debt/0004-grading-venezuelan-100-per-lapse.md).

## Alternativas consideradas

- **`is_current` derivado (columna generada)**. Descartado por el producto:
  se prefiere mantener el override manual para cubrir años con fechas
  custom. El partial unique index + transacción atómica se mantienen como
  están.
- **Media Técnica (Bachillerato de 6 años) en el seed**. Descartado: el
  producto asume 5 años por defecto. La Media Técnica se cubre en una
  iteración futura con override admin.
- **Quitar el form de creación de niveles completamente**. Mantenido el
  endpoint `POST /academic-levels` para uso administrativo (futuro). El
  frontend ya no lo expone.
