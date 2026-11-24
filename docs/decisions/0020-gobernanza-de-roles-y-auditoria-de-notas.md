# ADR-0020: Gobernanza estricta de roles en evaluaciones y auditoría de notas

## Status

Accepted

## Date

2026-11-24

## Context

La matriz RBAC original daba a Dirección y Coordinación todos los permisos,
incluidos `EvaluationManage` y `GradeManage`. En la práctica eso significaba que
quien supervisaba el proceso podía crear indicadores, cargar notas y anularlas,
mientras el docente asignado —responsable pedagógico de la materia— no tenía por
qué ser el único autor de esas mutaciones. Además, `calculate_term_results`,
`calculate_annual_results` y `apply_remediation` compartían `GradeManage` con la
escritura de notas: quitar ese permiso a oficina rompía el cierre oficial de
lapsos y años, que sí le corresponde.

La vista de Calificaciones para roles de oficina era un conjunto de listados
pensado para gestionar evaluaciones, sin una lectura agregada que permitiera
ver, de un vistazo, qué sección estaba lista para emitir boletines. Para auditar
había que recorrer `GET /gradebook` curso por materia (N+1) y cruzar nombres de
docentes con el directorio de RRHH, al que Administración accede hoy por un
permiso (`EmployeeRead`) que no debería ser un requisito de la auditoría.

## Decision

- **Permisos propios para la consolidación oficial**: se añaden
  `TermResultManage` y `AnnualResultManage`, exclusivos de `Director` y
  `Coordinator`. `calculate_annual_results` y `apply_remediation` pasan a usar
  `AnnualResultManage`. `calculate_term_results` lleva una puerta manual en el
  controlador porque el docente de Preescolar necesita el mismo endpoint para
  «Observaciones del Lapso».
- **Cero excepciones en evaluaciones y notas**: `EvaluationManage` y
  `GradeManage` son exclusivos de `Teacher`. Dirección y Coordinación los
  pierden; Administración nunca los tuvo. `Administrative` mantiene la etiqueta
  «Administrativo/a» y absorbe Control de Estudios (estudiantes,
  representantes, matrículas, auditoría y boletines), sin consolidar resultados.
- **Salvaguarda Preescolar**: un `Teacher` solo puede invocar
  `calculate_term_results` cuando el régimen del nivel es `descriptive` y
  dentro de su `TeacherScope`; en Primaria/Bachillerato recibe `403`. Un
  `Administrative` recibe `403` en cualquier régimen. Dirección y Coordinación
  consolidan los tres regímenes. `GradingAccess::full` se conserva para oficina
  porque la auditoría necesita lectura total y los servicios exigen
  `ensure_write` para la consolidación; la RBAC del extractor es la puerta de
  escritura de notas.
- **Menú y rutas**: el sidebar de oficina queda en «Auditoría de notas»,
  «Planilla», «Resultados por lapso», «Resultados anuales» y «Boletines». Se
  retira «Evaluaciones» y se elimina el feature Angular `evaluations/`: el
  docente crea, edita, cierra y borra indicadores dentro de la Planilla. Las
  URLs antiguas redirigen a `/grading`.
- **Auditoría de notas con 0 N+1**: `GET /api/v1/grading/audit-summary?school_year_id=&term_id=`
  devuelve, en un número constante de consultas, KPIs y un desglose por
  curso/materia con `expected_grades`, `missing_grades`, borradores y resultados
  consolidados. Primaria/Bachillerato cuentan `evaluaciones publicadas/closed ×
  matrículas activas` frente a notas vigentes (no anuladas ni sustituidas);
  Preescolar cuenta una observación por matrícula activa frente a
  `term_subject_results.descriptive_summary`. El DTO embebe
  `homeroom_teacher_name` y `teacher_name`, de modo que la auditoría no depende
  de `EmployeeRead`.
- **Planilla en modo auditoría**: los tres roles de oficina ven los borradores
  como columnas etiquetadas, celdas sin cargar resaltadas y una barra de
  contexto con cargas completas; no ven controles de carga, anulación,
  publicación ni alta de indicadores. Los deep-links de «Revisar planilla» y
  «Boletines» conservan el `term_id` auditado, aunque esté cerrado.

## Consequences

- Un docente sin asignación activa no puede escribir notas aunque su rol sea
  `teacher`: `GradingAccess::ensure_write` sigue siendo la segunda barrera.
- Dirección y Coordinación ya no pueden corregir notas «por accidente» desde
  su sesión; deben hacerlo el docente asignado. La consolidación oficial y el
  cierre de lapso/año quedan intactos.
- El contrato `GET /gradebook` es aditivo (`draft_evaluations`); los clientes
  que ignoran el campo siguen funcionando.
- El smoke test verifica el 200 de auditoría y el 403 de creación de
  evaluación con token de Dirección; ninguno de los dos pasos muta datos, así
  que es idempotente en corridas consecutivas.

## Alternatives considered

### Mantener `GradeManage` en Dirección pero restringirlo en el servicio

- Advantages: menos permisos nuevos y menos cambios en la matriz.
- Disadvantages: la puerta quedaría repartida entre el extractor y reglas
  condicionales del servicio, fácil de romper al añadir un endpoint; además no
  distinguiría cargar notas de consolidar resultados.
- Reason not chosen: separar `TermResultManage`/`AnnualResultManage` hace que
  el permiso nombre la acción y que la RBAC sea la única autoridad de mutación.

### Dar a Administración `TermResultManage` para cerrar lapsos

- Advantages: simplifica el flujo de Control de Estudios.
- Disadvantages: confunde auditoría con firma de resultados oficiales y
  contradice la regla de que Administración no consolida.
- Reason not chosen: Administración solo observa; la firma es de Dirección o
  Coordinación.

## Verification

`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`, `pnpm exec tsc --noEmit`, `pnpm build`, `pnpm test` ×2 y
`tools/scripts/smoke.sh`. Penpot: página `10 · Auditoría de Notas` con 1 tablero
raíz y 3 frames auditados (0 solapes, 0 desbordes, 0 contenedores colapsados,
0 IBM Plex, 0 colores fuera de `--stl-*`), sin tocar `00–09` ni los 6 Token Sets.
