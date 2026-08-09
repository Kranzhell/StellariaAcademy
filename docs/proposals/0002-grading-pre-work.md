# Propuesta 0002: destino de la auditoría y validación de suma de pesos en grading

| Campo | Valor |
|---|---|
| Estado | Aceptada |
| Fecha | 2026-06-29 |
| Ámbito | Módulo `grading`, Fase 3 del `ROADMAP.md` |
| Decisiones | 2 (auditoría y suma de pesos) |

## Contexto

El ROADMAP de Fase 3 (`docs/architecture/ROADMAP.md`) abre dos decisiones
pendientes antes de implementar `evaluations`, `student_evaluation_grades`
y `term_subject_results`:

1. ¿Dónde se registra la auditoría de cambios académicos sensibles?
2. ¿Cómo se valida la suma de `weight_percentage` de las evaluaciones
   de una materia en un lapso?

El estado actual del esquema (`backend/migration/src/m20260531_220000_create_schema.rs`)
ya tiene:

- `academic_audit_logs` con `entity_table`, `entity_id`, `action`,
  `before_data`, `after_data`, `actor_user_id`, `actor_employee_id`,
  `reason`, `occurred_at`. Sin `deleted_at`; es un log inmutable.
- `evaluations` con `chk_evaluations_weight` (cada fila ∈ [0, 100] o NULL).
  Sin constraint agregada sobre la suma de pesos.
- `student_evaluation_grades` con `supersedes_grade_id` que enlaza la
  cadena de correcciones append-only.

## Decisión 1 — Destino de la auditoría: **A**

**Opción A (aceptada):** extender `academic_audit_logs` insertando eventos
para los nuevos `entity_table` (`evaluation`, `student_evaluation_grade`,
`term_subject_result`).

- **Pros:** sin esquema nuevo, sin migración adicional, aprovecha
  índices GIN sobre `after_data` y los índices por actor.
- **Contras:** la tabla se vuelve heterogénea en semántica (mezcla
  eventos de identidad, académicos y de auditoría de seguridad si se
  añaden en el futuro).
- **Justificación:** `entity_table` es `varchar(100)` libre, por lo que
  añadir valores nuevos no requiere migración. La columna `action`
  también es libre y admite verbos como `create`, `supersede`,
  `void`, `close`.

**Opción B (descartada):** tabla nueva `grading_audit_logs`.

- **Pros:** separación estricta, sin acoplamiento.
- **Contras:** migración adicional, doble índice GIN, doble API de
  consulta. Para una sola institución por despliegue (ver
  `CONTEXT.md`) el coste no compensa.

### Eventos a registrar en `academic_audit_logs`

| `entity_table` | `action` | `before_data` | `after_data` | `reason` |
|---|---|---|---|---|
| `evaluation` | `create` | NULL | Fila creada. | NULL |
| `evaluation` | `update` | Estado anterior. | Estado nuevo. | Opcional. |
| `evaluation` | `soft_delete` | Fila eliminada. | NULL | Opcional. |
| `student_evaluation_grade` | `create` | NULL | Fila creada. | NULL |
| `student_evaluation_grade` | `supersede` | Fila anulada. | Nueva fila correctiva. | Motivo. |
| `student_evaluation_grade` | `void` | Fila anterior. | NULL | Obligatorio. |
| `term_subject_result` | `create` | NULL | Fila creada. | NULL |
| `term_subject_result` | `update` | Estado anterior. | Estado nuevo. | Opcional. |
| `term_subject_result` | `soft_delete` | Fila eliminada. | NULL | Opcional. |

Los inserts se hacen dentro de la misma transacción `sea_orm` que la
mutación, propagando `DatabaseTransaction` desde el servicio hasta el
repositorio.

## Decisión 2 — Suma de pesos: **A**

**Opción A (aceptada):** validación en servicio, best-effort.

- **Implementación:** `grading::services::create_evaluation` y
  `update_evaluation` ejecutan un `SELECT SUM(weight_percentage)` sobre
  las evaluaciones activas del mismo `(course_subject_id, term_id)` y
  rechazan con `400 validation_error` si la suma supera 100.
