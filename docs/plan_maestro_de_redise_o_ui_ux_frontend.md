# Plan Maestro de Rediseño UI/UX y Corrección Funcional — Stellaria Academy (Frontend Angular 22)

> **Propósito:** Guiar la refactorización y el rediseño UI/UX del frontend (`frontend/src/app/**`) en 4 etapas incrementales, corrigiendo los 30 hallazgos verificados en `docs/flujos-ui-ux.md` y `docs/flujo-ui-ux-creacion-cursos.md` y alineando la experiencia con el ciclo real de gestión de un colegio venezolano.
> **Restricción de alcance:** El backend en Rust/Loco (`backend/`) está cerrado y probado. El trabajo de estas 4 etapas se realiza en `frontend/`, consumiendo el contrato HTTP de `/api/v1`. **Excepción autorizada (Etapa 2):** para cerrar el gap de cuentas de usuario, el tri-state de fechas opcionales y los perfiles vinculados se añadieron tres extensiones de backend sin migraciones (ver `docs/decisions/0003-administracion-cuentas-usuarios.md`).

---

## Principios Rectores del Rediseño

1. **Cero exposición de jerga de base de datos ni UUIDs crudos:** El usuario nunca debe ver un UUID en pantalla ni términos internos como `TeacherScope`, `course_subject` o enums en inglés (`director`, `mother`, `primary`, `active`, `passed_remediation`). Toda entidad referenciada debe mostrar su nombre humano (`Apellidos, Nombres`, `4.to Grado "A"`, `Matemática`).
2. **Gating estricto por permisos y alcance (`can_write` / `via_homeroom_view`):** Ningún rol debe ver botones de escritura (`Crear`, `Editar`, `Eliminar`, `Activar`, `Cerrar`, `Asignar`) si carece del permiso en `core/auth/permissions.ts` o si está viendo una materia en modo lectura como Docente Guía (`via_homeroom_view === true` / `can_write === false`).
3. **Errores reales y estados honestos:** Los fallos de red o `403`/`500` jamás deben disfrazarse como `empty state` ("No hay registros todavía"). Los códigos `409` y `400` del backend deben llegar íntegros al usuario con microcopy claro en español.
4. **Flujos continuos acordes al ciclo escolar:** Crear una entidad padre (como un Curso o un Estudiante) debe guiar naturalmente al siguiente paso operativo (agregar materias y docente guía, o vincular representante y matricular) sin callejones sin salida.
5. **Calidad y pruebas en cada etapa:** Cada etapa debe cerrar con `pnpm test` y `pnpm build` en verde, añadiendo tests unitarios reales que monten `errorInterceptor` y prueben el envío de formularios.

---

## Mapa de Ejecución en 4 Etapas

| Etapa | Foco principal | Hallazgos que resuelve (`#` del informe) |
| :--- | :--- | :--- |
| **Etapa 1** | **Base transversal, desbloqueo de formularios, sesión, errores, toasts y permisos globales** (`core/`, `shared/`, `layout/`) | `#1`, `#4`, `#5`, `#6`, `#10`, `#11`, `#12`, `#14`, `#15`, `#17`, `#25`, `#26`, `#27`, `#28` |
| **Etapa 2** | **Calendario Académico y Directorio de Comunidad** (`academic-calendar/`, `directory/`, `identity/`) | `#3`, `#7`, `#16` (parcial), `#18` (parcial), `#24` (navegación) |
| **Etapa 3** | **Flujo continuo de Cursos, Cargas Docentes, Matrículas y Grilla de Horarios** (`enrollment/`, `scheduling/`) | `#18`, `#19`, `#23`, `#30` + todas las fricciones de `flujo-ui-ux-creacion-cursos.md` |
| **Etapa 4** | **Workspace unificado de Calificaciones, cierre de Preescolar y Boletín imprimible** (`grading/`) | `#2`, `#8`, `#9`, `#13`, `#16`, `#20`, `#21`, `#22`, `#29` |

---

## ETAPA 1 — Base Transversal, Desbloqueo Crítico, Sesión, Errores y Permisos

### 1.1 Objetivos de la Etapa 1

