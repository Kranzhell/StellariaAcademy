---
name: stl-design
description: Contrato visual de Stellaria Academy — Tailwind CSS v4 CSS-first, tokens --stl-*, dupla tipográfica local Plus Jakarta Sans + Inter, badges EBRA y regla 100 % offline en LAN. Usar al modificar estilos, temas, badges, accesibilidad o al editar tokens en Penpot MCP. Complementa a angular-vitest.
---

# Sistema visual `stl-*` (Tailwind v4)

## Fuente de verdad

- **Penpot**: archivo conectado por MCP, página `00 · Design Tokens`. Penpot
  manda en la decisión de tokens; `frontend/src/styles.css` es su espejo
  ejecutable y la única definición de color en código.
- **Código**: `frontend/src/styles.css` (tokens y clases base) y
  `frontend/src/app/shared/` (componentes). Ningún componente inventa colores.
- Documentación de referencia: `docs/design-system.md` (contrato «Estelar y
  sobrio», vigente en Fases 1–4).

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
  --font-display: "Plus Jakarta Sans", var(--font-sans);
  --font-numeric: "Inter", system-ui, sans-serif;
  --radius-md: 8px;
  --shadow-md: 0 4px 6px rgb(10 13 18 / 0.07), ...;
}
```

Los `@source` son obligatorios: Tailwind v4 con Angular CLI 22 **no
autodescubre** los templates HTML ni los `.ts`; sin esas líneas las utilities
de las features no se incluyen en el CSS compilado. Mantenerlos sincronizados
si se añade un subdirectorio.

No quedan alias legacy `--color-*` en código: el contrato canónico es `--stl-*`.
En componentes se usa `var(--stl-token)` o la utilidad
`bg-(--stl-card)`, `text-(--stl-ink)`.

## Tokens semánticos

Los seis Token Sets cerrados en Penpot son Primitives, Semantic, Semantic Dark,
Academic, Academic Dark y Type. Espejos vigentes:

| Token CSS | Claro | Oscuro |
|---|---|---|
| `--stl-canvas` | `#F6F7FB` | `#0E1320` |
| `--stl-card` | `#FFFFFF` | `#151C2E` |
| `--stl-raised` | `#FFFFFF` | `#1D263D` |
| `--stl-overlay` | `#FFFFFF` | `#24304D` |
| `--stl-sunken` | `#EEF1F7` | `#0A0F1A` |
| `--stl-border-subtle` | `#E2E6EF` | `#242E45` |
| `--stl-border-strong` | `#8A93A8` | `#536282` |
| `--stl-ink` | `#121726` | `#E8ECF4` |
| `--stl-ink-muted` | `#525B70` | `#99A5BD` |
| `--stl-accent-solid` | `#2B3D8F` | `#4E67D6` |
| `--stl-accent-hover` | `#1E2C6E` | `#627BE8` |
| `--stl-accent-on` | `#FFFFFF` | `#FFFFFF` |
| `--stl-accent-text` | `#2B3D8F` | `#8EA4FF` |
| `--stl-focus-ring` | `#4E67D6` | `#7C96F5` |
| `--stl-star` | `#B6862C` | `#E2B75B` |
| `--stl-brand-bg` | `#EEF2FA` | `#11182B` |
| `--stl-brand-bg-deep` | `#E2E9F7` | `#0B101D` |
| `--stl-brand-ink` | `#121726` | `#EDF1FA` |
| `--stl-brand-muted` | `#4C5770` | `#8E9CB8` |
| `--stl-brand-border` | `#D5DDF0` | `rgba(142, 164, 255, 0.16)` |
| `--stl-brand-emblem` | `var(--stl-accent-solid)` | `var(--stl-star)` |
| `--stl-success` | `#197037` | `#7CE0A3` |
| `--stl-warning` | `#874E00` | `#F7C972` |
| `--stl-danger` | `#A92227` | `#FFA8A8` |
| `--stl-info` | `#02629C` | `#7CC4FA` |

La paleta azul anterior está retirada; no se reproduce aquí. El tema se aplica
con `data-theme` en `<html>`; `--stl-topbar-height` es **56 px** y el sidebar va
de **240 px** a **64 px** en rail.

Reglas:

1. **Cero hex/OKLCH sueltos fuera de `styles.css`**. Si falta un token, se
   añade primero en Penpot y luego se espeja en el CSS. Para superficies
   tintadas usa `color-mix(in srgb, …)` con tokens.
2. **Tema oscuro por tokens**, no por clases de color duplicadas: conmutar el
   conjunto semántico oscuro en el `<html>` es suficiente.
