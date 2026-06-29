---
name: atomic-commits
description: >
  Enforce atomic, conventional commits for the Stellaria Academy repository.
  Use this skill whenever staging, committing, or reviewing commits before
  creating a PR or handing work back to the user.
license: MIT
compatibility: git 2.30+
metadata:
  author: stellaria-academy
  version: "1.0.0"
allowed-tools: Bash(git:*) Read Write Edit Glob Grep
---

# Atomic Commits

Every commit must represent a single, coherent, reversible change. This keeps
history readable, bisectable and easy to review.

## Core rule

**One logical change per commit.**

A commit should:

- touch only files related to the same concern;
- be reversible without breaking unrelated functionality;
- have a message that describes *why* and *what* in one sentence.

## Conventional prefixes

Use these prefixes in Spanish, lowercase, followed by a colon and a space:

| Prefix | Use for |
|---|---|
| `feat:` | New behavior, endpoints, domains, user-facing functionality. |
| `fix:` | Bug fixes, including test fixes. |
| `refactor:` | Internal restructuring with no behavior change. |
| `test:` | New or updated tests, test infrastructure. |
| `docs:` | Documentation, ADRs, comments, README, AGENTS.md. |
| `chore:` | Build, tooling, dependencies, formatting, non-functional changes. |
| `perf:` | Performance improvements (rare). |
| `security:` | Security hardening (only when it is the dominant change). |

If a change touches both code and docs for the same feature, keep them in one
`feat:` or `docs:` commit **only when the docs are small and directly tied**
(e.g. updating MAP.md routes for the same feature). Otherwise split them.

## What to split

**Bad (mixed concerns):**

```text
feat: implement directory module and fix authz bug and update docs
```

**Good (atomic):**

```text
feat: implement directory module (people, employees, students, guardians)
fix: add missing GuardianRead permission to Director
refactor: simplify set_person_email update builder
docs: document directory routes in MAP.md and API.md
```

**Bad (code + unrelated formatting):**

```text
feat: add student endpoint and run cargo fmt
```

**Good:**

```text
chore: format code with cargo fmt
feat: add student creation endpoint
```

## Commit message language

- Messages are in **Spanish**.
- Use imperative mood ("agrega", "corrige", "refactoriza", "actualiza").
- Keep the first line under 72 characters.
- Add a body only when the *why* is not obvious.

Examples:

```text
feat: extender RBAC con permisos de directorio
refactor: reescribir find_user_with_role_by_email con find_also_related
test: agregar pruebas de integración para creación de estudiantes
docs: actualizar API.md con endpoints de directory
chore: usar PostgreSQL 18 en docker-compose de desarrollo
```

## Before committing

Always inspect the working tree before creating a commit:

```bash
git status
git diff --stat
git diff <file>
```

If `git diff --stat` shows unrelated files together, split the commit:

```bash
# Stage only the files for the first logical change
git add backend/src/modules/directory/repositories.rs
git commit -m "refactor: simplificar set_person_email"

# Stage the next logical change
git add backend/tests/directory.rs
git commit -m "test: agregar pruebas de directory"
```

## What NOT to commit

- Secrets, `.env` files, or generated credentials.
- `target/`, `node_modules/`, or other ignored build artifacts.
- Half-working code. Each commit should leave the project buildable and, when
  possible, tests passing.

## Git mutations require explicit user approval

Do **not** run `git push`, `git rebase`, `git reset --hard`, `git commit --amend`
or any destructive remote mutation unless the user explicitly asks for it.
Creating commits is allowed; rewriting published history or pushing is not.

## Verification checklist

Before finishing a task:

- [ ] `git status` shows only intended changes.
- [ ] `git diff` is coherent and focused.
- [ ] Each commit has a conventional prefix and a clear Spanish message.
- [ ] No mixed concerns in a single commit.
- [ ] `cargo fmt`, `cargo check`, `cargo clippy` pass (for Rust changes).
- [ ] No push, force-push or rebase was performed without approval.
