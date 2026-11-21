# Design System de Stellaria Academy

Contrato visual canónico del frontend. La fuente de verdad son los **6 Token
Sets cerrados en Penpot** (`Primitives`, `Semantic`, `Semantic Dark`,
`Academic`, `Academic Dark`, `Type`). Este documento describe su proyección a
CSS, tipografía, iconos, tema y movimiento. Ningún valor debe inventarse en el
código: si falta un token, se propone en Penpot primero.

## 1. Principios

- **100 % offline en LAN**: cero peticiones a dominios externos. Ni Google
  Fonts, ni CDNs de iconos, ni fuentes remotas. Todo se sirve desde el mismo
  binario que la SPA.
- **Claro es el protagonista**; el Grafito Oscuro es un tema completo, no una
  inversión de colores.
- **Un solo sistema de iconos**: `<stl-icon>`, SVG inline de trazo único. No
  se usan ligaturas de fuentes ni `innerHTML`.
- **Contraste**: `border.strong` ≥ 3.0:1 en entradas; `focus.ring` visible en
  todo elemento interactivo.
- **Sin jerga interna** en la UI: ni códigos de régimen, ni nombres de
  servicios, ni «personas» como concepto de usuario.

## 2. Tokens semánticos → CSS

Los nombres canónicos usan el prefijo `--stl-*` para no colisionar con las
utilidades generadas por Tailwind v4. Los alias `--color-*` se conservan
únicamente para las features aún no rediseñadas (Shell, Planilla, Directorio).

| Penpot (`Semantic`) | CSS claro | CSS oscuro (`Semantic Dark`) |
|---|---|---|
| `color.canvas` | `--stl-canvas: #F5F7F9` | `#171C26` |
| `color.surface.card` | `--stl-card: #FFFFFF` | `#1F2633` |
| `color.surface.raised` | `--stl-raised: #FFFFFF` | `#283142` |
| `color.surface.overlay` | `--stl-overlay: #FFFFFF` | `#323D52` |
| `color.surface.sunken` | `--stl-sunken: #EEF0F4` | `#12161F` |
| `color.border.subtle` | `--stl-border-subtle: #DFE1E5` | `#313A4B` |
| `color.border.strong` | `--stl-border-strong: #868E9C` | `#6A768B` |
| `color.text.primary` | `--stl-ink: #181B1F` | `#E1E5EA` |
| `color.text.muted` | `--stl-ink-muted: #51555C` | `#A8B1C0` |
| `color.accent.solid` | `--stl-accent-solid: #2A5FB7` | `#3B72CE` |
| `color.accent.hover` | `--stl-accent-hover: #1D4A93` | `#4D82DA` |
| `color.accent.onSolid` | `--stl-accent-on: #FFFFFF` | `#FFFFFF` |
| `color.accent.text` | `--stl-accent-text: #2A5FB7` | `#7AA9FA` |
| `color.focus.ring` | `--stl-focus-ring: #3D77D7` | `#7AA9FA` |
| `color.status.success` | `--stl-success: #197037` | `#7CE0A3` |
| `color.status.warning` | `--stl-warning: #874E00` | `#F7C972` |
| `color.status.danger` | `--stl-danger: #A92227` | `#FFA8A8` |
| `color.status.info` | `--stl-info: #02629C` | `#7CC4FA` |
| `color.status.dangerSolid` | `--stl-danger-solid: #A92227` | `#D4383D` |
| `color.scrim` | `--stl-scrim: #11161F6B` | `#080B12A6` |

El selector de tema aplica `data-theme="light|dark"` en `<html>`; el bloque
`:root[data-theme="dark"]` de `frontend/src/styles.css` contiene la tabla
completa. La paleta `hue 270` (morado) y `--color-accent-warm*` **no existen**.

## 3. Badges académicos (19)

Los 18 tokens de `Academic` / `Academic Dark` más el par
`status.draft`/`status.closed` forman el registro de badges. Cada badge es
**tinted + borde de 1 px** (clase base `.stl-badge`) y usa tres variables
`--badge-<clave>-{bg,fg,border}`.

| Grupo | Claves | Uso |
|---|---|---|
| Notas EBRA | `grade-excelente`, `grade-bien`, `grade-regular`, `grade-aceptable` | **Orden estricto `E → B → R → A`** |
| Literal anual | `final-a`, `final-b`, `final-c`, `final-d`, `final-e` | Resultado anual de Primaria |
| Progreso | `progress-initiated`, `progress-in_progress`, `progress-consolidated` | Preescolar |
| Estado de evaluación | `status-draft`, `status-published`, `status-closed`, `status-cancelled` | **«Borrador» ≠ «Cerrada»**: gris `tint.draft` vs. slate `tint.closed` |
| Cuantitativo | `quant-pass`, `quant-attention`, `quant-fail` | 1–20 y estados anuales |

