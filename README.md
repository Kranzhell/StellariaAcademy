# Stellaria Academy

Monorepo con el backend (Rust + Axum + SeaORM + PostgreSQL) y el frontend
(Angular 22, paquete npm `stellaria-web`) del sistema de gestión escolar
Stellaria Academy.

## Estructura

| Carpeta        | Contenido                                                        |
|----------------|------------------------------------------------------------------|
| `backend/`     | API REST en Rust (`stellaria-core` + crate `migration`).         |
| `frontend/`    | App Angular 22 standalone (pnpm, package `stellaria-web`).       |
| `tools/`       | Scripts auxiliares (p. ej. seeder de datos demo).                |
| `docs/legacy/` | Documentación histórica de BD y API. Solo referencia.            |

Cada proyecto es independiente: Cargo gestiona el backend, pnpm el frontend.

## Requisitos

- **Backend**: toolchain Rust estable, PostgreSQL con extensión `btree_gist`.
- **Frontend**: Node.js ≥ 20, pnpm ≥ 9.

## Quick start

```bash
docker compose up -d
cp backend/.env.example backend/.env
cargo run -p migration -- up
cargo run                       # servidor en :3000
```

Datos demo tras el bootstrap:

```bash
node tools/scripts/seed-dev-data.mjs
```

Detalles completos en [`AGENTS.md`](AGENTS.md).

## Seguridad

Reporta vulnerabilidades de forma privada siguiendo [`SECURITY.md`](SECURITY.md).
No publiques detalles sensibles en un issue.