1. **Desbloquear los 10 modales de `features/enrollment` (Hallazgo `#1` - Bloqueante):**
   - En `shared/form-dialog/form-dialog.component.ts`: además de recibir `[formId]`, si `formId()` está vacío o para mayor resiliencia, enlazar o exigir `[formId]` en las 10 instancias de `features/enrollment` (`courses-list.html`, `subjects-list.html`, `course-detail.html` x4, `enrollments-list.html`, `enrollment-detail.html`, `teacher-assignments-detail.html`).
   - Verificar que ningún `<stl-form-dialog>` del repositorio tenga `formId` vacío.

2. **Alinear el contrato de errores HTTP en toda la app (Hallazgo `#4` - Alto):**
   - `core/http/error.interceptor.ts` transforma el error a `{ status, error: <code>, message: <description> }`, pero ~30 componentes leen `err?.error?.message`, `err?.error?.description` o `err?.error?.error` (en `scheduling`).
   - Crear en `core/errors/` un helper tipado `getApiErrorMessage(err: unknown, fallback: string): string` y `getApiErrorCode(err: unknown): string | null` que soporte tanto el shape del interceptor (`err.message` / `err.error`) como `HttpErrorResponse` crudo, **y además** incluir en el objeto emitido por `errorInterceptor` compatibilidad o migrar los ~30 handlers para usar `getApiErrorMessage` y `getApiErrorCode`.
   - Con esto debe activarse de inmediato `scheduleOverlapCopy` en `scheduling` y el catálogo de errores `409` en `enrollment`, `directory`, `academic-calendar` y `grading`.

3. **Persistir la sesión frente a recargas de página (Sección 4.1 y 5.1):**
   - En `core/session/session.service.ts`: hidratar `_token`, `_user` y `_expiresAt` desde `sessionStorage` (o `localStorage`) al iniciar el servicio; validar si `expiresAt <= now` al hidratar (limpiando si ya expiró); y sincronizar el almacenamiento en `setSession()` y `clear()`.

4. **Corregir componentes base en `shared/` (`#10`, `#11`, `#12`, `#14`, `#15`, `#27`, `#28`):**
   - **`<stl-select>` (`#12`):** Si no se pasa `placeholder`, renderizar por defecto `<option value="" disabled>Selecciona una opción…</option>` para que el `<select>` nativo nunca muestre visualmente la primera opción mientras el `FormControl` subyacente vale `''`.
   - **`<stl-text-input>` (`#11`, `#14`):**
     - Soportar `type="number"` (o crear/habilitar coerción numérica cuando el control es numérico en `max_capacity`, `weekly_hours`, `workload_percentage`, `capacity`).
     - Sincronizar el valor del elemento `<input>` nativo en `writeValue()` / `effect()` cuando el control o signal externo se resetea a `''`, de modo que el botón *"Limpiar búsqueda"* borre efectivamente el texto visible en los 8 listados.
   - **Parseo de fechas locales sin desfase UTC (`#10`):**
     - Crear una utilidad compartida `parseLocalDate(isoDate: string): Date` que descomponga `'YYYY-MM-DD'` como `new Date(year, month - 1, day)` en hora local y usarla en `<stl-date-input>`, `school-years-list`, `school-year-detail` y cualquier formateador `es-VE`, eliminando el corrimiento de 1 día hacia atrás en Venezuela (`UTC-4`).
   - **`<stl-confirm-dialog>` con soporte asíncrono y error (`#15`):**
     - Añadir inputs `submitting = input(false)` y `errorMessage = input<string | null>(null)`.
     - **No cerrar el diálogo automáticamente dentro de `onConfirm()`**: emitir `confirm` para que el componente padre ejecute el `DELETE`/`PATCH`, muestre spinner mientras `submitting()` es `true`, pinte el `errorMessage()` dentro del modal si falla, y cierre el diálogo solo en `next`.
   - **Sistema global de notificaciones `<stl-toast>` (`#25`):**
     - Crear `ToastService` (`success`, `error`, `info`) y montar `<stl-toast-container>` en `shell.component.html` con `role="status"` / `aria-live="polite"` para dar feedback claro al crear, editar, borrar o cerrar etapas.
   - **Accesibilidad en `password-input` y `bottom-sheet` (`#27`, `#28`):**
     - Propagar `aria-invalid` y `aria-describedby` en `password-input`.
     - Añadir cierre con tecla `Escape` y bloqueo de scroll al abrir `stl-bottom-sheet`.