- **Limitación documentada:** no se garantiza bajo concurrencia. Dos
  inserciones simultáneas pueden pasar ambas el check y dejar la suma
  en 110 %. Esta limitación se documenta en el código (`///` antes de
  la función) y en `MAP.md` para que sea visible al lector.
- **Pros:** sin migración, sin triggers, alineado con `DATABASE.md`
  ("No se usan triggers para reglas de negocio").
- **Contras:** la garantía de integridad queda delegada al operador
  y a la buena suerte de no tener colisiones.

**Opción B (descartada):** constraint declarativa con `SUM` agregado.

- Tendría que ser un trigger `BEFORE INSERT OR UPDATE` o un check
  constraint con subconsulta. Ambas opciones chocan con
  `DATABASE.md` (triggers desaconsejados, CHECK con subquery no soportado
  en PostgreSQL antes de la 16 para la mayoría de patrones).
- Si se quiere garantía absoluta, se reabre en una fase posterior.

**Opción C (descartada):** trigger `BEFORE INSERT OR UPDATE`.

- Explícitamente desaconsejado por `DATABASE.md` (preferir constraint
  declarativa; trigger solo cuando las anteriores no puedan garantizar la
  invariante).
- Introduce lógica de negocio en la base que se duplica con el servicio.

## Implicaciones en el código

- `core/authz.rs`: añadir 4 permisos: `EvaluationManage/Read`,
  `GradeManage/Read`.
- `modules/grading/services.rs::create_evaluation` y `update_evaluation`:
  SELECT previo de suma de pesos.
- `modules/grading/services.rs::create_grade` y `supersede_grade` y
  `void_grade`: insertar en `academic_audit_logs` dentro de la misma
  transacción.
- `modules/grading/repositories.rs`: nueva función
  `insert_audit_log<C: ConnectionTrait>` que acepte una transacción
  compartida.
- `docs/architecture/MAP.md` y `docs/reference/API.md`: documentar los
  nuevos endpoints y la decisión sobre pesos.

## Riesgos identificados

| Riesgo | Mitigación |
|---|---|
| El PATCH append-only (supersede) requiere orden estricto de tres operaciones atómicas (anular vigente, insertar nueva, insertar audit). | Test explícito que verifica que un fallo de constraint entre los pasos hace rollback completo. |
| La limitación de la suma de pesos bajo concurrencia pasa desapercibida. | Documentación visible en el código y en MAP.md. Test del happy path. |
| `academic_audit_logs` se llena rápidamente con eventos de grading. | `entity_table` y `occurred_at` están indexados (`ix_audit_entity`, parcial sobre `actor_user_id` y `actor_employee_id`). Consultas por tabla son eficientes. |

## Decisiones abiertas que no se resuelven aquí

- Auditoría de seguridad (login fallido, cambio de rol, etc.): queda
  pendiente para Fase 5 (`hardening.md`).
- Replicación o archivado de `academic_audit_logs` después de N años:
  fuera de alcance de Fase 3.

## Referencias

- [`docs/architecture/ROADMAP.md`](../architecture/ROADMAP.md), Fase 3.
- [`docs/architecture/MAP.md`](../architecture/MAP.md), "Evaluación, horarios y auditoría" y RBAC.
- [`docs/architecture/DATABASE.md`](../../backend/doc/DATABASE.md), sección "Triggers" y "Invariantes de alto valor".
- [`docs/security/hardening.md`](../security/hardening.md), sección "Logs y auditoría".
- [`backend/migration/src/m20260531_220000_create_schema.rs`](../../backend/migration/src/m20260531_220000_create_schema.rs), líneas 659–808 (evaluations y student_evaluation_grades), 977–1023 (academic_audit_logs).
- [`backend/src/entities/academic_audit_logs.rs`](../../backend/src/entities/academic_audit_logs.rs).
- [`docs/decisions/0008-student-guardian-account-model.md`](../decisions/0008-student-guardian-account-model.md) (aceptada el 2026-08-09 a partir de la propuesta 0001).
