---
name: sea-orm-cli
description: >
  Reference for the `sea-orm-cli` command line tool used by Stellaria
  Academy to regenerate SeaORM entity files from the PostgreSQL schema.
  Use this skill when the schema changes (new migration applied), when
  bootstrapping a development database, when refreshing entities after
  pulling changes, or when troubleshooting the codegen workflow.
license: MIT
compatibility: sea-orm-cli 2.0.x, SeaORM 2.0+, Rust 1.85+
metadata:
  author: stellaria-academy
  version: "1.0.0"
allowed-tools: Bash(cargo:*) Bash(sea-orm-cli:*) Read Write Edit Glob Grep
---

# SeaORM CLI

This skill documents `sea-orm-cli` for the Stellaria Academy backend.
Entities under `backend/src/entities/` are auto-generated from the
PostgreSQL schema; the migration in
`backend/migration/src/m20260531_220000_create_schema.rs` is the
executable source of truth.

`sea-orm-cli` is the tool that turns a live schema into those entity
files. The companion `sea-orm-no-raw-sql` skill governs how the
generated entities are consumed at runtime.

## Version

The project pins `sea-orm = "2.0.0-rc.41"` (see
[`backend/Cargo.toml`](../../backend/Cargo.toml)). Install a CLI from
the same 2.0 line:

```bash
cargo install sea-orm-cli@^2.0.0-rc
```

The CLI is invoked as `sea-orm-cli`. For SQL Server (MSSQL) support,
see the upstream installation notes; Stellaria uses PostgreSQL only.

## Environment

The CLI reads `DATABASE_URL` from the process environment or from a
`.env` file in the project root. For local development, copy
[`backend/.env.example`](../../backend/.env.example) to
`backend/.env` and run the CLI from the `backend/` directory so that
the connection string resolves against `docker-compose.yml`.

```env
DATABASE_URL=postgres://stellaria:stellaria@localhost:5432/stellaria_academy
```

## Help

Every command and subcommand supports `-h`/`--help`:

```bash
sea-orm-cli -h
sea-orm-cli generate -h
sea-orm-cli generate entity -h
```

## Generate entity files

Discovers every table in the target database and writes one SeaORM
entity file per table into the output directory.

Supported databases: MySQL, PostgreSQL, SQLite.

Command line options (current as of `sea-orm-cli` 2.0.x):

| Option | Description |
|---|---|
| `-u` / `--database-url` | Database URL (default: `DATABASE_URL` from env) |
| `-s` / `--database-schema` | Database schema. Ignored for MySQL and SQLite; for PostgreSQL the default is `public`. |
| `-o` / `--output-dir` | Output directory (default: current directory) |
| `-v` / `--verbose` | Print debug messages |
| `-l` / `--lib` | Generate `lib.rs` instead of `mod.rs` |
| `--include-hidden-tables` | Include tables whose names start with `_` (hidden by default) |
| `--ignore-tables` | Skip the listed tables (default: `seaql_migrations`) |
| `--compact-format` | Compact entity format (default: `true`) |
| `--expanded-format` | Expanded entity format (0.x style) |
| `--with-serde` | Derive `Serialize` / `Deserialize` (`none`, `serialize`, `deserialize`, `both`; default `none`) |
| `--serde-skip-deserializing-primary-key` | Mark primary key `#[serde(skip_deserializing)]` |
| `--serde-skip-hidden-column` | Mark hidden columns (name starts with `_`) `#[serde(skip)]` |
| `--date-time-crate` | Datetime crate to use (`chrono`, `time`; default `chrono`) |
| `--max-connections` | Max DB connections for the discovery pool (default `1`) |
| `--model-extra-derives` | Append extra derive macros to the model struct |
| `--model-extra-attributes` | Append extra attributes to the model struct |
| `--enum-extra-derives` | Append extra derive macros to generated enums |
| `--enum-extra-attributes` | Append extra attributes to generated enums |
| `--seaography` | Emit additional structs for `seaography` integration |

Since `1.1.6`:

| Option | Description |
|---|---|
| `--with-prelude` | `all` (default), `none`, or `all-allow-unused-imports`. Controls whether `prelude.rs` is generated and added to `mod.rs`/`lib.rs`. |
| `--impl-active-model-behavior` | Emit empty `ActiveModelBehavior` impls |
| `--acquire_timeout` | Acquire timeout in seconds for the discovery connection |

Since `2.0.0`:

| Option | Description |
|---|---|
| `--entity-format` | `dense` (new in 2.0), `compact` (1.0 style), or `expanded` (0.x style) |
| `--big-integer-type` | `i32` or `i64` for `BIGINT`; intended for SQLite |

## Workflow in Stellaria

Entities live at `backend/src/entities/`. They are regenerated every
time a new migration is applied. The exact procedure:

1. Edit the new migration under `backend/migration/src/` (the source of
   truth — see [`docs/legacy/DATABASE.md`](../../docs/legacy/DATABASE.md)).
2. Apply it locally:

    ```bash
    cd backend
    cargo run -p migration -- up
    ```

3. Regenerate entities with the same flags the project uses. The
   default output (`dense` format, `chrono` datetimes, `public` schema,
   `seaql_migrations` excluded) matches what is already committed:

    ```bash
    sea-orm-cli generate entity \
        -u "$DATABASE_URL" \
        -o src/entities
    ```

4. Inspect the diff: `git diff src/entities/`. Regeneration is
   deterministic for the same schema and the same CLI version; the diff
   must reflect only the migration you just applied.
5. Do not hand-edit generated files. If the generated output needs
   adjustments, fix the migration (the schema source of truth) and
   regenerate, or document an exception in
   `docs/legacy/DATABASE.md` when the underlying constraint is in the
   generated entity rather than the schema.
6. Commit the migration and the regenerated entities in the same
   `feat:`/`refactor:` commit when they describe one logical change.
   Per the `atomic-commits` skill, large entity diffs can be a
   separate commit only when they are completely mechanical and the
   PR reviewer can verify them in isolation.

The directory layout produced by the CLI is:

```text
backend/src/entities/
├── mod.rs
├── prelude.rs
├── sea_orm_active_enums.rs
└── <table>.rs      # one file per table
```

The project's `src/entities/people.rs` and `src/entities/users.rs`
contain `#[sea_orm(ignore, ...)]` annotations on `email` because the
column is `citext`. The CLI does not add these annotations
automatically; they are part of the post-codegen hand-tuning that
Stellaria maintains in-tree. Do not let the CLI overwrite them: review
the diff and re-apply the annotation if necessary.

**Always pass `--compact-format`.** The 2.0 default
(`--entity-format dense`) emits `#[sea_orm::model]` and uses
`DeriveModelEx`, which in `sea-orm` 2.0.0-rc.x does not honor
`#[sea_orm(ignore, ...)]` and fails to compile with:

```text
error[E0599]: no variant, associated function, or constant named
`Email` found for enum `users::Column` in the current scope
```

`--compact-format` uses the legacy `DeriveEntityModel` derive, which
preserves the `#[sea_orm(ignore, ...)]` annotations on `users.email`
and `people.email` and keeps the project's existing style
(separate `Relation` enum and `impl Related<...>` blocks). The
invocation that matches what is currently committed in the
repository is:

```bash
sea-orm-cli generate entity \
    -u "$DATABASE_URL" \
    -o src/entities \
    --with-serde both \
    --compact-format
```

## Examples

Generate entities of database `bakery` into `./src/entity`:

```bash
sea-orm-cli generate entity \
    --database-url protocol://username:password@localhost/bakery \
    --output-dir ./src/entity \
    --entity-format dense
```

Generate from `DATABASE_URL` into the project layout:

```bash
sea-orm-cli generate entity -o src/entities
```

Generate with serde derives and a custom derive on the model:

```bash
sea-orm-cli generate entity \
    -o src/entities \
    --with-serde both \
    --model-extra-derives "PartialEq,Eq"
```

## Related skills

- `sea-orm-no-raw-sql` — rule set for using SeaORM/sea-query builders
  at runtime; the generated entities are the inputs this skill
  constrains.
- `postgres` — PostgreSQL operational guidance; the CLI introspects a
  live database, so the connection, pool and schema concerns from that
  skill apply to the discovery connection as well.
- `atomic-commits` — how to commit a migration plus its regenerated
  entities in a reviewable way.

## References

- [`sea-orm-cli` on crates.io](https://crates.io/crates/sea-orm-cli)
- [SeaORM docs: generating entities](https://www.sea-ql.org/SeaORM/docs/generate-entity/sea-orm-cli/)
- [`backend/migration/README.md`](../../backend/migration/README.md) — migrator CLI
- [`docs/legacy/DATABASE.md`](../../docs/legacy/DATABASE.md) — schema policy and codegen workflow