5. **Navegación, RBAC visual y Estados de Error Reales (`#5`, `#6`, `#17`, `#24`, `#26`):**
   - **Shell y rutas (`layout/shell/`):**
     - Permitir que el ítem **Panel** (`/dashboard`) sea visible para todos los roles autenticados (no atarlo a `Permission.UserRead`).
     - Retirar del menú principal el ítem roto **Docentes** (`/teacher` con `stl-coming-soon`) y su tarjeta engañosa del dashboard, evitando la confusión con `/directory/employees`.
     - Traducir el rol en el menú del shell y en `/identity/account` (`director` -> `Director`, `coordinator` -> `Coordinador`, `administrative` -> `Administrativo`, `teacher` -> `Docente`).
     - Corregir `/identity/reset`: si falta `?token=` en la URL, mostrar inmediatamente el banner de alerta *"El enlace de recuperación no es válido o está incompleto"* con enlace a `/identity/forgot`.
   - **Guard de permisos y ocultamiento de botones de escritura (`#5`):**
     - Implementar `permissionGuard(requiredPermissions)` en `core/auth/` y aplicarlo en las rutas que requieren permisos específicos (ej. `/directory/employees` requiere `Permission.EmployeeRead`).
     - Exponer en `SessionService` (o directiva/helper) un método limpio `can(permission: Permission): boolean` y ocultar todos los botones de `Crear`, `Editar`, `Eliminar`, `Activar`, `Cerrar` en las pantallas cuando el usuario no posea el permiso `.manage` correspondiente.
   - **Separar `loadError` de `empty` en listados y detalles (`#6`, `#17`):**
     - En los 12 listados y 10 detalles: cuando el `GET` falle (`403`, `500`, red), guardar el mensaje en un signal `loadError` y mostrar un estado de error explícito con botón **"Reintentar"** en lugar de mostrar el `empty state` o dejar la pantalla en blanco.

### 1.2 Prompt para el Agente — Etapa 1

```text
Vamos a ejecutar la Etapa 1 del rediseño UI/UX y corrección funcional del frontend en Angular (`frontend/`).
Lee `docs/plan-rediseno-ui-ux-frontend.md` (sección "ETAPA 1") y revisa los hallazgos #1, #4, #5, #6, #10, #11, #12, #14, #15, #17, #24, #25, #26, #27 y #28 de `docs/flujos-ui-ux.md`.

Arma el plan en modo Plan para resolver toda la Etapa 1 en commits atómicos:
1. fix(shared,core): persistir sesión, corregir parseo local de fechas YYYY-MM-DD, placeholder en stl-select, limpieza/números en stl-text-input y a11y en password-input/bottom-sheet.
2. fix(core,shared): alinear contrato de errorInterceptor con helper de errores, agregar ToastService y soporte de error/submitting en stl-confirm-dialog.
3. fix(enrollment): enlazar [formId] en los 10 stl-form-dialog de matrícula y verificar todos los diálogos de la app.
4. feat(auth,layout): aplicar gating por Permission en botones de escritura, arreglar visibilidad de Panel en shell, retirar el placeholder /teacher del nav, traducir roles y separar estados de error vs empty en listados/detalles.
5. test(frontend): actualizar y agregar tests unitarios (montando errorInterceptor y probando envíos de formularios en diálogos).
```

---

## ETAPA 2 — Calendario Académico y Directorio de la Comunidad

> **Estado:** completada (11 commits: 3 de backend, 7 de frontend y 1 de
> documentación). Cierra los hallazgos `#3`, `#7`, `#16` (parcial), `#18`
> (parcial), `#24` y el gap Journey 12.5.

### 2.1 Objetivos de la Etapa 2

1. **Calendario Académico (`/academic-calendar` — Sección 7):**
   - **Confirmación en transiciones irreversibles (`#16`):** Antes de ejecutar **Activar año escolar** (`planned -> active`) o **Cerrar año escolar** (`active -> closed`), abrir `<stl-confirm-dialog>` explicando las consecuencias (ej. *"Al cerrar el año escolar se cerrarán automáticamente todos los lapsos abiertos y no se podrán registrar más cambios"*).
   - **Diferenciación visual de estados:** Asignar estilos de chip distintos para `Planificado` (neutro/azul), `Activo` (acento/verde) y `Cerrado` (sunken/ámbar-gris).
   - **Soporte UI para `force_open` en lapsos:** En cada tarjeta de lapso dentro de `school-year-detail`, mostrar y permitir alternar `force_open` ("Habilitar carga extraordinaria / Forzar apertura") cuando el lapso esté cerrado y el año no esté cerrado, mostrando un chip claro cuando esté activo.
   - **Consistencia en validación de fechas y feedback:**
     - Exigir `start_date < end_date` tanto en el alta como en la edición.
     - No silenciar los mensajes de validación deshabilitando el botón sin explicación: mostrar el error inline bajo las fechas apenas `inicio >= fin`.
     - Limpiar `successMessage` al iniciar cualquier nueva edición o petición, y recargar la lista desde el servidor tras crear un año para respetar el orden `start_date DESC`.
     - Añadir handler de error en `loadTerms`.

