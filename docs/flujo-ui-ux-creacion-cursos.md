# Flujo UI/UX — Creación de un curso (“4.to Grado · Sección A”)

> **Propósito.** Documentar el recorrido real de la UI para dar de alta un curso, el
> contrato HTTP que consume y los puntos de fricción detectados en el código actual.
> **Alcance.** Frontend Angular 22 (`frontend/`) + contrato del backend Loco (`backend/`).
> **Referencias de línea.** Verificadas sobre el árbol actual; pueden desplazarse con
> refactors menores.

---

## 1. Resumen en una frase

No existe una página de alta dedicada: crear un curso es un **modal de un solo paso**
dentro del listado `/enrollment/courses`. El “nombre” del curso no se escribe; se
**compone** de `nivel académico + sección`. El régimen de calificación
(`grading_regime`) nunca se elige: se deriva del nivel.

---

## 2. Mapa de pantallas

```
Sidebar
  └─ Matrícula  ▸ Cursos ──────────────► /enrollment/courses        (listado + modal de alta)
                    ├─ Materias ───────► /enrollment/subjects
                    ├─ Asignaciones ───► /enrollment/teacher-assignments
                    └─ Matrículas ─────► /enrollment/enrollments

  Tarjeta de curso ────────────────────► /enrollment/courses/:id    (detalle: datos, materias, docentes)
                                               ├─ Editar curso (modal)
                                               └─ Asignar docente a materia (modal)
```

| Pantalla | Ruta | Componente | Carga |
|---|---|---|---|
| Listado de cursos | `/enrollment/courses` | `CoursesListComponent` | lazy |
| Detalle del curso | `/enrollment/courses/:id` | `CourseDetailComponent` | lazy, `input()` con `withComponentInputBinding()` |
| Materias | `/enrollment/subjects` | `SubjectsListComponent` | lazy |
| Asignaciones | `/enrollment/teacher-assignments` | `TeacherAssignmentsListComponent` | lazy |
| Matrículas | `/enrollment/enrollments` | `EnrollmentsListComponent` | lazy |

Rutas: `frontend/src/app/app.routes.ts:34-77` y
`frontend/src/app/features/enrollment/enrollment.routes.ts:5-64`.
El ítem de sidebar “Matrícula” se filtra por `Permission.SubjectRead`
(`layout/shell/shell.component.ts:28-71`).

---

## 3. Prerrequisitos de datos

Antes de que el modal tenga sentido, deben existir:

| Dato | Cómo se crea | Nota UX |
|---|---|---|
| Año escolar | `POST /api/v1/school-years` con `{ year_start, start_date?, end_date? }` | `code` y `name` se **derivan** de `year_start`. El modal muestra años en cualquier estado (`planned/active/closed`) |
| Nivel académico | Sembrado por migración (`m0002_seed_academic_levels`) | 15 niveles; el de este ejemplo es literalmente **`4.to Grado`** (UUID `…104`, `stage = primary`) |
| Sección | **No es catálogo**: texto libre 1–10 chars | Único por `(school_year_id, academic_level_id)` |
| Materias | `POST /api/v1/subjects` | Se vinculan al curso **después** del alta |
| Docentes | `POST /api/v1/employees` (`employee_type = teacher`) | El alta de curso no los pide |

`grading_regime` resultante para este caso: `qualitative_primary` (EBRA).

---

## 4. Flujo principal (camino feliz)

```mermaid
flowchart TD
    A["Sidebar: Matrícula › Cursos"] --> B["GET /courses?page=1&page_size=25"]
    B --> C{"¿items vacío?"}
    C -- sí --> D["Empty state: 'Los cursos se crean al combinar un año escolar, un nivel y una sección'"]
    C -- no --> E["Grid 2 col: chip de sección · nivel · año · capacidad"]
    D --> F["Click 'Crear curso'"]
    E --> F
    F --> G["Abre dialog showModal + reset del form"]
    G --> H["En paralelo: GET /school-years?page=1&page_size=50 y GET /academic-levels"]
    H --> I["Formulario: Año · Nivel · Sección · Capacidad"]
    I --> J{"¿Form válido?"}
    J -- no --> K["markAllAsTouched → error inline por campo"] --> I
    J -- sí --> L["POST /courses · botón pasa a spinner 'Crear curso…'"]
    L -- 201 --> M["items.update prepend + createOpen=false"]
    L -- "409 course_year_level_section_taken" --> N["Banner rojo dentro del modal"] --> I
    L -- "409 school_year_closed" --> N
    L -- "403 forbidden" --> N
    M --> O["Tarjeta nueva arriba del grid"]
    O --> P["Click tarjeta → /enrollment/courses/:id"]
```

