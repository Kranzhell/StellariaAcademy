# Sistema de Docentes — SAGAC (API + Web)

> Documento explicativo del funcionamiento del módulo de docentes: qué podía ver cada tipo de usuario, cómo funcionaban las "evaluaciones" y sus indicadores, y cómo se traducía todo esto en la interfaz (UI/UX).
>
> Fuentes analizadas: `SAGAC-API/` (Rust / Rocket / SeaORM / PostgreSQL) y `SAGAC-WEB/` (Angular 21 / Tailwind 4 / daisyUI 5), más la documentación de endpoints (`docs/api.md` en ambos proyectos).

---

## 0. Resumen ejecutivo

- No existe **un único rol "docente"**. El sistema separa a los docentes en **dos flujos casi idénticos**:
  - **Docente de grado** (profesor guía de una sección) → rutas `/teacher/*`.
  - **Docente especialista** (profesor de materia) → rutas `/specialist/*`.
- **No existen** los roles `COORDINADOR` ni `ESTUDIANTE` como tipos de usuario con login. "Coordinador" aparece solo como un **cargo de ejemplo** (`cargo: "Coordinador de Matemáticas"`) en la documentación, y los estudiantes son entidades de datos administradas por el ADMIN, sin cuenta propia.
- La palabra **"evaluación"** no aparece como módulo, tabla ni entidad: es el **nombre conceptual** del subsistema de calificación (`Grading`), formado por **indicadores + notas + escala de literales + lapsos + boletines PDF**.
- El **control de acceso real** está en el backend (Rust), pero es **parcial**: hay guards de rol, aunque la mayoría de los endpoints están sin proteger y **no hay filtrado por curso/materia** del usuario autenticado. El frontend replica restricciones a nivel de ruta y de interfaz.

---

## 1. Tipos de usuario

### 1.1 Roles de cuenta (`usuarios.rol`)

Guardados como **strings libres** (no hay enum de Rust ni de TypeScript centralizado).

| Rol | Quién lo crea | Uso real |
|---|---|---|
| `ADMIN` | `auth/services.rs` → `create_first_admin` | Acceso total |
| `DOCENTE` | `auth/services.rs` → `create_user` (valor por defecto) | Docente de grado |
| `ESPECIALISTA` | `create_user` y auto-asignación al crear especialista | Docente de materia |
| `DOCENTE_GUIA` | **Nadie** (no hay código que lo cree) | Rol "fantasma": se lee en `auth/services.rs` y se documenta, pero nunca se asigna |

> Archivos: `SAGAC-API/src/entities/usuarios.rs`, `SAGAC-API/src/modules/auth/{services,guards,jwt,routes}.rs`; `SAGAC-WEB/src/app/core/data/models.ts` (`AuthUser.rol`), `SAGAC-WEB/src/app/domains/admin/models/admin.models.ts` (`UserAccount.rol`, que sí incluye `DOCENTE_GUIA`).

### 1.2 Tipos de empleado (`empleados.tipo`)

Concepto distinto al rol de login. Define la naturaleza del empleado:

- Valores válidos en la BD: `DOCENTE`, `ADMINISTRATIVO`, `OBRERO` y (añadido por migración) `ESPECIALISTA`.
- **Inconsistencia conocida**: el validador del DTO (`staff/dtos.rs`) todavía rechaza `ESPECIALISTA`; la asignación de especialista lo escribe directamente en el servicio, saltándose el validador.
- Un empleado **DOCENTE o ESPECIALISTA** puede recibir una cuenta de usuario; al asignar un especialista a una materia, el sistema **promueve automáticamente** su `tipo` y su `rol` a `ESPECIALISTA` (`academic/services.rs`).

### 1.3 Cómo resuelve el frontend el rol (inicio de sesión)

`SAGAC-WEB/src/app/core/services/auth.service.ts` usa *signals* y *computed*:

```ts
isAdmin         = computed(() => user?.rol === 'ADMIN');
isGradeTeacher  = computed(() => user?.rol === 'DOCENTE' && user?.tipo === 'DOCENTE' && !!user?.curso_id);
isSpecialist    = computed(() => user?.rol === 'ESPECIALISTA' || (user?.rol === 'DOCENTE' && user?.tipo === 'ESPECIALISTA'));
```

Tras el login, `navigateToDefaultRoute()` redirige según el rol:

| Condición | Destino |
|---|---|
| `rol === 'ADMIN'` | `/admin` |
| `rol === 'ESPECIALISTA'` o `tipo === 'ESPECIALISTA'` | `/specialist` |
| `rol === 'DOCENTE'` | `/teacher` |
| Otro | `/login` |

La sesión se guarda en `localStorage` (`sge_auth`, `sge_token`) y un interceptor adjunta el JWT a cada petición.

**Diferencias en la respuesta del login (backend)**: el `UserInfo` incluye `nombres`/`apellidos` del empleado y, según el rol:
- `DOCENTE` / `DOCENTE_GUIA` → `curso_id` (curso donde es profesor guía en el año activo).
- `ESPECIALISTA` → `materia_ids` (materias asignadas en el año activo).
- `ADMIN` → ninguno de los dos campos (se omiten del JSON).

> `GET /auth/me` usa la misma lógica, pero devuelve `nombres` y `apellidos` vacíos.

---

## 2. Qué podía ver y hacer un docente (y qué no)

### 2.1 Seguridad en el backend (Rust)

Guards definidos en `SAGAC-API/src/modules/auth/guards.rs`:

| Guard | Regla | Mensaje de error |
|---|---|---|
| `AuthUser` | Cualquier JWT válido | 401: "Token no proporcionado / Formato inválido / Token inválido o expirado" |
| `AdminUser` | `rol === 'ADMIN'` | 403: "Requiere rol ADMIN" |
| `DocenteUser` | `rol ∈ {DOCENTE, ESPECIALISTA, ADMIN}` | 403: "Requiere rol DOCENTE, ESPECIALISTA o ADMIN" |

**Endpoints protegidos (solo 15):**

- `AuthUser`: `GET /auth/me`, `POST /auth/password`.
- `AdminUser`: `PUT /auth/users/:id/password`, `POST/GET /auth/users`, `PATCH/DELETE /auth/users/:id`, `POST /enrollments/:id/reactivate`.
- `DocenteUser`: `POST /grading/indicators`, `PUT /grading/indicators/:id`.

**Hallazgo crítico:** el resto de endpoints **no tienen guard**. Esto incluye todos los de `/students`, `/staff`, `/academic` (incluso `PATCH /academic/lapsos/:id/forzar`, documentado como "rol ADMIN"), la consulta de indicadores, el guardado de notas (individual y por lote), el listado de notas y **ambos reportes PDF**. Tampoco existe **filtrado a nivel de datos**: los servicios nunca reciben el `AuthUser`, y el `curso_id`/`materia_ids` del login no se usan para limitar resultados.

En la práctica, un docente en el backend:

- ✅ **Podía**: crear y actualizar indicadores; guardar notas en cualquier curso/lapso (si el lapso está abierto); listar todas las notas e indicadores; generar el PDF de cualquier estudiante o sección; y —por falta de guards— consultar/modificar estudiantes, empleados y datos académicos.
- ❌ **No podía**: crear/listar/activar/eliminar cuentas de usuario ni cambiar la contraseña de otro (403 "Requiere rol ADMIN"); reactivar inscripciones retiradas (403).

### 2.2 Control de acceso en el frontend (Angular)

Guards en `SAGAC-WEB/src/app/core/guards/`:

- `authGuard` → exige sesión; si no, redirige a `/login?returnUrl=...`.
- `setupStatusGuard` → fuerza `/setup` si no hay usuarios.
- `adminGuard`, `gradeTeacherGuard` (comprueba solo `rol === 'DOCENTE'`), `specialistGuard`.
- Existe un `roleGuard` genérico que lee `route.data['roles']` / `['type']`, pero **ninguna ruta lo utiliza**.

Rutas (`app.routes.ts`):

```
/teacher    → gradeTeacherGuard → TeacherLayoutComponent + teacher.routes (dashboard, grades, indicators)
/specialist → specialistGuard   → SpecialistLayoutComponent + specialist.routes (dashboard, grades, indicators)
/admin      → adminGuard        → AdminLayoutComponent + admin.routes (9 páginas: años, materias, cursos, empleados, estudiantes, inscripciones, asignaciones, cuentas, dashboard)
```

**La frontera de permisos real en la UI es el menú lateral de cada dominio** (los componentes genéricos `layout/menu`, `layout/sidebar`, `layout/header` son placeholders vacíos con `<p>menu works!</p>`):