2. **Directorio de la Comunidad (`/directory` — Sección 8):**
   - **Desbloquear alta de personas/estudiantes sin documento de identidad (`#3` - Bloqueante):**
     - En los 4 wizards (`people-list`, `employees-list`, `students-list`, `guardians-list`), si `document_number.trim()` está vacío, enviar `document_type: undefined` y `document_number: undefined` en el payload. Si el usuario escribe un número, validar que tenga formato válido junto con su `document_type`.
   - **Corregir pérdida de email al editar persona (`#7` - Alto):**
     - En `person-detail.component.ts`, al abrir el modal de edición precargar `email: person.email ?? ''` (y todos los campos existentes).
     - En `guardian-detail.component.ts`, mostrar también el documento de identidad, fecha de nacimiento y dirección de la persona vinculada.
   - **Permitir limpiar fechas opcionales (`ended_on`, `exit_date`, `birth_date`):**
     - Enviar `null` o cadena vacía según acepte el contrato PATCH cuando el usuario borre una fecha para reactivar o corregir un registro, y eliminar el microcopy falso de *"el backend puede auto-generarlo"* o *"se usará la fecha de hoy"* donde el campo queda `NULL`.
   - **Flujo continuo Estudiante <-> Representante (`#18` parcial):**
     - En `student-detail.component.ts` ("Vincular representante"):
       - Ampliar la consulta de candidatos (`page_size = 100`) y permitir búsqueda reactiva.
       - Añadir una pestaña o modo dentro del mismo modal (**"Elegir existente" | "Crear nuevo representante"**) que permita registrar al padre/madre (`POST /guardians`) y vincularlo al estudiante (`POST /students/{id}/guardians`) en un solo paso sin salir de la ficha del alumno.
       - Traducir el parentesco en el diálogo de confirmación de desvinculación (`mother` -> `Madre`, `father` -> `Padre`, `guardian` -> `Representante legal`, `other` -> `Otro`).
   - **Clarificar la arquitectura de información de `/directory`:**
     - En `/directory` home, destacar las 3 tarjetas operativas del colegio (**Estudiantes**, **Representantes**, **Personal del Plantel**) y ajustar el copy de **Personas** para explicar que es el padrón civil general, enlazando desde `person-detail` o las tarjetas a sus perfiles asociados y cancelando peticiones en vuelo (`switchMap` o `Subscription.unsubscribe()`) al cambiar rápido los chips de filtro en `/directory/employees`.
     - Advertir con confirmación si se cambia `employee_type` en `employee-detail`, indicando que modifica el rol de acceso del empleado.

### 2.2 Prompt para el Agente — Etapa 2

```text
Con la Etapa 1 completada, vamos a ejecutar la Etapa 2 (Calendario Académico y Directorio) siguiendo `docs/plan-rediseno-ui-ux-frontend.md` (sección "ETAPA 2") y las secciones 7 y 8 de `docs/flujos-ui-ux.md`.

Arma el plan en modo Plan para cubrir:
1. feat(academic-calendar): confirmaciones antes de activar/cerrar año escolar, estilos diferenciados para planned/active/closed, toggle de force_open en lapsos, validación consistente start_date < end_date con feedback visible y manejo de errores en loadTerms.
2. fix(directory): omitir document_type cuando document_number esté vacío en los 4 wizards (bloqueante #3), precargar email en person-detail para evitar pérdida de datos (#7), mostrar datos completos en guardian-detail, corregir microcopy y cancelar requests solapados en filtro de empleados.
3. feat(directory): permitir crear y vincular un representante nuevo directamente desde student-detail, ampliar page_size de representantes y traducir parentescos en confirmaciones.
4. test(frontend): cubrir con specs el alta sin documento, la preservación del email al editar persona y el flujo de calendario.
```

---

