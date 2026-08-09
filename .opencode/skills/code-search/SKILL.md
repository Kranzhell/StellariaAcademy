---
name: code-search
description: Use when the task involves searching, reading, navigating, or exploring code — including finding files, symbols, function calls, patterns, or understanding code structure. Do NOT use for shell commands, docs drafting, or build/run tasks.
---

# Code Search Skill

## Rule: always use `greplm-search` subagent for code tasks

When you need to search, navigate, or explore the codebase — any task that involves finding files, understanding code structure, symbol lookup, call graphs, references, or reading code — you MUST use the `task` tool with `subagent_type: "greplm-search"`.

**Never use `explore` or `general` for code tasks.** Only use them for shell commands, build scripts, or non-code research.

## How to call code search tasks

```
task(
  description = "Describe what code you need",
  prompt = "What to search for and what to return",
  subagent_type = "greplm-search"
)
```

## Examples of code tasks (USE greplm-search)

- "find files related to X"
- "where is function Y defined"
- "who calls function Z"
- "show me the implementation of X"
- "find all usages of Y"
- "what symbols are in file X"
- "search for pattern X in the codebase"
- "explain how X works"
- "build context for task X" (greplm pack)

## Non-code tasks (use explore or general)

- Running `cargo build`, `pnpm test`, etc.
- Drafting documentation
- Git operations (staging, committing)
- Shell operations

## Greplm tools available

- `greplm_search_code` — content search (ranked)
- `greplm_find_symbol` — symbol definitions
- `greplm_goto_definition` — navigate to definition
- `greplm_find_callers` / `greplm_find_callees` — call graph
- `greplm_impact_of` — blast radius analysis
- `greplm_resolved_references` — references + definitions
- `greplm_structural_search` — AST pattern search
- `greplm_build_context` — token-budgeted context pack
- `greplm_changed_since` — files changed since revision
- `greplm_symbol_history` — symbol commit history
- `greplm_git_blame` — blame for a line
- `greplm_repo_summary` — repo stats