- Docente de grado → solo 3 enlaces: Dashboard, Cargar Notas, Indicadores.
- Especialista → los mismos 3 enlaces bajo `/specialist/*`.
- Admin → 9 enlaces de administración.

### 2.3 Restricciones adicionales por tipo de docente

| Restricción | Docente de grado | Especialista |
|---|---|---|
| Curso | **Uno solo**, desde `user.curso_id` | Varias asignaciones (`asignaciones`/`materia_ids`) |
| Materias | Solo materias **no especialidad** (`!subject.es_especialidad`) | Solo sus asignaciones |
| Filtros de indicadores/notas | Materia + Lapso | Asignación + Sección + Lapso |
| Descarga de boletín PDF | ✅ En el dashboard | ❌ Tarjeta "Reportes" estática |

> Estas restricciones son **de interfaz y de carga de datos**, no una autorización del servidor: los endpoints siguen sin filtrar por curso. El mensaje de error ante un 403 en indicadores es `"No tienes permisos para realizar esta acción."`. El guardado de notas se bloquea en el cliente cuando el lapso está cerrado (`lapso.esta_abierto !== false`).

---

## 3. Cómo funcionaban las "evaluaciones" y sus indicadores

### 3.1 Concepto y modelo de datos

No hay entidad `evaluaciones`. La evaluación se compone de:

| Pieza | Entidad / archivo | Función |
|---|---|---|
| **Indicador** | `indicadores` (`SAGAC-API/src/entities/indicadores.rs`) | Una "columna" de la evaluación: criterio medible `(materia_id, curso_id, lapso, numero_columna, descripcion)`. `lapso` ∈ {1,2,3}; `numero_columna` 1–10; descripción 5–500 caracteres. Clave única en `(materia, curso, lapso, columna)`. Soft-delete con `deleted_at`. |
| **Nota** | `notas` (`entities/notas.rs`) | La "celda": `(inscripcion_id, indicador_id, literal)`, con `literal ∈ {A,B,R,E}`. Upsert por par inscripción+indicador, transaccional en lote. |
| **Literal** | Catálogo estático (`grading/dtos.rs`, `shared/catalogs.rs`) | La escala cualitativa: **A** = Aceptable (1), **R** = Regular (2), **B** = Bien (3), **E** = Excelente (4). |
| **Lapso** | `lapsos` | Período de calificación con fecha de inicio/fin y `forzar_apertura`. |
| **Inscripción** | `inscripciones` | Enlace estudiante ↔ curso; las notas se adjuntan vía `inscripcion_id`. |
| **Boletín** | `grading/reports.rs` (Tera + plantillas HTML → PDF) | Agrupa notas por materia del indicador y muestra las "competencias" (`descripcion` + `literal`). |

**Relación clave:** el **indicador define qué se evalúa**, el **literal define la calificación** y la **nota es el cruce estudiante × indicador**. El reporte usa los indicadores como puente entre los literales crudos y las competencias por materia del boletín.

### 3.2 Reglas de negocio

- **Escala de literales**: `validate_literal` solo acepta `A`, `B`, `R`, `E`.
- **Control de lapso** (`check_lapso_open`): se puede guardar solo si `forzar_apertura === true` o si la fecha actual está entre `fecha_inicio` y `fecha_fin`; si no → `"El lapso {n} no está abierto para edición"`.
- **Cálculo del literal final** (reportes): umbral acumulativo del 70% de los indicadores → `≥70% E` → "A"; `E+B` → "B"; `E+B+R` → "C"; todos → "D"; si no → "E".
- **Nombre del docente en el boletín**: se toma de `curso.profesor_guia_id`, **no del usuario logueado**.
- **Reportes**: lapso 1 y 2 usan `plantilla-reporte.html`; lapso 3 usa `planilla-reporte-final.html`. El reporte por lote imprime consecutivamente los boletines de una sección.

### 3.3 Endpoints de evaluación

