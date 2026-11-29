# Backend — Loco 1.3.1 / SeaORM 2.0.4

Backend Loco con PostgreSQL.Lee primero el `AGENTS.md` de la raíz; el detalle
operativo vive en las skills canónicas de `.opencode/skills/`.

- Arquitectura, RBAC (`RequirePermission`, `AuditActor`), transacciones,
  codegen de entities y tests: skill **`loco-seaorm`**.
- Reglas de negocio, códigos 409 y boletines: skill **`stellaria-domain`**.
- Commits, compuertas y Docker: skill **`repo-workflow`**.
- Búsqueda de código: skill **`code-search`** (MCP `greplm`).

Comandos habituales:

```sh
cargo loco start
cargo loco db migrate
cargo loco db entities
cargo loco task seed
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

`backend/assets/templates/boletin.typ` es intocable salvo petición explícita.
No hay skills locales en `backend/` (la antigua copia en `.claude/` se eliminó).
