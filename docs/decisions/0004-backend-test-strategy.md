# ADR-0004: Estrategia de pruebas del backend con testcontainers

## Status

Accepted

## Date

2026-06-28

## Context

El backend no tiene pruebas. El `TECHNICAL_DESIGN.md` exige que las
funcionalidades nuevas partan de criterios de aceptación numerados y que las
pruebas verifiquen comportamiento mediante interfaces públicas, pero no fija
herramientas ni layout.

El esquema PostgreSQL depende de extensiones (`pgcrypto`, `citext`,
`btree_gist`), tipos range (`daterange`), columnas generadas (`period`) y
restricciones de exclusión GiST. Estas características no pueden reproducirse con
una base embebida como SQLite ni con un esquema mock; requieren PostgreSQL real.

La skill TDD del repositorio prescribe verificación por interfaces públicas,
ciclos verticales (un test → una implementación) y evitar mocks de
colaboradores internos. Las pruebas de integración contra PostgreSQL real cumplen
ese principio mejor que pruebas unitarias con repositorios mockeados.

## Decision

1. Las pruebas del backend serán de **integración**, ejecutando el router Axum
   completo contra una instancia PostgreSQL real levantada con
   **testcontainers** (imagen `postgres:16`).
2. Cada prueba levanta un contenedor, aplica `Migrator::up` desde el crate
   `migration` y construye un `AppState` de prueba con su propia conexión.
3. Las solicitudes HTTP se envían con `tower::ServiceExt::oneshot` sobre el
   `Router` real, sin sustituir handlers.
4. Se priorizan ciclos verticales TDD: un test → una implementación → repetir.
5. Las pruebas se documentan en `docs/reference/TESTING.md` (nuevo): criterios de
   aceptación numerados, convenciones de nombres, cómo ejecutar y requisitos
   (Docker disponible).
6. Las pruebas unitarias se reservan para validaciones puras sin dependencias
   (p. ej. parseo de enums, validación de campos) cuando aporten valor.

## Alternatives considered

### Mocks de repositorios con trait objects

- Advantages:
  - Ejecución rápida sin contenedor.
  - No requiere Docker en CI.
- Disadvantages:
  - No valida el esquema real, las restricciones GiST, `citext` ni las FK
    compuestas.
  - Acopla las pruebas a la estructura interna de servicios/repositorios.
  - Las pruebas pasan aunque la base rechace operaciones que deberían fallar.
- Reason not chosen:
  - El valor de las pruebas reside en verificar el comportamiento contra las
    invariantes reales de PostgreSQL, que son el núcleo de integridad del sistema.

### sqlx::test con base de datos efímera compartida

- Advantages:
  - Menos overhead que un contenedor por prueba.
  - Aislamiento por esquema.
- Disadvantages:
  - Requiere una instancia PostgreSQL externa ya disponible; no es autosuficiente.
  - `sqlx::test` opera sobre `PgPool`, no sobre `DatabaseConnection` de SeaORM,
    añadiendo fricción.
  - Las extensiones y tipos range pueden no estar disponibles en una instancia
    arbitraria.
- Reason not chosen:
  - testcontainers garantiza un entorno reproducible con las extensiones
    necesarias sin depender de infraestructura externa.

### Base de datos de desarrollo compartida

- Advantages:
  - Sin overhead de contenedor.
- Disadvantages:
  - Las pruebas mutan datos y pueden interferir entre sí o con el desarrollo
    manual.
  - No es reproducible: el estado previo afecta el resultado.
  - Requiere limpieza manual.
- Reason not chosen:
  - Violía el aislamiento y la reproducibilidad que exige TDD.

## Consequences

### Positive

- Las pruebas validan las invariantes reales de PostgreSQL (GiST, `citext`, FK
  compuestas, exclusiones).
- El router se prueba por su interfaz HTTP pública, alineado con la skill TDD.
- El entorno es reproducible: cualquier máquina con Docker ejecuta las pruebas.
- Regresiones en migraciones se detectan temprano.

### Negative

- Requiere Docker disponible en la máquina y en CI.
- Las pruebas son más lentas que unitarias (levantar contenedor + migrar).
- Mayor consumo de recursos durante la ejecución.

### Risks and mitigations

- Risk: lentitud excesiva por contenedor por prueba.
  Mitigation: reutilizar el contenedor cuando sea seguro (migrar una vez,
  truncar tablas entre pruebas) y paralelizar con cautela.
- Risk: Docker no disponible en CI.
  Mitigation: usar un runner con Docker o un servicio Postgres en CI; documentar
    el requisito en `TESTING.md`.
- Risk: tests acoplados a datos compartidos.
  Mitigation: cada prueba parte de una base migrada y limpia; usar truncado o
    contenedor fresco según el costo.

## Implementation notes

- Añadir `[dev-dependencies]`: `tower` (con `util`), `testcontainers`,
  `http-body-util`, `serde_json` (ya presente).
- Crear `tests/common/mod.rs` con un helper que levanta el contenedor, migra y
  construye `Router` + token.
- Las pruebas de `identity` se escriben primero como regresión y patrón.
- Las pruebas de `academic_calendar` siguen con ciclos verticales.
- `docs/reference/TESTING.md` se crea en esta etapa.

## References

- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md)
- [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md)
- [testcontainers-rs](https://rust.testcontainers.org/)
- [Axum testing](https://github.com/tokio-rs/axum/blob/axum-v0.8.9/examples/testing/src/main.rs)
- Skill TDD del repositorio (`.agents/skills/tdd/SKILL.md`)