| Endpoint | Guard | Uso |
|---|---|---|
| `GET /grading/indicators` | — | Listar (filtros materia, curso, lapso) |
| `POST /grading/indicators` | `DocenteUser` | Crear indicador |
| `PUT /grading/indicators/:id` | `DocenteUser` | Actualizar indicador |
| `GET /grading/literals` | — | Escala estática |
| `POST /grading/years/:year_id/grades` | — | Guardar nota (upsert) |
| `POST /grading/years/:year_id/grades/batch` | — | Guardar varias notas |
| `GET /grading/grades` | — | Listar notas (filtros) |
| `GET /grading/reports/student/:id?lapso=` | — | Boletín individual PDF |
| `GET /grading/reports/batch?curso_id=&lapso=` | — | Boletines por sección PDF |

> ⚠️ **Integración rota detectada**: el frontend expone `deleteIndicator()` que llama a `DELETE /grading/indicators/:id` (y la UI tiene botón "Eliminar indicador"), pero **el backend no implementa esa ruta**. La acción fallaría con 404.

### 3.4 Flujo de carga de notas (frontend)

1. `TeacherGradesComponent` carga datos iniciales con `loadInitialData(user.curso_id)`: materias, literales, año activo y lapsos. Las materias se filtran para excluir las de especialidad.
2. El usuario elige **Materia** y **Lapso** en los filtros.
3. Se consultan inscripciones activas, indicadores, estudiantes y notas; se construye un `Map<"inscripcionId_indicadorId", literalId>`.
4. `grades-grid` renderiza un `<select>` por cruce estudiante × indicador.
5. Los cambios quedan **pendientes** en el componente padre hasta pulsar **"Guardar notas"**, que envía un lote. El botón se deshabilita si falta alguna nota o si el lapso está cerrado.

---

## 4. Diferencia de vista entre tipos de usuario

| Tipo | Menú lateral | Dashboard | Particularidades |
|---|---|---|---|
| **Docente de grado** (`/teacher`) | "Docente": Dashboard · Cargar Notas · Indicadores | Badge "Docente de grado"; "Mi Curso Asignado" (grado, sección, lapso); acciones rápidas: Cargar Notas (con enlace), Mis Estudiantes (estático), **Reportes con "Descargar PDF" funcional**; "Actividad Reciente" | Un solo curso por `curso_id`; aviso `"No tienes un curso asignado actualmente"` si no tiene curso |
| **Docente especialista** (`/specialist`) | "Docente Especialista": mismos 3 enlaces bajo `/specialist` | Badge "Docente especialista"; "Mis Asignaciones" (grados, materias, lapso); acciones: Cargar Notas e Indicadores (enlazadas), Reportes (**solo badge "Disponible"**) | Varias asignaciones; aviso `"No tienes asignaciones activas actualmente"`; sin descarga PDF |
| **Administrador** (`/admin`) | "Administración": 9 enlaces (años, materias, cursos, empleados, estudiantes, inscripciones, asignaciones, cuentas, dashboard) | Dashboard administrativo | Único con CRUD de datos académicos y de cuentas/contraseñas; **sin UI de notas/indicadores** |
| **Coordinador / Estudiante** | — | — | **No existen como roles de login** |

A nivel de **datos devueltos por la API**, solo cambia la respuesta de autenticación (`curso_id` vs `materia_ids`). El resto de DTOs son idénticos para todos los llamantes: no hay diferenciación de vista por rol fuera del frontend.

---

## 5. Perspectiva UI/UX

### 5.1 Arquitectura de navegación

Cada dominio implementa su **propio layout con sidebar** (`teacher-layout`, `specialist-layout`, `admin-layout`) en lugar de un shell global configurable. El layout genérico (`layout/`) quedó como **placeholder sin implementar**, lo que explica que la navegación esté duplicada por rol. Esto tiene una consecuencia UX: **el menú es la única señal visual de los permisos**, y no hay un componente central que declare "qué ve cada rol".

El `teacher-layout` incluye un **overlay móvil** con transición y cierre al tocar fuera (`lg:hidden`, estados `opacity-0/opacity-100`), gestionado por `LayoutService.sidebarOpen()`. Es un patrón correcto de *drawer* móvil, aunque el botón de apertura vive en el `main-layout` (navbar "SAGAC", iniciales del usuario, "Perfil" y "Cerrar Sesión", estos dos últimos como placeholders).

### 5.2 Dashboard del docente

El dashboard (`teacher.component.html`) está muy cuidado en lo visual:

- **Hero de bienvenida** con badge de rol ("Docente de grado"), saludo personalizado (`¡Bienvenido, {{ nombres }}!`) y una tarjeta con el año escolar.
- **"Mi Curso Asignado"**: métricas en grid (grado/sección, estudiantes —actualmente un "—", lapso actual) con iconos SVG.
- **Acciones rápidas**: tarjetas con icono, título, descripción y badge de contexto (`N materias`, `Mis estudiantes`). Solo "Cargar Notas" es un enlace real; "Mis Estudiantes" es estático y "Reportes" tiene el botón de descarga con estados: deshabilitado si no se puede, spinner "Generando..." mientras descarga, y `alert-error` si falla.
- **Actividad reciente**: lista con badges de color por estado (Completado/Actualizado/Pendiente). Es **contenido de demostración hardcodeado** ("Hace 2 horas", "Tienes 3 materias sin calificaciones").

### 5.3 Carga de notas

- **Filtros** en dos columnas (`grid-cols-1 md:grid-cols-2`) con `<label>` y badge de "disponibles"/"Activo". La selección coherente se confirma con un `alert-success` ("Filtros aplicados correctamente. Cargando grilla...").
- **Estados vacíos y de carga bien diferenciados**: antes de elegir filtros, una ilustración SVG invita a seleccionar Materia y Lapso; durante la carga, un spinner grande; si no hay estudiantes, un `alert-warning`.
- **Grilla** con contadores (`N estudiantes`, `N indicadores`, `N pendientes`) y estado del lapso con badge verde/rojo ("Abierto"/"Cerrado").
- **Feedback y prevención de errores**: tip explicativo con los literales y aviso de que "los cambios quedan pendientes hasta que pulses Guardar"; botón deshabilitado si hay celdas vacías; `alert-error` si falla el guardado.

### 5.4 Indicadores

- Botón "Nuevo Indicador" **deshabilitado hasta que los filtros estén listos** — una buena restricción proactiva que evita crear indicadores huérfanos.
- Tabla *zebra* con columna "Col.", descripción y acciones con iconos editar/eliminar y `aria-label`.
- **Modal** (`role="dialog"`, `aria-modal="true"`, `aria-labelledby`) con formulario reactivo: textarea de descripción, campo numérico de columna solo al editar, estados de error y botón con spinner. El número de columna nuevo se autocalcula como `max + 1`.
- El botón "Eliminar" llama al endpoint inexistente (ver §3.3): es un **caso claro de desajuste UI↔API** que generaría una experiencia de error.

### 5.5 Design system y accesibilidad

- Se usa consistentemente **daisyUI**: `card`, `badge`, `alert`, `btn`, `table`, `modal`, `loading`, `divider`, `select`, `textarea`. Paleta semántica por color (primary, success, warning, error, info, neutral), lo que refuerza la comprensión sin depender solo del texto.
- **Responsive**: `flex-col sm:flex-row`, grids `md:grid-cols-2/3`, tablas con `overflow-x-auto`, drawer móvil.
- **Accesibilidad**: hay `aria-label` en botones de icono, `role`/`aria-modal`/`aria-labelledby` en el modal y `for`/`id` en los campos. Quedan **brechas**: el modal no implementa *focus trap* ni cierre con `Escape`, y el navbar móvil usa items de ejemplo ("Item 1", "Parent").
- **Observación general**: la experiencia está más pulida en el flujo del docente de grado que en el del especialista (sin PDF, con más filtros y tarjetas estáticas), y conviven elementos de demo (actividad reciente, menú global, "Perfil") con funcionalidad real.

---

## 6. Conclusiones

1. El sistema modela docentes como **dos perfiles complementarios** (grado y especialista) con interfaces paralelas; no hay coordinadores ni estudiantes con login.
2. La separación de vistas se logra con **guards de ruta + sidebars por dominio**, pero la **autorización real del backend es incompleta**: faltan guards en la mayoría de endpoints y no hay filtrado por curso, por lo que el "no podía ver" depende sobre todo de la interfaz.
3. Las **evaluaciones** son el subsistema `Grading`: indicadores (columnas) × notas (celdas) con literales A/R/B/E, restringidas por lapso abierto y consolidadas en boletines PDF.
4. Desde UI/UX, el flujo está bien resuelto (estados de carga/vacío, feedback, responsive, componentes semánticos), con deudas técnicas: layouts placeholder, datos de demostración, inconsistencia en el orden de los literales y el endpoint de borrado de indicadores no implementado.
