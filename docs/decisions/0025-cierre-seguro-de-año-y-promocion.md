# ADR-0025: Cierre seguro de año escolar, progresión y promoción en lote

## Status

Accepted

## Date

2026-11-27

## Context

La auditoría del flujo de fin de año (`docs/decisions/0024-…` y código de
`services/academic_calendar/years.rs`, `services/grading/annual.rs`,
`services/enrollments/enrollments.rs`) verificó estos huecos:

- Cerrar un año no resolvía el estado de las matrículas: las transiciones solo
  existen de forma manual, una por una (`enrollments.rs:238-310`).
- No existe regla de progresión oficial: `3.er Nivel → 1.er Grado` y
  `6.to Grado aprobado → egreso` no están implementados en backend ni en UI.
- Cerrar el año no valida nada: a diferencia del cierre de lapso, no hay un
  `close-impact` que anticipe lapsos abiertos, borradores ni definitivas
  incompletas (`terms.rs:80-125`).
- Los boletines PDF de lote (`models/enrollments.rs::list_active_for_course_with_student`,
  `services/grading/report_pdf/context.rs`) y la planilla histórica
  (`services/grading/gradebook.rs::get`) filtran solo `EnrollmentStatus::Active`,
  por lo que un año cerrado deja de imprimirse aunque el boletín individual
  (`find_live_by_id`) siga funcionando.
- No hay promoción/reinscripción en lote ni aviso al matricular fuera del nivel
  esperado. La clonación de cursos/equipo/especialistas del año anterior queda
  fuera del alcance de esta decisión (siguiente iteración).

## Decision

### Progresión oficial (Preescolar y Primaria)

`1.er Nivel → 2.do Nivel → 3.er Nivel → 1.er Grado → 2.do Grado → 3.er Grado →
4.to Grado → 5.to Grado → 6.to Grado → Egresado (graduated)`.

No existe salto a Bachillerato: ADR-0021 mantiene ese régimen fuera del
contrato. La cadena se implementa por `(stage, level_number)` y no por nombres,
de modo que funciona con los niveles sembrados en `m0002`.

### Resolución automática al cerrar el año

Dentro de la misma transacción que cierra los lapsos y consolida las
definitivas anuales (`years.rs:297-318`), se resuelve toda matrícula `active`:

| Etapa / nivel | Literal integral | Estado resultante |
|---|---|---|
| Preescolar (1–3) | cualquiera (no se calcula) | `promoted` |
| Primaria (1–5) | `A`, `B`, `C`, `D` | `promoted` |
| Primaria (1–5) | `E` | `repeating` |
| Primaria (6) | `A`, `B`, `C`, `D` | `graduated` |
| Primaria (6) | `E` | `repeating` |
| Primaria (cualquiera) | sin literal completo | `repeating` |

`withdrawn`, `transferred`, `cancelled` y `graduated` no se alteran. El literal
integral se calcula con la misma escala EBRA del boletín (`E=4, B=3, R=2, A=1`;
umbrales `3.50/2.75/2.00/1.25`) y exige tres resultados de lapso por materia,
tal como `report_card.rs`. **Sin notas válidas o con lapsos incompletos se
resuelve `repeating` y se reporta en `unresolved_enrollments`**: es una regla
determinista y conservadora, no bloquea el cierre y evita promover sin
evidencia. La proyección que alimenta el `close-impact` y la que aplica el
cierre comparten la misma función (`project_year_close`), precargando cursos,
niveles, matrículas, notas y resultados en `HashMap`s: cero consultas por
estudiante.

### Cierre seguro (`GET /api/v1/school-years/{id}/close-impact`)

