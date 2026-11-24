# Auditoría integral de flujos y backlog — Stellaria Academy

> **Fecha:** 2026-11-21
> **Modo:** solo lectura/auditoría. No se modificó código Angular, Rust ni Penpot al recaudar esta información.
> **Alcance:** `frontend/src/app/features/` (9 features: `identity`, `shell` vía `layout/shell`, `dashboard`, `directory`, `enrollment`, `academic-calendar`, `scheduling`, `grading`, `settings`), `backend/src/{controllers,services,views}` y matriz RBAC de `backend/src/core/authz.rs`.
> **Limitación:** el MCP de Penpot sigue desconectado. Lo marcado como «diseñado en Penpot» proviene del trabajo cerrado en sesiones previas (`01 · Layout & Components`, `03 · Planilla de Calificaciones`, `04 · Directorio y Altas`), no de una re-inspección del lienzo.
> **Uso de este archivo:** §§1–4 son el mapa; §5 es el checklist vivo. Marca `- [ ]` → `- [x]` al cerrar cada ítem y registra el commit en la tabla final.

---

## 1. Inventario de lo ya reworkeado (Bloque 1 y Bloque 3)

### 1.1 Bloque 1 — Design System + Identidad: RESUELTO

| Qué | Evidencia |
|---|---|
| Tokens `--stl-*` + 19 badges EBRA + Inter única offline + anti-FOUC + `.stl-switch` | `frontend/src/styles.css:151-169` (alias), clases `.stl-badge--*`, `.stl-switch` |
| 59 iconos `<stl-icon>` SVG nativos, 0 `material-symbols`, 0 `innerHTML` en producción | `shared/icon/icon.registry.ts`; gate offline verificado: 0/0/1 fuente |
| Login/setup/forgot/reset rediseñados, errores LAN con «Reintentar» | `identity/login/login.component.ts:140`, `reset:119`, `forgot:93`, `setup:157` |
| `public-context` con `setup_available`, logo público con ETag, nombre real del plantel | backend `controllers/auth.rs:97-98` |
| Selector de tema | `shared/theme-toggle/` |

**Flecos residuales dentro de estas mismas áreas:**

1. **`/identity/account` quedó como placeholder de solo lectura** — el comentario lo admite: «Aquí vivirá el CRUD de usuarios en iteraciones futuras» (`identity/account/account.component.ts:14-16`). Solo muestra usuario/correo/rol/expiración (`account.component.html:24-70`). No hay cambio de contraseña propio ni edición de datos personales.
2. **No existe endpoint de cambio de contraseña propio en el backend**: `controllers/auth.rs:92-98` solo tiene `bootstrap/login/forgot/reset/current`; `controllers/users.rs:65` tiene `POST /users/{id}/reset-password` pero es **solo administrativo** (resetear a otro). El camino self-service es `forgot`→`reset`, que depende de SMTP (`services/identity/auth.rs:129-135`) y en el despliegue real `smtp_configured: false`. **Un docente no puede cambiar su contraseña hoy.** ← crítico silencioso.
3. **Deuda de tokens**: 49 archivos siguen con alias legacy `--color-*` (los alias existen en `styles.css:151-169`, pero el contrato canónico es `--stl-*`). Distribución: `shared/` 14, `grading/` 11, `enrollment/` 9, `scheduling/` 5, `academic-calendar/` 5, `layout/` 2 (Shell), `dashboard/` 2, `settings/` 1, `identity/` 1 (`account.component.html` mezcla `--color-text` con `--stl-info` en el mismo template).
4. **Saludo del dashboard deriva del email, no del nombre real** — «cuando llegue el CRUD de usuarios se usará el first_names real» (`dashboard/home/home.component.ts:16-18, 86-94`; repetido en `teacher-panel/teacher-panel.component.ts:51-55`). El directorio ya tiene los nombres reales; falta integrarlos.

### 1.2 Bloque 3 — Directorio y Altas Atómicas: RESUELTO

