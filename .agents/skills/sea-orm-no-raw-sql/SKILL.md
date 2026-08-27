---
name: sea-orm-no-raw-sql
description: >
  Rule set for Stellaria Academy backend repositories and services.
  Enforces using SeaORM/sea-query builders instead of raw SQL strings.
  Use this skill whenever writing, reviewing or refactoring Rust code
  that queries or mutates PostgreSQL data through SeaORM.
license: MIT
compatibility: Rust 1.85+, SeaORM 2.0+
metadata:
  author: stellaria-academy
  version: "1.0.0"
allowed-tools: Bash(cargo:*) Bash(rustfmt:*) Bash(clippy:*) Read Write Edit Glob Grep
---

# SeaORM: No Raw SQL

This skill defines the boundary between acceptable SeaORM/sea-query usage
and forbidden raw SQL in the Stellaria Academy backend.

## Core rule

**Use SeaORM/sea-query builders for every database operation.**

Allowed APIs:

- `EntityTrait::find`, `EntityTrait::find_by_id`, `EntityTrait::insert`,
  `EntityTrait::update`, `EntityTrait::delete`.
- `ActiveModelTrait` for inserts/updates.
- `Query::insert()`, `Query::update()`, `Query::select()`, `Query::delete()`
  from `sea_query`.
- `ColumnTrait`, `QueryFilter`, `QueryOrder`, `PaginatorTrait`.
- `find_also_related`, `find_with_related`, `find_linked` for joins.
- `Expr::cust_with_values` **only** for the justified exceptions below.

Forbidden APIs:

- `Statement::from_sql_and_values` with a hand-written SQL string.
- Any string containing complete `SELECT`, `INSERT`, `UPDATE` or `DELETE`
  statements passed to the database.
- Raw string concatenation to build SQL.

## Justified exceptions

The following exceptions are allowed when no SeaORM API can express the
required PostgreSQL semantics. They must be accompanied by a comment
explaining why.

### 1. Email normalization

Email is stored as `text` and normalized to lowercase in the application layer.
Use `Column::Email.eq(normalized_email)` directly — no cast needed.
The functional unique index `ux_users_email_lower ON users (LOWER(email))`
provides case-insensitive uniqueness enforcement at the schema level.

### 2. Health checks

A minimal `SELECT 1` health check via `execute_unprepared` is acceptable
because it has no business semantics and no entity mapping exists for it.

```rust
// Allowed: trivial readiness probe with no entity semantics.
db.execute_unprepared("SELECT 1").await?;
```

## Anti-patterns and fixes

### Anti-pattern: raw SQL JOIN

```rust
// FORBIDDEN
let row = UserRow::find_by_statement(Statement::from_sql_and_values(
    db.get_database_backend(),
    "SELECT u.id, u.status, e.employee_type \
     FROM users u \
     JOIN employees e ON e.id = u.employee_id \
     WHERE LOWER(u.email) = LOWER($1)",
    [Value::from(email.to_string())],
))
.one(db)
.await?;
```

### Correct: eager loading with SeaORM

```rust
let result = users::Entity::find()
    .find_also_related(employees::Entity)
    .filter(users::Column::Email.eq(email.to_string()))
    .one(db)
    .await?;

if let Some((user, Some(employee))) = result {
    // use user and employee
}
```

### Anti-pattern: enum cast via raw expression

```rust
// FORBIDDEN
Expr::cust_with_values("$1::user_status", vec![Value::from("active".to_string())])
```

### Correct: enum value via DeriveActiveEnum

```rust
use crate::entities::sea_orm_active_enums::UserStatus;

// SeaORM converts the enum to the proper PostgreSQL enum value.
UserStatus::Active.into()
```

### Anti-pattern: duplicated query builder branches

```rust
// AVOID: two full Query::update constructions
let stmt = if let Some(em) = email {
    Query::update().table(table).value(...).and_where(...).to_owned()
} else {
    Query::update().table(table).value(...).and_where(...).to_owned()
};
```

### Correct: factor out the varying value

```rust
// Email is stored as text; use ActiveModel directly.
let mut active: people::ActiveModel = person.into();
active.email = Set(email.map(|e| e.to_lowercase()));
active.update(db).await?;
```

## Decision tree

1. Can the operation be expressed with `EntityTrait` / `ActiveModel`? **Use it.**
2. Do you need a join? **Use `find_also_related` / `find_with_related`.**
3. Do you need a custom filter on an email column? **Normalize the input to lowercase and use `Column::Email.eq()`.**
4. Do you need a custom filter on any other column? **Use `ColumnTrait`
   (`Column::X.eq(...)`) or `Expr`.**
5. Do you need to write an enum column? **Use the Rust enum `.into()`.**
6. Nothing above fits? **Stop and ask; do not write raw SQL.**

## Verification

After changes, run:

```bash
cd backend
cargo fmt --all
cargo clippy --all-targets --all-features --locked -- -D warnings
```

Search for forbidden patterns before considering work done:

```bash
grep -R "Statement::from_sql_and_values\|from_sql_and_values" src/
grep -R '"SELECT \|"INSERT INTO \|"UPDATE \|"DELETE FROM ' src/
```

The only matches should be:

- `execute_unprepared("SELECT 1")` in `core/health.rs`.
- No matches at all for `Statement::from_sql_and_values`.