**Detalle del listado**

- `PAGE_SIZE = 25`; “Cargar más” acumula páginas (`page === 1 ? items : [...current, ...items]`).
- El buscador filtra **solo lo ya cargado** (el helper lo declara: “Filtra sobre los
  resultados ya cargados”).
- Si el rol es `teacher`, se muestra un banner “Filtrado a tus cursos homeroom” y se
  filtra client-side por `homeroom_teacher_id`.
- Orden del backend: `created_at DESC, id DESC`, por eso el prepend tras crear es
  consistente con el orden del servidor.

---

## 5. Wireframe del modal

```
┌──────────────────────────────────────────────────────────┐
│  Crear curso                                        [×]  │
├──────────────────────────────────────────────────────────┤
│  ⚠ [banner de error, solo si falló]                      │
│                                                          │
│  El docente-guía se asigna después con la edición        │
│  del curso.                                              │
│                                                          │
│  Año escolar *              Nivel académico *            │
│  ┌────────────────────┐     ┌────────────────────┐       │
│  │ 2026-2027        ▾ │     │ 4.to Grado       ▾ │       │
│  └────────────────────┘     └────────────────────┘       │
│                                                          │
│  Sección *                  Capacidad máxima *           │
│  ┌────────────────────┐     ┌────────────────────┐       │
│  │ A                  │     │ 30               │       │
│  └────────────────────┘     └────────────────────┘       │
│  Hasta 10 caracteres.       Número máximo de             │
│  Única por (año, nivel).    estudiantes. Default 30.     │
├──────────────────────────────────────────────────────────┤
│                                  [Cancelar] [Crear curso] │
└──────────────────────────────────────────────────────────┘
```

Formulario reactivo tipado (`FormGroup` + `FormControl` `nonNullable`):

| Campo | Control | Validaciones | Origen de opciones |
|---|---|---|---|
| `school_year_id` | `FormControl('')` | `required` | `GET /school-years?page=1&page_size=50` |
| `academic_level_id` | `FormControl('')` | `required` | `GET /academic-levels` (ordenado por `level_number` en cliente) |
| `section` | `FormControl('')` | `required`, `maxLength(10)` | texto libre, se envía con `trim()` |
| `max_capacity` | `FormControl(30)` | `required`, `min(1)` | default 30 |

`loadCreateDependencies()` se ejecuta **al abrir** el modal, no al montar la página.
No hay wizard: es un único paso, aunque el comentario del código lo llame “Wizard”.

---

## 6. Secuencia técnica de un click en “Crear curso”

```mermaid
sequenceDiagram
    autonumber
    actor U as Usuario (director/coordinator)
    participant C as CoursesListComponent (signals)
    participant S as EnrollmentService
    participant I as Interceptores
    participant API as Loco · POST /api/v1/courses
    participant DB as PostgreSQL

    U->>C: click "Crear curso"
    C->>C: reset del form + loadCreateDependencies()
    C->>API: GET /school-years y GET /academic-levels
    API-->>C: catálogos → SelectOption[]
    U->>C: completa y envía
    C->>C: ¿inválido? markAllAsTouched y corta
    C->>C: createSubmitting = true
    C->>S: createCourse({school_year_id, academic_level_id, section, max_capacity})
    S->>I: HttpClient POST /courses
    I->>I: baseUrl + Bearer JWT
    I->>API: POST /api/v1/courses
    API->>API: RequirePermission(CourseManage) → 403 si no
    API->>API: validate(): section 1..10, max_capacity > 0
    API->>DB: BEGIN · año no cerrado · empleado elegible · INSERT courses
    API->>DB: si Preescolar/Primaria con homeroom → ensure_homeroom_assignments()
    API-->>C: 201 CourseResponse (con grading_regime y summaries)
    C->>C: items.update([created, ...items]) + cierra modal
    Note over C: sin refetch, sin toast, sin navegación
```

