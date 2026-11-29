# Flujos UI/UX — Stellaria Academy (frontend completo)

> **Propósito.** Documentar en un solo lugar todos los flujos de interfaz del frontend
> Angular 22: mapa de navegación, vistas por rol, patrones transversales, pantalla por
> pantalla, journeys end-to-end y los defectos de UI verificados.
> **Alcance.** `frontend/src/app/**` (8 features, 61 componentes en total) contrastado con el
> contrato del backend Loco (`backend/src/**`).
> **Método.** Lectura de código con referencias `archivo:línea`. No se ejecutó la app;
> cuando un hallazgo es inferencia (no verificado en runtime) se marca **`(inferido)`**.
> **Deep-dive previo.** `docs/flujo-ui-ux-creacion-cursos.md` cubre el alta de cursos con
> más detalle; este documento lo integra y lo amplía al resto del producto.
>
> **Vigencia.** Es una fotografía de la auditoría original: varias referencias
> describen código ya retirado y se conservan como evidencia histórica, no como
> estado actual. En Fase 2 se eliminaron `bottom-sheet` (nav móvil), el módulo de
> Aulas (`classrooms-list`/`classroom-detail`, sustituido por redirects a
> Horarios), `blockExistingGuardian` de `person-lookup`, la lista de resultados
> por lapso/anual y el helper de caché `SchoolProfileCache::invalidate`.

---

## Índice

