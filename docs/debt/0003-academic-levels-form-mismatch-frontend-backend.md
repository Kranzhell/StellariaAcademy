# Debt-0003 — Desajuste entre el form de niveles académicos y el enum del backend

- Estado: Cerrado por [ADR-0007](../decisions/0007-academic-calendar-venezuelan-rules.md)
- Fecha de apertura: 2026-08-08
- Fecha de cierre: 2026-08-08 (Iteración 6 de Fase 4)

## Síntomas

El form de creación de niveles académicos en `academic-levels-list.component.html`
ofrecía opciones que **no coincidían** con los valores válidos del enum
`AcademicStage` del backend:

```html
<!-- Frontend (incorrecto) -->
<option value="early_childhood">Educación temprana</option>
<option value="preprimary">Preescolar</option>
<option value="primary">Primaria</option>
<option value="secondary">Secundaria</option>
<option value="highersec">Media superior</option>

<!-- Backend (lo que aceptaba) -->
// academic_stage = 'primary' | 'middle_general' | 'high_school' | 'other'
```

Idéntico problema en `default_grading_scale`:

```html
<!-- Frontend (incorrecto) -->
<option value="numeric_1_5">Numérica 1–5</option>
<option value="numeric_1_10">Numérica 1–10</option>
<option value="letter_a_e">Letras A–E</option>
<option value="letter_a_f">Letras A–F</option>
<option value="percentage">Porcentaje 0–100</option>

<!-- Backend -->
// grading_scale_type = 'quantitative_0_20' | 'qualitative_letters'
```

Resultado: cualquier submit del form devolvía `400 validation_error` en
producción. Los specs del servicio y del componente pasaban porque
mockeaban el HTTP y no ejercitaban el backend real.

Adicionalmente, `getTerm` (`AcademicCalendarService.getTerm`) apuntaba a
`/terms/{id}`, una ruta que **no existía** en el backend — código muerto
introducido al implementar el feature.

## Causa raíz

Al implementar el feature `academic-calendar` como read-only MVP se eligieron
labels de UI genéricos ("Educación temprana", "Media superior", "Numérica
1–5") sin verificar contra los enums del backend ni contra el dominio
educativo objetivo (sistema venezolano). La desalineación no se detectó
porque:

- Los specs mockeaban `HttpTestingController` sin verificar la respuesta
  del backend.
- El form no se ejercitó manualmente en un entorno con backend activo.

## Cierre

Cerrado por [ADR-0007](../decisions/0007-academic-calendar-venezuelan-rules.md),
que aplica las reglas oficiales del sistema educativo venezolano:

- El enum `academic_stage` se reduce a `preschool`, `primary`, `high_school`
  (alineado con la LOE Art. 25).
- El enum `grading_scale_type` se renombra y amplía a `quantitative_1_20`,
  `qualitative_letters_a_e`, `qualitative_descriptive_ebra`.
- El frontend ya no expone form de creación para niveles académicos — el
  listado es read-only con el seed canónico. Los labels humanos vienen
  del diccionario `STAGE_LABEL` / `GRADING_SCALE_LABEL` en
  `academic-calendar.types.ts`.
- `getTerm` se elimina del service (era dead code).
- `academic_calendar` ahora expone `PATCH /school-years/{id}` y
  `PATCH /school-years/{id}/terms/{termId}` para edición inline.

## Lecciones

- Los specs HTTP que mockean el backend deben incluir al menos un test de
  extremo a extremo contra el backend real (testcontainers), o no
  detectan drift entre el contrato del cliente y el del servidor.
- Cuando un feature se construye como MVP, conviene anclar las opciones
  de los `<select>` a los enums del backend (vía un type narrowing local
  o importando el tipo del módulo de tipos del backend si se comparte).
- El sistema educativo objetivo (venezolano en este caso) debe ser
  declarado en la documentación al inicio del feature, no cuando aparecen
  fricciones de UX.