## ETAPA 3 — Cursos, Cargas Docentes, Matrículas y Grilla de Horarios

> **Estado:** completada (12 commits: 2 de backend, 9 de frontend y 1 de
> documentación). Cierra los hallazgos `#18`, `#19`, `#23`, `#30` y las
> fricciones de `flujo-ui-ux-creacion-cursos.md`. El enriquecimiento de DTOs
> (docente, estudiante, curso, materia y aula por nombre) se registra en
> `docs/decisions/0004-summaries-legibles-matricula-horarios.md`; no hubo
> migraciones.
>
> **Resultado:**
> - Alta de curso con años no cerrados (vigente preseleccionado), niveles
>   activos, docente guía opcional con `employee.read`, toast y redirección a
>   la ficha para configurar materias.
> - Ficha de curso con nombre del docente guía, 100 materias, badge
>   Regular/Especialidad, docente vigente por materia y bloque de estado de
>   configuración con enlace `?course_id=` a matrícula.
> - `report_card_order` expuesto en crear/editar materia; asignaciones con
>   docente, materia y curso legibles, buscador en español y `routerLinkActive`
>   real en el subnav de matrícula.
> - Matrículas con estudiante/curso/año legibles, transiciones legales por
>   estado (`repeating` puede reintegrarse o cerrarse) y sin fuga de matrículas
>   ajenas mientras el docente resuelve su alcance homeroom.
> - Horarios con filtros de backend (año, lapso, curso, docente, aula), grilla
>   semanal L–V por franja, detalle con materia/docente, enlace desde el aula y
>   wizard que filtra cursos por año, asignaciones activas y horas `HH:MM` con
>   `fin > inicio`.

### 3.1 Objetivos de la Etapa 3

1. **Rediseñar el alta y configuración de un Curso (`/enrollment/courses` y `/:id` — `flujo-ui-ux-creacion-cursos.md`):**
   - **Filtros inteligentes en el modal "Crear curso":**
     - Filtrar el selector de años escolares para mostrar únicamente años no cerrados (`status !== 'closed'`), preseleccionando por defecto el año `active` (o `planned` si no hay activo).
     - Filtrar el selector de niveles académicos a aquellos con `is_active === true`.
     - Incluir opcionalmente el selector de **Docente de Aula / Profesor Guía (`homeroom_teacher_id`)** en el mismo modal de alta (si el usuario tiene permiso `employee.read`), mostrando `Apellidos, Nombres · Código/Cédula`.
   - **Redirección y guía post-creación:**
     - Al crear un curso (`201`), mostrar un toast *"Curso 4.to Grado A creado"* y navegar automáticamente a `/enrollment/courses/:id`.
     - En `course-detail`, mostrar un bloque de **Estado de Configuración del Curso** (ej. `✓ Docente Guía asignado`, `✓ N materias configuradas`, `✓ N/30 estudiantes matriculados`) con botones de acción directa para completar lo que falte.
   - **Cero UUIDs y visibilidad completa en `course-detail` (`#18`, `#19`):**
     - Resolver y mostrar el **nombre completo del Docente Guía** en lugar del UUID crudo `homeroom_teacher_id`.
     - Cargar todas las materias del curso con `page_size: 100`.
     - Mostrar en cada materia del curso su badge (`Materia regular` vs. `Especialidad`), las horas semanales y **el nombre del docente asignado actualmente** (cruzando con `GET /teacher-assignments` para ese curso), permitiendo asignar o cambiar al docente desde la misma fila de la materia y refrescando la vista al guardar.
     - En `/enrollment/subjects`, exponer el campo numérico `report_card_order` ("Orden en el boletín") en los modales de crear y editar materia.

