# Debt-0004 — Reglas de evaluación VE: 100 por lapso y boletín final A–E

- Estado: Abierto
- Fecha de apertura: 2026-08-08
- Origen: [ADR-0007](../decisions/0007-academic-calendar-venezuelan-rules.md)

## Contexto

El sistema educativo venezolano tiene dos reglas de evaluación que viven en
el feature `grading` (no en `academic-calendar`). Las documentamos aquí
para que la siguiente iteración del feature `grading` las implemente desde
el inicio.

## Reglas

### Regla 5 — Total 100 por lapso

- Cada lapse (lapso) tiene un plan de evaluación cuyo **total ponderado es 100**.
- El docente diseña el plan y decide los pesos/ponderaciones por evaluación.
- El backend debe impedir (o avisar) si la suma de pesos del lapse excede 100.
- La nota final del lapso se calcula como `round(total_alumno / 100 * 20)`
  para cuantitativas, o el equivalente A–E / E-B-R-A para cualitativas.
- Las evaluaciones individuales dentro del lapse son a libre criterio del
  docente (pueden ser cualitativas E/B/R/A o cuantitativas 1–20, en función
  de la escala del nivel).

### Regla 6 — Boletín final A–E

- Al cierre de los 3 lapsos del año, el **boletín final** muestra una sola
  letra A–E calculada en función del % de "E" (Excelente) en las
  evaluaciones individuales del año.
- Esta letra es **exclusiva del boletín final**, no se usa en evaluaciones
  individuales. Las evaluaciones individuales siguen siendo A–E (oficial
  para Inicial/Primaria) o E/B/R/A (práctica).
- La regla de mapeo (>90% E → A, …) queda por definir con producto.

## Aplicabilidad por nivel

| Nivel | Escala por defecto | Evaluación individual | Boletín final |
|---|---|---|---|
| Preescolar | `qualitative_letters_a_e` | A–E | A–E |
| Primaria | `qualitative_letters_a_e` | A–E o E/B/R/A | A–E |
| Bachillerato | `quantitative_1_20` | 1–20 | 1–20 (cuantitativa) |

La elección de escala por evaluación dentro del nivel queda a criterio del
docente, siempre consistente con el feature de evaluación que se implemente.

## Pendiente para `grading`

- Definir el modelo de datos: `evaluations`, `student_evaluation_grades`,
  `term_subject_results`, `subject_results` (anual).
- Definir el cálculo del boletín final A–E (regla de mapeo por % E).
- Definir la UI del docente para diseñar el plan de evaluación (suma ≤ 100).
- Documentar las reglas de promoción y recuperación (Art. 115 de la
  G.O. 5.662 Ext. 2003: revisión en 2ª quincena de julio).
- Soporte para asistencia mínima (75% — Art. 109 de la G.O. 5.662 Ext. 2003).

## Referencias normativas

- LOE Art. 25, 49 (G.O. 5.929 Ext., 2009).
- G.O. 5.662 Ext. (2003), Reglamento de Evaluación, Arts. 100, 109, 110, 111, 114, 115.
- G.O. 5.428 Ext. (2000), escala cualitativa A–E, Art. 16.
- Figueroa (2007), SciELO Educere v.11 n.38, cita literal de los artículos
  anteriores.
