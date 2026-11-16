# ADR-0007: Alcance de materias por etapa y año en `subjects.code`

## Status

Accepted

> **Sustituido por ADR-0012:** el alcance ya no vive en `subjects.code`; se
> persiste en `applies_to_preschool` / `applies_to_primary`.

## Date

2026-11-16

## Context

El catálogo `subjects` es plano: `code`, `name`, `is_specialty`,
`report_card_order`. No distingue áreas de Preescolar, materias de Primaria ni
materias de Bachillerato, y dentro de Bachillerato conviven materias generales
(de 1.º a 5.º año) con materias específicas desde un año determinado (Física,
Química desde 3.er año). En la práctica, el selector «Agregar materia» del
detalle de curso mostraba todo el catálogo mezclado.

La etapa exige **cero migraciones**: no se puede añadir una columna
`stage`/`level_number` ni una tabla puente materia↔nivel. Además,
`ux_subjects_name_active` hace que dos filas no puedan compartir nombre, así que
duplicar «Matemática» por etapa produciría nombres artificiales («Matemática
(Primaria)») que luego aparecerían en el boletín.

## Decision

El alcance se codifica como sufijos estructurados en `subjects.code`, después
del mnemónico, separados por puntos:

| Sufijo | Significado |
|---|---|
| `PRE` | Preescolar |
| `PRI` | Primaria (1.º–6.º) |
| `BAC` | Bachillerato completo (1.º–5.º) |
| `BAC{n}` | Bachillerato desde el año `n` |
| `BAC{n}-{m}` | Bachillerato del año `n` al `m` |

Ejemplos: `MAT.PRI.BAC`, `FIS.BAC3`, `LEN.PRE.PRI`, `HVE.BAC1-2`.

Un código sin sufijos —o una materia sin código— es **global**: aparece al final
del selector y puede asociarse a cualquier curso. Así sobreviven los códigos
planos existentes (`LEN`, `MAT`, `ING-01`).

El parser vive en `services/enrollments/subject_scope.rs` y es puro:

- `SubjectScope::parse(code)` valida los tokens al crear/editar materia
  (`400 validation_error` si un sufijo es desconocido o el rango es inválido);
- `matches_stage`/`matches_level` deciden la aplicabilidad;
- la API expone `scope` derivado (`kind`, `preschool`, `primary`,
  `high_school_years`, `label`) para que la UI agrupe y muestre chips sin
  reimplementar el parser;
- `GET /subjects` acepta `stage` y `level_number` y filtra en Rust, repaginando
  el vector (catálogo pequeño; el alcance no es una columna).

El frontend usa el constructor de alcance (mnemónico + Preescolar/Primaria/
Bachillerato con rango de años) al crear y editar materia; `draftFromSubject`
precarga el estado desde `subject.scope`, de modo que editar nunca obliga a
tocar el string crudo del código.

## Alternatives considered

### Nueva columna `stage`/`level_number` o tabla puente

- Advantages: filtrado en SQL, integridad referencial.
- Disadvantages: exige migración y contradice la regla de la etapa; un rango
  de años requeriría dos columnas o una tabla hija.
- Reason not chosen: la etapa prohíbe migraciones.

### Inferir el alcance por el nombre de la materia

- Advantages: sin cambios de contrato.
- Disadvantages: frágil ante sinónimos, mayúsculas y nombres nuevos; imposible
  de validar.
- Reason not chosen: el nombre es copy, no metadato.

### Duplicar la materia por etapa con nombres distintos

- Advantages: cada fila tendría un alcance simple.
- Disadvantages: `ux_subjects_name_active` impide el mismo nombre; los nombres
  artificiales se filtran al boletín y a los reportes.
- Reason not chosen: el nombre debe seguir siendo el oficial.

### Guardar un JSON de alcance en `code`

- Advantages: más expresivo.
- Disadvantages: `code` se muestra como identificador legible; un JSON rompe la
  convención de mnemónicos y el límite de 30 caracteres.
- Reason not chosen: los sufijos son legibles y acotados.

## Consequences

### Positive

- El selector «Agregar materia» muestra por defecto las materias del nivel del
  curso y las globales; las de otras etapas quedan detrás de un checkbox
  explícito.
- El catálogo puede expresar materias generales de Bachillerato y materias
  específicas desde un año sin filas duplicadas ni cambios de esquema.
- El seeder declara el pensum de demostración con los mismos códigos que usa la
  UI.

### Negative

- Los puntos pasan a ser separadores reservados en `code`; un código legado con
  puntos que no sea un sufijo válido falla al guardarse (los códigos existentes
  sin puntos siguen siendo globales).
- El filtrado por alcance se resuelve en memoria, no en SQL (aceptable por el
  tamaño del catálogo).
- El alcance es una convención de datos: una escritura directa a la base puede
  dejarlo inconsistente.

### Risks and mitigations

- Risk: materias mal codificadas quedan fuera del selector esperado.
  Mitigation: validación estricta en create/update y etiqueta `scope.label`
  visible en la lista y el detalle.
- Risk: confundir el alcance con una regla de autorización.
  Mitigation: `course_subjects::create` no bloquea materias fuera de alcance; el
  filtro es una ayuda de UX (documentado aquí y en las reglas de negocio).

## Implementation notes

- `backend/src/services/enrollments/subject_scope.rs`: parser, matching, label y
  unit tests.
- `backend/src/views/enrollments.rs`: `SubjectScopeResponse`, validación y
  filtros `stage`/`level_number`.
- `backend/src/services/enrollments/subjects.rs`: filtrado y repaginación en
  Rust.
- `backend/src/tasks/seed.rs`: materias de demostración con alcance
  (`MAT.PRI.BAC`, `FIS.BAC3`, …).
- `frontend/src/app/features/enrollment/utils/subject-scope.ts`: constructor de
  código y matching para el selector del curso.
- Sin cambios de esquema ni de entidades SeaORM.

## References

- `backend/src/services/enrollments/subject_scope.rs`
- `backend/src/views/enrollments.rs`
- `backend/src/tasks/seed.rs`
- `frontend/src/app/features/enrollment/utils/subject-scope.ts`
- ADR-0006 (secciones automáticas y pensum heredado)
