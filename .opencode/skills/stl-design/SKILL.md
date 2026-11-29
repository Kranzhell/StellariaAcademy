---
name: stl-design
description: Contrato visual de Stellaria Academy — Tailwind CSS v4 CSS-first, tokens --stl-*, badges EBRA, tipografía Inter autohospedada y regla 100 % offline en LAN. Usar al modificar estilos, temas, badges, accesibilidad o al editar tokens en Penpot MCP. Complementa a angular-vitest.
---

# Sistema visual `stl-*` (Tailwind v4)

## Fuente de verdad

- **Penpot**: archivo conectado por MCP, página `00 · Design Tokens`. Penpot
  manda; `frontend/src/styles.css` es su espejo 1:1.
- **Código**: `frontend/src/styles.css` (definición única de tokens) y
  `frontend/src/app/shared/` (componentes). Ningún componente inventa colores.
- Documentación de referencia: `docs/design-system.md`.

Stack: Tailwind CSS **4.3.3**, PostCSS 8.5, Angular CLI 22.2. Sin Angular
Material ni librerías de iconos.

## Tailwind v4 CSS-first

`styles.css` es el entry point global:

```css
@import "tailwindcss";

@source "./src/**/*.html";
@source "./src/**/*.ts";

@theme {
  --font-sans: "Inter", system-ui, ...;
  --font-numeric: "Inter", system-ui, sans-serif;
  --radius-md: 8px;
  --shadow-md: 0 4px 6px rgb(10 13 18 / 0.07), ...;
}
```

Los `@source` son obligatorios: Tailwind v4 con Angular CLI 22 **no
autodescubre** los templates HTML ni los `.ts`; sin esas líneas las utilities
de las features no se incluyen en el CSS compilado. Mantenerlos sincronizados
si se añade un subdirectorio.

Los alias legacy `--color-*` viven solo en el bloque de compatibilidad de
`styles.css` (≈líneas 151–169). El contrato canónico es `--stl-*`: en
componentes se usa `var(--stl-token)` o la utilidad
`bg-(--stl-card)`, `text-(--stl-ink)`.

## Tokens semánticos

Los seis Token Sets cerrados en Penpot son Primitives, Semantic, Semantic Dark,
Academic, Academic Dark y Type. Los espejos más usados:

| Token CSS | Claro | Oscuro |
|---|---|---|
| `--stl-canvas` | `#F5F7F9` | `#171C26` |
| `--stl-card` | `#FFFFFF` | `#1F2633` |
| `--stl-raised` | `#FFFFFF` | `#283142` |
| `--stl-overlay` | `#FFFFFF` | `#323D52` |
| `--stl-sunken` | `#EEF0F4` | `#12161F` |
| `--stl-border-subtle` | `#DFE1E5` | `#313A4B` |
| `--stl-border-strong` | `#868E9C` | `#6A768B` |
| `--stl-ink` | `#181B1F` | `#E1E5EA` |
| `--stl-ink-muted` | `#51555C` | `#A8B1C0` |
| `--stl-accent-solid` | `#2A5FB7` | `#3B72CE` |
| `--stl-accent-hover` | `#1D4A93` | `#4D82DA` |
| `--stl-focus-ring` | `#3D77D7` | `#7AA9FA` |
| `--stl-success` | `#197037` | `#7CE0A3` |
| `--stl-warning` | `#874E00` | `#F7C972` |
| `--stl-danger` | `#A92227` | `#FFA8A8` |
| `--stl-info` | `#02629C` | `#7CC4FA` |

Reglas:

1. **Cero hex/OKLCH sueltos fuera de `styles.css`**. Si falta un token, se
   añade primero en Penpot y luego se espeja en el CSS.
2. **Tema oscuro por tokens**, no por clases de color duplicadas: conmutar el
   conjunto semántico oscuro en el `<html>` es suficiente.
3. **Un solo sistema de iconos**: `<stl-icon>`, SVG inline desde
   `shared/icon/icon.registry.ts`. Prohibido `material-symbols`, iconos remotos
   y `innerHTML`.

## Badges EBRA y progreso

- Clase base `.stl-badge`: relleno *tinted* + borde 1 px; usa tres variables
  (fondo, texto y borde) por variante.
- **19 badges**: EBRA (`grade-excelente`, `grade-bien`, `grade-satisfactorio`,
  `grade-en-inicio`, etc.) y progreso descriptivo de Preescolar.
- El único productor de las clases es
  `features/grading/utils/grading-presentation.ts`
  (`stl-badge stl-badge--${key}`). No se usan tonos ni clases ad hoc en los
  templates; el orden es `E → B → R → A`.
- `.stl-switch`, `.stl-section-tabs` y el resto de utilidades del sistema se
  definen en `styles.css`, nunca en un componente suelto.

## Regla 100 % offline (LAN)

- **Inter variable** es la única fuente: un `woff2` autohospedado en
  `frontend/public/fonts/`, `@font-face { font-display: swap }`. Sin Google
  Fonts, CDN ni fuentes display.
- `frontend/public/theme-init.js` aplica el tema antes del primer pintado
  (anti-FOUC) leyendo la preferencia guardada.
- Sin peticiones a dominios externos: todo lo que ve el usuario sale del bundle
  servido por el mismo binario Loco (SPA + API en el mismo origen; en
  producción CORS está desactivado).

## Checklist compacto de accesibilidad (WCAG 2.2)

- Todo control tiene etiqueta asociada (`label for` / `aria-label`) y `id`
  único; `stl-*` exponen `inputId`.
- Navegación por teclado completa: Tab, Esc, Enter y flechas en calendarios;
  foco visible con `--stl-focus-ring` (nunca `outline: none` sin sustituto).
- Diálogos (`<dialog>.showModal()`): focus trap, ESC y cierre por backdrop;
  `aria-modal` correcto.
- `aria-current="page"` en la pestaña activa de `stl-section-tabs`; estados
  `aria-invalid` / `aria-describedby` en campos con error.
- Contraste AA para texto normal y AA large para encabezados; verificar también
  el tema oscuro.
- Tablas con encabezados `<th scope>` y ordenación anunciada; badges con texto,
  nunca solo color.
- `prefers-reduced-motion` respetado en animaciones y marquesinas.
- Sin `innerHTML` con contenido de usuario; SVG decorativo con `aria-hidden`.

## Penpot MCP (opcional)

Solo cuando se vaya a **escribir** en Penpot, no para consumir tokens:

1. La página `00 · Design Tokens` manda: no tocar Angular hasta aprobar el
   lienzo visualmente.
2. En Penpot el punto es jerarquía: no coexistir `color.accent` y
   `color.accent.hover`; usar nombres hermanos para evitar colisiones.
3. Los themes activan **sets**, no valores dentro de un token: un set por
   variante de valor.
4. Evitar contenedores colapsados y textos solapados; verificar el canvas antes
   de cerrar la sesión MCP.

## Antipatrones

Hex en componentes, alias `--color-*` en código nuevo, `(click)` sin role de
botón, `outline: none`, fuentes o iconos remotos, badges pintados a mano y
copiar el CSS de Penpot sin el token correspondiente.
