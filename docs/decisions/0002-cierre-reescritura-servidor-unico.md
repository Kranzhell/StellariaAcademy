# ADR-0002: Cierre de la reescritura — backend Loco, auditoría transaccional, servidor único y cutover

## Status

Accepted

## Date

2026-11-15

## Context

La reescritura de Stellaria Academy avanzó por fases (Identity, Calendario,
Directorio, Matrículas, Scheduling, Grading 6a/6b) manteniendo en paralelo el
backend Axum anterior (`backend/`) y el nuevo (`backend-loco/`). Llegado el
cierre quedaban cinco problemas estructurales:

- dos implementaciones del mismo dominio en el árbol, con riesgo de editar la
  equivocada;
- eventos críticos (transiciones de año, `force_open`, cambios de guía y
  asignaciones, anulación de notas, reparaciones, cierres anuales) sin traza
  persistida, pese a que `academic_audit_logs` ya existía desde `m0001`;
- el único seeder era un script Node que hablaba por HTTP y duplicaba reglas
  de negocio;
- el frontend y la API se servían por separado, con CORS y dos despliegues;
- el CI apuntaba al backend legacy y ejecutaba `cargo test` sin PostgreSQL, de
  modo que los tests de integración no podían correr.

## Decision

1. **Backend único en `backend/`.** El backend Loco (crate `stellaria-core` +
   `migration`) pasa a ocupar `backend/` y se elimina el Axum legacy. Las
   reglas de negocio se conservan en `docs/`; el código histórico queda solo en
   el historial de git.
2. **Auditoría transaccional en los servicios.** `services/audit.rs` expone
   `AuditActor` (usuario + empleado) y `record(...)`, que inserta en
   `academic_audit_logs` usando el `ConnectionTrait` recibido. Cada mutación
   crítica escribe su traza **dentro de la misma transacción** que el cambio:
   transiciones de `school_years`, `force_open` de `academic_terms`, cambio de
   `courses.homeroom_teacher_id`, alta/edición/baja de `teacher_assignments`,
   anulación de notas, reparación anual y cierre anual. Los snapshots
   `before_data`/`after_data` son JSON estable; la anulación guarda el motivo
   también en `reason`.
3. **Seed como tarea de Loco.** `cargo loco task seed` puebla una base limpia
   usando los servicios de dominio (no HTTP), respetando invariantes y
   generando auditoría real. Cubre Preescolar, Primaria y Bachillerato con año
   activo, tres lapsos, personal con credenciales, aulas, horarios,
   estudiantes con representantes, matrículas, evaluaciones, notas, cierres y
   una reparación aprobada. Falla si ya existen usuarios. Reemplaza el seeder
   HTTP en Node.
4. **Servidor único.** En producción el binario sirve la SPA compilada
   (`frontend/dist/stellaria-web/browser`) con `middlewares.static` de Loco y
   fallback a `index.html`. Un catch-all `/api/v1/{*path}` registrado con
   `any` responde JSON 404 para **cualquier verbo**, de modo que el fallback de
   la SPA nunca intercepta la API. Desarrollo sigue con Angular en `:4200` y
   CORS; `static` solo se habilita en `config/production.yaml`.
5. **CI real.** El workflow del backend levanta PostgreSQL 18 como servicio
   para `cargo test` y añade un job de smoke que compila la SPA, migra, siembra
   y ejecuta `tools/scripts/smoke.sh` contra el binario en modo producción.
6. **Mantener la separación por capas.** Controllers finos, servicios de
   dominio con transacciones e invariantes, modelos SeaORM con scopes y DTOs en
   `views/`; la auditoría se implementa en la capa de servicios, no en los
   controladores.

## Alternatives considered

### Mantener ambos backends y hacer el corte más adelante

- Advantages: menor riesgo inmediato de regresión.
- Disadvantages: dos fuentes de verdad, CI ambigua y deuda de mantenimiento.
- Reason not chosen: todas las fases funcionales ya están cerradas y con
  cobertura de integración; postergar el corte solo acumula riesgo.

### Seeder HTTP en Node adaptado al contrato nuevo

- Advantages: valida el contrato desde fuera, como un cliente real.
- Disadvantages: duplica reglas de negocio, no genera auditoría por servicios
  y es más lento; el contrato ya está cubierto por tests de integración.
- Reason not chosen: una tarea Loco sobre los servicios es más simple y
  consistente. La validación HTTP queda cubierta por el smoke test y la suite.

### Auditoría con triggers de base de datos

- Advantages: captura cambios aunque se salten la capa de servicios.
- Disadvantages: difícil de expresar actores y motivos, acopla el schema a la
  lógica y complica las migraciones; el proyecto no usa extensiones.
- Reason not chosen: el helper transaccional en servicios mantiene la
  atomicidad y el contexto de actor que exige la norma.

### Servir la SPA desde nginx u otro servidor separado

- Advantages: separación de responsabilidades y caché estática dedicada.
- Disadvantages: dos procesos y un despliegue más para un producto de este
  tamaño.
- Reason not chosen: el requisito es un servidor único; Loco ya trae el
  middleware de estáticos.

## Consequences

### Positive

- Una sola implementación del dominio y un solo binario de despliegue.
- Traza completa y atómica de los eventos académicos críticos, con actor
  (`actor_user_id` / `actor_employee_id`) y snapshots consultables.
- Datos de demostración reproducibles y coherentes con las reglas reales.
- CI cubre `fmt`, `clippy`, tests de integración con PostgreSQL y el smoke del
  servidor único.

### Negative

- El arranque en producción exige haber ejecutado `pnpm build`; `must_exist`
  hace fallar el boot si falta el `dist` (fail-fast deliberado).
- El catch-all de API debe registrarse al final del router; una ruta nueva mal
  ordenada podría quedar tapada.
- El seed exige una base limpia (`cargo loco db reset`); no es idempotente.
- Los actores de auditoría son nullable para procesos internos y seeds.

### Risks and mitigations

- Risk: el fallback de la SPA intercepta rutas de API inexistentes.
  Mitigation: catch-all `/api/v1/{*path}` con `any` + verificación en
  `tools/scripts/smoke.sh` para todos los verbos.
- Risk: una mutación crítica se guarda sin traza si se agrega un servicio nuevo
  sin hook.
  Mitigation: los escenarios de `tests/requests/audit.rs` cubren los siete
  puntos y deben extenderse al añadir eventos.
- Risk: divergencia entre la SPA desplegada y el contrato de la API.
  Mitigation: el job de smoke compila frontend y backend en el mismo commit.

## Implementation notes

- `backend/src/services/audit.rs`, hooks en
  `services/academic_calendar/{years,terms}.rs`,
  `services/enrollments/{courses,teacher_assignments}.rs` y
  `services/grading/{grades,remediation,annual}.rs`.
- `backend/src/tasks/seed.rs` + `cargo loco task seed`.
- `backend/src/controllers/api_fallback.rs`, `backend/config/production.yaml`
  (`middlewares.static`), `tools/scripts/smoke.sh`.
- `.github/workflows/backend.yml`: PostgreSQL de servicio y job `smoke`.
- Migraciones sin cambios: `academic_audit_logs` proviene de `m0001`.

## References

- `docs/decisions/0001-users-username-login-identifier.md`
- `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md`
- `backend/migration/src/m0001_baseline_schema.rs`
- `backend/tests/requests/audit.rs`
