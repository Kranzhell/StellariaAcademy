# Deuda: cobertura de tests y ausencia de CI

| Campo | Valor |
|---|---|
| Estado | Parcialmente cerrado |
| Prioridad | Alta |
| Severidad | Media |
| Área | Backend, frontend, repositorio |
| Fecha de detección | 2026-06-29 |
| Origen | Fase 0 del [`ROADMAP.md`](../../architecture/ROADMAP.md) |
| Cierre previsto | Tras verificar pipelines en verde y habilitar branch protection |

## Resumen

Stellaria Academy cuenta con pruebas de integración reales para los
módulos `identity`, `academic_calendar` y `directory` (ver
[`docs/reference/TESTING.md`](../reference/TESTING.md) y
[ADR-0004](../decisions/0004-backend-test-strategy.md)), pero el
repositorio no tiene integración continua ni medición de cobertura. Esto
permite que regresiones y desvíos de estilo lleguen a `main` sin
detección automática.

## Evidencia

- No existe el directorio `.github/` (verificado en este commit).
- No hay `cargo fmt --check`, `cargo clippy` ni `cargo test` ejecutándose
  en ningún evento de Git.
- No hay medición de cobertura de líneas ni de ramas con
  `cargo llvm-cov` o `cargo tarpaulin`.
- `frontend/` no tiene `pnpm test` ni `pnpm build` ejecutándose en cada
  cambio; solo hay dos pruebas Vitest generadas por Angular CLI.
- La propia inconsistencia detectada en
  [`AGENTS.md`](../../AGENTS.md) — que afirmaba "Backend tests do not
  exist yet" a pesar de que los tests de `identity`, `academic_calendar`
  y `directory` ya suman ~1500 líneas en `backend/tests/` — es un
  ejemplo de los desvíos que el CI ayudaría a prevenir.

## Impacto

- **Regresiones silenciosas:** un cambio de esquema o de validación que
  rompa una invariante puede entrar a `main` sin que ninguna prueba
  automática lo detecte. Los tests actuales descubren el problema
  únicamente cuando alguien los ejecuta localmente.
- **Inconsistencias de estilo y de clippy:** sin un gate de CI con
  `cargo clippy --all-targets --all-features --locked -- -D warnings`,
  los warnings se acumulan y se normalizan.
- **Build del frontend sin verificar:** `pnpm build` puede fallar en
  producción sin que nadie lo haya detectado en el flujo normal de
  desarrollo.
- **Fricción de revisión:** las Pull Requests carecen de un verificador
  objetivo que confirme formato, lints y tests; toda la responsabilidad
  recae en el revisor humano.
- **Auditoría y trazabilidad:** no hay registro automático de qué commit
  rompió qué prueba.

## Área afectada

- **Backend:** todos los módulos (`identity`, `academic_calendar`,
  `directory`, y los futuros `enrollments`, `scheduling`, `grading`).
- **Frontend:** aplicación Angular, incluyendo el build de producción
  y las pruebas Vitest existentes.
- **Repositorio:** convenciones de contribución y confianza en el
  historial de `main`.

## Remediación recomendada

### Corto plazo (esta Fase 0)

1. Añadir `.github/workflows/backend.yml` con tres jobs:
   - `fmt`: `cargo fmt --all -- --check`.
   - `clippy`: `cargo clippy --all-targets --all-features --locked
     -- -D warnings`.
   - `test`: `cargo test --locked` con Docker disponible
     (testcontainers se encarga de PostgreSQL; no hace falta servicio
     Postgres en el workflow).
2. Añadir `.github/workflows/frontend.yml` con un job que ejecute
   `pnpm install --frozen-lockfile`, `pnpm test --watch=false` y
   `pnpm build` sobre `working-directory: frontend`.
3. Activar branch protection en `main` requiriendo los checks de CI
   antes de hacer merge.

### Mediano plazo (durante las Fases 1–3 del roadmap)

4. Medir cobertura con `cargo llvm-cov` y reportar en el CI.
5. Definir un presupuesto mínimo de cobertura por módulo nuevo
   siguiendo el principio de `TESTING.md`: "caminos críticos: éxito,
   validación, conflictos de invariantes y autorización".
6. Revisar si los tests deben paralelizarse con `cargo nextest` para
   acortar el tiempo total del job `test`.

### Largo plazo (Fase 5 del roadmap)

7. Auditoría de dependencias con `cargo audit` y `pnpm audit`.
8. Secret scanning y Dependabot (este último pospuesto explícitamente
   desde Fase 0; ver [`ROADMAP.md`](../../architecture/ROADMAP.md)).

## Mitigaciones parciales ya en vigor

- [`docs/reference/TESTING.md`](../reference/TESTING.md) fija la
  convención de nombres y la estrategia general de pruebas.
- [ADR-0004](../decisions/0004-backend-test-strategy.md) establece
  testcontainers como estrategia oficial, garantizando que las pruebas
  se ejecutan contra PostgreSQL real.
- Los criterios de aceptación numerados en
  [`TESTING.md`](../reference/TESTING.md) sirven como contrato
  ejecutable para cada módulo nuevo.
- La skill `tdd` del repositorio
  (`.agents/skills/tdd/SKILL.md`) prescribe ciclos verticales y
  verificación por interfaces públicas.

## Estado

Parcialmente cerrado. Los dos workflows de CI (`backend.yml` y
`frontend.yml`) ya están mergeados en `main`; este punto se considera
atendido para el objetivo de "tener CI obligatorio".

Pendientes abiertos que mantienen este documento como "Abierto" en
global:

- Verificar que ambos pipelines pasan en verde en la primera ejecución
  real y fijar branch protection en `main` que los exija.
- Medir cobertura con `cargo llvm-cov` y reportar en el CI.
- Definir un presupuesto mínimo de cobertura por módulo nuevo.
- Paralelizar con `cargo nextest` si el job `test` lo justifica.
- Auditoría de dependencias (`cargo audit`, `pnpm audit`), secret
  scanning y Dependabot (estos últimos pospuestos explícitamente desde
  la Fase 0; ver [`ROADMAP.md`](../../architecture/ROADMAP.md)).

## Referencias

- [`docs/architecture/ROADMAP.md`](../../architecture/ROADMAP.md),
  Fase 0.
- [`docs/reference/TESTING.md`](../reference/TESTING.md).
- [`docs/decisions/0004-backend-test-strategy.md`](../decisions/0004-backend-test-strategy.md).
- [`AGENTS.md`](../../AGENTS.md), sección "Commit discipline".