Cadena de interceptores (`app.config.ts:10-16`):
`baseUrlInterceptor` → `authInterceptor` → `errorInterceptor`.
El de errores **no** hace `catchError` en el servicio: relanza
`{ status, error: <code>, message: <description> }`.

---

## 7. Máquina de estados del modal

```mermaid
stateDiagram-v2
    [*] --> Cerrado
    Cerrado --> Abierto: click "Crear curso"
    Abierto --> Abierto: submit inválido (touched + inline)
    Abierto --> Enviando: submit válido
    Enviando --> Cerrado: 201 → prepend de tarjeta
    Enviando --> Abierto: 4xx → banner de error
    Abierto --> Cerrado: Cancelar / ESC / backdrop
    Enviando --> Cerrado: Cancelar (la petición sigue viva)
```

Signals: `createOpen`, `createSubmitting`, `createError`, `createFormId`
(`courses-list.component.ts:84-97`).

Interacciones soportadas por `<stl-form-dialog>`: cierre con ESC (`@HostListener('close')`),
click en backdrop, botón de cerrar con `aria-label="Cerrar"`, focus trap nativo de
`<dialog showModal()>`.

---

## 8. Contrato HTTP que consume la UI

### Cursos

| Método | Path | Permiso | Éxito |
|---|---|---|---|
| POST | `/api/v1/courses` | `CourseManage` | 201 `CourseResponse` |
| GET | `/api/v1/courses` | `CourseRead` | 200 `Page<CourseResponse>` |
| GET | `/api/v1/courses/{id}` | `CourseRead` | 200 |
| PATCH | `/api/v1/courses/{id}` | `CourseManage` | 200 |
| DELETE | `/api/v1/courses/{id}` | `CourseManage` | 204 sin cuerpo |

`POST /courses` recibe **exactamente**:

```json
{
  "school_year_id": "uuid",
  "academic_level_id": "uuid",
  "section": "A",
  "homeroom_teacher_id": null,
  "max_capacity": 30
}
```

- `grading_regime` **no** se envía: se deriva de `academic_level.stage`.
- `homeroom_teacher_id` es opcional; en el alta la UI no lo expone.
- `section` se valida 1–10 chars tras `trim`; `max_capacity > 0` (default 30).

Respuesta 201 (forma relevante):

```json
{
  "id": "uuid",
  "school_year_id": "uuid",
  "academic_level_id": "uuid",
  "section": "A",
  "homeroom_teacher_id": null,
  "max_capacity": 30,
  "grading_regime": "qualitative_primary",
  "school_year": { "id": "uuid", "code": "2026-2027", "name": "Año Escolar 2026-2027" },
  "academic_level": {
    "id": "uuid", "level_number": 4, "name": "4.to Grado",
    "stage": "primary", "grading_regime": "qualitative_primary"
  }
}
```

Los summaries vienen anidados: la tarjeta se pinta sin refetch.

### Catálogos

| Recurso | Endpoint | Forma |
|---|---|---|
| Años escolares | `GET /api/v1/school-years` | `Page<SchoolYearResponse>` (`planned/active/closed`) |
| Niveles | `GET /api/v1/academic-levels` | **array plano**, incluye `is_active = false` |
| Docentes | `GET /api/v1/employees?employee_type=teacher&page=1&page_size=100` | `Page<EmployeeResponse>` |

No existe catálogo ni endpoint de `/sections`.

### Sub-recursos posteriores

| Acción | Endpoint | Nota |
|---|---|---|
| Agregar materia | `POST /api/v1/courses/{id}/subjects` | `{ subject_id, weekly_hours? }`; en Primaria autoasigna al Docente de Aula |
| Editar materia | `PATCH /api/v1/courses/{course_id}/subjects/{course_subject_id}` | Se direcciona por **su propio id**, no por `subject_id` |
| Asignar docente | `POST /api/v1/teacher-assignments` | `{ course_subject_id, employee_id, role?, status?, workload_percentage? }` |
| Matricular | `POST /api/v1/enrollments` | `{ student_id, course_id, enrollment_date? }` |

### Formato de error

```json
{ "error": "<codigo_estable>", "description": "<texto>" }
```

Códigos relevantes en este flujo:

