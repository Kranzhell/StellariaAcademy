# Design System de Stellaria Academy

Contrato visual canónico del frontend. La fuente de verdad en Penpot es la
página `00 · Design Tokens`; su espejo ejecutable y definitivo en código es
`frontend/src/styles.css`. Este documento describe la proyección vigente
«Estelar y sobrio» (Fases 1–3) a CSS, tipografía, iconos, tema, movimiento y
patrones de pantalla. Ningún valor debe inventarse en el código: si falta un
token, se propone primero en Penpot y luego se espeja en `styles.css`.

## 1. Principios

- **100 % offline en LAN**: cero peticiones a dominios externos. Las dos
  tipografías y los iconos se sirven desde el mismo binario que la SPA.
- **Claro y oscuro son igual de protagonistas**: el tema oscuro es un conjunto
  semántico completo (`data-theme="dark"`), no una inversión de colores.
- **Un solo sistema de iconos**: `<stl-icon>`, SVG inline de trazo único. No se
  usan ligaturas de fuentes ni `innerHTML`.
- **Contraste**: `border.strong` ≥ 3,0:1 en entradas; `focus.ring` visible en
  todo elemento interactivo; texto y badges con AA verificado en ambos temas.
- **Cero hex/OKLCH sueltos** fuera de `styles.css`: en componentes solo tokens
  `--stl-*`, `--badge-*` y `color-mix()`.
- **Copy institucional**: la interfaz no menciona tecnologías del stack ni
  licencias; solo vocabulario escolar (año, lapso, matrícula, boletín, curso).

## 2. Tokens semánticos → CSS

Los nombres canónicos usan `--stl-*` para no colisionar con utilidades de
Tailwind v4. No quedan alias `--color-*` en código nuevo ni en los módulos
rediseñados; `styles.css` es la única definición de color.

| Penpot (`Semantic`) | CSS claro | CSS oscuro (`Semantic Dark`) |
|---|---|---|
| `color.canvas` | `--stl-canvas: #F6F7FB` | `#0E1320` |
| `color.surface.card` | `--stl-card: #FFFFFF` | `#151C2E` |
| `color.surface.raised` | `--stl-raised: #FFFFFF` | `#1D263D` |
| `color.surface.overlay` | `--stl-overlay: #FFFFFF` | `#24304D` |
| `color.surface.sunken` | `--stl-sunken: #EEF1F7` | `#0A0F1A` |
| `color.border.subtle` | `--stl-border-subtle: #E2E6EF` | `#242E45` |
| `color.border.strong` | `--stl-border-strong: #8A93A8` | `#536282` |
| `color.text.primary` | `--stl-ink: #121726` | `#E8ECF4` |
| `color.text.muted` | `--stl-ink-muted: #525B70` | `#99A5BD` |
| `color.accent.solid` | `--stl-accent-solid: #2B3D8F` | `#4E67D6` |
| `color.accent.hover` | `--stl-accent-hover: #1E2C6E` | `#627BE8` |
| `color.accent.onSolid` | `--stl-accent-on: #FFFFFF` | `#FFFFFF` |
| `color.accent.text` | `--stl-accent-text: #2B3D8F` | `#8EA4FF` |
| `color.focus.ring` | `--stl-focus-ring: #4E67D6` | `#7C96F5` |
| `color.status.success` | `--stl-success: #197037` | `#7CE0A3` |
| `color.status.warning` | `--stl-warning: #874E00` | `#F7C972` |
| `color.status.danger` | `--stl-danger: #A92227` | `#FFA8A8` |
| `color.status.info` | `--stl-info: #02629C` | `#7CC4FA` |
| `color.status.dangerSolid` | `--stl-danger-solid: #A92227` | `#D4383D` |
| `color.scrim` | `--stl-scrim: #0C112057` | `#04070E9E` |
| `color.info.background` | `--stl-info-bg: #EAF1FD` | `#152741` |
| `color.info.border` | `--stl-info-border: #C6D8F7` | `#2E4B7D` |
| `color.danger.background` | `--stl-danger-bg: #FDEDED` | `#341A20` |
| `color.danger.border` | `--stl-danger-border-token: #F2C6C8` | `#6B3038` |

### Tokens de identidad «Estelar»

| Token | Claro | Oscuro |
|---|---|---|
| `--stl-star` | `#B6862C` | `#E2B75B` |
| `--stl-brand-bg` | `#EEF2FA` | `#11182B` |
| `--stl-brand-bg-deep` | `#E2E9F7` | `#0B101D` |
| `--stl-brand-ink` | `#121726` | `#EDF1FA` |
| `--stl-brand-muted` | `#4C5770` | `#8E9CB8` |
| `--stl-brand-border` | `#D5DDF0` | `rgba(142, 164, 255, 0.16)` |
| `--stl-brand-emblem` | `var(--stl-accent-solid)` | `var(--stl-star)` |