1. [Cómo leer este documento](#1-cómo-leer-este-documento)
2. [Mapa de navegación](#2-mapa-de-navegación)
3. [Roles y vistas](#3-roles-y-vistas)
4. [Patrones transversales de UI/UX](#4-patrones-transversales-de-uiux)
5. [Identidad y cuenta](#5-identidad-y-cuenta)
6. [Dashboard y portal docente](#6-dashboard-y-portal-docente)
7. [Calendario académico](#7-calendario-académico)
8. [Directorio](#8-directorio)
9. [Matrícula](#9-matrícula)
10. [Horarios](#10-horarios)
11. [Calificaciones](#11-calificaciones)
12. [Journeys end-to-end](#12-journeys-end-to-end)
13. [Inventario de componentes compartidos](#13-inventario-de-componentes-compartidos)
14. [Mapa global de endpoints](#14-mapa-global-de-endpoints)
15. [Hallazgos consolidados](#15-hallazgos-consolidados)
16. [Apéndice: microcopy y convenciones](#16-apéndice-microcopy-y-convenciones)

---

## 1. Cómo leer este documento

Cada pantalla se documenta con una ficha de 8 campos:

| Campo | Qué responde |
|---|---|
| **Ruta** | URL y componente que la sirve (lazy) |
| **Rol** | Quién la ve y quién puede escribir, según permisos |
| **Llega desde** | Puntos de entrada reales (nav, tarjeta, breadcrumb, deep link) |
| **Sale hacia** | Navegación de salida |
| **Acciones** | Botones, modales, wizards y su efecto |
| **API** | Endpoints consumidos |
| **Estados** | `loading` / `empty` / `no-matches` / `error` / `success` |
| **Fricción** | Problema verificado, si lo hay |

Convenciones:

- `✅` lectura · `✏️` escritura · `❌` sin acceso.
- `PAGE_SIZE` es el tamaño de página de los listados (cursor manual).
- “Acumulativo” = el botón **Cargar más** concatena páginas en memoria; la búsqueda
  filtra **solo lo ya cargado** en casi todas las listas.
- Los permisos se declaran en `core/auth/permissions.ts`; el backend los revalida.

---

## 2. Mapa de navegación

### 2.1 Árbol de rutas

```
/                                  → redirect a /dashboard
│
├── /identity/login                (pública, fuera del shell)
├── /identity/setup                (pública)
├── /identity/forgot               (pública)
├── /identity/reset                (pública)
│
└── [SHELL autenticado · authGuard]
    ├── /dashboard                 Panel (tarjetas de acceso directo)
    ├── /identity/account          Mi cuenta
    ├── /teacher                   Portal docente → "Próximamente"
    │
    ├── /academic-calendar
    │   ├── /                      Home (2 tarjetas)
    │   ├── /school-years          Listado + modal de alta
    │   ├── /school-years/:id      Detalle (estado + lapsos)
    │   ├── /academic-levels       Listado agrupado por etapa
    │   └── /academic-levels/:id   Detalle (solo is_active)
    │
    ├── /directory
    │   ├── /                      Home (4 tarjetas)
    │   ├── /people[/:id]          Personas
    │   ├── /employees[/:id]       Empleados
    │   ├── /students[/:id]        Estudiantes (+ vínculo de representantes)
    │   └── /guardians[/:id]       Representantes
    │
    ├── /enrollment
    │   ├── /                      Home (4 tarjetas)
    │   ├── /subjects[/:id]        Materias
    │   ├── /courses[/:id]         Cursos (+ materias del curso + asignar docente)
    │   ├── /teacher-assignments[/:id]  Asignaciones docente↔materia
    │   └── /enrollments[/:id]     Matrículas (+ cambio de estado)
    │
    ├── /scheduling
    │   └── /schedule-slots[/:id]  Horarios (grilla por curso + detalle)
    │
    └── /grading
        ├── /                      Home (picker materia+lapso + 5 tarjetas)
        ├── /gradebook             Matriz editable de notas
        ├── /evaluations[/:id]     Evaluaciones
        ├── /grades[/:id]          Notas
        ├── /term-results[/:id]    Resultados por lapso
        ├── /annual-results[/:id]  Resultados anuales + reparación
        └── /report-card           Boletín

/**  → wildcardRedirectGuard → /dashboard si hay sesión, /identity/login si no
```

Fuentes: `app.routes.ts:1-83`, `features/*/*.routes.ts`. Todas las features se cargan
con `loadComponent` (lazy) y repiten `authGuard` aunque el padre ya lo aplica.

### 2.2 Shell y navegación

```
┌──────────────────────────────────────────────────────────────────────────┐
│ ✦ Stellaria Academy   Panel Calendario Directorio Docentes Matrícula     │
│                       Horario Calificaciones        (◉) correo  ⌄        │
├──────────────────────────────────────────────────────────────────────────┤
│                                                        max-w-6xl         │
│   <router-outlet/>                                     p-4 md:p-6        │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘

< md: nav oculta → botón hamburguesa → <stl-bottom-sheet title="Navegación">
      menú de usuario: cabecera "Sesión: {role}" · Mi cuenta · Cerrar sesión
```

- Header sticky `top-0 z-40`, `min-h-16`, `bg-(--color-surface-raised)`
  (`layout/shell/shell.component.html:1-2`).
- Wordmark enlaza a `/dashboard` con `aria-label="Ir al panel"` (`:4-6`).
- Ítem activo: `routerLinkActive` → fondo sunken + acento (`:13-19`).
- Menú de usuario con CDK Menu (`:39-73`).
- `logout()` = `session.clear()` + `/identity/login` (`shell.component.ts:102-105`).
- `main` limitado a `max-w-6xl` (`:78-80`).

---

## 3. Roles y vistas

### 3.1 Los 4 roles

El rol se deriva de `employees.employee_type` y viaja en el JWT como claim `role`.
El frontend **no** decodifica el token: recibe `role` en la respuesta de login y lo
guarda en memoria (`core/session/session.service.ts:39-49`).

| Rol | Descripción funcional | Escritura (resumen) |
|---|---|---|
| `director` | Dirección del colegio | Todo |
| `coordinator` | Coordinación académica | Todo (mismo set que director) |
| `administrative` | Administración / secretaría | Estudiantes, representantes y matrículas |
| `teacher` | Docente | Evaluaciones y notas (según asignación) |

### 3.2 Matriz de permisos

Fuente: `core/auth/permissions.ts:29-118`. `director` y `coordinator` reciben
`Object.values(Permission)`; los otros dos, sets explícitos.

| Dominio | Permiso | director | coordinator | administrative | teacher |
|---|---|:--:|:--:|:--:|:--:|
| Calendario | `academic_calendar.read` | ✅ | ✅ | ✅ | ✅ |
| Calendario | `academic_calendar.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Personas | `person.read` | ✅ | ✅ | ✅ | ✅ |
| Personas | `person.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Empleados | `employee.read` | ✅ | ✅ | ✅ | ❌ |
| Empleados | `employee.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Estudiantes | `student.read` | ✅ | ✅ | ✅ | ✅ |
| Estudiantes | `student.manage` | ✏️ | ✏️ | ✏️ | ❌ |
| Representantes | `guardian.read` | ✅ | ✅ | ✅ | ✅ |
| Representantes | `guardian.manage` | ✏️ | ✏️ | ✏️ | ❌ |
| Usuarios | `user.read` | ✅ | ✅ | ❌ | ❌ |
| Materias | `subject.read` | ✅ | ✅ | ✅ | ✅ |
| Materias | `subject.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Cursos | `course.read` | ✅ | ✅ | ✅ | ✅ |
| Cursos | `course.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Materias del curso | `course_subject.read` | ✅ | ✅ | ✅ | ✅ |
| Materias del curso | `course_subject.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Asignaciones | `teacher_assignment.read` | ✅ | ✅ | ✅ | ✅ |
| Asignaciones | `teacher_assignment.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Matrículas | `enrollment.read` | ✅ | ✅ | ✅ | ✅ |
| Matrículas | `enrollment.manage` | ✏️ | ✏️ | ✏️ | ❌ |
| Horarios | `schedule.read` | ✅ | ✅ | ✅ | ✅ |
| Horarios | `schedule.manage` | ✏️ | ✏️ | ❌ | ❌ |
| Evaluaciones | `evaluation.read` | ✅ | ✅ | ✅ | ✅ |
| Evaluaciones | `evaluation.manage` | ✏️ | ✏️ | ❌ | ✏️ |
| Notas | `grade.read` | ✅ | ✅ | ✅ | ✅ |
| Notas | `grade.manage` | ✏️ | ✏️ | ❌ | ✏️ |

### 3.3 Navegación visible por rol

`shell.component.ts:28-71` + filtro `hasAnyPermission` (`:95-97`).

| Ítem | Ruta | Permiso | director | coordinator | administrative | teacher |
|---|---|---|---|:--:|:--:|:--:|:--:|
| Panel | `/dashboard` | `user.read` | ✓ | ✓ | **✗** | **✗** |
| Calendario | `/academic-calendar` | `academic_calendar.read` | ✓ | ✓ | ✓ | ✓ |
| Directorio | `/directory` | `person.read` | ✓ | ✓ | ✓ | ✓ |
| Docentes | `/teacher` | `employee.read` | ✓ | ✓ | ✓ | **✗** |
| Matrícula | `/enrollment` | `subject.read` | ✓ | ✓ | ✓ | ✓ |
| Horario | `/scheduling` | `schedule.read` | ✓ | ✓ | ✓ | ✓ |
| Calificaciones | `/grading` | `grade.read` | ✓ | ✓ | ✓ | ✓ |

> **Efecto lateral (histórico, corregido en Etapa 9):** `administrative` y
> `teacher` no veían “Panel” porque el ítem exigía `user.read`. La Etapa 9
> sustituye esta matriz por navegación declarada por rol; ver §17.

### 3.4 Qué ve cada rol, pantalla por pantalla

| Pantalla | director | coordinator | administrative | teacher |
|---|---|---|---|---|
| Login / setup / forgot / reset | público | público | público | público |
| Mi cuenta | ✅ | ✅ | ✅ (solo por menú de usuario) | ✅ (solo por menú) |
| Dashboard | 7 tarjetas | 7 tarjetas | 5 tarjetas (sin Docentes ni Mi cuenta) | 5 tarjetas (sin Docentes ni Mi cuenta) |
| Docentes (portal) | Próximamente | Próximamente | Próximamente | sin acceso (nav oculto) |
| Calendario | ✅✏️ | ✅✏️ | ✅ (botones de escritura visibles → 403) | ✅ (botones visibles → 403) |
| Directorio · Personas | ✅✏️ | ✅✏️ | ✅ (Crear/Editar visibles → 403) | ✅ (Crear/Editar visibles → 403) |
| Directorio · Empleados | ✅✏️ | ✅✏️ | ✅ (escritura visible → 403) | ✅ (lectura 403 → empty falso) |
| Directorio · Estudiantes | ✅✏️ | ✅✏️ | ✅✏️ | ✅ (escritura visible → 403) |
| Directorio · Representantes | ✅✏️ | ✅✏️ | ✅✏️ | ✅ (escritura visible → 403) |
| Matrícula · Materias | ✅✏️ | ✅✏️ | ✅ (Crear visible → 403) | ✅ (Crear visible → 403) |
| Matrícula · Cursos | ✅✏️ | ✅✏️ | ✅ (Crear visible → 403) | ✅ + banner homeroom + filtro a sus cursos de guía |
| Matrícula · Asignaciones | ✅✏️ | ✅✏️ | ✅ | ✅ (solo lectura) |
| Matrícula · Matrículas | ✅✏️ | ✅✏️ | ✅✏️ | ✅ + filtro a matrículas de sus cursos homeroom |
| Horarios · Aulas | ✅✏️ | ✅✏️ | ✅ (escritura visible → 403) | ✅ (escritura visible → 403) |
| Horarios · Bloques | ✅✏️ | ✅✏️ | ✅ (escritura visible → 403) | ✅ + lista filtrada por TeacherScope |
| Calificaciones · Home | ✅ | ✅ | ✅ (picker con todo el año) | ✅ (picker con su alcance) |
| Gradebook | ✅✏️ | ✅✏️ | ✅ solo lectura | ✏️ donde tiene asignación; guía en solo lectura |
| Evaluaciones | ✅✏️ | ✅✏️ | ✅ solo lectura | ✏️ |
| Notas | ✅✏️ | ✅✏️ | ✅ solo lectura | ✏️ |
| Resultados por lapso | ✅✏️ | ✅✏️ | ✅ (Cerrar lapso visible → 403) | ✅ (guía en solo lectura) |
| Resultados anuales | ✅✏️ | ✅✏️ | ✅ (Cerrar año visible → 403) | ✅ (sin botón de reparación) |
| Boletín | ✅ | ✅ | ✅ | ✅ solo si es Docente/Profesor Guía del curso; si no, 403 |

**Regla de oro del gating actual:** el frontend oculta **poco**. Solo esconden cosas el
nav del shell, las tarjetas del dashboard, las tarjetas del home de matrícula/horarios y
`canCreate` de cursos/matrículas. El resto de botones de escritura se muestran a todos
los roles autenticados y el backend responde 403. `roleGuard` es un stub
(`core/auth/role.guard.ts:1-5`) y no se usa en ninguna ruta.

### 3.5 Vistas específicas por rol

| Mecanismo | Dónde | Comportamiento |
|---|---|---|
| Banner “Filtrado a tus cursos homeroom” | `enrollment/courses/list` (`html:28-40`), `enrollment/enrollments/list` (`html:28-40`) | Solo `role === Teacher`; el filtrado es **client-side** sobre lo cargado |
| Banner de alcance | `enrollment/home` (`html:10-23`), `scheduling/home` (`html:11-24`), `grading/home` (`html:10-24`) | Avisa al docente que solo verá su alcance; no se repite en listados ni detalles |
| Banner `via_homeroom_view` | Evaluaciones, notas, lapsos, anuales, gradebook | “Vista de solo lectura como Docente Guía” |
| Aviso de solo lectura | Gradebook (`html:42-46`) | Cuando `can_write === false` |
| `canCreate` | Cursos (`ts:56`), matrículas (`ts:64`) | Cursos: cualquier no-Teacher. Matrículas: cualquier no-Teacher |
| Badge de tipo | Empleados | Muestra `employee_type` traducido en el detalle |
| Portal docente | `/teacher` | `stl-coming-soon` para todos (no hay vista de docente real) |

### 3.6 Personas (journeys por rol)

**Directora** — configura el colegio de punta a punta:

```
Login → Dashboard (7 tarjetas)
  → Calendario: crear año (planned) → activar → ajustar 3 lapsos
  → Directorio: crear empleados (docentes, coordinación, administración)
  → Matrícula: crear materias → crear cursos → materias del curso → docente de aula
  → Horarios: aulas → bloques (año/curso/materia/docente/aula)
  → Calificaciones: evaluaciones → notas → cerrar lapso → cerrar año → boletín
```

**Coordinador** — idéntico a Directora; su diferencia es funcional/organizativa, no de
permisos (mismo set de 30).

**Administrativo** — matrícula y comunidad:

```
Login → Dashboard (5 tarjetas, sin Docentes)
  → Directorio: personas, estudiantes, representantes (✏️)
  → Matrícula: consulta materias/cursos/asignaciones (✅) y gestiona matrículas (✏️)
  → Calificaciones: consulta boletín y notas (✅)
  ✗ No puede crear cursos, materias, asignaciones, aulas, horarios ni calificaciones
```

**Docente** — su alcance:

```
Login → Dashboard (5 tarjetas, sin Docentes)
  → Matrícula: ve solo cursos donde es homeroom_teacher → detalle (para él, sin gating)
  → Horarios: bloques filtrados por TeacherScope
  → Calificaciones: picker con las materias de su alcance → gradebook editable
      · como Docente Guía (homeroom de otra materia) → solo lectura
  → Boletín: solo de sus cursos guía
  ✗ No puede crear matrículas, cursos, aulas ni horarios; no lee /employees
```

---

## 4. Patrones transversales de UI/UX

### 4.1 Arquitectura de la capa de UI

```
Componente (standalone, signals)
   │  inject()
   ▼
Service del feature (@Service, HttpClient puro, sin estado)
   │  rutas relativas: '/courses'
   ▼
baseUrlInterceptor  →  /api/v1
authInterceptor     →  Authorization: Bearer <token>
errorInterceptor    →  401 ⇒ clear + /identity/login ; resto ⇒ {status, error, message}
   │
   ▼
Backend Loco
```

- **Sesión en memoria**: `_token`, `_user`, `_expiresAt` son signals privadas
  (`session.service.ts:29-35`). **Un refresh pierde la sesión** (no hay localStorage ni
  sessionStorage); no hay refresh de token ni auto-logout por expiración: la sesión solo
  se limpia cuando un request devuelve 401.
- **Errores**: el interceptor **reemplaza** el `HttpErrorResponse` por
  `{ status, error: <code>, message: <description> }` (`error.interceptor.ts:34-41`).
  Cualquier consumidor que lea `err.error.message` o `err.error.description` **nunca**
  obtiene el texto del backend (ver §15).
- **Rutas**: `withComponentInputBinding()` habilitado → los `:id` llegan como
  `input('')` y se recargan con `effect()`.

### 4.2 Patrón listado → detalle

```
┌ Listado ─────────────────────────────┐      ┌ Detalle /:id ─────────────────┐
│ header + [Crear X]                    │      │ ← Volver                       │
│ subnav de pills (si hay hermanos)     │ ───▶ │ header + [Editar] [Eliminar]   │
│ buscador (filtra lo cargado)          │      │ <dl> de datos                  │
│ grid de tarjetas (2 col)              │      │ secciones hijas (materias,     │
│ [Cargar más] si page < total_pages    │ ◀─── │ vínculos, acciones)            │
└───────────────────────────────────────┘      └────────────────────────────────┘
        ▲ prepend tras crear                          │ tras borrar → listado
```

- **Listados**: `PAGE_SIZE` 20–25, acumulativos, sin paginación numérica.
- **Búsqueda**: cliente sobre `items` cargados; el helper lo declara. Excepción:
  `employees` filtra `employee_type` en servidor.
- **Creación**: `form-dialog` (1 paso) o `wizard-form-dialog` (2–3 pasos) con
  `FIELDS_BY_STEP` y `markAsTouched` por paso.
- **Edición**: modal con form precargado.
- **Borrado**: `confirm-dialog` con tono `danger`; el diálogo se cierra al confirmar.
- **Éxito**: silencioso. No hay toasts ni snackbars en todo el producto. El único
  feedback es que el modal se cierra y el ítem aparece en la lista (prepend local).

### 4.3 Estados estándar

| Estado | Cómo se ve | Dónde |
|---|---|---|
| `loading` | Texto “Cargando…” (detalles) o spinner solo dentro de “Cargar más” (listados) | Casi todas |
| `empty` | Tarjeta punteada con icono + título + explicación del modelo | Listados |
| `no-matches` | “No hay coincidencias para «término»” + “Limpiar búsqueda” | Listados con buscador |
| `error` | **Casi nunca existe**: el fallo del GET se pinta como `empty` | Ver §15 |
| `not-found` | Solo para 404; 403/500 dejan la página en blanco | Detalles |
| `success` | Cierre de modal / prepend / mensaje inline en algunos detalles | Todos |

### 4.4 Componentes y utilidades de UX

| Necesidad | Solución | Notas |
|---|---|---|
| Modal de formulario | `<stl-form-dialog>` | `<dialog showModal()>`: focus trap + ESC + backdrop; submit por `form="<formId>"` |
| Wizard | `<stl-wizard-form-dialog>` + `<stl-wizard-steps>` | Footer custom con Atrás/Siguiente/Enviar |
| Confirmación destructiva | `<stl-confirm-dialog>` | Tono `danger`/`neutral`; sin estado de error |
| Fecha | `<stl-date-input>` | CVA que emite ISO; calendario con teclado y drill-down |
| Contraseña | `<stl-password-input>` | Toggle de visibilidad |
| Select | `<stl-select>` | Sin placeholder ⇒ muestra la primera opción |
| Texto | `<stl-text-input>` | Solo tipos texto (no `number`) |
| Nav móvil | `<stl-bottom-sheet>` | `aria-modal` pero sin focus trap ni ESC |
| Estado “en construcción” | `<stl-coming-soon>` | Solo en `/teacher` |
| Decoración | `stl-wordmark`, `stl-starfield`, `stl-constellation-backdrop` | Login/setup |
| Avatar/sesión | `<stl-avatar-pill>` | Iniciales + email + “expira en…” |

### 4.5 Formularios: lo que se valida en cliente

| Formulario | Validaciones reales |
|---|---|
| Login | `required` en identifier y password |
| Setup | nombres/apellidos req + max 100; username con regex 3–32; email; password 8–128 |
| Forgot | email req + formato |
| Reset | password 8–128 + confirmación manual |
| Persona | nombres/apellidos req + email formato (sin maxlength) |
| Empleado | ídem + tipo req |
| Estudiante | ídem |
| Representante | ídem |
| Materia | nombre req (sin maxlength) |
| Curso | año/nivel/sección req; sección max 10; capacidad min 1 |
| Aula | código req + max 30; capacidad **sin validador** |
| Bloque horario | todos req; **sin** validar formato ni orden de horas |
| Evaluación | año/curso/materia/lapso req; título max 150; peso 0.01–100; **sin** validar suma |
| Nota | exactamente un tipo; numérica 1–20; **sin** consultar régimen |
| Reparación | req + rango 1–20 en código |

### 4.6 Diseño y accesibilidad

- **Tailwind v4 CSS-first** con tokens semánticos (`--color-surface`, `-text`, `-border`,
  `-accent`, `-danger`, …) en `src/styles.css:84-115`; dark mode automático por
  `prefers-color-scheme` (`:123-145`). Sin Angular Material.
- **Tipografía**: Plus Jakarta Sans para `h1` (`--font-display`) + Inter.
  Iconos: Material Symbols vía Google Fonts (`index.html:10-20`).
- **A11y bien**: `<dialog>` nativo, `role="alert"`/`role="status"`, `aria-label` en
  botones de icono, `aria-invalid`/`aria-describedby` en select/text-input, target
  táctil `min-h-11`.
- **A11y mal**: `password-input` no propaga `aria-invalid`; `bottom-sheet` sin focus
  trap; tooltip del avatar solo hover; celdas del gradebook sin nombre accesible.
- **Motion**: animaciones de dialog/view-fade con `prefers-reduced-motion: reduce`
  (`styles.css:182-254`).

---

## 5. Identidad y cuenta

Rutas públicas fuera del shell para que el split-panel ocupe el viewport completo
(`app.routes.ts:7-31`, comentario incluido). Layout compartido: aside con
`constellation-backdrop` + wordmark + tagline, y card de formulario a la derecha.

### 5.1 Login — `/identity/login`

| Campo | Valor |
|---|---|
| Componente | `features/identity/login/login.component.ts:27` |
| Rol | Público; si ya hay sesión, consume `pendingRedirect` y navega |
| Llega desde | URL directa, `authGuard`, wildcard, logout, 401 del interceptor |
| Sale hacia | `pendingRedirect.consume()` → default `/dashboard` |
| API | `POST /auth/login` `{identifier, password}` |
| Estados | loading “Ingresando…”; error `role="alert"`; éxito por query param |

- Campos: “Correo o usuario” (`autocomplete=username`) y contraseña con toggle.
- Copy: “Entra con tu correo o tu usuario.”
- Mensajes: “Correo, usuario o contraseña incorrectos.” (`invalid_credentials`);
  “Tu cuenta no está activa. Contacta al director del colegio.” (`inactive_user`).
- Banners de éxito desde otras pantallas: `?bootstrapped=1` → “Tu cuenta fue creada.
  Inicia sesión.”; `?reset=1` → “Tu contraseña fue actualizada. Inicia sesión.”
- **Sesión solo en memoria**: recargar la página obliga a loguearse otra vez.

### 5.2 Setup (bootstrap) — `/identity/setup`

| Campo | Valor |
|---|---|
| Componente | `setup/setup.component.ts:48` |
| Rol | Público; si ya hay sesión → `/dashboard` |
| Sale hacia | `/identity/login?bootstrapped=1` |
| API | `POST /auth/bootstrap` |
| Estados | loading “Creando cuenta…”; errores inline |

- Campos: nombres\*, apellidos\*, usuario\*, email\*, tipo de documento (V/E/P, default V),
  número, contraseña\* (8–128). Preview del alias normalizado.
- Regla de username: trim+lowercase, 3–32, `/^[a-z][a-z0-9._]*$/`, sin `..` ni punto final.
- Idempotencia: no hay pre-chequeo de “sistema ya inicializado”; si ya existe, el backend
  responde `409 bootstrap_done` → “El sistema ya fue inicializado. Inicia sesión con una
  cuenta existente.”
- Replica los requisitos del backend: crea persona + empleado director + usuario en una
  transacción.

### 5.3 Forgot — `/identity/forgot`

- Campo único email. El backend responde 200 siempre (no filtra existencia).
- Éxito: reemplaza el formulario por mensaje genérico (“Si el correo está registrado,
  recibirás un enlace… Revisa también la carpeta de spam.”). Sin redirect.
- Copy promete vencimiento a 30 min (solo texto del cliente).

### 5.4 Reset — `/identity/reset?token=...`

- Campos: contraseña (8–128) + confirmación; mismatch manual.
- Éxito → `/identity/login?reset=1`.
- **Fricción**: el token se lee una sola vez en el constructor; si no hay token, el botón
  queda deshabilitado y el mensaje “El enlace no es válido o está incompleto.” es
  inalcanzable → formulario inerte sin explicación.

### 5.5 Mi cuenta — `/identity/account`

- Solo lectura desde `SessionService`: avatar, usuario, correo, rol y “Sesión expira”.
- CTA “Ir al panel”. Sin logout propio (está en el menú del shell).
- El rol se imprime crudo en inglés (`director`, `coordinator`).

**Flujo de identidad**

```mermaid
flowchart LR
    A["/identity/setup"] -->|201| B["/identity/login?bootstrapped=1"]
    B -->|POST /auth/login| C["pendingRedirect o /dashboard"]
    B -->|"¿olvidaste?"| D["/identity/forgot"]
    D -->|"siempre 200"| D2["Mensaje genérico"]
    D2 -->|"enlace con token"| E["/identity/reset"]
    E -->|"201"| B
    C -->|"menú › Mi cuenta"| F["/identity/account"]
    C -->|"401 en cualquier request"| B
```

---

## 6. Dashboard y portal docente

### 6.1 Panel — `/dashboard`

| Campo | Valor |
|---|---|
| Componente | `features/dashboard/home/home.component.ts:78` |
| Rol | Todos (pero el ítem de nav exige `user.read`) |
| API | **Ninguna**: todo se deriva de la sesión |
| Estados | Sin loading, sin empty, sin error |

- Saludo “Hola, {nombre derivado del email}” + “Tu espacio de trabajo”.
- Grid de tarjetas filtradas por `hasAnyPermission` (`ts:99-101`): Calendario, Directorio,
  Docentes, Matrícula, Horario, Calificaciones, Mi cuenta.
- Descripciones: la de Docentes (“Asignaturas, cursos y asignaciones.”) no corresponde a
  la página real (que es “Próximamente”); la de Horario promete vista “por curso”, que no
  existe.

### 6.2 Portal docente — `/teacher`

| Campo | Valor |
|---|---|
| Componente | `features/teacher/home/home.component.ts:5` |
| Rol | `employee.read` (nav); la **ruta no tiene guard ni chequeo** |
| Contenido | `<stl-coming-soon featureName="Docentes" …>` |
| API | Ninguna (`TeacherService` es una clase vacía) |

**Fricción conceptual:** conviven dos “Docentes” con significados distintos:
el ítem de nav “Docentes” lleva a un placeholder, mientras el CRUD real de empleados
docentes vive en `/directory/employees`. Son dos entradas con el mismo nombre y
resultados opuestos.

---

## 7. Calendario académico

Feature `/academic-calendar` — 5 pantallas. Es el origen de todo: sin año escolar no se
puede crear curso, matrícula, horario ni calificación.

### 7.1 Home — `/academic-calendar`

| Campo | Valor |
|---|---|
| Componente | `academic-calendar/home/home.component.ts:27` |
| Rol | Todos (permiso de nav `academic_calendar.read`) |
| Llega desde | Nav del shell, tarjeta del dashboard |
| Sale hacia | `/school-years` y `/academic-levels` (2 tarjetas Bento) |
| API | Ninguna |

### 7.2 Años escolares — `/academic-calendar/school-years`

| Campo | Valor |
|---|---|
| Componente | `school-years/list/school-years-list.component.ts:35` |
| Rol | Todos ven; escribir requiere `academic_calendar.manage` (solo director/coordinator), pero **el botón se muestra a todos** |
| Llega desde | Home del feature, breadcrumb “← Calendario académico” |
| Sale hacia | Detalle `/school-years/{id}` |
| API | `GET /school-years?page&page_size` · `POST /school-years` |
| Estados | `loading` · `empty` “No hay años escolares registrados todavía.” · error **silenciado** (cae en empty) · success = prepend |

- Listado de tarjetas (`PAGE_SIZE = 12`, acumulativo): nombre, código, chip de estado y
  rango de fechas en `es-VE`.
- Sin búsqueda, sin filtros, sin orden configurable (servidor: `start_date DESC`).
- **Modal “Crear año escolar”**:
  - Chips “Año de inicio”: `[año actual, +1, +2]` — no se pueden crear años pasados.
  - Nombre y Código son `readonly` y se derivan en vivo: `2026-2027` → `Año Escolar 2026-2027`.
  - Fechas por defecto 01/09 → 31/07; preview “Lapsos que se crearán” (3 tarjetas).
  - Valida que las fechas no estén vacías y `inicio <= fin`; **no** valida solape ni
    código duplicado (los resuelve el backend: `school_year_code_taken`,
    `school_year_overlap`).
  - Submit: “Crear año escolar {nombre}” → `POST /school-years` → el backend crea el año
    en `planned` **y sus 3 lapsos** en la misma transacción.

### 7.3 Año escolar — `/academic-calendar/school-years/:id`

| Campo | Valor |
|---|---|
| Componente | `school-year-detail.component.ts:35` |
| Rol | Todos ven; acciones de escritura sin gating |
| Sale hacia | “← Años escolares”; no enlaza a cursos ni matrículas del año |
| API | `GET /school-years/{id}` · `PATCH /school-years/{id}` · `GET /school-years/{id}/terms` · `PATCH …/terms/{termId}` |
| Estados | “Cargando…” · 404 → “No se encontró el año escolar…” · lapsos vacíos · banners success/error |

- **Periodo**: fechas editables **solo si `status === 'planned'`** (helper: “Las fechas
  solo se editan mientras el año está planificado.”).
- Transiciones: “Activar año” (`planned → active`, exige que no haya otro activo) y
  “Cerrar año” (`active → closed`, cierra automáticamente los lapsos abiertos).
  Ambas pasan por `<stl-confirm-dialog>` con copy explícito; el cierre advierte
  que es irreversible y que cerrará los lapsos abiertos.
- **Lapsos**: 3 tarjetas con Inicio/Fin editables (salvo año cerrado), chip
  Abierto/Cerrado, botón “Abrir/Cerrar lapso”, y Guardar/Cancelar solo si hay cambios.
  No se crean ni se borran lapso: los siembra el backend.
- `force_open` se alterna por lapso con un chip «Carga extraordinaria» y copy que
  explica que permite calificar fuera de fecha y que el cierre del año lo
  desactiva.

### 7.4 Niveles académicos — `/academic-calendar/academic-levels` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `academic-levels-list.component.ts:33` · `academic-level-detail.component.ts:25` |
| Rol | Todos ven; escritura solo director/coordinator (sin gating visual) |
| API | `GET /academic-levels` · `GET /academic-levels/{id}` · `PATCH /academic-levels/{id}` `{is_active}` |
| Estados | `saving` deshabilita todos los botones · empty · banner de error |

- Los 15 niveles vienen sembrados por migración: **no se crean ni se borran**, solo se
  habilitan/deshabilitan. Copy explícito: “Los niveles no se crean ni se borran: solo se
  habilita qué niveles imparte el colegio.”
- Listado agrupado por etapa (Preescolar → Primaria → Bachillerato) con conteo.
- Detalle: Etapa, Régimen de calificación, Disponibilidad + toggle.
- **Fricción**: el listado de niveles usado en el formulario de cursos **no filtra
  `is_active`**, pero aquí sí existe el flag. Los cursos pueden crearse sobre un nivel
  deshabilitado.

**Flujo de calendario**

```mermaid
flowchart TD
    A["Crear año escolar<br/>chips año + fechas"] -->|"POST /school-years"| B["planned + 3 lapsos"]
    B --> C["Detalle: ajustar fechas (solo planned)"]
    C --> D["Activar año"]
    D -->|"409 school_year_active_exists"| C
    D --> E["active"]
    E --> F["Abrir/Cerrar lapsos"]
    F --> G["Cerrar año"]
    G -->|"arrastra cierre de lapsos abiertos"| H["closed (terminal)"]
```

**Fricciones del feature**

| Hallazgo | Evidencia | Impacto |
|---|---|---|
| Fechas mostradas un día antes en zonas UTC-negativas (`new Date('YYYY-MM-DD')` se interpreta UTC y se formatea local) | `school-years-list.component.ts:218-219,229,253-254` | Rango del año y preview desplazados un día en Venezuela (UTC-4); invisible en CI (UTC) |
| Escritura sin gating: `teacher`/`administrative` ven “Crear año”, “Activar”, “Cerrar”, “Guardar” y reciben 403 | `school-years-list.html:8-15`; `school-year-detail.html:46-75`; `academic-levels-list.html:62-69` | 2 de 4 roles operan una UI que siempre falla |
| Error de listado = empty falso | `school-years-list.ts:200-202`; `academic-levels-list.ts:78-80` | “No hay años” cuando en realidad hubo 403/500 |
| 404/403/500 colapsan en “No se encontró…” | `school-year-detail.ts:360-363`; `academic-level-detail.ts:83-86` | Sin diagnóstico ni reintento |
| Validación de fechas inconsistente: crear acepta `inicio == fin`; editar exige `<` | `school-years-list.ts:153-156` vs `school-year-detail.ts:87-91` | Un año de 1 día genera 3 lapsos colapsados imposibles de editar después (`term_overlap`) |
| Mensajes de validación inalcanzables: el botón Guardar se deshabilita con fechas inválidas | `school-year-detail.ts:141,244` + `html:70,151` | Botón muerto sin explicación |
| Cerrar año sin confirmación (terminal) | `school-year-detail.html:47-66` | Un clic accidental deja el año cerrado sin vuelta atrás |
| Tras crear no se refresca: prepend local rompe el orden `start_date DESC` y desfasa “Cargar más” | `school-years-list.ts:172-176` | Lista desordenada hasta recargar |
| `loadTerms` sin handler de error | `school-year-detail.ts:366-377` | Fallo de red se ve como “No hay lapsos registrados” |
| `successMessage` nunca se limpia | `school-year-detail.ts:162,187,259,281` | Mensaje verde junto a un error rojo posterior |
| `planned` y `closed` se ven idénticos (solo `active` se resalta) | `school-years-list.html:43-50` | No se distingue de un vistazo |
| `force_open` sin UI | `academic-calendar.types.ts:65,72`; `school-year-detail.html:132-139` | No se puede forzar un lapso cerrado para calificar |

---

## 8. Directorio

Feature `/directory` — 9 pantallas. CRUD de personas y sus tres perfiles
(empleado, estudiante, representante) + vínculo estudiante↔representante.

### 8.1 Home — `/directory`

| Campo | Valor |
|---|---|
| Componente | `directory/home/home.component.ts:22` |
| Rol | Todos (`person.read`); las 4 tarjetas se muestran siempre |
| Sale hacia | `/people`, `/employees`, `/students`, `/guardians` |
| API | Ninguna (sin conteos a propósito) |

Copy: “Comunidad académica”. El home muestra **tres superficies operativas**
(Personal del Plantel, Estudiantes y Representantes). “Personas” ya no es una
entrada aislada: `/people/:id` se alcanza desde el perfil vinculado de cada rol y
muestra a qué perfil(es) pertenece la persona.

### 8.2 Personas — `/directory/people` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `people/list/people-list.component.ts:71` · `people/detail/person-detail.component.ts:63` |
| Rol | Ver: todos. Crear/Editar/Eliminar: solo director/coordinator (`person.manage`), sin gating visual |
| API | `GET/POST /people` · `GET/PATCH/DELETE /people/{id}` |
| Estados | empty “No hay personas registradas todavía” · no-matches · error silenciado |

- **Alta con wizard de 3 pasos**: Identidad (nombres\*, apellidos\*, género, nacimiento) →
  Documento (tipo V/E/P, número) → Contacto (teléfono, email, dirección).
- Listado: avatar con iniciales, nombre completo, `tipo · número` o “Sin documento
  registrado”.
- Detalle: `<dl>` de solo lectura + Editar (sin documento) + Eliminar con confirm.
- Sub-recursos: **ninguno**. No hay atajo al empleado/estudiante/representante de esa
  persona → el detalle es un callejón sin salida.

### 8.3 Empleados — `/directory/employees` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `employees-list.component.ts:81` · `employee-detail.component.ts:70` |
| Rol | Ver: director/coordinator/administrative. **Teacher no tiene `employee.read` → 403** (se pinta como lista vacía) |
| API | `GET /employees?employee_type&page&page_size` · `POST/PATCH/DELETE /employees[/{id}]` |
| Estados | empty “No hay empleados que coincidan con el filtro” · no-matches · error silenciado |

- Chips de filtro **en servidor**: Todos / Docente / Administrativo / Director / Coordinador.
- Wizard de 3 pasos: Persona·Identidad → Persona·Documento y contacto → Empleado
  (tipo\*, código, cargo, especialidad, fecha de ingreso).
- **Solo existe el alta “desde cero”**: se envía `person` inline; la variante
  `person_id` (vincular una persona existente) está en el DTO pero ninguna pantalla la usa.
- Detalle: código, cargo, especialidad, ingreso/egreso + tarjeta “Persona vinculada”.
- **`employee_type` es editable** aquí (el comentario del componente dice que es inmutable),
  y de él se deriva el rol del JWT en el siguiente login.
- No hay vínculo a cuenta de usuario, asignaciones ni horario.

### 8.4 Estudiantes — `/directory/students` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `students-list.component.ts:68` · `student-detail.component.ts:66` |
| Rol | Ver: todos. Crear/Editar/Eliminar: director/coordinator/administrative (`student.manage`) |
| API | `GET/POST /students` · `GET/PATCH/DELETE /students/{id}` · `GET/POST /students/{id}/guardians` · `DELETE …/{guardian_id}` |
| Estados | empty/no-matches · “Cargando representantes…” · “No hay representantes disponibles para vincular.” |

- Alta con wizard de 3 pasos (código y fecha de ingreso opcionales).
- Detalle: código, ingreso/egreso + sección **“Representantes vinculados”**.
- **Vincular representante**: modal con select de representante (primera página de
  `GET /guardians`, filtrada en cliente por nombre/documento), parentesco\*, y 3
  checkboxes: principal (default false), puede recoger (false), recibe notificaciones (true).
  Si no hay candidatos, el select se oculta y solo queda un texto → **no se puede crear un
  representante desde aquí**.
- Desvincular con confirm; el copy interpola el enum crudo: “¿Quitar la relación «mother»…?”.

### 8.5 Representantes — `/directory/guardians` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `guardians-list.component.ts:67` · `guardian-detail.component.ts:45` |
| Rol | Ver: todos. Gestión: director/coordinator/administrative |
| API | `GET/POST /guardians` · `GET/PATCH/DELETE /guardians/{id}` |
| Estados | empty/no-matches · error silenciado |

- Alta con wizard de **2 pasos** (identidad + documento/contacto + ocupación).
- Detalle: ocupación, email, teléfono + link al perfil de persona. **Omite documento,
  nacimiento y dirección**, que sí se capturan en el alta.
- No lista los estudiantes vinculados (no existe endpoint inverso).

**Flujo de alta en directorio**

```mermaid
flowchart TD
    subgraph Comunidad
      P["Persona<br/>(/people)"]
      E["Empleado<br/>(/employees)"]
      S["Estudiante<br/>(/students)"]
      G["Representante<br/>(/guardians)"]
    end
    P -->|"solo si se creó como persona suelta<br/>(no hay UI para vincular)"| X["Sin perfil"]
    E -->|"envía person inline"| P2["Persona creada"]
    S -->|"envía person inline"| P2
    G -->|"envía person inline"| P2
    S -->|"POST /students/{id}/guardians"| G
    E -.->|"users.employee_id (solo bootstrap)"| U["Usuario"]
```

**Fricciones del feature**

| Hallazgo | Evidencia | Impacto |
|---|---|---|
| El documento es opcional en la UI pero **obligatorio en el backend** si se envía el tipo: `document_type` viaja siempre (default V) y `document_number` puede ir `undefined` | `people-list.ts:218-219`; `views/directory.rs:160-178` | Alta bloqueada con 400 para cualquier persona sin documento (caso normal en menores); el paso no lo marca requerido |
| Errores del backend nunca se muestran (`err?.error?.message` sobre el shape del interceptor) | 14 sitios, p. ej. `person-detail.ts:201,233`; `core/http/error.interceptor.ts:37-41` | Se pierde “document already exists”, “employee code already in use”, “already has a primary guardian” |
| **Editar persona borra el email**: el modal precarga `email: ''` y guarda `''` (borrado semántico) | `person-detail.ts:158,188`; backend `services/directory/people.rs:146-148` | Pérdida de dato silenciosa con cualquier edición |
| Borrar/desvincular falla en silencio: `confirm-dialog` cierra al instante y no tiene slot de error | `confirm-dialog.ts:84-87`; `person-detail.ts:231-234` | El usuario cree que borró |
| Borrar persona no oculta su empleado/estudiante (JOIN sin filtrar `deleted_at`) | `services/directory/people.rs:159-165`; `models/employees.rs:79-88` | “Ver perfil de persona” → “No se encontró la persona solicitada” |
| Sin gating: un `teacher` entra por URL, ve las 4 tarjetas y los botones de escritura | `directory.routes.ts:8-63`; `core/auth/role.guard.ts:3-5` | 403 pintados como vacío |
| “Limpiar búsqueda” no limpia el input (solo el signal) | `people-list.ts:155-157`; `text-input.component.ts:56-76` | El texto viejo se concatena con lo nuevo |
| Candidatos a vincular limitados a 25 (`listGuardians()` sin `page_size`) y vínculos mostrados también a 25 | `student-detail.ts:366,376` | Representantes imposibles de vincular/desvincular |
| Microcopy falso: “el backend puede auto-generarlo” (código) y “se usará la fecha de hoy” | `employees-list.html:221,243`; `students-list.html:191,198` | El registro queda NULL y el usuario cree lo contrario |
| No se pueden limpiar `ended_on` / `exit_date` / `birth_date` (se envía `undefined` y el PATCH omite) | `employee-detail.ts:181`; `student-detail.ts:200`; `person-detail.ts:181` | Empleados/estudiantes no se pueden “reactivar” |
| `employee_type` editable altera el RBAC efectivo | `employee-detail.html:113-120`; `services/identity/auth.rs:214-229` | Un director puede cambiarse el rol a sí mismo sin aviso |
| Carrera al cambiar el filtro de empleados (sin cancelar request previo) | `employees-list.ts:145-149,163-165` | Chips rápidos pintan el listado del filtro anterior |
| Alta hace prepend y rompe el orden por apellidos del backend | `people-list.ts:231`; `models/people.rs:69-71` | Lista desordenada hasta recargar |

---

## 9. Matrícula

Feature `/enrollment` — 9 pantallas. Es el corazón operativo: materias, cursos,
asignaciones docentes y matrículas.

Subnav común (pills): **Materias · Cursos · Asignaciones · Matrículas**
(`courses-list.html:21-26` y equivalentes). Sin `routerLinkActive`: la pill activa está
hardcodeada por pantalla.

### 9.1 Home — `/enrollment`

| Campo | Valor |
|---|---|
| Componente | `enrollment/home/home.component.ts:7` |
| Rol | Todos (`subject.read`); banner de alcance solo para `teacher` |
| Sale hacia | 4 listados (pills y tarjetas) |
| API | Ninguna |

Copy del banner docente: “Como docente, solo verás los cursos donde eres docente-guía y
las matrículas de tus cursos homeroom”. Es exacto solo para Cursos y Matrículas; Materias
y Asignaciones no se filtran.

### 9.2 Materias — `/enrollment/subjects` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `subjects-list.component.ts:23` · `subject-detail.component.ts:23` |
| Rol | Ver: todos. Crear/Editar/Eliminar: director/coordinator; **botones visibles a todos** |
| API | `GET/POST /subjects` · `GET/PATCH/DELETE /subjects/{id}` |
| Estados | empty · no-matches · error silenciado · detalle: solo 404 |

- Listado: chip con `code`, nombre, “Especialidad”/“Materia regular”.
- Alta: Nombre\*, Código (opcional), Tipo (regular/especialidad). Helper:
  “Las de especialidad nunca se auto-asignan al Docente de Aula.”
- `report_card_order` está en el `FormGroup` y en el DTO, **pero no tiene input** en ningún
  template → no se puede configurar el orden del boletín desde la UI.
- El alta de materia está **bloqueada** por el defecto `[formId]` (§15.1).

### 9.3 Cursos — `/enrollment/courses` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `courses-list.component.ts:34` · `course-detail.component.ts:66` |
| Rol | `canCreate = no ser Teacher`; escritura real: `course.manage` (director/coordinator). `administrative` ve “Crear curso” y recibe 403 |
| API | `GET/POST /courses` · `GET/PATCH/DELETE /courses/{id}` · `GET/POST/DELETE /courses/{id}/subjects[/{csId}]` · `POST /teacher-assignments` |
| Estados | empty · no-matches · error silenciado · detalle: solo 404 |

- Listado: chip de sección, nivel, año · capacidad. `PAGE_SIZE 25`.
- Docente: banner homeroom + filtro client-side por `homeroom_teacher_id`.
- **Alta**: Año escolar\*, Nivel académico\*, Sección\* (1–10, única por año+nivel),
  Capacidad\* (default 30). Sin docente-guía (copy: “se asigna después con la edición”).
  `grading_regime` nunca se elige: se deriva del nivel.
- **Detalle**: datos + régimen + sección “Materias del curso”:
  - “Agregar materia” → `POST /courses/{id}/subjects` (solo `subject_id` + `weekly_hours`).
  - Editar horas semanales · Quitar materia.
  - “Asignar docente a una materia” → `POST /teacher-assignments` con materia, docente,
    rol, estado y carga. **Deshabilitado si no hay materias.**
  - Editar curso → sección, capacidad y **docente-guía** (opciones de
    `GET /employees?employee_type=teacher`).
- Efectos en backend: al fijar docente-guía en Preescolar/Primaria se autoasignan las
  materias regulares como `role = primary`, `status = active`, carga `10.00 %` y sin
  `valid_until`. En Bachillerato solo es Profesor Guía, sin asignaciones.
- Fricciones específicas: UUID crudo del docente-guía; lista de materias truncada a 25
  (`listCourseSubjects` sin `page_size`); selector de docentes vacío para `teacher` (403
  en `/employees`); “Asignar docente” cierra sin feedback ni refresco; el resumen de
  materia no expone `is_specialty`, así que no se distingue una especialidad.

### 9.4 Asignaciones — `/enrollment/teacher-assignments` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `teacher-assignments-list.component.ts:12` · `...-detail.component.ts:36` |
| Rol | Ver: todos. Gestionar: director/coordinator (sin gating visual) |
| API | `GET /teacher-assignments` · `GET/PATCH/DELETE /teacher-assignments/{id}` |
| Estados | empty (copy menciona `course_subject`) · no-matches · error silenciado |

- **No hay botón de creación**: el alta solo existe dentro del detalle del curso.
- Listado: código de empleado, rol, badge de estado, carga y vigencia. **No muestra curso
  ni materia**, aunque `course_subject.subject_name` viene en el payload.
- Búsqueda client-side sobre enums crudos (`primary`, `active`) mientras la UI muestra
  “Principal”, “Activa” → buscar en español da 0 resultados.
- Detalle: edita rol, estado y carga; muestra `course_subject_id` como UUID.
- Borrado falla en silencio (el error se escribe en un signal visible solo dentro del
  modal de edición ya cerrado).

### 9.5 Matrículas — `/enrollment/enrollments` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `enrollments-list.component.ts:34` · `enrollment-detail.component.ts:37` |
| Rol | Ver: todos. Crear: no-Teacher (`enrollment.manage` incluye administrative). Cambiar estado/eliminar: director/coordinator/administrative |
| API | `GET/POST /enrollments` · `GET/PATCH/DELETE /enrollments/{id}` |
| Estados | empty · no-matches · error silenciado · detalle: 404 |

- Listado: chip `student_code`, “Sección X”, badge de estado, fecha de matrícula.
- Docente: banner + filtro por sus cursos homeroom (con fuga momentánea mientras
  resuelve el GET de cursos: `myHomeroomCourseIds === null` ⇒ muestra todas).
- **Alta**: Estudiante\* (primeros 100), Curso\* (primeros 100), Fecha (opcional, hoy).
  No envía `school_year_id`: el backend lo deriva del curso.
- **Detalle y máquina de estados**: el select ofrece **los 7 estados sin filtrar**
  (`active, withdrawn, transferred, promoted, repeating, graduated, cancelled`).
  Terminales: `withdrawn`, `transferred`, `graduated`, `cancelled`; desde ellas cualquier
  cambio devuelve `409 enrollment_invalid_status_transition`. `promoted` sí puede pasar a
  `repeating`. Fecha de retiro opcional (el backend pone hoy si falta, aunque el helper
  diga “Requerido si el nuevo status es Retirada”).
- Errores de transición y de cupo (`course_capacity_exceeded`) se muestran como texto
  genérico.

**Flujo de matrícula de un estudiante**

```mermaid
flowchart TD
    A["/enrollment/enrollments"] --> B["Crear matrícula"]
    B --> C["Elegir estudiante (100)"]
    C --> D["Elegir curso (100)"]
    D --> E["Fecha opcional"]
    E -->|"POST /enrollments"| F{"Backend"}
    F -->|"201"| G["active"]
    F -->|"409 student_already_enrolled_in_year"| H["Error genérico"]
    F -->|"409 course_capacity_exceeded"| H
    G --> I["Detalle: Cambiar status"]
    I --> J{"Transición legal?"}
    J -->|"sí"| K["nuevo estado"]
    J -->|"no (terminal)"| L["409 → error genérico<br/>el select reabre"]
```

**Fricciones del feature**

| Hallazgo | Evidencia | Impacto |
|---|---|---|
| **`[formId]` ausente en los 10 `stl-form-dialog`** ⇒ el submit del footer no dispara `ngSubmit` | `courses-list.html:109-116`; `subjects-list.html:93-100`; `course-detail.html:142-149,172-179,220-227,252-259`; `enrollments-list.html:114-121`; `enrollments-detail.html:81-88` | **Bloqueante**: alta de materia y de curso imposibles con el botón |
| `canCreate` por rol en vez de permiso; “Crear materia” visible a todos | `courses-list.ts:56`; `subjects-list.html:8-15` | 403 evitable |
| Los 4 detalles sin gating: Teacher/Administrative ven Editar/Eliminar/Agregar/Asignar/Cambiar status | `subjects-detail.html:14-31`; `course-detail.html:14-31,86-93,128-136`; `enrollments-detail.html:18-33` | Acciones condenadas a 403 |
| El detalle de curso no valida alcance homeroom: un docente abre cualquier curso por URL | `course-detail.ts:66-72` | Rompe el alcance que promete el banner |
| Filtro homeroom client-side sobre 25 ítems: “no veo mis cursos” sin mensaje | `courses-list.ts:59-80`; `html:50-56` | Paginación engañosa |
| Buscador con enums en inglés | `teacher-assignments-list.ts:41-44`; `enrollments-list.ts:77-82` | Buscar “Principal”/“Activa” da 0 |
| Errores de borrado invisibles | `course-detail.ts:300-303,334-337`; `enrollment-detail.ts:182` | Fallo silencioso |
| UUIDs crudos: docente-guía, año de la matrícula, `course_subject` | `course-detail.html:69-72`; `enrollment-detail.html:61-64`; `teacher-assignment-detail.html:67-70` | Ilegible para el operador |
| `stl-select` sin placeholder: se ve la primera opción pero el control sigue `''` | `select.component.html:23-28`; `courses-list.html:122-137` | `required` falla con un valor “visiblemente elegido” |
| Capacidad/horas/carga con `stl-text-input` (string) sobre DTO numérico | `courses-list.html:148-155`; `course-detail.html:161-167` | JSON inválido si el usuario edita el número (**inferido**) |
| Los 7 estados sin derivar transiciones legales | `enrollment-detail.ts:27-35` | Intentos condenados con error genérico |
| `listCourseSubjects` sin `page_size` y vínculos de estudiante a 25 | `course-detail.ts:381-395`; `student-detail.ts:366` | Truncamiento silencioso |

---

## 10. Horarios

> **Estado vigente (ADR-0022):** el módulo de Aulas se retiró y la creación de
> bloques se simplificó. Las secciones 10.2–10.4 describen el diagnóstico
> previo y se conservan como histórico; la descripción vigente es la de
> «Estado actual» al final de esta sección.

Feature `/scheduling` — 5 pantallas. Modelo: **aula** + **bloque horario** (curso,
materia, docente, día, franja, lapso opcional).

### 10.1 Home — `/scheduling`

| Campo | Valor |
|---|---|
| Componente | `scheduling/home/home.component.ts:7` |
| Rol | Todos (`schedule.read`); banner solo para `teacher` |
| Sale hacia | `/scheduling/schedule-slots` |
| API | Ninguna |

Copy del banner para docente incluye jerga interna: “(per **TeacherScope**)”.

### 10.2 Aulas — `/scheduling/classrooms` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `classrooms-list.component.ts:21` · `classroom-detail.component.ts:34` |
| Rol | Ver: todos. Crear/Editar/Eliminar: `classroom.manage` (director/coordinator), sin gating visual |
| API | `GET/POST /classrooms` · `GET/PATCH/DELETE /classrooms/{id}` |
| Estados | empty · no-matches · error silenciado · detalle: solo 404 |

- Listado: badge de código, nombre, “N puestos”. `PAGE_SIZE 25`.
- Alta: Código\* (1–30, único **global**, incluso frente a aulas borradas),
  Nombre, Capacidad (sin validador en cliente; default 30 en backend).
- Detalle: código, nombre, capacidad, timestamps; edita los tres campos.
- **No muestra los bloques del aula** ni enlaza a un listado filtrado → la pregunta
  natural “¿dónde se usa esta aula?” no tiene respuesta en la UI.
- Microcopy contradictorio: “Único entre aulas activas” (es global) y “Vacío para borrar
  (no recomendado)” sobre un campo `required`.

### 10.3 Bloques horarios — `/scheduling/schedule-slots` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `schedule-slots-list.component.ts:58` · `schedule-slot-detail.component.ts:54` |
| Rol | Ver: todos (el backend aplica TeacherScope). Escribir: `schedule.manage` |
| API | `GET/POST /schedule-slots` · `GET/PATCH/DELETE /schedule-slots/{id}` |
| Estados | empty · no-matches · error silenciado · detalle: solo 404 |

- Listado: badge de aula, “{Día} · HH:MM–HH:MM”, “Sección X”. **No muestra año, lapso,
  materia ni docente.**
- **Wizard de alta (3 pasos)**:
  1. Año escolar\* + Lapso (opcional) + Curso\*.
  2. Materia del curso\* + Docente (asignación)\*.
  3. Aula (opcional) + Día (1–7) + Hora inicio/fin (texto libre).
- El **año elegido no se envía**: el backend lo deriva del curso. Los cursos no se filtran
  por año, así que se puede combinar año mostrado y curso de otro año.
- No se valida formato `HH:MM` ni `fin > inicio`; los helpers prometen ambas cosas.
- Al crear, el bloque se antepone a la lista aunque el servidor ordena por día/hora.
- Detalle: día, franja, año, lapso, curso, aula, timestamps; **omite materia y docente**,
  es decir, justo lo que identifica el bloque. Edita lapso, aula, día y horas.

### 10.4 Representación del horario y conflictos

- **No hay grilla semanal.** No existe componente de calendario: el “horario” es una
  `<ul>` de tarjetas en 2 columnas, ordenada por día/hora. Sin vista por curso, docente,
  aula ni día.
- El backend **sí** soporta filtros (`course_id`, `teacher_employee_id`, `classroom_id`,
  `day_of_week`, `school_year_id`, `term_id`) y el servicio los reenvía, pero ninguna
  pantalla los usa.
- Los conflictos se detectan **solo en el backend** (transacción con `FOR UPDATE` sobre
  curso → empleado → aula). La UI tiene copy preparado para los 3 códigos
  (`course_schedule_conflict`, `teacher_schedule_conflict`, `classroom_schedule_conflict`)
  pero **nunca se muestra** por el desajuste de `err.error.error`.

**Flujo de creación de bloque**

```mermaid
flowchart TD
    A["Crear bloque"] --> B["Paso 1: año + lapso + curso"]
    B --> C["Paso 2: materia + asignación docente"]
    C --> D["Paso 3: aula + día + horas"]
    D -->|"POST /schedule-slots (sin school_year_id)"| E{"Backend deriva año del curso<br/>y docente de la asignación"}
    E -->|"201"| F["Bloque creado<br/>(prepend, fuera de orden)"]
    E -->|"409 course_schedule_conflict"| G["Error genérico"]
    E -->|"409 teacher_schedule_conflict"| G
    E -->|"409 classroom_schedule_conflict"| G
```

**Fricciones del feature**

| Hallazgo | Evidencia | Impacto |
|---|---|---|
| Códigos de error leídos un nivel de más (`err?.error?.error`) — **resuelto**: `scheduleOverlapCopy` está activo en el detalle y listado de bloques | `scheduling.types.ts:134`; `schedule-slot-detail.component.ts:226,263`; `schedule-slots-list.component.ts:494` | El mensaje de solape sí se muestra (hallazgo histórico) |
| Capacidad como string desde `stl-text-input` | `classrooms-list.ts:66,131-135`; `classroom-detail.ts:55,113-116` | Crear/editar aula con capacidad falla (**inferido**) |
| Horas como texto libre, sin `type=time`, pattern ni comparación | `schedule-slots-list.html:176-191` | 400 frecuentes sin pista |
| El año del wizard no se envía y los cursos no se filtran por año | `schedule-slots-list.ts:264-273,301-313` | Bloque creado en un año distinto del mostrado |
| Selector de docente incluye asignaciones **inactivas** y no muestra el nombre (solo `employee_code · role`) | `schedule-slots-list.ts:358-371` | 409 evitable e imposible distinguir docentes sin código |
| `stl-select` sin placeholder: el “Año escolar” se ve elegido pero `required` falla y “Siguiente” no avanza | `select.component.html:10-26`; `schedule-slots-list.ts:216-231` | Trampa de validación |
| Detalle omite materia y docente; listado solo “Sección X” | `schedule-slot-detail.html:49-82` | No se puede auditar el horario |
| Sin vistas ni filtros por curso/docente/aula | `schedule-slots-list.ts:165-183` | Feature incompleto: “todo el colegio, 25 por página” |
| Escritura visible para `teacher`/`administrative` | `classrooms-list.html:8-15`; `schedule-slots-list.html:8-15` | 403 |
| Borrado en silencio y `editError` reutilizado | `classroom-detail.ts:158-160`; `schedule-slot-detail.ts:218-225` | El usuario cree que borró |
| Cerrar con backdrop/ESC descarta el wizard de 3 pasos sin confirmar | `form-dialog.ts:99-104` | Pérdida de datos |

### 10.5 Estado actual tras ADR-0022

- **Navegación:** un único enlace «Horarios» (`/scheduling/schedule-slots`).
  Las antiguas URLs `/scheduling/classrooms[/:id]` redirigen a Horarios.
- **Filtros:** Año escolar (activo por defecto) y Curso. La grilla semanal es
  la vista por defecto; la lista sigue disponible como vista secundaria.
- **Alta:** si hay curso seleccionado, el modal toma ese curso y solo pide
  **Materia del curso, Día, Hora inicio y Hora fin** (4 campos). Si el filtro
  está en «Todos», el modal muestra además el selector de Curso. El docente se
  muestra como texto de solo lectura, deducido de la asignación `primary`
  activa; si no hay, un aviso inline indica que se asigne en
  Matrícula › Asignaciones y el envío se bloquea sin deshabilitar el botón.
- **Bloque anual:** en Preescolar y Primaria no se ofrece «Lapso»; `term_id`
  queda `null`.
- **Persistencia:** `POST /schedule-slots` no envía `teacher_assignment_id`;
  el backend resuelve el docente y deriva el año del curso. El payload de aulas
  no existe y el contrato ya no expone `classroom_id` ni los códigos de error
  de aula.
- **Docente:** «Mi Horario» conserva su alcance por `TeacherScope` y ya no
  muestra columna ni badge de aula.

---

## 11. Calificaciones

Feature `/grading` — 8 pantallas. Dos ejes: **régimen** (derivado del nivel) y
**alcance del docente** (`can_write`, `via_homeroom_view`).

### 11.1 Regímenes y cómo cambia la UI

| Régimen | Etapa | Nota por evaluación | Cierre de lapso | Cierre anual |
|---|---|---|---|---|
| `descriptive` | Preescolar | Progreso: Iniciado / En proceso / Consolidado | `descriptive_summary` por estudiante | Estado `promoted` |
| `qualitative_primary` | Primaria | Literal EBRA: E / B / R / A | Síntesis por moda | Literal A–E consolidado |
| `quantitative_1_20` | Bachillerato | Numérica 1.00–20.00 | Promedio ponderado; pesos deben sumar 100 % | Media de 3 lapsos + `CEIL` |

La UI **nunca** pregunta el régimen: lo recibe en el payload (`grading_regime`). En
cambio, algunos formularios ofrecen los tres tipos de nota a la vez (ver fricciones).

### 11.2 Home — `/grading`

| Campo | Valor |
|---|---|
| Componente | `grading/home/home.component.ts:29` |
| Rol | Todos (`grade.read`); banner solo `teacher` |
| Sale hacia | Gradebook con `?course_subject_id&term_id`; 5 tarjetas (evaluaciones, notas, lapsos, anuales, boletín) |
| API | `GET /my-scope` |
| Estados | “Cargando tu alcance…” · error “No se pudo cargar tu alcance.” · si no hay materias, el picker **no se renderiza** y no hay copy |

- `my-scope` devuelve las materias del actor con `can_write` y `available_terms`.
- El picker preselecciona la primera materia y el primer lapso; **ignora `can_write`**.
- Badges de “Etapas en tu alcance”.

### 11.3 Gradebook — `/grading/gradebook`

| Campo | Valor |
|---|---|
| Componente | `gradebook/gradebook.component.ts:39` |
| Rol | Escritura celda a celda solo si `can_write && evaluation.status === 'published'` |
| Llega desde | Solo el picker del home (query params); deep link sin params → error |
| API | `GET /gradebook?course_subject_id&term_id` · `PUT /evaluations/{ev}/grades/{enr}` |
| Estados | loading · error específico si 404 (“no está en tu alcance”) · sin evaluaciones publicadas · sin matrículas · `saveError` global |

- Matriz: filas = matrículas activas del curso; columnas = evaluaciones `published` /
  `closed`; última columna “Lapso” con el resultado (`quantitative_final` /
  `qualitative_ebra` / `descriptive_summary`).
- Editor por régimen: `input type=number` 1–20 (paso 0.01), select EBRA o select de progreso.
- Guardado **on change** (blur/Enter), spinner por celda; validación local del formato.
  Si el backend falla, el input **no revierte** el valor tecleado.
- Evaluaciones `closed` quedan de solo lectura **sin indicador** de por qué.
- Banner “Vista como Docente Guía” y banner “Consulta en solo lectura”.
- Celdas sin `aria-label` (dependen del contexto de tabla).

**Quién puede escribir en el gradebook**

| Actor | `can_write` | Cómo se ve |
|---|---|---|
| Docente con asignación activa a la materia | ✓ | Celdas editables en evaluaciones `published` |
| Docente guía de la sección (otra materia) | ✗ | Banner + solo lectura |
| Directivos sin asignación | ✗ | Solo lectura del año activo |
| Administrative | ✗ | Solo lectura |

### 11.4 Evaluaciones — `/grading/evaluations` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `evaluations-list.component.ts:57` · `evaluation-detail.component.ts:23` |
| Rol | Escribir: `evaluation.manage` (director/coordinator/teacher). El botón “Crear” del listado se muestra a todos |
| API | `GET/POST /course-subjects/{cs}/evaluations` · `GET/PATCH/DELETE /evaluations/{id}` |
| Estados | empty · no-matches · error de listado silenciado · detalle: solo 404 |

- El listado exige **Curso + Materia** (y opcional Lapso); sin contexto muestra
  “Selecciona un curso y una materia”.
- **Wizard de 3 pasos**: Año + Curso → Materia + docente + Lapso → Título\* (150),
  Peso % (0.01–100), Fecha (`stl-date-input`), Descripción.
  No valida la suma de pesos (409 `evaluation_weight_exceeded`).
- Listado en tarjetas: título, estado, `#número`, peso, fecha de entrega.
- Detalle: todo lectura (el servicio tiene `updateEvaluation` pero **no hay UI de
  edición**). Acciones por estado:
  - `draft` → Publicar · Cancelar · Eliminar.
  - `published` → Cerrar · Cancelar.
  - `closed` / `cancelled` → terminales.
  - **Cerrar y Cancelar no piden confirmación**; Eliminar sí.

### 11.5 Notas — `/grading/grades` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `grades-list.component.ts:72` · `grade-detail.component.ts:61` |
| Rol | Escribir: `grade.manage`; el botón “Registrar nota” se muestra a todos |
| API | `GET /course-subjects/{cs}/grades` · `PUT /evaluations/{ev}/grades/{enr}` · `POST …/void` |
| Estados | empty · no-matches · detalle exige **3 query params** |

- Listado en tarjetas: badge de nota, título de evaluación, fecha/hora, EBRA, badge “Guía”,
  observación. **No muestra al estudiante.**
- **Wizard de alta (3 pasos)**: Año + Curso → Materia → Evaluación\* + Matrícula\* +
  tres campos de nota simultáneos (Numérica, EBRA, Progreso) + Observación.
  Valida “exactamente un tipo” pero **no consulta el régimen** → en Primaria se puede
  enviar numérica y recibir `409 grade_regime_mismatch`.
- Detalle: badge grande, título de evaluación, UUID de materia y de matrícula,
  observación, “Sustituye a”, bloque de anulación.
  - **Corregir**: modo inicial siempre `quantitative`, selector de tipo, valor,
    observación y **Motivo\*** que **nunca se envía**.
  - **Anular**: motivo\* → `POST …/void` → navega al listado.
  - La corrección reutiliza `PUT` (el backend anula la vigente y crea otra con
    `supersedes_grade_id`).
- El detalle busca la nota dentro de **una** página de 50 → deep links viejos pueden dar
  “no encontrada”.

### 11.6 Resultados por lapso — `/grading/term-results` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `term-results-list.component.ts:28` · `term-result-detail.component.ts:23` |
| Rol | Ver: todos. Cerrar lapso: `grade.manage`; botón visible para todos y para el guía |
| API | `GET /course-subjects/{cs}/term-results` · `POST /course-subjects/{cs}/terms/{term}/results/calculate` |
| Estados | empty “No hay resultados por lapso todavía / Cierra el lapso…” · error de listado silenciado |

- Filtros: Curso\* → Materia\* → Lapso (con opción “Todos los lapsos”).
- Botón **“Cerrar lapso”**: un clic, **sin confirmación**; envía `{}` y reporta
  “Lapso cerrado: N estudiante(s); M sin notas válidas.”
- Tarjetas: badge de nota, lapso, “Calculado …”, resumen descriptivo, badge guía.
  **No identifican al estudiante** (solo `enrollment_id` en el detalle).
- Detalle: UUIDs crudos, bloque “Cerrado”, resumen descriptivo; sin acciones.
- Re-cerrar sobrescribe `closed_at`/`closed_by` y desincroniza anuales ya calculados.

### 11.7 Resultados anuales — `/grading/annual-results` y `/:id`

| Campo | Valor |
|---|---|
| Componentes | `annual-results-list.component.ts:26` · `annual-result-detail.component.ts:29` |
| Rol | Ver: todos. Cerrar año: `grade.manage`. Reparación: `grade.manage` + estado |
| API | `GET /course-subjects/{cs}/annual-results` · `POST …/annual-result/calculate` · `GET /annual-results/{id}` · `POST /annual-results/{id}/remediation` |
| Estados | empty · no-matches · error silenciado · detalle: 404 |

- Filtros: Curso\* → Materia\*. Búsqueda por código de estudiante o matrícula (carga
  `listEnrollments` para mapear el UUID).
- **“Cerrar año”**: un clic, sin confirmación; reporta
  “Cierre anual completado: N estudiante(s); M sin los 3 lapsos completos.” — pero
  `skipped` también incluye estudiantes sin notas válidas, y no se identifican.
- Tarjetas: badge final, matrícula, estado, “Cerrado {fecha}”, “Reparación: {nota}”.
- Detalle: promedio anual (con decimales), definitiva (`CEIL`), literal (Primaria),
  cerrado, bloque de reparación. **No muestra estudiante ni materia.**
- **Reparación** (solo Bachillerato y solo `in_remediation`): nota\* 1–20, fecha opcional,
  notas opcionales. Copy: “Si alcanza 10.00 el estudiante aprueba; por debajo queda
  aplazado.” El resultado reemplaza el objeto y cierra el modal.

### 11.8 Boletín — `/grading/report-card`

| Campo | Valor |
|---|---|
| Componente | `report-card/report-card.component.ts:28` |
| Rol | Roles globales + Docente/Profesor Guía del curso; otro docente → 403 |
| API | `GET /enrollments/{id}/report-card` + `GET /courses`, `/courses/{id}/subjects`, `/enrollments?course_id`, `/school-years/{id}/terms` |
| Estados | loading · error (409/403/genérico) · sin empty state |

- Selector Curso\* → Matrícula\*, botón “Ver boletín” (no auto-carga).
- Cabecera: nombre del estudiante, nivel · sección, badge “Promedio general” (solo
  Bachillerato) y “Literal integral” (Primaria).
- Tabla: materia × 3 lapsos + columna Anual + Estado (`promoted`, `passed`,
  `in_remediation`, …). Celdas: `quantitative_final ?? qualitative_ebra ??
  descriptive_summary ?? '—'`.
- **No hay impresión ni exportación** (`window.print`, `@media print` o descarga).
- **No ordena por `report_card_order`** aunque el campo viene en el payload: el orden es
  el del backend (por `id`).
- Cambiar de matrícula **no limpia** el boletín anterior hasta pulsar “Ver boletín”.
- El copy del 403 dice que solo el Docente de Aula/Guía puede consultarlo, pero el backend
  también autoriza a directivos y administrativos.

**Flujo de cierre de período**

```mermaid
flowchart TD
    A["Home /grading<br/>picker materia + lapso"] --> B["Gradebook"]
    B -->|"PUT por celda"| C["Notas por evaluación"]
    C --> D["/grading/term-results"]
    D --> E["Cerrar lapso (1 clic)"]
    E -->|"Bachillerato: pesos == 100%"| F["resultado del lapso"]
    E -->|"409 evaluation_weights_incomplete"| G["Error genérico"]
    E -->|"Preescolar: envía {} → 400"| H["No se puede cerrar"]
    F --> I["/grading/annual-results"]
    I --> J["Cerrar año (1 clic)"]
    J --> K{"¿in_remediation?"}
    K -->|"sí (solo Bachillerato)"| L["Registrar reparación"]
    K -->|"no"| M["promoted / passed / failed"]
    L --> N["passed_remediation / failed"]
    M --> O["/grading/report-card"]
    N --> O
```

**Fricciones del feature**

| Hallazgo | Evidencia | Impacto |
|---|---|---|
| Las pantallas de notas **no identifican al estudiante** (ni listado ni detalle, solo `enrollment_id`) | `grades-list.html:90-131`; `grade-detail.html:78-81`; `grading.types.ts:113-130` | No se sabe de quién es la nota |
| Notas descriptivas (Preescolar) se muestran como `—`: `formatGrade` solo cubre numérica/EBRA | `utils/grading-presentation.ts:135-145`; `grade-detail.html:9-11` | Régimen descriptivo ilegible |
| “Corregir” exige Motivo pero no lo envía (el backend registra uno fijo en inglés) | `grade-detail.html:183-190`; `grade-detail.ts:196-220`; backend `grades.rs:89-95` | Auditoría engañosa |
| Diálogo de corrección abre siempre en Numérica y permite cambiar de tipo sin conocer el régimen | `grade-detail.ts:171,185-187` | 409 `grade_regime_mismatch` |
| “Anular nota” usa `stlDialogFooter`, que **no existe** como directiva: el bloque cae en el body y se duplica el footer | `grade-detail.html:215-237` | Modal roto visualmente |
| El wizard de notas ofrece evaluaciones `draft`/`closed` | `grades-list.ts:451-465` | 409 `evaluation_not_published` |
| **No hay captura del resumen descriptivo de Preescolar**: el cierre envía `{}` y el backend lo exige | `term-results-list.ts:206-207`; `grading.service.ts:135`; backend `preschool.rs:30-35` | Cerrar lapso de Preescolar siempre falla |
| Acciones masivas (“Cerrar lapso”, “Cerrar año”) sin confirmación y sobrescriben resultados ya cerrados | `term-results-list.html:8-16`; `annual-results-list.html:8-16` | Re-cierre accidental desincroniza anuales |
| Fallo de listado se presenta como “vacío” | `term-results-list.ts:136-138`; `annual-results-list.ts:124` | Incita a recalcular sobre un error |
| Detalles en blanco ante 403/500 | `term-result-detail.ts:72-78`; `annual-result-detail.ts:81-86` | Sin diagnóstico |
| Resultado anual no identifica estudiante ni materia | `annual-result-detail.html:6-39,53-83` | Imposible verificar la reparación |
| “Cerrado” muestra la fecha de reparación | `annual-results-list.ts:168-173` | Cronología falsa |
| `skipped` mal atribuido y sin detalle | `annual-results-list.ts:196-198` | No se sabe a quién corregir |
| Boletín sin orden por `report_card_order` | `report-card.html:104-121`; `grading.types.ts:261` | Materias en orden arbitrario |
| Boletín conserva el documento anterior al cambiar de matrícula | `report-card.ts:59-68` | Riesgo de leer notas del alumno equivocado |
| Sin impresión/exportación del boletín | sin `window.print`/`@media print` | El flujo muere en pantalla |
| `administrative` y guías ven botones de escritura que dan 403 | `term-results-list.html:11`; `annual-results-list.html:11`; `permissions.ts:69-89` | Fricción sistemática |

---

## 12. Journeys end-to-end

### 12.1 Puesta en marcha del colegio (día 1, rol Director)

```mermaid
flowchart TD
    A["/identity/setup<br/>crear Director"] --> B["Login"]
    B --> C["Calendario › Crear año escolar<br/>planned + 3 lapsos"]
    C --> D["Calendario › Activar año"]
    D --> E["Directorio › Empleados<br/>docentes, coordinación, administración"]
    E --> F["Matrícula › Materias<br/>regulares y especialidades"]
    F --> G["Matrícula › Cursos<br/>nivel + sección + capacidad"]
    G --> H["Curso › Agregar materias"]
    H --> I["Curso › Editar → Docente-guía<br/>(autoasigna primary en Preescolar/Primaria)"]
    I --> J["Horarios › Aulas"]
    J --> K["Horarios › Bloques<br/>año/curso/materia/docente/aula"]
    K --> L["Directorio › Estudiantes + Representantes"]
    L --> M["Matrícula › Matrículas<br/>estudiante + curso"]
    M --> N["Calificaciones › Evaluaciones"]
```

Dependencias duras:

| Para crear… | Debe existir antes | Regla que puede romperlo |
|---|---|---|
| Curso | Año abierto + nivel | `409 school_year_closed`; unicidad `(año, nivel, sección)` |
| Materia del curso | Curso + materia | `409 course_subject_already_in_course` |
| Asignación | Materia del curso + empleado activo | `409 teacher_assignment_multiple_primary`, `_duplicate` |
| Matrícula | Estudiante + curso | cupo, unicidad por año/curso, año abierto |
| Bloque | Curso + materia + asignación activa + aula | anti-solape curso/docente/aula |
| Evaluación | Materia del curso + lapso | pesos ≤ 100 % |
| Nota | Evaluación `published` + matrícula | un solo tipo por régimen |

**Puntos donde el journey se corta hoy:** el alta de curso y de materia no se puede
enviar con el botón (§15.1); el docente-guía no se puede fijar en el alta; el selector de
docentes no carga para `teacher`; los formularios numéricos pueden enviar strings.

### 12.2 Matricular a un estudiante nuevo

```
/directory/students → Crear estudiante (wizard 3 pasos: persona + documento + código)
   ↓ (obliga a número de documento; si se omite → 400)
/directory/students/:id → Vincular representante
   ↓ (solo primera página de guardians; si no está, no se puede crear aquí)
/enrollment/enrollments → Crear matrícula
   ↓ (estudiante de los primeros 100; curso de los primeros 100)
/enrollments/:id → Cambiar status
```

Fricciones: documento obligatorio aunque la UI no lo marque; selección limitada a 100
registros; errores de cupo/duplicado genéricos; estados terminales ofrecidos igualmente.

### 12.3 Ciclo de un lapso (docente)

```
/grading (picker: materia + lapso)
   → /grading/gradebook         [edita celdas publicadas]
   → /grading/evaluations       [crea y publica evaluaciones]
   → /grading/grades            [registra, corrige, anula]
   → /grading/term-results      [cierra lapso]
   → /grading/report-card       [consulta boletín]
```

- El docente solo ve sus materias (`my-scope`) y escribe donde tiene asignación activa.
- Como Docente Guía de otra materia: banners de solo lectura en gradebook, evaluaciones y
  notas, pero **los botones de cierre de lapso/año siguen activos** → 403.
- Preescolar no puede cerrar lapso desde la UI (no hay captura del resumen descriptivo).

### 12.4 Cierre de año y reparación

```
/grading/annual-results → Curso + Materia → "Cerrar año"
   ↓ (omite estudiantes sin los 3 lapsos; reporta solo contadores)
/grading/annual-results/:id
   ↓ si status = in_remediation y rol con GradeManage
"Registrar reparación" → nota 1–20 → passed_remediation | failed
   ↓
/report-card → boletín (sin impresión)
```

### 12.5 Alta de personal (empleado) — resuelto en Etapa 2

```
/directory/employees → Crear empleado (persona inline)
   ↓
Ficha del empleado → tarjeta «Acceso al sistema» (Director/Coordinador)
   ↓
Sin cuenta: «Habilitar acceso» → POST /users (usuario + email + contraseña)
   ↓
Cuenta vinculada por employee_id; el rol se deriva de employee_type
   ↓
Con cuenta: «Restablecer contraseña» → POST /users/{id}/reset-password
```

El backend expone ahora `/api/v1/users` (`controllers/users.rs`) con `UserRead`
para consultar y `UserManage` para crear/resetear (ver ADR-0003). El alta de
empleado sigue sin crear la cuenta automáticamente: habilitarla es un paso
explícito y auditado en la ficha. El portal docente (`/teacher`) sigue siendo un
placeholder.

### 12.6 Recuperación de contraseña

```
Login → "¿Olvidaste tu contraseña?" → /identity/forgot
   → POST /auth/forgot (200 siempre)
   → correo con enlace (stub en dev/test)
   → /identity/reset?token=...
   → POST /auth/reset → /identity/login?reset=1
```

Fricción: sin `?token=` el formulario queda inerte sin mensaje.

---

## 13. Inventario de componentes compartidos

`frontend/src/app/shared/` — 15 piezas. Todas standalone.

| Componente | Selector | Propósito | Inputs / Outputs clave | Usado en |
|---|---|---|---|---|
| `form-dialog` | `stl-form-dialog` | Modal de formulario sobre `<dialog>` nativo | `open, title, submitLabel, cancelLabel, submitting, errorMessage, formId, customFooter` / `openChange, cancel` | **22 instancias**: enrollment 10, directory 6, grading 3, scheduling 3 |
| `wizard-form-dialog` | `stl-wizard-form-dialog` | Wizard 2–3 pasos con footer propio | `open, title, steps, currentStep, submitting, errorMessage, formId` / `openChange, cancel, next, previous, submit` | **7 pantallas**: directory personas/empleados/estudiantes/representantes, grading evaluaciones/notas, scheduling bloques |
| `wizard-steps` | `stl-wizard-steps` | Stepper presentacional | `steps, currentIndex` | dentro del wizard |
| `confirm-dialog` | `stl-confirm-dialog` | Confirmación destructiva | `open, title, message, confirmLabel, cancelLabel, confirmTone` / `openChange, confirm, cancel` | **13 instancias**: directory 5, enrollment 5, scheduling 2, grading 1 |
| `date-input` | `stl-date-input` | Fecha con calendario; ISO al control, DD/MM/AAAA al usuario | `inputId, label, helperText, placeholder, required, invalid, touched, min, max` | 11 templates |
| `password-input` | `stl-password-input` | Contraseña con toggle | `inputId, autocomplete, placeholder, minlength, maxlength, required` | login, setup, reset |
| `select` | `stl-select` | Select base | `inputId, label, helperText, placeholder, required, options, invalid, touched` | 22 templates |
| `text-input` | `stl-text-input` | Input base (solo tipos texto) | `type(text\|email\|search\|tel\|url), …` | 25 templates |
| `avatar-pill` | `stl-avatar-pill` | Iniciales + email + expiración | `email, expiresAt` | shell, account |
| `bottom-sheet` | `stl-bottom-sheet` | Panel inferior | `open, title` / `closed` | nav móvil |
| `coming-soon` | `stl-coming-soon` | Módulo en construcción | `featureName, featureDescription, icon` | `/teacher` |
| `starfield` | `stl-starfield` | Estrellas SVG animadas | `count, seed, opacityMin, opacityMax` | setup |
| `constellation-backdrop` | `stl-constellation-backdrop` | Constelación decorativa | `variant(login\|setup), opacity` | login, setup, forgot, reset |
| `wordmark` | `stl-wordmark` | Isotipo + nombre | `size(sm\|lg)` | shell + pantallas de identidad |
| `overlay-host` (servicio) | — | Reubica `.cdk-overlay-container` dentro del dialog abierto | `attachTo(el)`, `restore()` | form-dialog, confirm-dialog |

**Contratos que conviene conocer:**

- `form-dialog` **exige** `[formId]` para que el botón de submit funcione; su default es
  `''` y el resto de features lo pasan… salvo matrícula (§15.1).
- `confirm-dialog` cierra el diálogo en el mismo click de confirmar y **no** tiene slot de
  error ni estado `submitting` → ningún fallo de borrado se puede mostrar dentro.
- `wizard-form-dialog` emite `cancel` sin `openChange`: el consumidor debe cerrar.
- `date-input` abre el calendario al recibir foco y solo lo cierra por Esc o click fuera
  (no por blur).
- `select` sin `placeholder` muestra la primera opción con el control en `''`.

---

## 14. Mapa global de endpoints

Prefijo `/api/v1`. Permisos en notación del backend (`XxxRead` / `XxxManage`) y del
frontend (`xxx.read` / `xxx.manage`).

### Identidad

| Método | Path | Permiso | Notas |
|---|---|---|---|
| POST | `/auth/login` | público | `identifier` = email o username |
| POST | `/auth/bootstrap` | público | 409 `bootstrap_done` si ya hay director |
| POST | `/auth/forgot` | público | 200 siempre |
| POST | `/auth/reset` | público | token de un uso |
| GET | `/auth/current` | autenticado | no usado por el frontend |
| GET | `/users?page&page_size&employee_id` | `UserRead` | listado de cuentas |
| GET | `/users/{id}` | `UserRead` | detalle de cuenta |
| POST | `/users` | `UserManage` | alta para un empleado activo; 409 `employee_already_has_user`, `username_taken`, `email_taken` |
| POST | `/users/{id}/reset-password` | `UserManage` | reset administrativo directo |

### Calendario

| Método | Path | Permiso frontend |
|---|---|---|
| GET/POST | `/school-years` | `academic_calendar.read` / `.manage` |
| GET/PATCH | `/school-years/{id}` | `.read` / `.manage` (`status` solo `active`/`closed`) |
| GET | `/school-years/{id}/terms` | `.read` |
| GET/PATCH | `/school-years/{id}/terms/{termId}` | `.read` / `.manage` |
| GET | `/academic-levels`, `/academic-levels/{id}` | `.read` |
| PATCH | `/academic-levels/{id}` | `.manage` (solo `is_active`) |

### Directorio

| Método | Path | Permiso |
|---|---|---|
| GET/POST | `/people` · GET/PATCH/DELETE `/people/{id}` | `person.read` / `person.manage` |
| GET | `/people/{id}/profiles` | `person.read` (empleado/estudiante/representante activos) |
| GET/POST | `/employees` · GET/PATCH/DELETE `/employees/{id}` | `employee.read` / `employee.manage` |
| GET/POST | `/students` · GET/PATCH/DELETE `/students/{id}` | `student.read` / `student.manage` |
| GET/POST | `/students/{id}/guardians` | `guardian.read` / `student.manage` |
| DELETE | `/students/{id}/guardians/{guardianId}` | `student.manage` |
| GET/POST | `/guardians` · GET/PATCH/DELETE `/guardians/{id}` | `guardian.read` / `guardian.manage` |

### Matrícula

| Método | Path | Permiso |
|---|---|---|
| GET/POST | `/subjects` · GET/PATCH/DELETE `/subjects/{id}` | `subject.read` / `subject.manage` |
| GET/POST | `/courses` · GET/PATCH/DELETE `/courses/{id}` | `course.read` / `course.manage` |
| GET/POST | `/courses/{id}/subjects` | `course_subject.read` / `.manage` |
| GET/PATCH/DELETE | `/courses/{id}/subjects/{csId}` | `.read` / `.manage` |
| GET/POST | `/teacher-assignments` · GET/PATCH/DELETE `/{id}` | `teacher_assignment.read` / `.manage` |
| GET/POST | `/enrollments` · GET/PATCH/DELETE `/{id}` | `enrollment.read` / `.manage` |

### Horarios

| Método | Path | Permiso |
|---|---|---|
| GET/POST | `/schedule-slots` · GET/PATCH/DELETE `/{id}` | `schedule.read` / `.manage` |

Filtros vigentes de `/schedule-slots`: `school_year_id`, `course_id`, `q` (día,
curso, materia o docente) y `day_of_week`. El docente se deduce en el backend
de la asignación `primary` activa de la materia.

### Calificaciones

| Método | Path | Permiso |
|---|---|---|
| GET | `/my-scope` | `grade.read` |
| GET | `/gradebook?course_subject_id&term_id` | `grade.read` |
| GET/POST | `/course-subjects/{cs}/evaluations` | `evaluation.read` / `.manage` |
| GET/PATCH/DELETE | `/evaluations/{id}` | `.read` / `.manage` |
| GET | `/course-subjects/{cs}/grades` | `grade.read` |
| PUT | `/evaluations/{ev}/grades/{enr}` | `grade.manage` |
| POST | `/evaluations/{ev}/grades/{enr}/void` | `grade.manage` |
| GET | `/course-subjects/{cs}/term-results` | `grade.read` |
| POST | `/course-subjects/{cs}/terms/{term}/results/calculate` | `grade.manage` |
| GET | `/course-subjects/{cs}/annual-results` | `grade.read` |
| POST | `/course-subjects/{cs}/annual-result/calculate` | `grade.manage` |
| GET | `/annual-results/{id}` | `grade.read` |
| POST | `/annual-results/{id}/remediation` | `grade.manage` |
| GET | `/enrollments/{id}/report-card` | `grade.read` + regla de guía |

### Sobre de datos

```json
// Listado paginado (todos los GET de colección)
{ "items": [], "page": 1, "page_size": 25, "total_pages": 0, "total_items": 0 }

// Error estándar
{ "error": "course_year_level_section_taken", "description": "…" }

// Forma que entrega el interceptor al componente
{ "status": 409, "error": "course_year_level_section_taken", "message": "…" }

// PATCH del directorio: campo ausente conserva, null limpia
{ "birth_date": null, "ended_on": null, "exit_date": null, "admission_date": null }
```

---

## 15. Hallazgos consolidados

Tabla maestra, ordenada por severidad. `B` = bloqueante, `A` = alto, `M` = medio,
`b` = bajo. La columna “Alcance” indica cuántas pantallas/archivos toca.

| # | Sev | Hallazgo | Alcance | Evidencia |
|---|---|---|---|---|
| 1 | **B** | `[formId]` ausente en los `stl-form-dialog` de matrícula ⇒ el botón del footer no dispara `ngSubmit`; con ≥2 campos de texto, Enter tampoco resuelve la sumisión implícita | 10 diálogos / todo el feature | `form-dialog.ts:57` + `form-dialog.html:37-41`; `courses-list.html:109-116` y 9 más |
| 2 | **B** | Cierre de lapso en **Preescolar** siempre falla: la UI no captura `descriptive_summary` y envía `{}` | 1 pantalla / 1 régimen | `term-results-list.ts:206-207`; backend `preschool.rs:30-35` |
| 3 | **B** | Alta de persona sin número de documento → 400: `document_type` viaja siempre y el número es opcional en la UI | 4 wizards de alta | `people-list.ts:218-219`; `views/directory.rs:160-178` |
| 4 | **A** | **Contrato de error desalineado en ~30 sitios**: los componentes leen `err.error.message` o `err.error.description`; el interceptor entrega `err.error` como **string** y el texto en `err.message` | 30 handlers en 7 features | `core/http/error.interceptor.ts:34-41` vs `courses-list.ts:194`, `people-list.ts:237`, `scheduling` ×4, `grading` ×6 |
| 5 | **A** | Escritura visible sin permiso: botones Crear/Editar/Eliminar en casi todas las pantallas para roles de solo lectura; `roleGuard` es un stub | 20+ pantallas | `core/auth/role.guard.ts:3-5`; `permissions.ts`; p. ej. `subjects-list.html:8-15` |
| 6 | **A** | Fallo de carga = **empty falso** en todos los listados (el handler solo apaga `loading`) | 12 listados | p. ej. `people-list.ts:139-141`, `classrooms-list.ts:87-89`, `term-results-list.ts:136-138` |
| 7 | **A** | **Pérdida de dato silenciosa al editar persona**: el modal precarga `email: ''` y guarda `''` | 1 pantalla | `person-detail.ts:158,188`; backend `people.rs:146-148` |
| 8 | **A** | “Corregir nota” exige un motivo que **nunca se envía** (el backend registra uno fijo en inglés) | 1 pantalla | `grade-detail.html:183-190`; `grade-detail.ts:196-220` |
| 9 | **A** | Notas y resultados **no identifican al estudiante** (listados de notas y de lapsos; detalles con UUIDs) | 4 pantallas | `grades-list.html:90-131`; `term-results-list.html:113-129` |
| 10 | **A** | **Fechas un día antes** por parsear `YYYY-MM-DD` como UTC y formatear local | 3 features | `school-years-list.ts:218-219`; `date-input.ts:366-371` |
| 11 | **A** | Campos numéricos con `stl-text-input` (string) sobre DTO `i32/f64` ⇒ posible rechazo del extractor JSON (**inferido**) | 6 formularios | `text-input.ts:37`; `courses-list.ts:92-97`, `classrooms-list.ts:66` |
| 12 | **A** | `stl-select` sin placeholder: se muestra la primera opción con el control en `''` ⇒ `required` falla “inexplicablemente” | 22 templates | `select.component.html:23-28` |
| 13 | **A** | Detalle de nota depende de 3 query params y busca dentro de 1 página de 50; resultados de lapso, igual | 2 detalles | `grade-detail.ts:105-133`; `term-result-detail.ts:50-70` |
| 14 | **M** | “Limpiar búsqueda” limpia el signal pero no el input visible | 8 listados | `people-list.ts:155-157`; `evaluations-list.ts:229-235` |
| 15 | **M** | Borrado/desvinculación sin estado de error: `confirm-dialog` cierra al confirmar y no tiene slot de error | 11 detalles | `confirm-dialog.ts:84-87` |
| 16 | **M** | Acciones masivas e irreversibles sin confirmación (cerrar lapso, cerrar año, cerrar/cancelar evaluación) | 4 pantallas | `term-results-list.html:8-16`; `annual-results-list.html:8-16`; `evaluation-detail.html:30-51` |
| 17 | **M** | Detalles sin rama para 403/500: página en blanco bajo el header | 10 detalles | `course-detail.html:36-48`; `evaluation-detail.ts:66-72` |
| 18 | **M** | Listas truncadas por `page_size` omitido: materias del curso, vínculos de estudiante, candidatos a vincular (25) | 4 pantallas | `course-detail.ts:381-395`; `student-detail.ts:366,376` |
| 19 | **M** | UUIDs crudos en la UI donde el payload ya trae nombres o el nombre no se consulta | 4 detalles | `course-detail.html:69-72`; `enrollment-detail.html:61-64`; `teacher-assignment-detail.html:67-70` |
| 20 | **M** | Grading: corrección abre siempre en Numérica y los wizards ofrecen los 3 tipos sin mirar el régimen | 3 pantallas | `grade-detail.ts:171`; `grades-list.ts:337-350` |
| 21 | **M** | Boletín sin impresión/exportación y sin orden por `report_card_order` | 1 pantalla | `report-card.html:104-121` |
| 22 | **M** | Boletín conserva el documento anterior al cambiar de matrícula | 1 pantalla | `report-card.ts:59-68` |
| 23 | **M** | Horarios sin grilla ni filtros por curso/docente/aula; detalle de bloque omite materia y docente | 3 pantallas | `schedule-slots-list.ts:165-183`; `schedule-slot-detail.html:49-82` |
| 24 | **M** | Portal docente (`/teacher`) es un placeholder y no hay CRUD de usuarios: no se puede dar acceso a docentes desde la UI | 2 features | `teacher/home/home.component.ts:5-14`; `identity/account` |
| 25 | **M** | Sin feedback de éxito en ningún flujo (no existe toast/snackbar) | global | `shared/` sin servicio de notificaciones |
| 26 | **b** | Rol mostrado como enum crudo (`director`) en shell y account | 2 | `shell.component.html:54`; `account.component.html:37` |
| 27 | **b** | `bottom-sheet` con `aria-modal` sin focus trap, ESC ni bloqueo de scroll | 1 | `bottom-sheet.component.html:1-14` |
| 28 | **b** | `password-input` no propaga `aria-invalid`/`aria-describedby` | 3 | `password-input.component.html:2-14` |
| 29 | **b** | Celdas del gradebook sin nombre accesible | 1 | `gradebook.component.html:88-122` |
| 30 | **b** | Copy con jerga interna (“per TeacherScope”, `course_subject`) | 3 | `scheduling/home.component.html:20`; `teacher-assignments-list.html:22-27` |

### 15.1 Por qué el defecto `[formId]` es bloqueante

`stl-form-dialog` renderiza su botón así:

```html
<!-- form-dialog.component.html:37-41 -->
<button type="submit" [attr.form]="formId()" [disabled]="submitting()">…</button>
```

`formId` es un `input('')` (`form-dialog.component.ts:57`). Si el consumidor no lo pasa,
el atributo queda `form=""` y el botón **no pertenece a ningún formulario**. El `<form>`
proyectado no tiene botón propio (`grep type="submit"` en `features/enrollment` = 0), así
que `(ngSubmit)` nunca se dispara.

Estado por feature:

| Feature | `[formId]` | Consecuencia |
|---|---|---|
| `directory` | ✅ en todos | Funciona |
| `grading` | ✅ en los 4 | Funciona (los wizards envían por `(click)`) |
| `scheduling` | ✅ | Funciona |
| `enrollment` | ❌ en los 10 | **Ningún modal de matrícula se puede enviar** |

### 15.2 Por qué el contrato de error es el bug más rentable de arreglar

Un solo cambio en `error.interceptor.ts` (o en los componentes) desbloquea ~30 mensajes
que hoy son texto genérico:

```
Hoy:      { status: 409, error: 'course_year_level_section_taken', message: '…' }
Se lee:   err.error.message      → undefined   ⇒  "No se pudo crear el curso."
Se lee:   err.error.description  → undefined   ⇒  "No se pudo crear el curso."
Correcto: err.message            → "…"
```

Códigos que hoy nunca llegan al usuario: `subject_code_taken`,
`course_year_level_section_taken`, `course_capacity_exceeded`,
`student_already_enrolled_in_year`, `enrollment_invalid_status_transition`,
`teacher_assignment_multiple_primary`, `evaluation_weight_exceeded`,
`evaluation_not_published`, `grade_regime_mismatch`, `report_card_incomplete`,
`course_schedule_conflict`, `teacher_schedule_conflict`,
`classroom_schedule_conflict` y el resto del catálogo.

### 15.3 Por qué los tests no detectan nada de esto

- Los specs montan solo `baseUrlInterceptor`, **no** `errorInterceptor`
  (p. ej. `people-list.component.spec.ts:52`, `report-card.component.spec.ts:110-114`) →
  el desajuste de error es invisible.
- Ningún spec abre un modal, completa el form y envía: solo verifican GET, empty state,
  links y labels → el `[formId]` faltante es invisible.
- Los casos 403/500 no se simulan; solo 404.

### 15.4 Matriz de riesgo por rol

| Rol | Riesgo principal | Pantallas donde más lo sufre |
|---|---|---|
| `director` / `coordinator` | Bloqueos de creación (§15.1) y pérdida de datos | Matrícula (cursos/materias), Personas (email) |
| `administrative` | Botones de escritura que siempre dan 403 + boletín/notas sin identidad | Calendario, Cursos, Materias, Horarios, Evaluaciones |
| `teacher` | 403 en `/employees` (selects vacíos), gating de guía inconsistente, portal inexistente | Detalle de curso, Asignar docente, Cierre de lapso |
| Todos | Empty falso ante error, sin feedback de éxito, UUIDs en pantalla | Global |

---

## 16. Apéndice: microcopy y convenciones

### 16.1 Frases canónicas de la UI

| Contexto | Texto |
|---|---|
| Buscador | “Filtra sobre los resultados ya cargados.” |
| Empty genérico | “No hay {entidad} registradas todavía.” |
| Sin coincidencias | “No hay coincidencias para «{término}».” + “Limpiar búsqueda” |
| Sección única | “Hasta 10 caracteres. Única por (año, nivel).” |
| Capacidad | “Número máximo de estudiantes. Default 30.” |
| Docente-guía en alta de curso | “El docente-guía se asigna después con la edición del curso.” |
| Especialidad | “Las de especialidad nunca se auto-asignan al Docente de Aula.” |
| Año planificado | “Las fechas solo se editan mientras el año está planificado.” |
| Niveles | “Los niveles no se crean ni se borran: solo se habilita qué niveles imparte el colegio.” |
| Matrícula terminal | “Desde estados terminales (retirada, trasladada, graduada, cancelada) solo se puede re-crear la matrícula manualmente.” |
| Reparación | “Si alcanza 10.00 el estudiante aprueba; por debajo queda aplazado.” |
| Alcance docente | “Como docente, solo verás los cursos donde eres docente-guía…” |
| Docente guía (grading) | “Vista de solo lectura como Docente Guía de la sección.” |
| Forgot | “Si el correo está registrado, recibirás un enlace… Revisa también la carpeta de spam.” |
| Reset | “La contraseña debe tener al menos 8 caracteres.” |

### 16.2 Convenciones de código que afectan la UX

| Convención | Estado |
|---|---|
| Componentes standalone + `loadComponent` | ✅ 100 % |
| Signals para estado local (`signal`, `computed`) | ✅ 48 archivos |
| `input()` + `withComponentInputBinding()` para `:id` | ✅ en todos los detalles |
| Formularios reactivos tipados (`nonNullable`) | ✅ 33 archivos (dos estilos: `FormBuilder` en identity, `new FormGroup` en features) |
| Control flow `@if` / `@for` / `@switch` | ✅ (0 `*ngIf`/`*ngFor`) |
| `takeUntilDestroyed(destroyRef)` | ✅ 38 archivos |
| `ChangeDetectionStrategy.OnPush` | ❌ 0 de 61 componentes |
| Servicios con estado | ❌ solo `SessionService` y `PendingRedirectService` |
| Toasts / snackbars | ❌ no existe |
| Tests de formularios | ❌ ninguno |

### 16.3 Índice de archivos por feature

```
frontend/src/app/
├── app.routes.ts                  rutas raíz + shell
├── app.config.ts                  router + HttpClient + interceptores
├── core/
│   ├── auth/                      authGuard, roleGuard (stub), permisos, pendingRedirect
│   ├── http/                      baseUrl, auth, error interceptores
│   ├── session/                   SessionService (memoria)
│   └── errors/                    AppError
├── layout/shell/                  header + nav + menú de usuario + bottom sheet
├── shared/                        15 componentes (§13)
└── features/
    ├── identity/                  login, setup, forgot, reset, account
    ├── dashboard/                 panel de accesos directos
    ├── teacher/                   placeholder "Próximamente"
    ├── academic-calendar/         school-years, academic-levels
    ├── directory/                 people, employees, students, guardians
    ├── enrollment/                subjects, courses, teacher-assignments, enrollments
    ├── scheduling/                classrooms, schedule-slots
    └── grading/                   gradebook, evaluations, grades, term-results,
                                   annual-results, report-card
```

### 16.4 Documentos relacionados

| Documento | Contenido |
|---|---|
| `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md` | Fuente de verdad de negocio |
| `docs/flujo-ui-ux-creacion-cursos.md` | Deep-dive del alta de cursos |
| `AGENTS.md` | Convenciones del repo, comandos y RBAC |
| `docs/decisions/` | ADRs |

---

*Documento generado a partir de lectura estática del árbol en `main`. Las referencias de
línea pueden desplazarse con refactors; los hallazgos marcados **`(inferido)`** requieren
confirmación en runtime.*

---

## 17. Etapa 9 — Vista docente SAGAC y flujo de evaluación unificado

Esta sección **sustituye** las tablas de navegación de §3.3/§3.4 y el flujo de
§11 donde entren en conflicto. Decisión arquitectónica: `ADR-0013`.

### 17.1 Navegación por rol (`shell.component.ts`)

| Rol | Ítems del menú principal |
|---|---|
| `director` / `coordinator` | Panel, Calendario, Directorio, Matrícula, Horario, Calificaciones, Boletines (navegación administrativa completa) |
| `administrative` | Panel, Directorio, Matrícula, Horario, Boletines |
| `teacher` | Panel (`/dashboard`), Planilla de Notas (`/grading/gradebook`), Mi Curso / Estudiantes (`/enrollment/enrollments`), Mi Horario (`/scheduling/schedule-slots`), Boletines (`/grading/report-card`) |

Cada ítem declara `roles` y permisos requeridos. El antiguo filtro
`hasAnyPermission` se conserva para los permisos, pero los ítems sin permisos
requeridos (Panel) siempre se muestran.

### 17.2 Dashboard docente (`/dashboard`)

`HomeComponent` renderiza `TeacherPanelComponent` cuando
`session.role() === 'teacher'`; el resto de roles sigue viendo la rejilla de
accesos directos. El panel se alimenta de `my-scope` + `GET /courses` (recortado
en servidor) + conteos de matrículas. Tres perfiles:

* **Docente Guía:** tarjeta «Mi Curso Asignado» (nivel, sección, nº de
  estudiantes, lapso activo), lista de materias regulares con botón directo
  «Cargar Notas / Indicadores» → `/grading/gradebook?course_subject_id=…&term_id=…`
  y acceso a «Boletines de mi sección».
* **Especialista:** tarjeta «Mi Especialidad» y una tarjeta por grado/sección
  atendido con salto en 1 clic a la Planilla de ese curso.
* **Auxiliar / Suplente:** vista de su curso y enlace a Mi Horario en modo
  lectura, con aviso explícito de que no carga notas ni boletines.

### 17.3 Listados sin cursos ajenos

`GET /courses` y `GET /enrollments` recortan en servidor por
`TeacherScope::visible_course_ids()` (equipo de aula + asignaciones directas).
Desaparecen los banners de «filtro client-side»: los que quedan son
informativos. Los selectores de todas las pantallas de `/grading` usan
`GradingScopeService`: `my-scope` para docentes, catálogos para roles globales.

### 17.4 La Planilla como centro único

`/grading/gradebook` incorpora en su cabecera selectores de **Curso, Materia y
Lapso** (sincronizados con los query params), un toggle para incluir las
materias de especialidad de la sección en **solo lectura**, y tres acciones:

1. **+ Nuevo Indicador / Evaluación**: modal inline; crea con `auto_publish: true`
   y recarga la columna sin salir de la pantalla.
2. **Acciones por columna**: editar título, cerrar (`published → closed`) y
   eliminar. El borrado con notas responde `409 evaluation_has_grades` y la UI
   sugiere cerrar la columna.
3. **Consolidar / Cerrar Lapso**: para Preescolar abre el modal de resúmenes
   descriptivos; para Primaria confirma y calcula la moda EBRA. La columna
   «Definitiva del Lapso» se actualiza al final de la grilla.

Los listados sueltos (`evaluations`, `grades`, `term-results`,
`annual-results`) son vistas administrativas: el `roleGuard` muestra un toast y
redirige al docente a la Planilla si los abre por URL.

### 17.5 Cierre anual

Los resultados anuales muestran solo el literal `A`–`E` (Primaria) o el informe
descriptivo (Preescolar). Se ocultan la reparación y los promedios `1–20`; el
motor de Bachillerato sigue implementado pero inactivo (Etapa 6).
