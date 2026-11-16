---
name: code-search
description: Use when the task involves searching, reading, navigating, or exploring code — including finding files, symbols, function calls, patterns, or understanding code structure. Do NOT use for shell commands, docs drafting, or build/run tasks.
---

# Code Search Skill

## Regla: usa el MCP `greplm` directamente, siempre

El servidor MCP `greplm` está habilitado en `opencode.json`. Cuando la tarea
implique buscar, navegar o entender código — localizar archivos, símbolos,
llamadas, referencias, patrones o la estructura del repo — **la primera
herramienta que se llama es una `greplm_*`**, no `grep`/`rg`/`find` ni una
lectura completa de archivo.

No delegues la búsqueda a un sub-agente: ya no existe un `greplm-search`.
Hazlo en la sesión principal con estas herramientas.

## Herramientas MCP

| Herramienta | Uso |
|---|---|
| `greplm_build_context` | **Empieza aquí**: código relevante para la tarea dentro de un presupuesto de tokens. |
| `greplm_index_project` | Construir/refrescar el índice (incremental; `indexed 0 files` = sin cambios). |
| `greplm_search_code` | Búsqueda de contenido rankeada (regex, `lang`, whole-word, exhaustive). |
| `greplm_find_symbol` | Definiciones de símbolos (exacto, prefijo, subcadena, difuso). |
| `greplm_goto_definition` | Salto a definición tipado (archivo, línea, columna). |
| `greplm_find_callers` / `greplm_find_callees` | Grafo de llamadas: quién llama / a qué llama. |
| `greplm_impact_of` | Radio de impacto antes de modificar un símbolo. |
| `greplm_find_references` / `greplm_resolved_references` | Referencias y usos resueltos (definiciones, llamadas, imports). |
| `greplm_structural_search` | Patrones AST que una regex no puede expresar. |
| `greplm_changed_since` | Archivos y símbolos cambiados desde una revisión git. |
| `greplm_symbol_history` / `greplm_git_blame` | Historia de un símbolo y blame por línea. |
| `greplm_get_file_outline` | Outline de los símbolos de un archivo, en orden. |
| `greplm_repo_summary` | Estadísticas del repo. |

## Flujo recomendado

1. Localiza con `greplm_build_context`; si la consulta es concreta, usa
   `greplm_search_code` o `greplm_find_symbol`.
2. Antes de editar un símbolo: `greplm_impact_of` +
   `greplm_find_callers`/`greplm_find_callees`.
3. Resuelve tipos con `greplm_goto_definition` y todos los usos con
   `greplm_find_references`.
4. Usa `greplm_structural_search` cuando importe la forma del código.
5. Usa `greplm_git_blame`/`greplm_symbol_history`/`greplm_changed_since` para
   entender la evolución.

## Cuándo sí usar `grep`/`read`

- Confirmación puntual de una cadena literal exacta.
- Archivos que no son código (`.env`, YAML de config, Markdown, binarios).
- Cuando greplm no tenga el lenguaje indexado o el índice esté incompleto.

Cita rutas y líneas tal cual las emite greplm; no recalcules números de línea
leyendo el archivo.

## Tareas que NO son de búsqueda de código

- Ejecutar `cargo build`, `pnpm test`, etc.
- Redactar documentación.
- Operaciones git (staging, commits).
- Operaciones de shell.