| Qué | Evidencia |
|---|---|
| `<stl-person-lookup>` 4 estados, documento opcional, «Ya es estudiante (EST-####)» + Ver ficha, guardian por `guardian_id`/`person_id` | `shared/person-lookup/person-lookup.component.ts` |
| Altas atómicas `POST /students/full` y `/employees/full` con rollback real y RBAC condicional | backend `services/directory/students_full.rs`, `employees_full.rs`; tests `backend/tests/requests/directory.rs:2028-2416` |
| Búsqueda server-side `?q=` + `enrollment_status` en listados; badges Con/Sin acceso; `current_course`/`primary_guardian` | `directory/directory.service.ts`, `students/list/*`, `employees/list/*` |
| Guards alineados al RBAC condicional | `directory/directory.routes.ts:29-35, 50-56` |
| CTA docente con deep-link `employee_id` | `enrollment/teacher-assignments/list/teacher-assignments-list.component.ts:219-228` |

**Flecos residuales:**

1. **La edición de datos personales de un estudiante/empleado existente es imposible desde la UI.** El modal de edición del estudiante solo toca fechas: `editForm = { admission_date, exit_date }` (`directory/students/detail/student-detail.component.ts:116-119`). El del empleado edita lo laboral (`employee_code/employee_type/position/specialty/hired_on/ended_on`, `employees/detail/employee-detail.component.ts:138-146`) pero nunca nombres/documento/teléfono/contacto de la persona. El backend `PATCH /people/{id}` existe pero es API legacy sin UI. Corregir un nombre mal escrito o un teléfono cambiado no tiene camino en la app.
2. **`/directory/people/:id` sigue viva**: ruta en `directory.routes.ts:18-21` + `people/detail/person-detail.component.*` completos (con su propio modal de edición y enlaces a perfiles). Decisión previa fue dejarla como API legacy sin pill en la UI, pero el componente sigue mantenido: son dos fichas de persona en el árbol.
3. **`guardians-list` conserva el wizard antiguo** (`guardians/list/guardians-list.component.ts:22,49` `wizard-form-dialog`): la creación suelta de representantes es el único flujo del directorio que no usa `stl-person-lookup`.
4. **Alcance de datos del docente**: `GET /students` no recorta por rol (`services/directory/students.rs:162` `list` sin TeacherScope). El nav oculta Directorio a los docentes (`shell.component.ts:50-55` roles globales), pero por URL `/directory/students` muestra todo el directorio con cédulas y representantes (el docente tiene `PersonRead/StudentRead/GuardianRead`, `authz.rs:83-97`). No es un 403, es una decisión de alcance no explicitada.
5. **Modal de `enrollments-list`**: dropdowns de 100 estudiantes y 100 cursos para el alta de matrícula (`enrollments/list/enrollments-list.component.ts:248, 261`) — anotado para Bloque 2, sigue abierto.

---

## 2. Matriz completa de flujos pendientes (módulo por módulo)

Escala: **Crítico** = bloquea o arriesga el día a día · **Alto** = fricción diaria real · **Medio** = molesto/riesgo de datos · **Pulido** = cosmético/consistencia.

| Módulo / Flujo | Estado actual | Quién lo usa | Dolores concretos detectados | Severidad |
|---|---|---|---|---|
| **Shell** (nav, topbar, responsive) | Diseñado en Penpot (`01`), sin tocar | Todos | Topbar horizontal `flex-nowrap` con hasta 7 ítems para Dirección (`shell.component.html:8-21, 35-112`): riesgo de desborde en 1024–1280; `<main>` fijo en `max-w-6xl` (`shell.component.html:78`) aprieta tablas densas; todo con tokens legacy; sin sidebar colapsable ni `isHomeroom` | **Alto** |
| **Dashboard global** (Dirección/Admin/Coordinación) | Parcial (solo accesos directos) | Director, Coordinator, Administrative | Solo una rejilla de 6 shortcuts (`dashboard/home/home.component.html`); greeting por email; sin métricas ni accesos contextuales al año activo | Medio |
| **Panel del Docente** | Reworkeado (Etapas 9-10) | Guía, Especialista, Apoyo | N+1: una petición `listEnrollments(page_size:1)` por curso solo para `total_items` (`teacher-panel/teacher-panel.component.ts:139-156`); cursos con `page_size:100` (`:140`); perfiles guía/especialista/apoyo (`:72-77`) calculados client-side; greeting por email | Medio |
| **Directorio** | Reworkeado (Bloque 3) | Globales + docente por URL | Flecos del §1.2 (edición de persona, `/people` legacy, wizard guardianes, alcance docente) | Medio |
| **Enrollment — Materias** | Sin tocar | Director, Coordinator (lectura: Admin) | Búsqueda solo client-side sobre página cargada (`subjects/list/subjects-list.component.ts:60-63`); sin `?q=` servidor | Medio |
| **Enrollment — Cursos** | Sin tocar (detalle solo lectura por Etapa 8) | Director, Coordinator | `filtered` client-side (`courses/list/courses-list.component.ts:71-87`); alta con `page_size:100` de años/niveles (`:281,307`); detalle sin edición de pensum por materia/etapa (así se diseñó) | Medio |
| **Enrollment — Asignaciones de docentes** | Parcial (deep-link Bloque 3) | Director, Coordinator | `filtered` client-side (`teacher-assignments/list/teacher-assignments-list.component.ts:76-81`); selector de docente por dropdown de 100 | Medio |
| **Enrollment — Matrículas** | Sin tocar; modal anotado Bloque 2 | Director, Coordinator, Admin (crea), Docente (Mi Curso) | Búsqueda client-side que solo ve lo ya cargado (`enrollments-list.component.ts:75-93` + acumulado `:137-142`, `PAGE_SIZE=25 :35`); modal con 2 dropdowns de 100 (`:248,261`); sin `q` servidor | **Alto** |
| **Academic Calendar** | Sin tocar (Etapa 10: toggle `is_open` de lapsos OK) | Director, Coordinator | UI administrativa accesible por URL a docentes (Read); listados sin `q` servidor; cierre de lapso es un toggle sin confirmación de impacto visible (`school-years/detail/school-year-detail.component.ts:329-335`) | Pulido/Medio |
| **Scheduling — Aulas** | Sin tocar | Director, Coordinator | `filtered` client-side (`classrooms/list/classrooms-list.component.ts:53-63`); sin `q` | Pulido |
| **Scheduling — Bloques / Mi Horario** | Parcial: grilla semanal existe (`schedule-slots/list/schedule-slots-list.component.ts:106,154-170,296`) | Guía y Especialista (diario), Admin (gestión) | Docente ve el mismo listado administrativo recortado en servidor (`controllers/scheduling.rs:29-37`): filtros de 6 dropdowns orientados a admin (`:188-196`), `filtered` client-side (`:134`), wizard de varios pasos para crear bloque (`:58`), dropdowns de 100/50 (`:354,372,383,405,584,592,606,638,654`) | **Alto** |
| **Grading — Planilla (gradebook)** | Reworkeada (Etapas 9-10), diseñada en Penpot `03` | Guía y Especialista (diario) | Funcional OK (badge Lapso Abierto/Cerrado `gradebook.component.html:101-102`, celdas bloqueadas `:104,181`, indicadores por columna); pero todo el template con `--color-*`; modales hechos a mano (`max-w-md bg-black/40`, `:282-366`) en vez de `overlay-host/confirm-dialog`; submit descriptivo con `[disabled]="!descriptiveValid() \|\| descriptiveSubmitting()"` (`:366`) contra la regla «solo `loading()`» | **Alto** |
| **Grading — Evaluaciones (admin)** | Sin tocar (ADMIN_ONLY) | Director, Coordinator | Wizard para crear (`evaluations/list/evaluations-list.component.ts:34`); opciones con `page_size:100` (`:289,384`); `filtered` client-side (`:87-92`); flujo trimestral pero clave | Medio |
| **Grading — Notas (admin)** | Sin tocar (ADMIN_ONLY) | Director, Coordinator | Duplica el gradebook (misma entidad, otra UI); `page_size:100/50` (`grades/list/grades-list.component.ts:443,514,530`); `filtered` client-side (`:109`) | Medio |
| **Grading — Resultados por lapso** | Sin tocar (ADMIN_ONLY) | Director, Coordinator | Consolidación manual por materia (`term-results/list/term-results-list.component.ts:109`); `page_size:100` (`:338,360`); `filtered` client-side (`:75`) | Medio |
| **Grading — Resultados anuales** | Sin tocar (ADMIN_ONLY) | Director, Coordinator | Cálculo anual y reparación (`annual-results/list/annual-results-list.component.ts:215-233`); `filtered` client-side (`:54`) | Medio |
| **Grading — Boletines PDF** | Reworkeado (Etapa 11) | Director, Coordinator, Guía | Selectores con `page_size:100` (`report-card/report-card.component.ts:278`); flujo OK (individual + lote); docente recortado a su sección (`grading-scope.service.ts:104-117`) | Pulido |
| **Grading — Home** | Parcial (Etapa 9) | Todos con GradeRead | Picker de curso/materia/lapso con auto-redirect del docente a la Planilla (`grading/home/home.component.ts:82-118`); `my-scope` compartido | Pulido |
| **Settings — Identidad del plantel** | Reworkeado (Etapa 12) | Solo Director | Submit con `[disabled]="form.invalid \|\| saving()"` (`settings/school-profile/school-profile.component.html:63`) contra la regla; resto OK | Pulido |
| **Identity — Mi cuenta** | Placeholder | Todos | §1.1: sin cambio de contraseña propio, sin datos reales de la persona, tokens mezclados | **Crítico** |

---

## 3. Radar de dolores repetitivos (búsqueda sistemática)

### 3.1 Dropdowns/listas truncadas (`page_size: 100/50`)

| Lugar | Línea |
|---|---|
| `grading/grading-scope.service.ts` (cursos y materias del selector) | `:63, :141` |
| `grading/evaluations/list/evaluations-list.component.ts` | `:289, :384` |
| `grading/grades/list/grades-list.component.ts` | `:443, :514, :530` |
| `grading/term-results/list/term-results-list.component.ts` | `:338, :360` |
| `grading/report-card/report-card.component.ts` | `:278` |
| `enrollment/enrollments/list/enrollments-list.component.ts` (modal de alta) | `:248, :261` |
| `enrollment/courses/list/courses-list.component.ts` | `:281, :307` |
| `enrollment/courses/detail/course-detail.component.ts` | `:394` |
| `scheduling/schedule-slots/list/schedule-slots-list.component.ts` | `:354, :372, :383, :405, :584, :592, :606, :638, :654` |
| `scheduling/schedule-slots/detail/schedule-slot-detail.component.ts` | `:298` |
| `dashboard/teacher-panel/teacher-panel.component.ts` | `:140` |

**Filtrado client-side sobre páginas incompletas** (busca solo lo ya cargado): `enrollments-list:75-93` (acumula con load-more `:137-142`, `PAGE_SIZE=25 :35`), `courses-list:71`, `subjects-list:60`, `teacher-assignments-list:76`, `classrooms-list:53`, `schedule-slots-list:134`, `evaluations-list:87`, `grades-list:109`, `term-results-list:75`, `annual-results-list:54`.

### 3.2 Trampas de permisos (403) / enlaces rotos

- No hay 403 por enlaces visibles: todos los botones de acción usan `canManage`/`canX` coherentes con la matriz (`authz.rs:63-97`) y los `roleGuard` de grading redirigen con toast (`grading/grading.routes.ts:10, 30-88`). Bien resuelto en Bloque 3 y Etapas 8-9.
- **Trampa de contexto (no 403, confunde)**: el docente tiene `AcademicCalendarRead/PersonRead/SubjectRead/ScheduleRead` (`authz.rs:83-97`), así que por URL entra a `/directory`, `/enrollment`, `/academic-calendar`, `/scheduling` y ve UI administrativa en solo lectura; en `/directory/students` ve todo el plantel con cédulas (§1.2.4). No está decidido si es el alcance deseado.
- **Punto muerto inter-rol real**: Administrativo tiene `EnrollmentManage/StudentManage` pero **no** `CourseManage/SubjectManage/TeacherAssignmentManage` (`authz.rs:63-82`). Puede dar de alta estudiantes y matricular, pero si el nivel/curso del año activo no existe, no puede crearlo y depende de Dirección/Coordinación. Ninguna UI lo advierte.
- `identity/account` accesible a Admin pese a no tener `UserRead` (guard solo `authGuard`, `identity.routes.ts:15`): coherente, no es bug.
- `/directory/people/:id` ruteada (`directory.routes.ts:18-21`) sin enlaces desde la UI: ruta viva sin entrada visible (deuda, no enlace roto).

### 3.3 Flujos partidos / pérdida de contexto

1. Wizards donde ya no hacen falta: `schedule-slots` (crear bloque, `STEPS :58`), `evaluations` (crear, `:34`), `guardians-list` (crear representante, `:49`). El patrón Bloque 3 (vista dedicada + `stl-person-lookup`) no se extendió.
2. Duplicación de UI para la misma tarea: `grades-list` admin vs `gradebook`; «Crear y vincular» de `student-detail` vs wizard de `guardians-list` vs lookup del modal de vínculo.
3. Pérdida de filtros al volver: solo el gradebook sincroniza contexto en query params (`gradebook.component.ts:312-316`); ningún listado legacy lo hace (evaluaciones, matrículas, bloques: al volver del detalle se reinician filtros).
4. N+1 en Panel Docente: 1 request de matrículas por curso para contar (`teacher-panel.component.ts:146-156`).
5. Saltos de módulo sin contexto: desde una matrícula no hay deep-link al boletín; desde un bloque horario no hay deep-link a la Planilla de esa materia; el único deep-link agregado es empleado→asignaciones (Bloque 3).

### 3.4 Mal manejo de errores LAN / validaciones bloqueadas

- Errores LAN con «Reintentar»: OK en identity (4 componentes) y en todos los listados/detalles (`stl-alert` con `retryLoad`, verificado en 32 HTML que contienen «Reintentar»).
- `status === 0` → mensaje específico LAN solo existe en identity (`login.component.ts:140`, `reset:119`, `forgot:93`, `setup:157`). Fuera de identity, un error de red cae en el fallback genérico «No se pudieron cargar…»: no es texto técnico crudo (el interceptor normaliza `api-error.ts:5-25`), pero no menciona LAN ni ofrece el mismo tratamiento.
- Violaciones de «disabled solo por `loading()`»:
  - `settings/school-profile/school-profile.component.html:63` — `[disabled]="form.invalid || saving()"`.
  - `grading/gradebook/gradebook.component.html:366` — `[disabled]="!descriptiveValid() || descriptiveSubmitting()"`.
  Ambos dejan al usuario sin feedback de por qué no se puede enviar (el segundo sin mensaje de validación junto al control).
- Corrección: en `directory/students/create/*` y `employees/create/*` los submit solo usan `[disabled]="submitting()"` (verificado en los HTML nuevos).

### 3.5 Deuda visual y responsive

- Tamaños: `main` del shell fijo en `max-w-6xl` (`shell.component.html:78`); el gradebook (tabla de 30+ columnas con `overflow-x-auto`, `gradebook.component.html:161`) es el que más sufre; paneles del dashboard en `max-w-5xl` (`dashboard/home/home.component.html:1`).
- Topbar: `flex-nowrap` con 7 ítems para Dirección (`shell.component.html:8-21` + `shell.component.ts:35-112`), sin overflow handling declarado.
- Tokens: 49 archivos con `--color-*` (§1.1.3); componentes compartidos `select`, `text-input`, `date-input`, `form-dialog`, `confirm-dialog`, `wizard-*`, `toast`, `avatar-pill`, `bottom-sheet` incluidos: la base de controles no está migrada.
- Modales a mano en gradebook (`bg-black/40` + `max-w-md/max-w-2xl`, `gradebook.component.html:282-366`) en vez de `overlay-host`/`confirm-dialog` compartidos.
- Responsive: los listados legacy son grillas de tarjetas (`grid gap-3 sm:grid-cols-2/3`), así que móvil no está roto; el único riesgo real es el gradebook en pantallas pequeñas/1366 (tabla + columna de nombres sin freeze verificado). La tabla nueva de estudiantes sí tiene variante de tarjetas móviles (`students-list.component.html:81,129`).

---

## 4. Orden sugerido de ataque

Agrupado en bloques cortos por impacto real en el colegio. Los 3 primeros atacan el uso diario (docente guía/especialista + administración).

| # | Bloque | Contenido | Por qué primero |
|---|---|---|---|
| **B2** | Bloque 2 (ya diseñado en Penpot): Shell + `isHomeroom` + Planilla + modal de matrícula | (a) Shell: sidebar colapsable con `isHomeroom`, migración a `--stl-*`, `max-w` ampliable para tablas, fix del `flex-nowrap`; (b) Planilla: migrar tokens, sustituir modales a mano por `overlay-host`/`confirm-dialog`, quitar `[disabled]="!descriptiveValid()"`; (c) `enrollments-list`: reemplazar los 2 dropdowns de 100 por `stl-person-lookup` (estudiante) y selector de curso con `q` servidor | Es el bloque ya diseñado y el de mayor uso diario (la Planilla es el pan de cada día del docente) |
| **B4** | Identidad interna (crítico silencioso) | (a) Endpoint `POST /auth/change-password` (contraseña actual + nueva) + UI en `/identity/account`; (b) `/identity/account` con datos reales de la persona/empleado y migración de tokens; (c) saludo del dashboard y Panel Docente por `first_names` reales (apalancar `my-scope`/`/current`) | Sin esto un docente no puede cambiar su contraseña en un despliegue sin SMTP |
| **B5** | Búsqueda server-side en listados legacy + fin de `page_size:100` | Añadir `?q=` (patrón Bloque 3 ya probado) a: matrículas, cursos, materias, asignaciones, aulas, bloques, evaluaciones, notas, resultados lapso/anual. Reemplazar los 15 dropdowns truncados por pickers con búsqueda (`stl-person-lookup` para empleados/estudiantes; selects con `q` para materias/cursos). Persistir filtros en query params al estilo gradebook | Elimina el vicio #1 completo y el #3 (pérdida de contexto). Mecánico y con patrón validado |
| **B6** | Scheduling docente: «Mi Horario» real | Vista dedicada para docente (grilla semanal por defecto, sin los 6 filtros administrativos), quitar el wizard de creación para admin (formulario directo), deep-link bloque→Planilla de la materia | El horario es la segunda pantalla más usada por el docente; hoy es un listado administrativo recortado |
| **B7** | Grading administrativo consolidado | Fusionar `grades-list` en el gradebook (eliminar duplicación), quitar wizard de evaluaciones, confirmación de cierre de lapso con impacto visible (cuántas materias pendientes) y CTA de cierre anual más explícito | Reduce mantenimiento y fricción del flujo trimestral de dirección |
| **B8** | Deuda de tokens y pulido transversal | Migración mecánica `--color-*`→`--stl-*` en los 49 archivos (por módulo, después de cada bloque anterior para no crear conflictos), fix de los 2 `[disabled]` restantes | Cierre de consistencia con el contrato canónico; bajo riesgo si va por etapas |
| **B9** | Cierre de flecos de Bloque 3 | (a) Edición de datos personales en fichas de estudiante/empleado/representante (UI para `PATCH /people/{id}` o edición inline); (b) retirar ruta/componente `/directory/people/:id` o fusionarlo con las fichas; (c) wizard de `guardians-list` → `stl-person-lookup`; (d) decidir y aplicar alcance del docente en `GET /students` (recorte por TeacherScope o documentar la lectura total como intencional) | Cierra lo único que quedó a medias del trabajo ya entregado |

**Riesgo de sola/solapamiento:** B2 y B5 tocan parcialmente los mismos archivos (listados de enrollment/scheduling). Conviene hacer B2 primero y que B5 herede los patrones, o viceversa, pero no en paralelo. B8 es seguro en cualquier orden si se aplica por feature al final de cada bloque.

---

## 5. TODO — checklist de seguimiento

Leyenda: `- [ ]` pendiente · `- [x]` cerrado · en curso se anota en la tabla de avance. Cada ítem lleva la evidencia que lo originó para poder verificar el cierre.

### B2 · Shell + `isHomeroom` + Planilla + modal de matrícula *(diseñado en Penpot)* — CERRADO

- [x] Backend: `is_homeroom` en `GET /grading/my-scope` desde `courses.homeroom_teacher_id` del año activo (fallback sin año activo)
- [x] Shell: sidebar 240 px ↔ 64 px rail con `isHomeroom`, `localStorage` y tooltips accesibles; topbar 56 px con breadcrumb/theme-toggle/perfil; drawer con foco atrapado y cierre en `NavigationEnd`
- [x] Shell: menú exacto por perfil (Guía / Especialista / globales) sin `Mi cuenta` en los grupos
- [x] Shell: migrado a `--stl-*`; `<main>` fluido (`max-width: 1440px`) con `fullBleed` en `/grading/gradebook`
- [x] Planilla: contexto fijo, badge de lapso, tabla sticky por variables CSS y tarjetas móviles regime-aware; sin «Resultado lapso»
- [x] Planilla: `stl-grade-cell-menu` con CDK Overlay (E→B→R→A / progreso), teclado, spinner y error/reintento por celda
- [x] Planilla: observación Preescolar por celda (una entrada al contrato existente) y diálogos compartidos con submit solo por `submitting()`
- [x] Matrículas: buscador de estudiantes `GET /students?q=` (nombre, apellido, `EST-####`, cédula; sin `page_size: 100`) y cursos por año activo con cupos
- [x] Verificación B2: cargo fmt/clippy/test, pnpm build/test, smoke y gates offline/tokens

### B4 · Identidad interna — CERRADO

- [x] Backend: nuevo `POST /api/v1/auth/change-password` (contraseña actual + nueva; Argon2, mín. 8) sin depender de SMTP
- [x] Backend: tests HTTP del endpoint (ok, contraseña actual incorrecta, contraseña corta, rate/timing-safe según aplique)
- [x] Frontend: formulario de cambio de contraseña en `/identity/account` (`account.component.{ts,html}`)
- [x] Frontend: `/identity/account` con nombre real de la persona y migración de tokens (`account.component.html` hoy mezcla `--color-*` con `--stl-info`)
- [x] Frontend: saludo real en `dashboard/home/home.component.ts:86-94` y `teacher-panel/teacher-panel.component.ts:51-55`
- [x] Verificación B4: `cargo fmt/clippy/test`, `pnpm build/test`

### B5 · Búsqueda server-side + fin de dropdowns truncados (parcial: 4B cerró catálogos y horarios) — CERRADO

- [x] `?q=` en `GET /enrollments` y cable en `enrollments-list.component.ts:75-93`
- [x] `?q=` en `GET /courses` y cable en `courses-list.component.ts:71`
- [x] `?q=` en `GET /subjects` y cable en `subjects-list.component.ts:60`
- [x] `?q=` en `GET /teacher-assignments` y cable en `teacher-assignments-list.component.ts:76` — Bloque 4B (también por nombre de materia; `specialist-assignments?q=` incluido)
- [x] `?q=` en `GET /classrooms` y cable en `classrooms-list.component.ts:53`
- [x] `?q=` en `GET /schedule-slots` y cable en `schedule-slots-list.component.ts:134`
- [x] `?q=` en `GET /evaluations` y cable en `evaluations-list.component.ts:87` — **Diferido al Bloque 5** (4B aplicó `fetchAllPages`; estos listados se reharán en B7) — **Bloque 5**: cerrado con `fetchAllPages`; `?q=` descartado por D5 (catálogos acotados por curso/materia/lapso)
- [x] `?q=` en `GET /grades` y cable en `grades-list.component.ts:109` — **Diferido al Bloque 5** (4B aplicó `fetchAllPages`; estos listados se reharán en B7) — **Bloque 5**: N/A, vista `grades/` eliminada y absorbida por la Planilla
- [x] `?q=` en `GET /term-results` y cable en `term-results-list.component.ts:75` — **Diferido al Bloque 5** (4B aplicó `fetchAllPages`; estos listados se reharán en B7) — **Bloque 5**: cerrado con `fetchAllPages`; `?q=` descartado por D5
- [x] `?q=` en `GET /annual-results` y cable en `annual-results-list.component.ts:54` — **Diferido al Bloque 5** (4B aplicó `fetchAllPages`; estos listados se reharán en B7) — **Bloque 5**: cerrado con `fetchAllPages`; `?q=` descartado por D5
- [x] Sustituir los 15 `page_size:100/50` listados en §3.1 por pickers con búsqueda (reutilizar `stl-person-lookup` para personas) — **Diferido al Bloque 5** (4B aplicó `fetchAllPages`; estos listados se reharán en B7) — **Bloque 5**: sustituidos todos los truncamientos por `fetchAllPages` (tope 20 páginas)
- [x] Persistir filtros en query params en los listados legacy (patrón `gradebook.component.ts:312-316`) — **Diferido al Bloque 5** (4B aplicó `fetchAllPages`; estos listados se reharán en B7) — **Bloque 5**: persistencia añadida en `evaluations`, `term-results`, `annual-results` y `schedule-slots`
- [x] Quitar N+1 del Panel Docente (`teacher-panel.component.ts:146-156`) — Bloque 4A (usa `enrolled_count`)
- [x] Verificación B5: tests backend/frontend + smoke

### B6 · Scheduling docente — CERRADO — CERRADO

- [x] Vista «Mi Horario» dedicada para docente (grilla semanal por defecto, sin filtros admin)
- [x] Quitar el wizard de creación de bloques (`schedule-slots-list.component.ts:58`) → formulario directo
- [x] Deep-link bloque horario → Planilla de la materia
- [x] Verificación B6

### B7 · Grading administrativo — CERRADO

- [x] Fusionar `grades-list` en el gradebook (retirar la vista duplicada y sus rutas) — **Bloque 5**: anulación con motivo absorbida en `gradebook`; rutas → redirect; vista eliminada
- [x] Quitar wizard de creación de evaluaciones (`evaluations-list.component.ts:34`) — **Bloque 5**: `stl-form-dialog` directo; `wizard-form-dialog` retirado (0 consumidores); `wizard-steps` conservado para `students-create`
- [x] Confirmación de cierre de lapso con impacto visible (materias pendientes) — **Bloque 5**: `close-impact` (3 agregados) + confirm-dialog con cifras reales
- [x] CTA de cierre anual más explícito — **Bloque 5**: CTA «Cerrar y consolidar lapso» / «Cerrar año y consolidar definitivas» con razón visible
- [x] Verificación B7 — **Bloque 5**: `cargo test` 252, `pnpm test` 654/654 ×2, `smoke.sh` 38/38

### B8 · Deuda de tokens y consistencia — CERRADO

- [x] Migrar `--color-*` → `--stl-*` en `shared/` (22 archivos: select, text-input, date-input, form-dialog, confirm-dialog, wizard-*, toast, avatar-pill, bottom-sheet…) — Bloque 2
- [x] Migrar en `grading/` (11), `enrollment/` (9), `scheduling/` (5), `academic-calendar/` (5), `dashboard/` (2), `settings/` (1), `identity/` (1) — **Bloque 4A: `dashboard/` e `identity/` migrados**; restan los demas — **Bloque 4B: `scheduling/`, `enrollment/` y `report-card/` migrados**; restan `grading/` (salvo report-card), `academic-calendar/`, `settings/` — **Bloque 5**: barrido completo, 0 `--color-*` en `frontend/src`; paleta `@theme` retirada
- [x] Quitar `[disabled]="form.invalid || saving()"` en `school-profile.component.html:63` — **Bloque 5**: submit solo por `saving()`, foco al primer inválido
- [x] Gate final offline: 0 dominios externos, 0 `material-symbols`, única fuente Inter, 0 `--color-*` en `src/app` — **Bloque 5**: gate offline limpio, única fuente Inter, 0 IBM Plex

### B9 · Flecos del Bloque 3 (parcial: 4 de 5 cerrados en 4A)

- [x] UI para editar datos personales de estudiante/empleado/representante (`student-detail.component.ts:116-119`, `employee-detail.component.ts:138-146`)
- [x] Retirar o fusionar `/directory/people/:id` (`directory.routes.ts:18-21`) y `people/detail/person-detail.component.*`
- [x] Wizard de `guardians-list` → `stl-person-lookup` (`guardians-list.component.ts:22,49`)
- [x] Decir explícitamente el alcance del docente en `GET /students` (`services/directory/students.rs:162`): recortar por `TeacherScope` o documentar la lectura total
- [ ] Aviso en la UI a Administración cuando no exista curso del nivel activo que pueda crear (punto muerto `authz.rs:63-82`)

### B10 · Boletines y navegación — CERRADO

- [x] Retirar las píldoras `<nav aria-label="Secciones de calificaciones">` de `grading/` (home, evaluaciones, resultados por lapso y anuales, boletines) — el sidebar ya contiene el grupo completo
- [x] Unificar las pestañas de Directorio, Matrícula, Calendario y Horarios en el componente compartido `stl-section-tabs` (13 destinos, `aria-current`, foco visible)
- [x] Rediseñar la vista de boletines como documento por régimen: EBRA con badges `grade-*`, descriptivo con textos/progreso y cuantitativo con promedio solo si el payload lo trae
- [x] Selección por año escolar activo y curso fijo para el Docente Guía con un solo curso en su alcance
- [x] Lote de la sección con contador real de matrículas, confirm-dialog, empty state con 0 matrículas y errores LAN/409 accionables
- [x] Membrete con `SchoolBrandService` y fallback SVG; tabla accesible, tarjetas móviles y estados de carga/vacío
- [x] Penpot: página `07 · Boletines` con frames Desktop Claro y Móvil Oscuro Grafito, auditados (0 solapes, 0 desbordes, 1 tablero raíz)

### B11 · Matrícula docente y cierre de fugas de rol — CERRADO

- [x] `roleGuard` en las rutas administrativas de Enrollment, Directory, Academic Calendar, Scheduling y Grading; `homeroomGuard` con `catchError` LAN en Mi Curso y Boletines
- [x] `/directory/students/:id` accesible al Docente Guía desde Mi Curso con retorno «Volver a Mi Curso», representantes sin enlace y breadcrumb `['Mi Curso', 'Ficha del estudiante']`
- [x] Acordeón de Matrícula en el sidebar con filtro por permisos reales; retiro definitivo de las píldoras de `enrollment/`; breadcrumb Teacher `Mi Curso`
- [x] Vista `Mi Curso` para Docente Guía: año activo, `employee_id` real, `fetchAllPages`, contador `enrolled_count / max_capacity`, tabla con código `whitespace-nowrap tabular-nums` y tarjetas móviles
- [x] `Matrículas` admin con tabla densa full-bleed, filtros server-side (año/curso/estado/q) persistidos y modal de alta intacto
- [x] Deep-link exacto `/grading/report-card?course_id=&enrollment_id=` aplicado en el boletín; cobertura Rust del filtro `status=active|withdrawn`
- [x] Penpot: página `08 · Matrícula` con 3 frames (Mi Curso claro, Matrículas admin, Mi Curso móvil oscuro), 0 solapes/desbordes/IBM Plex

### B12 · Experiencia de Dirección — CERRADO

- [x] Penpot `09 · Dirección`: 1 tablero raíz, 3 frames (Dashboard claro, Usuarios + modal nuevo usuario, Usuarios móvil oscuro), 0 solapes/desbordes/IBM Plex, `00–08` y los 6 Token Sets intactos
- [x] Backend aditivo: `GET /users` con `?q=` (username, email, nombre y apellido del empleado, case-insensitive vía LEFT JOIN) y `?status=active|inactive|blocked`, `employee_name`/`role` en `UserResponse` (cuentas sin `employee_id` no se pierden), 0 N+1
- [x] `GET /school-years` con `term_count`/`open_terms` en una sola consulta agregada por página; año sin lapsos → `0/0`
- [x] `/identity/users` con `roleGuard` + `permissionGuard(UserRead)`, tabla densa full-bleed, filtros `q`/`status`, alta con picker de empleados (los que ya tienen cuenta se muestran marcados y no seleccionables), reset LAN sin SMTP y tarjetas móviles
- [x] Sidebar unificado: Directorio, Calendario y Horario como acordeones por permiso; Usuarios junto a Perfil escolar; 0 píldoras internas y 0 Homes de tarjetas (redirecciones absolutas por rol, verificadas para Director/Coordinación/Administración sin 403 ni bucles)
- [x] Dashboard ejecutivo con año activo, 3 chips de lapso, 4 KPIs reales (`total_items` con `page_size: 1`, `forkJoin`), aviso sin año activo y accesos filtrados por permiso; tarjetas estáticas retiradas de `/grading` para roles globales
- [x] `school-years-list` migrado a tabla densa con lapsos `open_terms/term_count`, paginación y ruta full-bleed

### Registro de avance

| Fecha | Bloque | Ítems cerrados | Commits | Notas |
|---|---|---|---|---|
| 2026-11-21 | — | Auditoría inicial | — | Estado: todos los ítems pendientes; head `456273a` |
| 2026-11-21 | B2 + shared | Bloque 2 completo + migración base de `shared/` | `5949bca`, `e4ef910`, `705012c`, `8a240f9`, `d41efe5` | `cargo test` 229 passed; `pnpm test` 624/624; `smoke.sh` 38/38; build sin warnings; 0 `--color-*` en shell/gradebook/shared |
| 2026-11-21 | 4A | Auth/account, edición de personas, limpieza B3, saludo real y recorte TeacherScope | `4f5cf3f`, `679894f`, `4293dbe`, `7479b4d`, `4fbdf98`, `eeb0a83`, `74b6ca4` | `cargo test` 237 passed; `pnpm test` 636/636; `smoke.sh` 38/38; build sin warnings; 0 `--color-*` en todos los archivos tocados |
| 2026-11-21 | 4B | Mi Horario, gestión sin wizard, `?q=` server-side y fin de `page_size:100` | `faa83a6`, `423b506`, `ac79148`, `42e7bf0`, `aaec56e`, `54a6c75`, `5cfa20a` | `cargo test` 248 passed; `pnpm test` 659/659; `pnpm build` sin warnings; `smoke.sh` 38/38; 0 `--color-*`, 0 `page_size:100`, 0 IBM Plex, gate offline limpio |
| 2026-11-22 | 5 | Cierre administrativo, barrido `--stl-*`, close-impact y specs deterministas | `db96172`, `64486cf`, `4220a3f`, `7c7aab1`, `54b1d27`, `31cb8e7`, `0ef4053` | `cargo fmt` · `clippy -D warnings` · `cargo test` 252 passed · `pnpm build` sin warnings · `pnpm test` 654/654 ×2 · `smoke.sh` 38/38 · 0 `--color-*`, 0 `page_size:100/50` no intencionales, 0 IBM Plex, gate offline limpio |

| 2026-11-22 | 6 | Boletines rediseñados y pestañas unificadas | `a4e56fc`, `57d0a9e`, `8279394`, `b0d7bfe` | Penpot `07 · Boletines` auditado; `pnpm build` sin warnings · `pnpm test` 672/672 ×2 · `smoke.sh` 38/38 · 0 `--color-*`, 0 IBM Plex, gate offline limpio |

| 2026-11-22 | 7 | Cierre de fugas de rol, Mi Curso y Matrículas admin | `3931d01`, `270516d`, `1a10daf`, `75ab09a` | Penpot `08 · Matrícula` auditado; `cargo test` 253 passed · `pnpm build` sin warnings · `pnpm test` 695/695 ×2 · `smoke.sh` 38/38 · 0 `--color-*`, 0 IBM Plex, gate offline limpio |

| 2026-11-22 | 8 | Experiencia de Dirección: usuarios, navegación unificada, dashboard real y años densos | `0fa761f`, `973ab75`, `835b436`, `773577d`, `849d0e0`, `1bfdd37` | Penpot `09 · Dirección` auditado; `cargo fmt` · `clippy -D warnings` · `cargo test` 257 passed · `pnpm build` sin warnings · `pnpm test` 729/729 ×2 · `smoke.sh` 38/38 · 0 `--color-*`, 0 IBM Plex, 0 píldoras, 0 homes, gate offline limpio |

### B13 · Gobernanza estricta de roles y auditoría de notas — CERRADO

- [x] Penpot `10 · Auditoría de Notas`: 1 tablero raíz, 3 frames (Auditoría claro con sidebar sin «Evaluaciones», Planilla en modo auditoría, Móvil Oscuro Grafito), 0 solapes/desbordes/IBM Plex, 0 colores fuera de `--stl-*`, `00–09` y los 6 Token Sets intactos; 3 PNG + vista general inspeccionados
- [x] Backend: `TermResultManage` y `AnnualResultManage` separados de `GradeManage`; `EvaluationManage`/`GradeManage` exclusivos de docente; salvaguarda de Preescolar (docente calcula observaciones descriptivas, no Primaria; Administración no consolida)
- [x] Backend: `GET /grading/audit-summary` agregado (0 N+1) con KPIs, cursos `ready/pending/empty`, desglose por materia y nombres de docentes embebidos
- [x] Backend: `GET /gradebook` aditivo con `draft_evaluations` visibles en auditoría; tests RBAC 403 y cobertura de cursos listos/pendientes/vacíos
- [x] Frontend: nueva vista `Auditoría de notas` en `/grading` para los 3 roles de oficina, sidebar simplificado, retiro del feature `evaluations/` y redirects
- [x] Frontend: Planilla en modo auditoría (barra de contexto, columnas «Borrador», celdas vacías resaltadas, CTA a Boletines) con deep-links que conservan `term_id`
- [x] ADR `docs/decisions/0020-gobernanza-de-roles-y-auditoria-de-notas.md` y smoke con auditoría 200 + mutación de Dirección 403 (idempotente en 2 corridas)

| 2026-11-24 | 13 | Gobernanza de roles, auditoría de notas y planilla solo lectura | `481ed2c`, `48ee951`, `7b9f2fe`, `5a25825`, `3f9dda3` y el commit de cierre de este bloque | Penpot `10 · Auditoría de Notas` auditado; `cargo fmt --all -- --check` · `clippy -D warnings` · `cargo test` 260 passed + 8 ignored · `pnpm exec tsc --noEmit` · `pnpm build` sin warnings · `pnpm test` 734/734 ×2 · `smoke.sh` 52/52 ×2 · 0 `--color-*`, 0 IBM Plex, gate offline limpio |

> Al cerrar un bloque, añade una fila con los commits y ejecuta la verificación completa: `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `pnpm build`, `pnpm test`, `tools/scripts/smoke.sh` y gate offline de `dist/`.

### B14 · Recorte de alcance a Preescolar y Primaria + Calificaciones en 2 ítems — CERRADO

- [x] Decisión registrada en `docs/decisions/0021-alcance-preescolar-primaria-y-calificaciones-consolidadas.md` (Accepted, 2026-11-23) y propagada a `AGENTS.md` y a `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md`
- [x] Backend: retirados `remediation.rs`, el endpoint `POST /annual-results/{id}/remediation`, el evento de auditoría, la escala 1–20, los pesos, `ceil_grade`, `weighted_average`, la rama cuantitativa de notas/lapso/anual/boletín y el chequeo de PDF; filtrados los niveles `high_school` de `GET /academic-levels` (404 en detalle) y eliminado `high_school_stage_disabled`
- [x] Sin migraciones nuevas: columnas y valores de ENUM legacy quedan sin uso; el contrato se cierra en código y se documenta en ADR-0021
- [x] Consolidación anual absorbida por el cierre del año: `ensure_primary_results_for_term` para los lapsos que se cierran y después `ensure_annual_results_for_year` en la misma transacción; endpoint idempotente `POST /school-years/{id}/annual-results/calculate` con `AnnualResultManage`
- [x] `TermResultManage` eliminado; `calculate_term_results` conserva la puerta manual: Preescolar docente 200 en su `TeacherScope`, Primaria docente 403, Administración 403, Dirección/Coordinación 200 vía `AnnualResultManage` (cubierto en `tests/requests/grading.rs`)
- [x] Frontend: menú de Calificaciones reducido a «Auditoría de notas» y «Boletines»; features `term-results/` y `annual-results/` eliminadas con redirects limpios a `/grading`; Planilla como detalle con breadcrumb `Auditoría de notas › Planilla` y «← Volver a Auditoría» solo para oficina; botón «Consolidar cierre anual» en el detalle del año con `stl-confirm-dialog`, feedback `calculated`/`skipped`, submit solo por `submitting()` y mensaje LAN en `status === 0`
- [x] Smoke idempotente: solo invoca el endpoint de consolidación anual (no cierra el año); 2 corridas consecutivas de 57/57
- [x] Penpot `01 · Layout & Components` y `10 · Auditoría de Notas`: acordeones con solo Auditoría + Boletines, breadcrumb y botón de retorno en `10/02`, `Inter` en ambas secciones, 0 solapes / 0 desbordes / 0 contenedores colapsados, 4 PNG inspeccionados; 6 Token Sets intactos

| Fecha | Bloque | Ítems cerrados | Commits | Notas |
|---|---|---|---|---|
| 2026-11-24 | 14 | Recorte a Preescolar+Primaria, Calificaciones en 2 ítems y consolidación anual | `243983a`, `377ac96`, `716748e`, `d166784`, `47e9c14`, `7c5665e`, `5bc44ab`, `63f9469`, `ef538bd`, `e50b889`, `a1701dd` y el commit de cierre documental de este bloque | Penpot `01` y `10` auditados con Inter; `cargo fmt --all -- --check` · `clippy -D warnings` · `cargo test` 261 passed + 0 ignored (suite principal) · `pnpm exec tsc --noEmit` · `pnpm build` sin warnings · `pnpm test` 709/709 ×2 · `smoke.sh` 57/57 ×2 · 0 `--color-*`, 0 IBM Plex, gate offline limpio |
