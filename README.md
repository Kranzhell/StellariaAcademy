# Stellaria Academy

Monorepo con el backend (Rust + Axum + SeaORM + PostgreSQL) y el frontend
(Angular 22, paquete npm `stellaria-web`) del sistema de gestión escolar
Stellaria Academy.

## Estructura

| Carpeta      | Contenido                                                                  |
|--------------|----------------------------------------------------------------------------|
| `backend/`   | API REST en Rust. Referencia de la API en [`docs/reference/API.md`](docs/reference/API.md). |
| `frontend/`  | UI en Angular 22 (paquete npm `stellaria-web`). **Pendiente de scaffolding** (ver `frontend/README.md`). |
| `AGENTS.md`  | Convenciones de desarrollo y comandos detallados.                          |
| `.agents/`   | Skills de OpenCode configurados para este repo.                            |

Cada proyecto es independiente: no hay workspace manager unificado. Rust
gestiona sus dependencias con Cargo, Angular con pnpm.

## Requisitos

- **Backend**: Rust ≥ 1.85, PostgreSQL con extensión `btree_gist`
  (`gen_random_uuid()` es built-in desde PG 13).
- **Frontend** (cuando se scaffoldee): Node.js ≥ 20, pnpm ≥ 9.

## Quick start

### Backend

```bash
cd backend
# Crear .env con DATABASE_URL y JWT_SECRET (ver AGENTS.md)
cargo run -p migration -- up   # aplicar migraciones
cargo run                       # levantar el servidor en :3000
```

Más detalles en [`AGENTS.md`](AGENTS.md).

## Seguridad

Reporta vulnerabilidades de forma privada siguiendo
[`docs/SECURITY.md`](docs/SECURITY.md). No publiques detalles sensibles en un
issue.

### Frontend

Pendiente de scaffolding. Ver [`frontend/README.md`](frontend/README.md) para
instrucciones.
