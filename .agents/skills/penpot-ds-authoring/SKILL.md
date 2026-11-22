---
name: penpot-ds-authoring
description: Autoría segura de Design Tokens y páginas visuales en el archivo Penpot conectado vía MCP. Evita colisiones de nombres, themes mal vinculados, contenedores colapsados, textos solapados y timeouts. Usar antes de crear o editar tokens, sets, themes o el lienzo de "00 · Design Tokens".
---

# Penpot DS Authoring

Autoría del sistema de diseño **dentro de Penpot** (MCP). Complementa a
`stellaria-design-system`, que define el contrato visual y cómo se consume en Angular.

**Fuente de verdad:** el archivo Penpot conectado, página `00 · Design Tokens`.
Penpot manda; el CSS es un espejo posterior. No se toca Angular hasta que el lienzo
esté aprobado visualmente.

## Causas raíz de los fallos ya ocurridos

| Síntoma observado | Causa real | Regla que lo evita |
|---|---|---|
| `Ya existe un token en la ruta: color.accent.hover` | En Penpot el punto es **jerarquía**: no pueden coexistir `color.accent` y `color.accent.hover` | Usar nombres **hermanos**, nunca prefijo + sufijo (§ Nombres) |
| Un theme no cambiaba los colores | Los themes activan **sets**, no valores dentro de un token | Un set por variante de valor (§ Themes) |
| Al leer `Semantic Dark` con Light activo devolvía Hex claros | `resolvedValue` resuelve por **nombre** con el theme activo | Resolver referencias a mano para documentar ambos temas (§ Resolver) |
| `Value not valid: :rect ... :appendChild` | Solo los **Boards** aceptan hijos | Contenedores = `createBoard()`; rectángulos solo como hoja |
| `Value not valid: ... :fills` con `#RRGGBBAA` | `fillColor` no acepta 8 dígitos | Separar `fillColor` (6) + `fillOpacity` (0–1) |
| `Font weight '500' not supported` | Fuente por defecto solo 200/300/400/600/700/900 | Usar 400/600/700 en el lienzo |
| `createText` rechazaba un número | El primer argumento debe ser string | Siempre `createText(String(x))` |
| Exportaciones vacías / secciones invisibles | Contenedores flex `row` quedan con **height = 0** (auto-sizing no propagado) | Corrector bottom-up de altura antes de exportar (§ Altura) |
| 188 "solapes" y 381 falsos desbordes | Auditoría mezclaba `textBounds` (local) con `bounds` (absoluto) | Auditar **solo `bounds`** (§ Auditoría) |
| Textos montados sobre tarjetas/chips | El texto se añadió como **hermano** del contenedor | Anidar el texto **dentro** de su pill/chip/tarjeta: es Flex, no x/y |
| `waitForLayoutUpdate timeout` / task > 120 s | Scripts demasiado grandes | Agrupar en lotes (~40–45 shapes por call) y reintentar ante desconexión |

## Reglas obligatorias

### Nombres de tokens
- El punto es jerarquía. Si existe `foo.bar`, **no** puede existir `foo.bar.baz`.
- Nombres especiales ya acordados (no renombrar): `color.accent.solid`, `color.accent.hover`,
  `color.accent.onSolid`, `color.accent.text`, `color.status.dangerSolid`.
- `Semantic` y `Semantic Dark` comparten **los mismos nombres**; por eso hace falta un set por tema.

### Sets y themes (estado actual, no alterar)
| Set | Tokens | Theme |
|---|---|---|
| `Primitives` | 127 | Light + Dark |
| `Type` | 28 | Light + Dark |
| `Semantic` | 20 | **solo Light** |
| `Semantic Dark` | 20 | **solo Dark** |
| `Academic` | 57 | **solo Light** |
| `Academic Dark` | 57 | **solo Dark** |

Cualquier valor de L2/L4 debe ser una referencia `{primitive.…}`. Cero Hex sueltos.
La sintaxis `oklch(...)` va en `description`, nunca en `value`.

### Resolver valores de ambos temas en una sola hoja
`penpot.library.local.tokens` devuelve `resolvedValueString` según el theme activo. Para
mostrar Claro y Oscuro lado a lado, resolver a mano:

