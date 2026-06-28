# Estrategia de pruebas de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-06-28 |
| Última revisión manual | 2026-06-28 |
| Audiencia | Desarrolladores y asistentes de IA |

## Alcance

Define cómo se prueban el backend y el frontend de Stellaria Academy. La
decisión de fondo está en
[ADR-0004](../decisions/0004-backend-test-strategy.md); este documento fija
convenciones operativas.

## Principios

- Las pruebas verifican **comportamiento** mediante interfaces públicas, no
  implementación.
- Se trabajan en **ciclos verticales** (un test → una implementación → repetir),
  no en bloques horizontales.
- Las pruebas de integración del backend usan PostgreSQL real, no mocks, porque
  las invariantes del esquema (GiST, `citext`, FK compuestas) son el núcleo de
  integridad.
- Cada funcionalidad nueva parte de criterios de aceptación numerados.

## Backend

### Herramientas

| Herramienta | Uso |
|---|---|
| `tower::ServiceExt::oneshot` | Enviar solicitudes HTTP al `Router` real sin abrir un socket. |
| `testcontainers` (imagen `postgres:16`) | Levantar PostgreSQL con las extensiones necesarias por prueba. |
| `migration::Migrator` | Aplicar el esquema completo desde una base vacía. |
| `http-body-util` | Leer el cuerpo de las respuestas en las pruebas. |

### Requisitos

- Docker debe estar disponible en la máquina o runner de CI.
- No se requiere una base de datos externa; testcontainers la provee.

### Layout

```
backend/
  tests/
    common/
      mod.rs        # helper: contenedor, migración, AppState, Router, token
    identity.rs     # pruebas de bootstrap y login
    academic_calendar.rs
```

### Helper común

`tests/common/mod.rs` expone una función que:

1. levanta un contenedor `postgres:16`;
2. aplica `Migrator::up` sobre la base vacía;
3. construye un `AppState` con la conexión del contenedor;
4. monta el `Router` real con ese estado;
5. opcionalmente hace bootstrap y login para obtener un token.

Cada prueba recibe el `Router` y envía solicitudes con `oneshot`.

### Convenciones de nombres

- `behavior_should_result_when_condition`, p. ej.
  `bootstrap_should_return_409_when_user_already_exists`.
- Una aserción principal por prueba cuando sea posible.

### Ejecución

```bash
cargo test                        # todas
cargo test identity               # solo identity
cargo test -- --nocapture         # ver salida
```

### Cobertura

No se fija un porcentaje mínimo. Se priorizan los caminos críticos: éxito,
validación, conflictos de invariantes y autorización.

## Frontend

El frontend usa Vitest con las pruebas generadas por Angular CLI en
`frontend/src/app/app.spec.ts`. No hay pruebas de negocio todavía. Cuando se
implementen, se documentará su convención aquí.

## Criterios de aceptación

Cada funcionalidad nueva registra sus criterios numerados en el PR o en este
documento cuando sean estables. Ejemplo para `academic_calendar`:

1. Crear un año escolar con fechas válidas responde `201`.
2. Solapamiento de fechas entre años responde `409 school_year_overlap`.
3. Marcar un segundo año como `is_current` responde `409 duplicate_current_year`.
4. `term_number` fuera de 1–6 responde `400 validation_error`.
5. Solapamiento de lapsos dentro del mismo año responde `409 term_overlap`.
6. `level_number` duplicado responde `409 level_number_taken`.
7. Un `teacher` autenticado puede listar pero no crear (`403 forbidden`).

## Referencias

- [ADR-0004](../decisions/0004-backend-test-strategy.md)
- [testcontainers-rs](https://rust.testcontainers.org/)
- Skill TDD (`.agents/skills/tdd/SKILL.md`)