2. **Mejorar Asignaciones y Matrículas (`/enrollment/teacher-assignments` y `/enrollment/enrollments`):**
   - **Asignaciones (`teacher-assignments`):**
     - Mostrar en las tarjetas del listado y en el detalle el **Nombre de la Materia**, el **Curso/Sección** y el **Nombre/Código del Docente** (nunca UUIDs crudos).
     - Hacer que el buscador filtre también por los textos traducidos al español (`Principal`, `Auxiliar`, `Suplente`, `Activa`, `Finalizada`) además del nombre de materia y código.
   - **Matrículas (`enrollments`):**
     - En el detalle de matrícula, mostrar el nombre del **Año Escolar**, del **Curso (Nivel + Sección)** y del **Estudiante** en lugar de UUIDs.
     - En el modal "Crear matrícula", mostrar junto a cada curso su nivel, sección y capacidad (`4.to Grado "A" — Cap. 30`).
     - En el modal "Cambiar status", ofrecer en el `<stl-select>` **únicamente las transiciones de estado permitidas por el backend** desde el estado actual (`active -> withdrawn | transferred | promoted | repeating | graduated | cancelled`; `promoted -> repeating`). Si la matrícula ya está en un estado terminal (`withdrawn`, `transferred`, `graduated`, `cancelled`), ocultar o deshabilitar el botón "Cambiar status" mostrando un aviso claro.
     - Para el rol `teacher`, esperar a que resuelva la carga de sus cursos homeroom antes de renderizar la lista de matrículas para evitar el parpadeo de matrículas ajenas, y validar también el alcance en `course-detail`.

3. **Horarios con Filtros Reales y Grilla Semanal (`/scheduling` — `#23`, `#30`):**
   - Eliminar la jerga `"(per TeacherScope)"` del banner de `/scheduling`.
   - **Vista de Horarios (`/scheduling/schedule-slots`):**
     - Añadir una **Barra de Filtros** en la parte superior conectada a los query params del backend (`school_year_id`, `course_id`, `teacher_employee_id`, `classroom_id`, `term_id`), preseleccionando el año escolar activo.
     - Implementar un conmutador de vista: **Grilla Semanal (Lunes a Viernes)** (vista por defecto al filtrar por curso, docente o aula) y **Lista de Bloques**.
     - Tanto en las tarjetas, en la grilla semanal como en `schedule-slot-detail`, mostrar claramente: **Materia**, **Curso (Nivel + Sección)**, **Docente**, **Aula** y **Franja horaria (`HH:MM – HH:MM`)**.
     - En `classroom-detail`, añadir un enlace directo a `/scheduling/schedule-slots?classroom_id={id}` ("Ver horario de esta aula").
   - **Wizard de Creación de Bloque Horario:**
     - En el Paso 1, al elegir el `school_year_id`, filtrar el selector de Cursos exclusivamente a los cursos de ese año escolar.
     - En el Paso 2, al elegir la materia del curso, filtrar el selector de asignaciones docentes solo a aquellas con `status === 'active'` y mostrar el nombre/código legible del docente.
     - En el Paso 3, usar inputs de hora (`type="time"` o formato validado `HH:MM`) y validar en cliente que `end_time > start_time` antes de habilitar el envío.

### 3.2 Prompt para el Agente — Etapa 3

```text
Vamos a ejecutar la Etapa 3 (Cursos, Cargas Docentes, Matrículas y Horarios) siguiendo `docs/plan-rediseno-ui-ux-frontend.md` (sección "ETAPA 3"), `docs/flujo-ui-ux-creacion-cursos.md` y las secciones 9 y 10 de `docs/flujos-ui-ux.md`.

Arma el plan en modo Plan para implementar:
1. feat(enrollment): rediseñar el alta y detalle de curso (filtrar años abiertos y niveles activos, elegir docente guía en el alta, redirigir al detalle al crear, mostrar nombre del docente guía, badge de especialidad, docente asignado por materia, page_size=100 y campo report_card_order en subjects).
2. fix(enrollment): reemplazar UUIDs por nombres legibles en teacher-assignments y enrollments, soportar búsqueda en español, restringir el selector de estado de matrícula solo a transiciones legales desde el estado actual y evitar el flash de matrículas no filtradas en rol teacher.
3. feat(scheduling): agregar barra de filtros conectada al backend (año, curso, docente, aula, lapso) y vista de Grilla Semanal (Lunes a Viernes) en schedule-slots, mostrar materia/docente/curso en listado y detalle, enlazar horario desde classroom-detail y validar año/asignaciones activas/horas en el wizard de bloques.
4. test(frontend): cubrir el flujo de creación de curso, transiciones de matrícula y filtros/validaciones de horarios.
```

---

## ETAPA 4 — Workspace de Calificaciones, Cierre de Preescolar y Boletín Imprimible