```js
const P = penpot.library.local.tokens.sets.find(s => s.name === 'Primitives');
function raw(setName, tokenName) {
  const t = penpot.library.local.tokens.sets.find(s => s.name === setName)
              .tokens.find(x => x.name === tokenName);
  if (!t) return null;
  let v = t.value;
  if (/^\{.*\}$/.test(v)) {
    const p = P.tokens.find(x => x.name === v.slice(1, -1));
    return p ? p.value : v;
  }
  return v;
}
```

### Layout del lienzo
- Ancho del board raíz **1500 px** (rango 1440–1600).
- Todo contenedor se crea con `addFlexLayout()`: `rowGap`/`columnGap`, padding generoso,
  `verticalSizing='auto'`, `horizontalSizing='fill'` (hijo) o `'fix'` (raíz).
- Textos: `growType='auto-height'` en párrafos/celdas; `auto-width` en títulos y etiquetas cortas.
- Grillas de swatches: `flex.wrap='wrap'`, 6 por fila, tarjeta con muestra + nombre + Hex + OKLCH
  en líneas separadas.
- Nunca posicionar texto con x/y sobre un contenedor: **anidarlo** como hijo con padding.

### Altura (obligatorio tras cualquier rebuild)
Los contenedores `row` colapsan a `height=0` aunque sus hijos tengan altura. Ejecutar
siempre al final, de abajo hacia arriba:

```js
function fix(n) {
  (n.children || []).forEach(fix);
  if (n.flex && n.children.length) {
    const need = Math.max(...n.children.map(k => k.y + k.height))
               - n.y + (n.flex.bottomPadding || 0) + 2;
    if (n.height < need - 1) {
      n.flex.verticalSizing = 'fix';
      n.resize(n.width || 100, need);
    }
  }
}
penpot.currentPage.root.children.forEach(fix);
```

### Auditoría (debe terminar en 0)
Comparar `bounds` de hermanos. Usar `textBounds` da falsos positivos.

```js
function box(n){ return {x:n.x, y:n.y, width:n.width||0, height:n.height||0}; }
let overlaps = 0, collapsed = 0;
function walk(n) {
  if (n.flex && n.children.length && n.height < 3) collapsed++;
  const k = n.children || [];
  for (let i=0;i<k.length;i++) for (let j=i+1;j<k.length;j++) {
    const A=box(k[i]), B=box(k[j]);
    const ox=Math.min(A.x+A.width,B.x+B.width)-Math.max(A.x,B.x);
    const oy=Math.min(A.y+A.height,B.y+B.height)-Math.max(A.y,B.y);
    if (ox>2 && oy>2) overlaps++;
  }
  k.forEach(walk);
}
penpot.currentPage.root.children.forEach(walk);
// Exigir: overlaps === 0 && collapsed === 0
```

## Flujo de trabajo

1. **Leer antes de escribir:** inspeccionar sets, themes, página y selección.
2. **No tocar tokens si el cambio es solo visual.** Si hay que tocarlos, hacerlo en lote y
   verificar `0 Hex sueltos` en L2/L4 al terminar.
3. **Rebuild por secciones**: cada script limpia sus propios hijos al inicio para que un
   reintento no duplique shapes. Lotes de ~45 shapes.
4. **Corrector de altura** → **auditoría 0/0** → **export PNG de cada sección afectada y
   vista general** → inspección visual.
5. Reportar: secciones con solapes, qué se corrigió, 0 colisiones, tokens intactos y
   `git status` del repo Angular intacto.

Recetas copiables (helpers Flex, swatches, badges, export, reintentos) en
`references/penpot-recipes.md`.

## Llamada a las herramientas

En Code Mode, las globals `penpot`/`penpotUtils` **no existen**. Usar siempre:

```js
await tools.penpot.execute_code({ code: "…" });
await tools.penpot.export_shape({ shapeId: "…", format: "png" });
```

Si aparece `No Penpot instance connected`, reintentar la misma llamada 3–4 veces antes de
pedir al usuario que reconecte el plugin.
