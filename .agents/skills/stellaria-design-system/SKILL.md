---
name: stellaria-design-system
description: Contrato visual, tokens CSS de Penpot, badges E/B/R/A y regla 100% offline en LAN para Stellaria Academy. Usar al modificar estilos, temas o componentes Angular.
---

# Stellaria Design System

Contrato visual del frontend de Stellaria Academy. Complementa a `tailwind-design-system`
(mecánica de Tailwind v4) con las decisiones específicas del plantel.

**Fuente de verdad:** el archivo de Penpot conectado al MCP, página `00 · Design Tokens`.
El código no inventa valores: los consume. Si Penpot y el CSS difieren, manda Penpot.

## Reglas obligatorias

1. **Usar únicamente variables CSS del sistema de tokens; prohibido escribir Hex/OKLCH sueltos.**
   - El único lugar donde puede aparecer un literal de color es el archivo único de definición
     de tokens (`frontend/src/styles.css`), y debe ser un espejo 1:1 de Penpot.
   - En componentes, templates y SCSS: solo `var(--token)` o su equivalente Tailwind
     `bg-(--color-surface-card)`, `text-(--color-text-primary)`.
   - Prohibido: `bg-[#1F2633]`, `color: #171C26`, `oklch(...)`, `rgba(...)` en componentes.
2. **Modo oscuro grafito (`#171C26`) con elevación por superficies + borde 1 px.**
   - El canvas oscuro es `primitive.graphite.canvas` → `color.canvas` del tema `Dark`.
   - La jerarquía se expresa con superficies, no con sombras: ver rampa más abajo.
   - Toda superficie sobre otra lleva **borde de 1 px** (`border-(--color-border-subtle)`).
     No separar paneles solo con `shadow-*`, ni usar bordes de 2 px+.
3. **Prohibido añadir enlaces a Google Fonts o CDNs externos (entorno LAN offline).**
   - Sin `<link href="https://fonts.googleapis.com/...">`, sin `@import url(http...)`,
     sin scripts/estilos/iconos servidos por jsdelivr, unpkg, cdnjs, etc.
   - Tipografías del token set `Type` (Inter, Instrument Serif, IBM Plex Mono) → alojar
     como `.woff2` propios en `frontend/public/fonts/` y declarar `@font-face` en `styles.css`.
   - Iconos: SVG en línea o fuente autocargada; nunca el CDN de Material Symbols.

## Mapeo Penpot → CSS

Los nombres de tokens Penpot (punto) se traducen a custom properties CSS (guion) sin
renombrar: `grade.excelente.bg` → `--grade-excelente-bg`, `color.surface.card` →
`--color-surface-card`. Los sets `Primitives` y `Type` son de definición: los componentes
**nunca** consumen tokens `primitive.*` directamente, solo `Semantic`, `Academic` y `Type`.

| Uso | Token Penpot | Variable CSS |
|-----|--------------|--------------|
| Fondo de página | `color.canvas` | `--color-canvas` |
| Tarjeta / panel | `color.surface.card` | `--color-surface-card` |
| Superficie elevada (header, menú) | `color.surface.raised` | `--color-surface-raised` |
| Superficie hundida (inputs, activo) | `color.surface.sunken` | `--color-surface-sunken` |
| Overlay / diálogo | `color.surface.overlay` | `--color-surface-overlay` |
| Borde normal | `color.border.subtle` | `--color-border-subtle` |
| Borde de énfasis | `color.border.strong` | `--color-border-strong` |
| Texto principal | `color.text.primary` | `--color-text-primary` |
| Texto secundario | `color.text.muted` | `--color-text-muted` |
| Botón primario | `color.accent.solid` / `.hover` / `.onSolid` | `--color-accent-solid` / `-hover` / `-on-solid` |
| Enlaces | `color.accent.text` | `--color-accent-text` |
| Foco de teclado | `color.focus.ring` | `--color-focus-ring` |
| Éxito / aviso / error / info | `color.status.*` | `--color-status-*` |
| Velo de modal | `color.scrim` | `--color-scrim` |

Al actualizar tokens: leer el catálogo con `penpotUtils.tokenOverview()` /
`penpotUtils.findTokenByName()`, exportar el CSS de Penpot y reemplazar solo los bloques
de definición en `frontend/src/styles.css`. No editar valores a mano.

