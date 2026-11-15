# Stellaria Academy — backend

API REST y servidor único de Stellaria Academy sobre [Loco](https://loco.rs)
1.3.1 (SeaORM 2 + PostgreSQL). En producción el mismo binario sirve la SPA de
Angular desde `frontend/dist/stellaria-web/browser`.

## Arquitectura

| Capa | Ubicación | Responsabilidad |
|---|---|---|
| Controllers | `src/controllers/` | Extracción HTTP/JWT, validación de forma, invocación y mapeo. Sin lógica de negocio. |
| Services | `src/services/<dominio>/` | Reglas de negocio, transacciones, invariantes pedagógicas y auditoría. |
| Models | `src/models/` | Consultas y scopes SeaORM tipados (sin SQL crudo). |
| DTOs | `src/views/` | Contratos de entrada/salida explícitos. |
| Tasks | `src/tasks/` | Operaciones CLI (`cargo loco task seed`). |

## Comandos

```sh
cargo loco start                 # servidor en :3000 (dev, SPA en :4200)
cargo loco db reset              # recrea el schema y corre las migraciones
cargo loco task seed             # escenario de demostración E2E
cargo loco db entities           # regenera entities tras cambiar el schema
cargo loco routes
cargo loco doctor

cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

## Entorno

Copia `.env.example` a `.env` (el binario lo carga con `dotenvy`). Variables
principales: `DATABASE_URL`, `TEST_ADMIN_DATABASE_URL`, `JWT_SECRET`,
`JWT_EXPIRATION_SECONDS`, `PORT`, `BINDING`, `HOST`, `CORS_ALLOWED_ORIGIN`,
`MAILER_*`, `LOG_LEVEL` y los límites de pool. El contrato completo está en
`.env.example` y `config/*.yaml`.

En producción (`LOCO_ENV=production`) `config/production.yaml` exige
`PORT`, `DATABASE_URL`, `JWT_SECRET`, `HOST`, `CORS_ALLOWED_ORIGIN` y
`MAILER_*`; además sirve la SPA con fallback a `index.html` y un catch-all
JSON para `/api/v1/*`.

## Datos de demostración

```sh
cargo loco db reset
cargo loco task seed
```

La tarea usa los servicios de dominio, falla si la base ya tiene usuarios y
deja un colegio completo (Preescolar, Primaria y Bachillerato) con
credenciales para todos los roles. Contraseña compartida: `Stellaria2026!`.

## Tests

`cargo test` crea una base efímera `test_<uuid>` desde la plantilla
`stellaria_test_template`; `TEST_ADMIN_DATABASE_URL` apunta a la base de
administración `postgres` y requiere permiso `CREATEDB`.