`frontend/src/app/features/grading/utils/grading-presentation.ts` es el único
lugar que produce las clases `stl-badge stl-badge--<clave>`. No se usan tonos
`bg-brand-*` ni `bg-warning-*` para badges.

## 4. Tipografía

- **Inter** (variable, un único `.woff2` latin, 300–700) es `font.family.sans`.
  Verificado: contiene `áéíóúüñÑ¿¡ºª«»·—…`.
- **No hay fuente display**: Instrument Serif se retiró de todo el frontend,
  incluidos encabezados, wordmark y el lema «Portal académico de Preescolar y
  Primaria». Toda la jerarquía tipográfica se resuelve con Inter
  (`font-sans font-semibold` en los `h1`/`h2`).
- `font.family.numeric` se resuelve con **Inter** +
  `font-variant-numeric: tabular-nums lining-nums` (utility `tabular-nums`).
  **No se incluye IBM Plex Mono**: el bundle no añade una segunda fuente.
- El único `.woff2` vive en `frontend/public/fonts/` y se precarga desde
  `index.html`. Peso total: 48 KB.

## 5. Iconos

`frontend/src/app/shared/icon/`:

- `icon.registry.ts`: `ICON_PATHS` es `Record<IconName, readonly string[]>`;
  cada valor es la lista de trazos `d` de los `<path>` del icono (viewBox
  24×24, `fill="none"`, `stroke="currentColor"`, `stroke-width="1.8"`).
- `icon.component.ts`: render nativo con `@for` y `<svg:path [attr.d]="d" />`.
  **Prohibido** `innerHTML` y `DomSanitizer`. `aria-hidden="true"` por defecto;
  el tamaño lo gobierna el `class` del consumidor (`text-base`, `text-xl`…).
- Para añadir un icono: dibujar el trazo en Penpot, añadir la entrada al
  registro con el mismo nombre y usarlo como `<stl-icon name="…" />`.

## 6. Tema (Claro / Oscuro / Sistema)

- `ThemeService` (`core/theme/`) mantiene `preference` y `resolved` como
  Signals, persiste en `localStorage['stl-theme']`, observa
  `prefers-color-scheme` cuando la preferencia es `system` y actualiza
  `data-theme`, `color-scheme` y `<meta name="theme-color">`.
- `index.html` incluye un script inline mínimo que aplica lo mismo antes del
  primer paint (anti-FOUC). Ambos deben permanecer sincronizados.
- `stl-theme-toggle`: segmentado `Claro / Oscuro / Sistema` en escritorio,
  botón compacto de 40×40 en móvil. En `/identity/login` vive en la esquina
  superior derecha del panel del formulario.

## 7. Movimiento

Duraciones `--duration-fast|base|slow` y curvas `--ease-*`. El bloque global
`@media (prefers-reduced-motion: reduce)` neutraliza animaciones, transiciones
y `scroll-behavior`. No se usan anillos giratorios ni fondos de estrellas.

## 8. Contrato de controles

- Inputs: `.stl-field-input` (48 px de alto, fuente 16 px, `border.strong`,
  `focus-visible` con `focus.ring`, `aria-invalid` con borde `dangerSolid`).
- Botones primarios: `accent.solid` + `accent.on`; secundarios: `surface.card`
  con `border.strong`. Estado de carga: `stl-spinner` + `aria-busy`, botón
  deshabilitado **solo** por `loading()`, nunca por `form.invalid`.
- Avisos: `stl-alert` con `danger` (LAN/5xx, con **Reintentar**), `info` y
  `success`. Errores de validación junto al campo con `aria-describedby`.
- Los states de error LAN usan el mensaje actionnable: «No se pudo conectar
  con el servidor del colegio. Revisa la red local e inténtalo de nuevo.»

## 9. Contexto público de identidad

`GET /api/v1/auth/public-context` expone `initialized`, `setup_available`
(`!initialized && bootstrap_enabled`), `smtp_configured`, `school_name`,
`logo_etag` y `logo_url`. El escudo se sirve por `GET /api/v1/auth/public-logo`
con ETag y `Cache-Control` público; el endpoint autenticado de
`school-profile` permanece intacto.

## 10. Directorio y Altas (Bloque 3)