> **Estado:** completada en su alcance operativo (13 commits: 3 de backend, 9 de
> frontend/tests y 1 de documentación). Cierra los hallazgos `#2`, `#8`, `#9`,
> `#13`, `#16` (cierres de grading), `#20` y `#29`. Las mejoras del boletín
> (`#21`, `#22`) y la impresión institucional quedan como feature pendiente y no
> forman parte de esta etapa. El enriquecimiento de DTOs y los endpoints de
> detalle por id se registran en
> `docs/decisions/0005-summaries-legibles-grading.md`; no hubo migraciones.
>
> **Resultado:**
> - Notas, resultados de lapso y resultados anuales muestran estudiante, materia,
>   régimen y curso por nombre; los detalles cargan por `GET /grades/{id}` y
>   `GET /term-results/{id}` en lugar de buscar en una página de 50.
> - La captura y la corrección de notas respetan el `grading_regime` de la
>   materia, el wizard solo ofrece evaluaciones `published` y el motivo de la
>   corrección queda auditado.
> - El cierre de lapso de Preescolar captura el `descriptive_summary` por
>   estudiante y envía `results[]`.
> - El gradebook revierte la celda si el `PUT` falla, marca las columnas cerradas
>   y etiqueta cada control; los cierres de lapso/año y las transiciones de
>   evaluación piden confirmación.

### 4.1 Objetivos de la Etapa 4

1. **Identidad visible del Estudiante y de la Materia en todo `/grading` (`#9`, `#13`):**
   - En `grades-list`, `grade-detail`, `term-results-list`, `term-result-detail`, `annual-results-list` y `annual-result-detail`: cruzar el `enrollment_id` con las matrículas del curso (`listEnrollments({ course_id, page_size: 100 })`) y `course_subject_id` con las materias del curso para mostrar siempre **`Apellidos, Nombres · Código/Cédula`**, el **Nombre de la Materia** y el **Curso**, eliminando por completo los UUIDs crudos de la interfaz.
   - Asegurar que `grade-detail` y `term-result-detail` carguen con `page_size: 100` (o consulten los datos necesarios) para no fallar cuando el curso supera 50 notas.

2. **Respeto estricto al `grading_regime` y soporte completo de Preescolar (`#2`, `#8`, `#20`, `#29`):**
   - **Formateo de Preescolar (`grading-presentation.ts`):** Actualizar `formatGrade()` para que devuelva la etiqueta legible de `preschool_progress` (`Iniciado`, `En proceso`, `Consolidado`) cuando el régimen sea `descriptive`, en lugar de devolver `'—'`.
   - **Wizards y modales adaptados al régimen (`grades-list` y `grade-detail`):**
     - Al elegir la materia en el wizard de `grades-list` o al abrir "Corregir nota" en `grade-detail`, leer el `grading_regime` de la materia/curso y renderizar **únicamente el control de entrada de ese régimen** (Numérica `1–20` solo en `quantitative_1_20`, selector `E/B/R/A` solo en `qualitative_primary`, selector `Iniciado/En proceso/Consolidado` solo en `descriptive`).
     - En el wizard de `grades-list`, filtrar el selector de evaluaciones para mostrar solo evaluaciones en estado `published`.
   - **Corrección y Anulación en `grade-detail` (`#8`):**
     - Eliminar el atributo inexistente `stlDialogFooter` en el modal de anulación para que no duplique el pie del diálogo.
     - En el modal "Corregir nota", no pedir un campo "Motivo" falso si se llama directamente a `PUT` (o bien encadenar `POST .../void` con el motivo seguido de `PUT` si el usuario ingresa motivo, o dejar el motivo exclusivamente en "Anular nota" explicando que corregir reemplaza la calificación vigente).
   - **Desbloquear el Cierre de Lapso en Preescolar (`#2` - Bloqueante):**
     - En `term-results-list.component` (y/o desde el `gradebook`), cuando la materia seleccionada tenga `grading_regime === 'descriptive'`, mostrar al pulsar **"Cerrar lapso"** un formulario/tabla con los estudiantes activos del curso para ingresar o editar el `descriptive_summary` de cada niño y enviarlo en `POST /course-subjects/{cs}/terms/{term}/results/calculate` con `{ results: [{ enrollment_id, descriptive_summary }] }`.