| HTTP | Código | Cuándo |
|---|---|---|
| 400 | `validation_error` | Payload inválido (p. ej. `section` vacía) |
| 401 | `unauthorized` | Token ausente/inválido |
| 403 | `forbidden` | `administrative` o `teacher` intentando crear |
| 404 | `not_found` | Año/nivel referenciado inexistente |
| 409 | `course_year_level_section_taken` | Ya existe ese `(año, nivel, sección)` |
| 409 | `school_year_closed` | El año está cerrado |
| 409 | `employee_not_active`, `employee_not_eligible_for_teaching` | Docente-guía inválido (solo vía PATCH) |
| 409 | `course_capacity_below_current` | Bajar capacidad por debajo de matrículas activas |

No se usa **422** en este backend.

---

## 9. Microcopy de la pantalla

| Elemento | Texto | Archivo |
|---|---|---|
| Título | `Cursos` (eyebrow `Matrícula`) | `courses-list.component.html:5-6` |
| Empty state | “No hay cursos registrados todavía” / “Los cursos se crean al combinar un año escolar, un nivel y una sección.” | `:53-54` |
| Sin coincidencias | “No hay coincidencias para «{término}»” + “Limpiar búsqueda” | `:59-67` |
| Banner docente | “Filtrado a tus cursos homeroom” | `:34-36` |
| Hint del modal | “El docente-guía se asigna después con la edición del curso.” | `:118-120` |
| Helper sección | “Hasta 10 caracteres. Única por (año, nivel).” | `:144` |
| Helper capacidad | “Número máximo de estudiantes. Default 30.” | `:152` |
| Buscador | “Sección, año escolar o nivel” + “Filtra sobre los resultados ya cargados.” | `:44-47` |
| Fallback de error | “No se pudo crear el curso.” | `courses-list.component.ts:194` |

---

## 10. Después del alta: el curso queda “vacío”

```
4.to Grado · A  ─┬─ Materias del curso   → "Agregar materia"  → POST /courses/{id}/subjects
                 │      └─ en Primaria, backend autoasigna al Docente de Aula (primary, 10%) si ya hay homeroom
                 ├─ Docente-guía          → "Editar curso"     → PATCH /courses/{id} (homeroom_teacher_id)
                 ├─ Asignar docente       → POST /teacher-assignments (habilitado solo si hay materias)
                 └─ Estudiantes           → /enrollment/enrollments → POST /enrollments
```

Orden real para dejar “4.to Grado A” operativo:

1. **Año escolar** existente y no cerrado.
2. **Curso** (nivel `4.to Grado` + sección `A` + capacidad).
3. **Materias** del curso (`course_subjects`).
4. **Docente de Aula** vía edición del curso; el backend propaga las asignaciones
   `primary` a las materias regulares de Preescolar/Primaria.
5. **Estudiantes** (`enrollments`), que consumen cupo y validan unicidad por año.

El detalle del curso **no tiene pestañas**: es una sola página con secciones
(datos → materias → modales de asignación).

---

## 11. Fricciones detectadas

