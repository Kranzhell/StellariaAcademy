---
name: code-search
description: Use when the task involves searching, reading, navigating, or exploring code — including finding files, symbols, function calls, patterns, or understanding code structure. Do NOT use for shell commands, docs drafting, or build/run tasks.
---

# Code Search (MCP `greplm`)

## Regla rectora

El servidor MCP `greplm` está configurado en `opencode.json` para este repo.
Cuando la tarea implique **buscar, navegar o entender código**, la primera
llamada es una herramienta `greplm_*`, no `grep`/`rg`/`find` ni la lectura
completa de un archivo. No delegues la exploración a un sub-agente: hazla en la
sesión principal.

`indexed 0 files` del indexador significa «sin cambios», no «índice vacío».

## Flujo (`build_context` → `impact` → `refs`)

1. **Índice** (una vez por sesión o tras cambios grandes): `greplm_index_project`.
2. **Contexto**: `greplm_build_context({ task, budget })` — carga el código
   relevante y su vecindad por relevancia y centralidad, en lugar de abrir
   archivos a ciegas. Empieza aquí en tareas abiertas.
3. **Localizar** (consulta concreta): `greplm_search_code` (regex, `lang`,
   whole-word, exhaustive) o `greplm_find_symbol` (exacto/prefijo/difuso).
4. **Antes de editar un símbolo**: `greplm_impact_of` para el radio de impacto,
   más `greplm_find_callers` / `greplm_find_callees` para el grafo.
5. **Resolver tipos y usos**: `greplm_goto_definition` y
   `greplm_find_references` / `greplm_resolved_references`.
6. **Cuando importa la forma del código**: `greplm_structural_search` (AST).
7. **Evolución**: `greplm_git_blame`, `greplm_symbol_history`,
   `greplm_changed_since`; outline con `greplm_get_file_outline`.

## Herramientas disponibles

| Herramienta | Uso principal |
|---|---|
| `build_context` | Paquete de contexto rankeado con presupuesto de tokens |
| `index_project` | Construye/actualiza el índice (incremental) |
| `search_code` | Contenido rankeado (regex, lenguaje, coincidencia exacta) |
| `find_symbol` / `goto_definition` | Definiciones y salto tipado |
| `find_callers` / `find_callees` / `impact_of` | Grafo de llamadas y blast radius |
| `find_references` / `resolved_references` | Todos los usos resueltos |
| `structural_search` | Patrones AST |
| `get_file_outline` / `repo_summary` | Estructura de un archivo / del repo |
| `git_blame` / `symbol_history` / `changed_since` | Historia y blame |

## Cuándo sí usar `grep`/`read`

- Confirmación puntual de una cadena literal exacta.
- Archivos que no son código: `.env`, YAML, Markdown, binarios.
- Cuando el lenguaje no esté indexado o el índice esté incompleto.

Cita rutas y líneas **tal cual las emite greplm**; no recalcules números de
línea leyendo el archivo. Separa siempre lo verificado (salida de greplm) de lo
inferido.

## No es búsqueda de código

Ejecutar `cargo build`/`pnpm test`, redactar documentación, operaciones git y
comandos de shell. Para esas tareas usa las herramientas correspondientes sin
pasar por greplm.