El emblema de respaldo de `stl-identity-brand` consume `--stl-brand-emblem`
para mantener AA dentro del panel de marca en ambos temas. Las superficies
tintadas se construyen con `color-mix(in srgb, …)` sobre estos tokens; nunca
con hex arbitrarios.

El selector de tema aplica `data-theme="light|dark"` en `<html>`; los bloques
`:root` y `:root[data-theme="dark"]` de `styles.css` contienen la tabla
completa. El `<meta name="theme-color">` se sincroniza en `ThemeService`,
`index.html` y `theme-init.js` (`#F6F7FB` claro / `#0E1320` oscuro).

## 3. Badges académicos (19)

Los 18 tokens de `Academic` / `Academic Dark` más el par
`status.draft`/`status.closed` forman el registro. Cada badge es **tinted +
borde de 1 px** (clase base `.stl-badge`) y usa tres variables
`--badge-<clave>-{bg,fg,border}` por tema.

| Grupo | Claves | Uso |
|---|---|---|
| Notas EBRA | `grade-excelente`, `grade-bien`, `grade-regular`, `grade-aceptable` | **Orden estricto `E → B → R → A`** |
| Literal anual | `final-a`, `final-b`, `final-c`, `final-d`, `final-e` | Resultado anual de Primaria |
| Progreso | `progress-initiated`, `progress-in_progress`, `progress-consolidated` | Preescolar |
| Estado de evaluación | `status-draft`, `status-published`, `status-closed`, `status-cancelled` | «Borrador» ≠ «Cerrada»: gris `tint.draft` vs. slate `tint.closed` |
| Cuantitativo | `quant-pass`, `quant-attention`, `quant-fail` | 1–20 y estados anuales |

`features/grading/utils/grading-presentation.ts` es el único productor de
`stl-badge stl-badge--<clave>`. **Regla vigente:** las píldoras de la barra
resumen de la Planilla usan clases propias `.stl-summary-pill--e|b|r|a` con
las variables `--badge-grade-*`, pero **no reutilizan** `.stl-badge--grade-*`
ni `.stl-badge--progress-*` fuera de la matriz; así los specs que consultan
badges dentro de la planilla siguen siendo deterministas.

## 4. Tipografía

Dupla local 100 % offline, ambas en `frontend/public/fonts/` y precargadas en
`frontend/src/index.html`:

- **Plus Jakarta Sans** variable (`woff2`, 500–800, ~27 KB):
  `--font-display`. Se usa en títulos H1/H2, wordmark, cifras KPI y encabezados
  de sección. `font-display: swap`.
- **Inter** variable (`woff2`, 300–700, ~48 KB): `--font-sans` para cuerpo,
  controles y texto de datos; `--font-numeric` con
  `font-variant-numeric: tabular-nums lining-nums` (utility `tabular-nums`)
  para códigos, cédulas, fechas y cifras. `font-display: swap`.

Instrument Serif e IBM Plex Mono **no existen** en el bundle; no se usan
Google Fonts, CDN ni fuentes remotas. En `@theme`:
`--font-display: "Plus Jakarta Sans", var(--font-sans);`.

## 5. Iconos

`frontend/src/app/shared/icon/`:

- `icon.registry.ts`: `ICON_PATHS` es `Record<IconName, readonly string[]>`;
  cada valor es la lista de trazos `d` de los `<path>` (viewBox 24×24,
  `fill="none"`, `stroke="currentColor"`, `stroke-width="1.8"`).
- `icon.component.ts`: render nativo con `@for` y `<svg:path [attr.d]="d" />`.
  **Prohibido** `innerHTML` y `DomSanitizer`. `aria-hidden="true"` por defecto;
  el tamaño lo gobierna el `class` del consumidor.
- Para añadir un icono: dibujar el trazo en Penpot, añadir la entrada al
  registro con el mismo nombre y usarlo como `<stl-icon name="…" />`.

## 6. Tema (Claro / Oscuro / Sistema)

- `ThemeService` (`core/theme/`) mantiene `preference` y `resolved` como
  Signals, persiste en `localStorage['stl-theme']`, observa
  `prefers-color-scheme` cuando la preferencia es `system` y actualiza
  `data-theme`, `color-scheme` y `<meta name="theme-color">`.
- `theme-init.js` aplica lo mismo antes del primer pintado (anti-FOUC);
  ambos deben permanecer sincronizados.