| # | Fricción | Evidencia | Impacto |
|---|---|---|---|
| 1 | **El botón de submit del modal está inerte**: falta `[formId]="createFormId"` en el `<stl-form-dialog>`, así que el footer renderiza `form=""` y `(ngSubmit)` nunca se dispara. Con 4 campos, Enter tampoco resuelve la sumisión implícita | `courses-list.component.html:109-116` vs. `form-dialog.component.html:39` y `form-dialog.component.ts:57` (default `''`) | **Bloqueante.** Mismo patrón sin enlazar en `course-detail.component.html` y `enrollments-list.component.html`; el resto de features sí lo enlaza |
| 2 | `canCreate` se decide por rol, no por permiso: `administrative` ve “Crear curso” aunque solo tiene `CourseRead` | `courses-list.component.ts:56`; `permissions.ts:78` | 403 evitable |
| 3 | El mensaje de error siempre cae al fallback porque lee `err?.error?.message`, pero el interceptor emite `{ status, error, message }` | `courses-list.component.ts:194`; `error.interceptor.ts:37-41` | Se pierde el microcopy específico (p. ej. “ya existe la sección A para ese año y nivel”) |
| 4 | `max_capacity` usa `stl-text-input` (solo tipos texto) sobre un `FormControl(30)` | `courses-list.component.html:148-155`; `text-input.component.ts:37` | Al editarlo viaja como string → 400 posible |
| 5 | Los selects no filtran estado: años `closed` y niveles `is_active = false` aparecen seleccionables | `courses-list.component.ts:203-224`; `services/academic_calendar/levels.rs:17-20` | Error recién al guardar (`school_year_closed`) |
| 6 | Sin confirmación de éxito ni navegación al detalle; solo aparece la tarjeta arriba | `courses-list.component.ts:187-191` | El usuario no sabe cuál es el paso siguiente |
| 7 | Si fallan los GET de catálogos, los selects quedan vacíos sin mensaje | `courses-list.component.ts:199-225` (sin rama `error`) | Callejón sin salida silencioso |
| 8 | `teacher` puede abrir cursos pero `GET /employees` le devuelve 403 | `course-detail.component.ts:343,512`; `core/authz.rs:78-95` | El select de docentes queda vacío |
| 9 | `roleGuard` es un stub sin uso; no hay guard por rol en ninguna ruta | `core/auth/role.guard.ts:1-5` | El control es solo ocultamiento de botones + backend |
| 10 | Cancelar durante el envío no aborta la petición: la respuesta sigue haciendo prepend | `courses-list.component.ts:165-196` (sin `unsubscribe` al cerrar) | Tarjeta “fantasma” posible |

**Lo que sí está bien resuelto:** el empty state explica el modelo mental
(año + nivel + sección), los helpers anticipan la unicidad y el default, `<dialog>`
nativo da focus trap y ESC, y la respuesta 201 trae los summaries anidados para pintar
la tarjeta sin refetch.

---

## 12. Checklist de verificación manual

Con un usuario `director` sobre la base sembrada:

- [ ] `/enrollment/courses` muestra el `Empty state` en una base limpia.
- [ ] “Crear curso” abre el modal y los dos selects se pueblan.
- [ ] Enviar vacío marca los 4 campos y no dispara request.
- [ ] Año `2026-2027` + nivel `4.to Grado` + sección `A` + capacidad `30` → 201.
- [ ] La tarjeta aparece **arriba** sin recargar y muestra `4.to Grado · Año … · Capacidad 30`.
- [ ] Repetir el mismo alta → banner con `course_year_level_section_taken`.
- [ ] Entrar a la tarjeta → se ven año, nivel, sección, capacidad, régimen
      `Cualitativo (EBRA)` y “Docente-guía: Sin asignar”.
- [ ] Agregar materia regular → en Primaria el Docente de Aula (si existe) queda
      asignado `primary` con `10.00 %`.
- [ ] Con rol `administrative`, el botón “Crear curso” **no** debería permitir el alta
      (hoy se muestra y el backend responde 403).

---

## 13. Referencias de código

**Frontend**

- `frontend/src/app/app.routes.ts:34-77`
- `frontend/src/app/features/enrollment/enrollment.routes.ts:5-64`
- `frontend/src/app/features/enrollment/courses/list/courses-list.component.{ts,html}`
- `frontend/src/app/features/enrollment/courses/detail/course-detail.component.{ts,html}`
- `frontend/src/app/features/enrollment/enrollment.service.ts:75-186`
- `frontend/src/app/features/enrollment/enrollment.types.ts:12-297`
- `frontend/src/app/shared/form-dialog/form-dialog.component.{ts,html}`
- `frontend/src/app/core/http/error.interceptor.ts:21-44`
- `frontend/src/app/core/auth/permissions.ts:21-118`

**Backend**

- `backend/src/controllers/enrollments.rs:306-351` (router)
- `backend/src/views/enrollments.rs:271-417` (DTOs de cursos)
- `backend/src/services/enrollments/courses.rs:41-273` (create/update/delete)
- `backend/src/services/enrollments/mod.rs:136-248` (`ensure_homeroom_assignments`)
- `backend/src/views/common.rs:14-49` (`Page<T>`)
- `backend/src/errors.rs:1-110` (formato de error)
- `backend/migration/src/m0001_baseline_schema.rs:481-496` (tabla `courses`)
- `backend/migration/src/m0002_seed_academic_levels.rs:34-57` (niveles sembrados)