## Modo oscuro grafito

El tema `Dark` (grupo `Color scheme`) activa los sets `Semantic Dark` + `Academic Dark` sobre
`Primitives`. En la app, el cambio de tema se hace sustituyendo los valores de los tokens
semánticos (`@media (prefers-color-scheme: dark)` / clase `.dark`), nunca dispersando
utilidades `dark:` con colores literales.

Rampa de superficies (de atrás hacia delante), todos tokens `primitive.graphite.*`:

| Nivel | Token | Hex | Variable de destino |
|-------|-------|-----|---------------------|
| Hundido | `primitive.graphite.sunken` | `#12161F` | `--color-surface-sunken` |
| Canvas | `primitive.graphite.canvas` | `#171C26` | `--color-canvas` |
| Tarjeta | `primitive.graphite.card` | `#1F2633` | `--color-surface-card` |
| Elevado | `primitive.graphite.raised` | `#283142` | `--color-surface-raised` |
| Overlay | `primitive.graphite.overlay` | `#323D52` | `--color-surface-overlay` |

Bordes: `subtle` `#313A4B`, `strong` `#6A768B`. Texto: `ink` `#E1E5EA`, `inkMuted` `#A8B1C0`.
El acento oscuro usa `primitive.brand.solidDark` / `textDark` (no los hex del tema claro).

```html
<!-- Bien: superficie elevada, borde de 1 px, tokens semánticos -->
<header class="bg-(--color-surface-raised) border-b border-(--color-border-subtle) text-(--color-text-primary)">
<!-- Mal -->
<header class="bg-[#283142] border-b-2 border-[#313A4B] text-white">
```

## Badges E/B/R/A (y literales A–E)

**No confundir dos escalas que se parecen y significan lo contrario:**

- **EBRA** = nota cualitativa de indicador en Primaria. Va de mejor a peor:
  `E` Excelente → `B` Bien → `R` Regular → `A` Aceptable.
  Tokens: `grade.excelente.*`, `grade.bien.*`, `grade.regular.*`, `grade.aceptable.*`.
- **Literal final A–E** = consolidación anual / definitiva. Va de mejor a peor:
  `A, B, C, D, E`. Tokens: `final.A.*` … `final.E.*`.

El backend expone ambos (`QualitativeEbra` y el literal calculado en `services/grading/calc.rs`);
el frontend debe elegir la familia de tokens según el campo, no por la letra.

Todo badge lleva tres tokens: `bg`, `fg` y `border` (1 px), del tema claro u oscuro vigente:

```html
<span
  class="inline-flex items-center rounded-full border px-2 py-0.5 text-xs font-semibold
         border-(--grade-excelente-border) bg-(--grade-excelente-bg) text-(--grade-excelente-fg)">
  E
</span>
```

- La letra siempre visible: el color **no** es el único portador del significado (accesibilidad).
- El mismo patrón aplica a `status.draft|published|closed|cancelled.*`,
  `progress.initiated|in_progress|consolidated.*` y `quant.pass|attention|fail.*`.
- Nunca `bg-green-100 text-green-800` ni `bg-emerald-500/20` para una nota EBRA: esos colores
  no pertenecen al sistema y rompen el tema oscuro.

## Verificación rápida (definition of done)

Antes de dar por terminado un cambio de estilos:

```bash
# No debe haber colores literales fuera del archivo de tokens
grep -RInE '#[0-9A-Fa-f]{3,8}|oklch\(' frontend/src --include='*.html' --include='*.ts' --include='*.scss' \
  | grep -v 'src/styles.css'

# No debe haber recursos externos en el shell
grep -RInE 'https?://' frontend/src/index.html frontend/src/styles.css
```

Ambos comandos deben salir vacíos. Además: `pnpm build` y `pnpm test` en `frontend/`.

## Deuda conocida (no introducir más)

`frontend/src/index.html` arrastra tres `<link>` a Google Fonts (Inter, Instrument Serif y
Material Symbols Outlined). Son deuda previa a esta skill: no añadir nuevos enlaces y,
al tocar `index.html`, migrarlos a `@font-face` con archivos locales. La fuente Display del
token set es `Instrument Serif` y la numérica `IBM Plex Mono`; los boletines Typst del backend
ya embeben Carlito y no deben descargarse de ningún CDN.