- `stl-theme-toggle`: segmentado compacto `Claro / Oscuro / Sistema` (32 px,
  radio 9 px, opción activa con `--shadow-sm`) en escritorio; botón compacto en
  móvil. En `/identity/login` vive arriba a la derecha del panel del
  formulario, nunca en el panel de marca.

## 7. Movimiento

Duraciones `--duration-fast|base|slow` y curvas `--ease-*`. El bloque global
`@media (prefers-reduced-motion: reduce)` neutraliza animaciones, transiciones
y `scroll-behavior`. No se usan anillos giratorios ni fondos de estrellas.

## 8. Contrato de controles

- Inputs: `.stl-field-input` (48 px de alto, fuente 16 px, `border.strong`,
  `focus-visible` con `focus.ring`, `aria-invalid` con borde `dangerSolid`).
  En Login se neutraliza el autofill del navegador con
  `box-shadow: 0 0 0 1000px var(--stl-card) inset` y
  `-webkit-text-fill-color: var(--stl-ink)`.
- Botones primarios: `accent.solid` + `accent.on`; secundarios: `surface.card`
  con `border.strong`. Estado de carga: `stl-spinner` + `aria-busy`, botón
  deshabilitado **solo** por `loading()`, nunca por `form.invalid`.
- Avisos: `stl-alert` con `danger` (LAN/5xx, con **Reintentar**), `info` y
  `success`. Errores de validación junto al campo con `aria-describedby`.
- Los estados de error LAN usan el mensaje actionnable: «No se pudo conectar
  con el servidor del colegio. Revisa la red local e inténtalo de nuevo.»

## 9. Contexto público de identidad

`GET /api/v1/auth/public-context` expone `initialized`, `setup_available`
(`!initialized && bootstrap_enabled`), `smtp_configured`, `school_name`,
`logo_etag` y `logo_url`. El escudo se sirve por `GET /api/v1/auth/public-logo`
con ETag y `Cache-Control` público; el endpoint autenticado de
`school-profile` permanece intacto. `stl-identity-brand` muestra el nombre y
escudo reales del plantel, con fallback SVG gobernado por
`--stl-brand-emblem`.

## 10. Directorio y Altas

- `<stl-person-lookup>` (`shared/person-lookup/`) busca por cédula V/E/P.
  Documento **opcional**; con menos de 4 caracteres no consulta. Cuatro
  estados: **Buscando en LAN**, **Persona encontrada**, **No registrada aún** y
  **Error de conexión LAN** (con *Reintentar*). En contexto `guardian`, un
  perfil existente se reutiliza por `guardian_id`.
- Las altas viven en vistas dedicadas (`/directory/students/new`,
  `/directory/employees/new`), contenedor centrado de ~760 px, sin drawers;
  el stepper es `stl-wizard-steps` (presentacional).
- Switches: `<button type="button" role="switch" [attr.aria-checked]>` con la
  clase `.stl-switch` (44×26 px, fondo `sunken` / `accent.solid`, knob
  `ink-muted` / `accent.on`, foco con `focus.ring`).
- Cédulas y códigos `EST-####` usan `--font-numeric` + `tabular-nums`.
- Los listados consultan `?q=` en servidor (debounce 300 ms), nunca filtran
  sobre los 100 primeros registros; el filtro `enrollment_status`
  (`enrolled`/`unenrolled`) se resuelve contra el año activo.
- La pill «Personas» no existe en la UI: `/directory/people` queda como API
  legacy sin uso en el frontend.

## 11. Patrones estructurales vigentes (Fases 1–3)

### Login

- Split **44/56** en escritorio; una columna en móvil.
- `.stl-login__brand` remapea localmente `--stl-ink` a `--stl-brand-ink` y
  `--stl-ink-muted` a `--stl-brand-muted`, y usa `--stl-brand-bg`,
  `--stl-brand-bg-deep`, `--stl-star` y `--stl-brand-border` en degradados y
  órbitas por `color-mix()`. En oscuro el panel es cielo nocturno; en claro,
  superficie tintada clara. El contraste del SVG de respaldo se resuelve con
  `--stl-brand-emblem`.
- La instancia móvil de `stl-identity-brand` vive en `.stl-login__form` y
  conserva los tokens normales del tema activo; `stl-theme-toggle` también está
  en el panel del formulario.
- Copy estrictamente institucional; cero tecnologías ni licencias.

### Shell

- Topbar de **56 px** gobernada por `--stl-topbar-height` (la misma variable
  alinea cabecera de sidebar y drawer). Fondo translúcido con
  `color-mix(in srgb, var(--stl-card) 92%, transparent)` + `blur(8px)`.