3. **Unificar la navegación desde el Gradebook y proteger cierres (`#16`, `#29`):**
   - En `/grading/gradebook`:
     - Mostrar en la cabecera el **contexto completo** (`Curso · Materia · Régimen · Lapso`) y accesos directos en pestañas o botones para ir a **Evaluaciones de esta materia**, **Cierre de lapso** y **Cierre anual** conservando preseleccionados el `course_id`, `course_subject_id` y `term_id` por query params (evitando que el docente tenga que volver a elegir curso y materia en cada pantalla).
     - En Bachillerato (`quantitative_1_20`), mostrar un indicador del **peso acumulado de las evaluaciones del lapso (`X% / 100%`)**.
     - Si una evaluación está `closed`, mostrar un chip `(Cerrada)` en su columna. Si un `PUT` de celda falla en el backend, revertir el valor del input al estado previo y mostrar el error.
     - Añadir `aria-label` descriptivo (`"Nota de {Estudiante} en {Evaluación}"`) en cada celda editable del `gradebook`.
   - **Gating y confirmación en acciones de cierre (`#16`):**
     - Ocultar los botones **"Cerrar lapso"**, **"Cerrar año"**, **"Crear evaluación"** y **"Registrar nota"** cuando `via_homeroom_view === true`, `can_write === false` o el rol sea `administrative`.
     - Pedir confirmación mediante `<stl-confirm-dialog>` antes de ejecutar **Cerrar lapso**, **Cerrar año**, **Cerrar evaluación** y **Cancelar evaluación**.
     - En `annual-results-list`, mostrar la fecha real de cierre anual (`closed_at`) sin confundirla con `remediation_date`, y aclarar el mensaje de `skipped` (*"N estudiante(s) omitidos por lapsos incompletos o sin calificaciones válidas"*).

4. **Boletín Ordenado y Listo para Imprimir (`/grading/report-card` — `#21`, `#22`):**
   - **Limpieza de estado (`#22`):** Limpiar inmediatamente el signal del boletín cargado (`reportCard.set(null)`) y cualquier error cuando el usuario cambie el selector de Curso o el selector de Matrícula.
   - **Orden oficial de materias (`#21`):** Ordenar las filas de materias del boletín por `report_card_order ASC NULLS LAST` y luego por nombre de materia.
   - **Corregir copy de error `403`:** Explicar que el boletín puede ser consultado por Dirección, Coordinación, Control de Estudios/Administración o el Docente Guía de la sección.
   - **Diseño de impresión (`window.print()` + `@media print`):**
     - Añadir el botón **"Imprimir boletín"** en la cabecera del boletín cargado.
     - Maquetar una vista/hoja de estilos `@media print` limpia (ocultando el header del shell, selectores y botones de acción) que incluya el encabezado institucional del plantel, los datos del estudiante/año/grado/sección, la tabla de calificaciones (y escala `E/B/R/A` + bloque del Artículo 108 con literal integral `A–E` en Primaria anual), y la grilla inferior de 3 firmas (`Representante`, `Docente Guía`, `Dirección`) + recuadro de `Sello`.

### 4.2 Prompt para el Agente — Etapa 4

```text
Vamos a ejecutar la Etapa 4 final (Workspace de Calificaciones, Cierre de Preescolar y Boletín Imprimible) siguiendo `docs/plan-rediseno-ui-ux-frontend.md` (sección "ETAPA 4") y la sección 11 de `docs/flujos-ui-ux.md`.

Arma el plan en modo Plan para implementar:
1. fix(grading): resolver y mostrar nombres de estudiantes, materias y cursos en grades, term-results y annual-results (cero UUIDs), ampliar page_size en detalles y corregir formatGrade para mostrar progreso descriptivo de Preescolar.
2. fix(grading): adaptar formularios de notas y corrección estrictamente al grading_regime de la materia, filtrar solo evaluaciones published, eliminar stlDialogFooter roto en anulación y corregir el flujo de motivo en corrección vs anulación.
3. feat(grading): implementar captura de descriptive_summary por estudiante para desbloquear el cierre de lapso en Preescolar (bloqueante #2), agregar confirmaciones en cierres de lapso/año/evaluación, ocultar botones de escritura cuando via_homeroom_view=true o sin permiso, revertir celda en error de gradebook y propagar query params de curso/materia/lapso entre gradebook, evaluations, term-results y annual-results.
4. feat(report-card): limpiar boletín al cambiar de alumno/curso, ordenar materias por report_card_order y agregar botón de impresión con maquetación @media print institucional (incluyendo escala, resumen Art. 108 para Primaria y firmas).
5. test(frontend): agregar tests unitarios para el cierre descriptivo de Preescolar, filtrado por régimen, orden del boletín y limpieza al cambiar de estudiante.
```