3. **Un solo sistema de iconos**: `<stl-icon>`, SVG inline desde
   `shared/icon/icon.registry.ts`. Prohibido `material-symbols`, iconos remotos
   y `innerHTML`.

## Tipografía (100 % offline)

- **Plus Jakarta Sans** variable 500–800: `--font-display` para títulos,
  wordmark y cifras KPI.
- **Inter** variable 300–700: `--font-sans` para cuerpo/controles y
  `--font-numeric` + `tabular-nums` para códigos, cédulas, fechas y cifras.
- Dos `.woff2` autohospedados en `frontend/public/fonts/`, precargados en
  `index.html`, `font-display: swap`. Sin Google Fonts, CDN, Instrument Serif
  ni IBM Plex Mono.

## Badges EBRA y progreso

- Clase base `.stl-badge`: relleno *tinted* + borde 1 px; usa tres variables
  `--badge-<clave>-{bg,fg,border}` por variante y tema.
- **19 badges**: `grade-excelente|bien|regular|aceptable`,
  `final-a|b|c|d|e`, `progress-initiated|in_progress|consolidated`,
  `status-draft|published|cancelled|closed`, `quant-pass|attention|fail`.
- El único productor de las clases es
  `features/grading/utils/grading-presentation.ts`
  (`stl-badge stl-badge--${key}`); el orden es `E → B → R → A`.
- La barra resumen de la Planilla usa `.stl-summary-pill--e|b|r|a` con las
  variables `--badge-grade-*`, **nunca** `.stl-badge--grade-*` fuera de la
  matriz: los specs consultan esos badges dentro de la planilla.
- `.stl-switch` y el resto de utilidades del sistema se definen en
  `styles.css`, nunca en un componente suelto. No existe `stl-section-tabs`.

## Patrones vigentes (referencia rápida)

- **Login**: split 44/56; `.stl-login__brand` usa tokens `--stl-brand-*` en
  claro y oscuro con contraste AA, emblema gobernado por
  `--stl-brand-emblem`; `stl-theme-toggle` y la instancia móvil de
  `stl-identity-brand` viven en `.stl-login__form`; autofill neutralizado; copy
  solo institucional.
- **Shell**: topbar 56 px translúcida, breadcrumb con punto `--stl-star` por
  `::before`, píldoras de navegación con `--stl-accent-text`, rail 64 px sin
  textos cortados y wordmark compacto de 32×32.
- **Dashboard / Panel Docente**: tarjeta del año activo con track de lapsos,
  KPIs bento con `--font-display` + `tabular-nums`, contenedores de ícono
  tintados; solo datos reales de los servicios actuales.
- **Planilla**: cabecera fija, conmutador `.stl-gradebook--compact` y resumen
  en memoria sobre `grades()` vigentes, sin endpoints nuevos.
- **Tablas**: clase base `.stl-table` en `@layer base`; conservar
  `whitespace-nowrap`/`tabular-nums` donde los specs lo exigen.

## Regla 100 % offline (LAN)

- El bundle solo sirve los dos `.woff2` locales y los SVG del registro de
  iconos. Sin peticiones a dominios externos: SPA y API comparten origen en
  producción (CORS desactivado).
- `frontend/public/theme-init.js` aplica el tema antes del primer pintado
  (anti-FOUC) leyendo la preferencia guardada; debe permanecer sincronizado con
  `ThemeService` y el `<meta name="theme-color">`.

## Checklist compacto de accesibilidad (WCAG 2.2)

- Todo control tiene etiqueta asociada (`label for` / `aria-label`) y `id`
  único; `stl-*` exponen `inputId`.
- Navegación por teclado completa: Tab, Esc, Enter y flechas en calendarios y
  en el menú de celdas; foco visible con `--stl-focus-ring` (nunca
  `outline: none` sin sustituto).
- Diálogos (`<dialog>.showModal()`): focus trap, ESC y cierre por backdrop;
  `aria-modal` correcto.
- `aria-current="page"` en el enlace activo de navegación; estados
  `aria-invalid` / `aria-describedby` en campos con error.
- Contraste AA para texto normal y AA large para encabezados; verificar también
  el tema oscuro y los badges.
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

Hex en componentes; alias `--color-*` en código nuevo; paleta anterior o
topbar desalineada con `--stl-topbar-height`; fuentes/CDN externos; Instrument
Serif o IBM Plex Mono; `stl-section-tabs`; reutilizar `.stl-badge--grade-*` en
resúmenes;
`(click)` sin role de botón; `outline: none`; copiar CSS de Penpot sin su token;
y copy que mencione tecnologías del stack o licencias.