- Sidebar **240 px** expandido ↔ **64 px** rail (`stl-sidebar-collapsed`). Los
  ítems son píldoras de 36 px, radio 9 px, hover con `color-mix()` de
  `--stl-ink`; el activo usa fondo `color-mix(accent.solid 10%, card)`, borde
  sutil, texto `--stl-accent-text` e indicador vertical de 3 px con
  `--stl-accent-solid`.
- En rail: enlaces cuadrados 40×40 centrados, sin texto ni chevrons, divisor
  horizontal de 24 px entre grupos, sin barra vertical del activo y
  `stl-wordmark` compacto con emblema de 32×32 (`--font-display` para el
  nombre completo en modo expandido).
- Breadcrumb con punto decorativo `--stl-star` de 6×6 vía `::before` (puro CSS,
  sin nodos de texto); divisor vertical entre tema y perfil;
  `stl-profile-button` como píldora sobria con avatar de 28×28.
- Drawer móvil con `cdkTrapFocus`, cierre por `Escape`/scrim y `NavigationEnd`;
  replica las mismas píldoras y micro-secciones.

### Dashboard y Panel Docente

- `home`: tarjeta protagonista del año escolar activo con acento estelar, badge
  `Vigente`, enlace *Gestionar* y un track de 3 lapsos (`is_open` →
  `status-published`, resto `status-closed`). Los KPIs del resumen general usan
  `--font-display` + `tabular-nums` en bento de 2/4 columnas.
- `teacher-panel`: tarjeta de curso/especialidad/rol de apoyo y tarjetas de
  materias con contenedor de ícono de 36×36, radio 10 px, fondo
  `color-mix(in srgb, var(--stl-accent-solid) 10%, var(--stl-card))` e ícono
  `--stl-accent-text`. Toda la información procede de `my-scope` y de
  `enrolled_count` de `/courses`; no se inventan métricas ni porcentajes.
- Los accesos directos se filtran por permisos reales; el saludo usa el nombre
  del perfil con fallback al alias de la sesión.

### Planilla EBRA

- Barra de contexto compacta con selectores de curso/materia/lapso, badge de
  estado y acción *+ Nuevo indicador*; separación clara respecto de la matriz.
- Matriz `fullBleed`: cabecera `position: sticky; top: 0` con fondo
  `var(--stl-sunken)` y borde inferior nítido, hover sutil por fila, columnas
  sticky y `tabular-nums` en contadores.
- Conmutador local **Cómoda / Compacta** aplica `.stl-gradebook--compact` sobre
  el raíz y solo ajusta el padding de `th`/`td`; no cambia datos ni filtros.
- Barra resumen inferior calculada **en memoria** sobre `grades()` vigentes
  (`!voided_at`): en EBRA muestra `E/B/R/A` con `.stl-summary-pill--*`; en
  régimen descriptivo muestra conteos de progreso. Etiquetas de una sola letra
  para no colisionar con textos asertados por los specs.
- `<stl-grade-cell-menu>` mantiene CDK Overlay, `role="listbox"/"option"`,
  flechas/Enter/Escape con retorno de foco, `.stl-cell-menu-divider`,
  `.stl-cell-error` y `.stl-cell-retry`. Foco visible con `--stl-focus-ring`.

### Tablas y listados

- Clase base `.stl-table` definida en `@layer base` de `styles.css`: cabecera
  `sunken` en mayúsculas suaves, `tabular-nums`, hover sutil de fila y celdas
  con borde inferior. Se adopta en Matrículas, Estudiantes, Empleados, Años
  escolares, Auditoría y Usuarios dentro de contenedores tarjeta
  (`--stl-card`, borde `--stl-border-subtle`, radio 12 px, scroll horizontal).
- Las utilidades asserted por los specs (`whitespace-nowrap`, `tabular-nums`)
  permanecen en las celdas correspondientes: las utilities ganan sobre la
  clase base al estar en capas posteriores.
- Se conservan `<th scope>`, `data-testid`, tarjetas móviles `*-card` y la
  navegación `view-detail` a la ficha; no se introdujo `stl-section-tabs` ni
  drawer de detalle en Matrículas.

## 12. Navegación y permisos

La navegación del Shell se deriva de `navGroupsFor(role, isHomeroom)` y de
permisos reales; no hay ítems fantasma. Docente Guía ve *Mi Curso* y
*Boletines*; el Especialista no. `Mi cuenta` vive solo en el menú de perfil.
`<main>` usa `max-width: 1440px`; `/grading/gradebook` declara
`data: { fullBleed: true }` para la tabla densa.