- `<stl-person-lookup>` (`shared/person-lookup/`) es el buscador de personas
  por cédula V/E/P. Documento **opcional** (los niños sin cédula se dan de
  alta igual); con menos de 4 caracteres no consulta. Cuatro estados:
  **Buscando en LAN** (`info` + spinner), **Persona encontrada** (chips de
  perfiles + *Reutilizar datos*), **No registrada aún** (`info`) y **Error de
  conexión LAN** (`danger` + *Reintentar*). Si la persona ya tiene el perfil
  que se está dando de alta, muestra el badge correspondiente y *Ver ficha*
  en lugar de reutilizar. En contexto `guardian`, un perfil existente se
  reutiliza por `guardian_id` y una persona sin perfil se vincula por
  `person_id`.
- Las altas viven en vistas dedicadas (`/directory/students/new`,
  `/directory/employees/new`), contenedor centrado de ~760 px, sin drawers.
  El stepper es `stl-wizard-steps` (presentacional). En móvil: `padding: 16px`,
  barra superior «Volver · Paso X de 3» y botón inferior full-width de 50 px.
- Switches: `<button type="button" role="switch" [attr.aria-checked]>` con la
  clase `.stl-switch` (44×26 px, fondo `sunken` / `accent.solid`, knob
  `ink-muted` / `accent.on`, foco con `focus.ring`). **No** se usan iconos
  `toggle_on`/`toggle_off`.
- Cédulas y códigos `EST-####` usan `font-sans tabular-nums`. No se introdujo
  IBM Plex Mono: Inter sigue siendo la única fuente del bundle.
- Los listados del directorio consultan `?q=` en servidor (debounce 300 ms),
  nunca filtran sobre los 100 primeros registros; el filtro `enrollment_status`
  (`enrolled`/`unenrolled`) se resuelve contra el año activo.
- La pill «Personas» no existe en la UI: `/directory/people` queda como API
  legacy sin uso en el frontend.

## 11. Shell, Planilla y controles base (Bloque 2)

- Sidebar de **240 px** expandido ↔ **64 px** rail de iconos (preferencia en
  `localStorage`, clave `stl-sidebar-collapsed`). En modo rail, tooltips
  accesibles por `aria-label`/`title` + CSS en `:hover`/`:focus-visible`.
  Topbar de **56 px** con breadcrumb, `stl-theme-toggle` y avatar; `Mi cuenta`
  vive solo en el menú de perfil. Drawer móvil con `cdkTrapFocus`, cierre por
  `Escape`/scrim y `NavigationEnd`.
- Navegación por grupos con filtro de permisos reales + `is_homeroom`
  (`GET /grading/my-scope`, derivado en servidor de
  `courses.homeroom_teacher_id` del año activo, con fallback a cualquier año
  si no hay año activo). Docente Guía ve *Mi Curso* y *Boletines*;
  Especialista no. `Mi cuenta` nunca aparece en los grupos.
- `<main>` usa ancho fluido con `max-width: 1440px`; la ruta
  `/grading/gradebook` declara `data: { fullBleed: true }` para tablas densas.
- Planilla: H1 Inter semibold 20–22 px, curso/materia fijos como etiqueta
  cuando el alcance tiene una sola opción, badge `status.published`/`closed`
  en el lapso y único botón `+ Nuevo indicador` si `can_write && is_open`.
  **No** hay columna «Resultado lapso» ni notas 1–20 en Primaria/Preescolar.
- Celdas EBRA y de progreso usan `<stl-grade-cell-menu>`: pills
  `.stl-badge--grade-*` (orden E → B → R → A) y `.stl-badge--progress-*` en un
  `role="listbox"` renderizado con **CDK Overlay** (fuera del
  `overflow-x-auto` de la tabla), navegable con flechas/Enter/Escape con
  retorno de foco. Spinner y error/reintento son por celda.
- La observación Preescolar por celda envía **una sola entrada** a
  `POST /course-subjects/{id}/terms/{term_id}/results/calculate` (contrato
  existente; el servicio hace upsert solo de las entradas recibidas).
- Los diálogos de la Planilla usan `stl-form-dialog`/`stl-confirm-dialog`.
  El submit se deshabilita **solo** por `submitting()`; la validación se
  muestra inline y lleva el foco al primer campo inválido.
- Los 22 archivos de `shared/` migraron de alias `--color-*` a tokens
  `--stl-*`, con `.stl-field-input` (borde fuerte, foco con `focus.ring`) en
  los controles. Los alias se mantienen en `styles.css` para módulos aún no
  migrados. Cero usos de `--color-*` en `layout/shell`, `gradebook` y `shared/`.
