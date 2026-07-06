---
name: documentation-and-adrs
description: Create and maintain architecture decision records and technical documentation for Stellaria Academy. Use when proposing or accepting significant architecture, database, authentication, API, frontend-integration, infrastructure, dependency, or deployment decisions; changing public HTTP contracts; or preserving non-obvious context for future developers and AI agents.
---

# Documentation and ADRs for Stellaria Academy

Document why a consequential decision exists, its constraints, rejected alternatives, and trade-offs. Do not restate self-explanatory code.

## Establish the source of truth

Read `AGENTS.md` first. Inspect the relevant implementation and documentation before drafting claims.

Use these ownership boundaries:

- `docs/decisions/`: numbered architecture decision records.
- `docs/architecture/MAP.md`: current navigation map and component responsibilities.
- `docs/architecture/TECHNICAL_DESIGN.md`: current cross-cutting technical design.
- `docs/reference/API.md`: public HTTP API contract (sustituye a `docs/legacy/eduapi.md`).
- `backend/migration/src/m20260531_220000_create_schema.rs`: database schema source of truth.
- `docs/legacy/educore_schema_redisenado.sql` and `docs/legacy/educore_schema_explicacion.md`: database redesign intent, subordinate to the migration and conservados como histórico.
- `AGENTS.md`: operational rules and high-signal repository conventions for humans and agents.

Do not put entity, table, enum, constraint, or migration inventories in `MAP.md`.

## Decide whether an ADR is warranted

Write an ADR for a decision that is expensive to reverse, affects multiple modules, establishes a durable constraint, or resolves meaningful competing approaches. Typical cases include:

- changing the Axum/SeaORM/PostgreSQL architecture;
- designing a major data model or migration strategy;
- changing authentication, authorization, JWT, password, or security policy;
- defining frontend/backend integration, CORS, proxying, or static serving;
- selecting a major dependency, hosting platform, observability stack, or deployment model;
- establishing a public API convention used across multiple endpoints.

Do not write an ADR for routine implementation details, small refactors, obvious bug fixes, generated entity changes, or decisions already dictated by an accepted ADR.

When uncertain, first write a short proposal and identify the concrete cost of reversing it. If that cost is low and local, update the appropriate current-state document instead of creating an ADR.

## Research before drafting

1. Read the relevant source, migration, existing ADRs, and current-state documents.
2. Separate verified repository facts from proposals and assumptions.
3. Identify the decision owner, constraints, alternatives, and consequences.
4. For framework or library claims that may have changed, consult official primary documentation.
5. Do not invent requirements or retroactively claim rationale that the repository cannot support. Mark unknown historical rationale explicitly.

## Number and name ADRs

Store ADRs as:

`docs/decisions/NNNN-short-kebab-case-title.md`

Find the highest existing numeric prefix and increment it. Start with `0001` when none exist. Never reuse a number or delete an accepted ADR; supersede it with a new ADR.

Use one of these statuses:

- `Proposed`: under discussion and not binding.
- `Accepted`: approved and binding.
- `Superseded by ADR-NNNN`: replaced by a later decision.
- `Deprecated`: no longer applicable without a direct replacement.
- `Rejected`: considered but not adopted.

Default a newly drafted ADR to `Proposed` unless the user explicitly states that the decision has already been approved.

## Use this ADR template

```markdown
# ADR-NNNN: Concise decision title

## Status

Proposed

## Date

YYYY-MM-DD

## Context

Describe the verified current state, problem, constraints, and decision drivers.
Distinguish facts from assumptions.

## Decision

State the chosen direction precisely. For a proposal, state the recommended
direction without presenting it as already implemented or approved.

## Alternatives considered

### Alternative name

- Advantages:
- Disadvantages:
- Reason not chosen:

## Consequences

### Positive

- Expected benefit.

### Negative

- Accepted cost or limitation.

### Risks and mitigations

- Risk: ...
  Mitigation: ...

## Implementation notes

- Follow-up work, sequencing, migration, compatibility, or rollback considerations.
- Omit this section when the ADR records policy without implementation work.

## References

- Repository files, issues, official documentation, or related ADRs.
```

Keep the decision concise. Put implementation detail in code, API documentation, technical design, or migration documentation unless it is necessary to understand the trade-off.

## Maintain consistency

When the documented decision changes the current system or its planned responsibilities:

1. Update `docs/architecture/MAP.md` in the same change when source structure, routes, controllers, services, repositories, DTOs, frontend artifacts, or their responsibilities change.
2. Update `docs/reference/API.md` when request/response contracts, routes, authentication requirements, status codes, or error codes change.
3. Update the appropriate database documentation when schema intent changes; keep the migration as the schema source of truth.
4. Update `docs/architecture/TECHNICAL_DESIGN.md` when a cross-cutting design description becomes stale.
5. Update `AGENTS.md` only for durable operational rules or repository conventions.
6. Link related ADRs and mark the old ADR as superseded when a decision changes.

An ADR describes the decision; it does not replace current-state documentation.

## Write inline documentation sparingly

Use comments for non-obvious invariants, safety constraints, external limitations, or reasons a simpler-looking approach is wrong. Match the repository convention: source comments and logs are in Spanish; user-facing error messages are in English.

Do not:

- narrate what Rust or TypeScript code already expresses;
- hand-edit generated SeaORM entities;
- leave commented-out code;
- use a TODO as a substitute for implementing or tracking required work;
- duplicate large explanations that should be linked from an ADR.

## Verify the result

Before completing documentation work:

- Confirm every factual claim against source code, migrations, or cited primary documentation.
- Confirm the filename, ADR number, date, title, and status agree.
- Confirm alternatives include meaningful trade-offs rather than straw men.
- Confirm negative consequences and operational risks are explicit.
- Confirm references are valid repository paths or authoritative links.
- Confirm all affected current-state documents were updated.
- Run formatting, link, or documentation checks when the repository provides them.
- Review `git diff` to ensure the change contains no unrelated edits.