Solo lectura, con `AcademicCalendarManage` (idéntico permiso al cierre de
lapso). Reporta antes de confirmar el cierre: lapsos abiertos, evaluaciones en
borrador, matrículas de Primaria sin literal integral y la proyección de
resoluciones (`promoted`, `repeating`, `graduated`, `unresolved`). La lista de
`unresolved_enrollments` incluye hasta 10 entradas más un `total_unresolved`,
para no construir un payload desproporcionado. El modal de «Cerrar año» muestra
este checklist real antes de la confirmación irreversible.

### Históricos legibles

El conjunto *reportable* es **`Active`, `Promoted`, `Repeating`, `Graduated`**.
Se usa en boletines PDF de lote, planilla histórica, auditoría y lecturas de
directorio filtradas por un año cerrado. Se excluyen explícitamente
`withdrawn`, `transferred` y `cancelled` para no imprimir ni contar matrículas
retiradas/canceladas. El acceso puntual por ID (`find_live_by_id`) no filtra por
estado y sigue permitiendo consultar cualquier registro histórico. La escritura
de notas y el control de cupo siguen exigiendo `Active`.

### Promoción en lote por sección

`POST /api/v1/enrollments/promote-batch`, con `EnrollmentManage` (Dirección,
Coordinación y Administración). Recibe el curso de origen de un año `closed` y
un curso destino de un año `planned`/`active`; solo promociona matrículas
`promoted`/`repeating`. Omite de forma idempotente a quien ya tiene matrícula
viva en el año destino (`active`/`promoted`/`repeating`/`graduated`). Bloquea el
curso destino con `FOR UPDATE`, ordena los ids y valida el cupo dentro de la
misma transacción. Devuelve `created`, `skipped_already_enrolled`,
`skipped_graduated`, `skipped_ineligible`, `skipped_unselected` y los ids
creados. La sección destino la elige libremente el usuario (se preselecciona la
misma letra si existe); el backend no impone correspondencia de sección.

### Aviso suave en alta manual

La SPA compara el nivel del curso elegido con el nivel esperado según la
matrícula cerrada previa del estudiante y, si no coincide o ya egresó de 6.º,
pide confirmación explícita antes de guardar. El backend **no** bloquea esta
coherencia.

### Contrato de solo lectura

`GradebookResponse` y `MyScopeCourseSubject` exponen `school_year_status`. La UI
de Calificaciones deshabilita la escritura y muestra un aviso cuando el año del
curso está `closed`, en vez de descubrir el `409 school_year_closed` al guardar.

## Alternatives considered

### Bloquear el cierre si falta algún literal integral

- Advantages: garantiza que no se cierre un año incompleto.
- Disadvantages: deja el año abierto indefinidamente cuando falta una nota y
  contradice el comportamiento actual (el cierre ya consolida con `skipped`).
- Reason not chosen: el checklist informa y la resolución determinista evita
  bloquear la operación irreversibles; el caso queda trazable y auditable.

### Copiar cursos, equipo de aula y especialistas del año anterior

- Advantages: reduce la carga de apertura del año siguiente.
- Disadvantages: introduce decisiones de dotación y cambios de alcance ajenos a
  esta entrega; la herencia de pensum ya existe (`pensum.rs:31-69`).
- Reason not chosen: se difiere a la siguiente iteración.

### Modificar la plantilla del boletín PDF

- Advantages: permitiría imprimir un sello de «year cerrado».
- Disadvantages: cambia el diseño validado y el hash visual del boletín.
- Reason not chosen: esta decisión solo cambia la selección de datos inyectada;
  `boletin.typ` permanece intacto.

## Consequences

- No hay migración nueva: `repeating` y `graduated` ya existen en el ENUM de
  `m0001`.
- Cerrar un año es una operación aún más irreversible: `planned → active →
  closed` y los estados de matrícula resultantes no se pueden revertir desde la
  API.
- Las matrículas `graduated` son terminales: un egresado que vuelva a estudiar
  requiere alta manual nueva.
- La UI de Matrículas debe ofrecer los estados `promoted`/`repeating`/`graduated`
  en el filtro y etiquetar los años cerrados.
