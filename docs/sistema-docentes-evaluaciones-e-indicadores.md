# Sistema de docentes, evaluaciones e indicadores

> **Para quién es este documento:** explica, en lenguaje funcional pero con referencias
> exactas al código, cómo funciona el permiso de los docentes (qué pueden ver y qué no),
> cómo funcionan las "evaluaciones" y sus "indicadores", y en qué cambia la vista según
> el tipo de usuario.
>
> **Contexto importante:** el backend actual es una **reescritura cerrada** (Loco 1.3.1).
> El backend Axum anterior se eliminó en la Fase 7, así que lo descrito aquí es el
> comportamiento **vigente**, no el legacy. La fuente de verdad de negocio es
> `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md`. El detalle de UI/UX
> está en `docs/flujos-ui-ux.md`.
>
> **Bachillerato está apagado** (Etapa 6 / TODO a futuro): solo operan Preescolar y
> Primaria. El motor numérico 1–20 se conserva implementado pero los endpoints que lo
> activan responden `409 high_school_stage_disabled`.

---

## 1. Los cuatro roles y la autoridad

El rol **no se elige en un formulario**: se deriva de `employees.employee_type` y viaja
en el JWT como claim `role`. Hay exactamente cuatro roles
(`backend/src/core/authz.rs:20-27`):

| Rol | Descripción funcional | Escritura (resumen) |
|---|---|---|
| `director` | Dirección del colegio | Todo |
| `coordinator` | Coordinación académica | Todo (mismo set que director) |
| `administrative` | Administración / secretaría | Estudiantes, representantes y matrículas |
| `teacher` | Docente | Evaluaciones y notas **según asignación** |

### 1.1 Permisos RBAC (la "licencia" de cada rol)

La autoridad es el **backend**: `Role::has_permission` (`backend/src/core/authz.rs:53-97`).
El frontend tiene un **espejo** en `frontend/src/app/core/auth/permissions.ts:65-114` que
solo sirve para filtrar navegación y pre-redirigir; **nunca** decide autorización real.

| Dominio | Permiso | director | coordinator | administrative | teacher |
|---|---|:--:|:--:|:--:|:--:|
| Calendario | `academic_calendar.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ❌ |
| Personas | `person.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ❌ |
| Empleados | `employee.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | **❌** / ❌ |
| Estudiantes | `student.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ |
| Representantes | `guardian.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ |
| Usuarios | `user.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ❌ | ❌ |
| Materias | `subject.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ❌ |
| Cursos | `course.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ❌ |
| Materias del curso | `course_subject.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ❌ |
| Asignaciones | `teacher_assignment.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ (solo lectura) |
| Matrículas | `enrollment.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ |
| Aulas / Horarios | `classroom.read` / `schedule.read` (+ `.manage`) | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ❌ |
| **Evaluaciones** | `evaluation.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ✏️ |
| **Notas** | `grade.read` / `.manage` | ✅ ✏️ | ✅ ✏️ | ✅ / ❌ | ✅ / ✏️ |

Puntos clave del `teacher`:
- **No tiene `EmployeeRead` ni `UserRead`** (`authz.rs:323-327`). Por eso el selector de
  docentes le sale vacío y no puede administrar cuentas ni empleados.
- **Sí tiene `EvaluationManage` y `GradeManage`**, pero esos permisos globales se
  refinan después con el `TeacherScope` (sección 2). Tener el permiso no significa poder
  escribir en cualquier materia.

### 1.2 Cómo se construye el acceso a calificaciones

El controlador resuelve un `GradingAccess` (`backend/src/services/grading/access.rs:19-63`)
con tres sabores:

```mermaid
flowchart TD
    A[Petición /grading] --> B{rol del JWT}
    B -->|director / coordinator| C[GradingAccess::full<br/>lee y escribe TODO]
    B -->|administrative| D[GradingAccess::read_only<br/>lee todo, NUNCA escribe]
    B -->|teacher| E[TeacherScope resuelto<br/>desde employee_id]
    E --> F[GradingAccess::teacher<br/>alcance acotado]
```

Este objeto viaja a los servicios de dominio, que aplican `ensure_read` / `ensure_write`
(`access.rs:139-163`): fuera de alcance → `403 forbidden`.

---

## 2. El docente: qué puede ver y qué no (`TeacherScope`)

Aquí está el corazón de la pregunta. El `TeacherScope`
(`backend/src/services/teaching/teacher_scope.rs:22-81`) se resuelve en **una sola pasada**
desde el `employee_id` del JWT (`teacher_scope.rs:88-114`) y produce **dos conjuntos**:

| Alcance | Origen en BD | Qué habilita |
|---|---|---|
| **Alcance directo** | `teacher_assignments` con `status='active'`, `deleted_at IS NULL`, unidas a `course_subjects` vivos | **Lectura y escritura** sobre esas materias |
| **Alcance de guía** (`homeroom`) | `courses` donde `homeroom_teacher_id = employee_id` y el curso está vivo | **Solo lectura** de las materias de su sección |

Regla de oro (literal del código, `teacher_scope.rs:8-9`):
> *El alcance de guía jamás habilita escritura: `can_write_course_subject` solo mira
> las asignaciones directas.*

### 2.1 Los tres métodos que deciden todo

| Método | `director`/`coordinator` | `administrative` | `teacher` |
|---|---|---|---|
| `can_read(course_subject)` (`access.rs:102-112`) | ✅ siempre | ✅ siempre | ✅ si es **asignación directa** **o** curso guía |
| `can_write(course_subject)` (`access.rs:117-123`) | ✅ siempre | ❌ nunca | ✅ **solo** asignación directa activa |
| `via_homeroom_view(course_subject)` (`access.rs:127-137`) | ❌ | ❌ | ✅ cuando lo ve **únicamente** por ser guía (está en el curso guía y **no** tiene asignación directa en esa materia) |

`via_homeroom_view` es la bandera que la UI usa para mostrar el cartel
*"Vista de solo lectura como Docente Guía de la sección"*.

### 2.2 Qué ve y qué no ve el docente, concretamente

| Situación | ¿Lo ve? | ¿Puede escribir? | Bandera |
|---|---|---|---|
| Materia donde tiene asignación activa | ✅ | ✅ (evaluaciones, notas, horarios) | `can_write = true` |
| Materia de su sección, pero es guía de otra materia | ✅ | ❌ | `via_homeroom_view = true` |
| Materia de otro curso / sin asignación | ❌ (403) | ❌ | — |
| Boletín de **su** sección como guía | ✅ | n/a (es consulta) | `is_homeroom_of = true` |
| Boletín de un curso donde no es guía | ❌ (403) | ❌ | — |
| Listado de empleados | ❌ (403 / selector vacío) | ❌ | sin `EmployeeRead` |
| Bloques de horario | ✅ pero **filtrados** a su alcance (`can_view_slot`) | ❌ | `TeacherScope` |

Notas sobre el boletín (`backend/src/services/grading/report_card.rs:55-58`): lo leen los
**roles globales** y el **Docente/Profesor Guía** del curso (`is_homeroom_of`). Un docente
con asignación en otra materia del mismo curso recibe `403`: el hecho de dictar una
materia **no** da derecho al boletín integral; solo el rol de guía lo da.

### 2.3 Matriz por pantalla (qué ve cada rol)

Fuente: `docs/flujos-ui-ux.md:215-246`.

| Pantalla | director | coordinator | administrative | teacher |
|---|---|---|---|---|
| Dashboard | 7 tarjetas | 7 tarjetas | 5 tarjetas | 5 tarjetas |
| Docentes (portal `/teacher`) | Próximamente | Próximamente | Próximamente | sin acceso (nav oculto) |
| Calendario / Personas / Aulas / Horarios | ✅ ✏️ | ✅ ✏️ | ✅ (botones → 403) | ✅ (botones → 403) |
| Directorio · Empleados | ✅ ✏️ | ✅ ✏️ | ✅ (escritura → 403) | ✅ lectura 403 → lista vacía |
| Matrícula · Materias | ✅ ✏️ | ✅ ✏️ | ✅ (Crear → 403) | ✅ (Crear → 403) |
| Matrícula · Cursos | ✅ ✏️ | ✅ ✏️ | ✅ (Crear → 403) | ✅ + banner homeroom + filtro a sus cursos guía |
| Matrícula · Asignaciones | ✅ ✏️ | ✅ ✏️ | ✅ | ✅ (solo lectura) |
| Matrícula · Matrículas | ✅ ✏️ | ✅ ✏️ | ✅ ✏️ | ✅ + filtro a sus cursos homeroom |
| Horarios · Bloques | ✅ ✏️ | ✅ ✏️ | ✅ (escritura → 403) | ✅ + lista filtrada por `TeacherScope` |
| Calificaciones · Home | ✅ | ✅ | ✅ (picker con todo el año) | ✅ (picker con su alcance) |
| **Gradebook** | ✅ ✏️ | ✅ ✏️ | ✅ solo lectura | ✏️ donde tiene asignación; **guía en solo lectura** |
| **Evaluaciones** | ✅ ✏️ | ✅ ✏️ | ✅ solo lectura | ✏️ (en sus materias) |
| **Notas** | ✅ ✏️ | ✅ ✏️ | ✅ solo lectura | ✏️ (en sus materias) |
| Resultados por lapso | ✅ ✏️ | ✅ ✏️ | ✅ (Cerrar → 403) | ✅ (guía en solo lectura) |
| Resultados anuales | ✅ ✏️ | ✅ ✏️ | ✅ (Cerrar año → 403) | ✅ (sin botón de reparación) |
| **Boletín** | ✅ | ✅ | ✅ | ✅ **solo si es guía** del curso; si no, 403 |

### 2.4 Mecanismos visuales que avisan del alcance

Fuente: `docs/flujos-ui-ux.md:248-258`.

- Banner **"Filtrado a tus cursos homeroom"** en listados de cursos y matrículas (solo `teacher`; el filtrado es client-side).
- Banner **de alcance** en los home de matrícula/horarios/calificaciones: avisa al docente de que solo verá su alcance.
- Banner **`via_homeroom_view`** en evaluaciones, notas, lapsos, anuales y gradebook: *"Vista de solo lectura como Docente Guía"*.
- Aviso **"Consulta en solo lectura"** en el gradebook cuando `can_write === false`.

> **Regla de oro del gating actual** (`flujos-ui-ux.md:242-246`): el frontend oculta poco.
> Solo se ocultan el nav del shell, las tarjetas del dashboard, las tarjetas de los home y
> `canCreate` de cursos/matrículas. El resto de botones de escritura se muestran a todos y
> el backend responde `403`. `roleGuard` es un stub y no se usa en ninguna ruta.

---

## 3. Evaluaciones e indicadores

### 3.1 ¿Qué significa aquí "indicador"?

En este sistema un **indicador** es el *tipo de valor con el que se califica* una
evaluación, y está **obligatoriamente ligado a la etapa del nivel** (`grading_regime`).
El usuario **nunca elige el régimen**: se deriva de `academic_level.stage`. Hay tres
regímenes mutuamente excluyentes
(`reglas_de_negocio…md:115-123`, `flujos-ui-ux.md:1021-1030`):

| Régimen | Etapa | Indicador por evaluación | Cierre de lapso | Cierre anual | ¿Aplaza? |
|---|---|---|---|---|---|
| `descriptive` | Preescolar | **Progreso descriptivo**: `initiated` / `in_progress` / `consolidated` + observación | Resumen descriptivo por estudiante | Informe descriptivo, siempre `promoted` | **No** (promoción automática) |
| `qualitative_primary` | Primaria | **Literal EBRA**: `E` / `B` / `R` / `A` | Síntesis por **moda** (desempate `E > B > R > A`) | Literal oficial `A`–`E` (no existe `F`) | **Sí** (la `E` aplaza) |
| `quantitative_1_20` | Bachillerato *(apagado)* | **Numérica 1.00–20.00** + peso % (suma 100 %) | Promedio **ponderado** exacto (2 decimales, sin `CEIL`) | Media de 3 lapsos + `CEIL` entero 1–20 | **Sí** (nota < 10 → reparación) |

Detalle de los indicadores:
- **Preescolar** (`reglas…md:125-128`): `descriptive_progress_type` =
  `initiated` (Iniciado), `in_progress` (En Proceso), `consolidated` (Consolidado),
  acompañado siempre de la `observation` redactada por el docente. Nunca números ni letras.
- **Primaria** (`reglas…md:130-140`): dos enums distintos y separados:
  - Durante los 3 lapsos → `qualitative_ebra`: `E`=Excelente, `B`=Bien, `R`=Regular, `A`=Aceptable.
  - Solo al cierre anual → `qualitative_final_letter`: `A`,`B`,`C`,`D`,`E` (escala venezolana).
- **Bachillerato** (`reglas…md:150-162`): `quantitative_grade` entre 1.00 y 20.00 (el **0 no existe**), con `weight_percentage` por evaluación. Toda la aritmética usa `rust_decimal`, nunca `f64` (`calc.rs:1-5`).

### 3.2 Ciclo de vida de una evaluación

Definido en `backend/src/services/grading/evaluations.rs:1-5`:

```mermaid
stateDiagram-v2
    [*] --> draft: crear (número autoasignado)
    draft --> published: Publicar
    draft --> cancelled: Cancelar
    draft --> [*]: Eliminar
    published --> closed: Cerrar
    published --> cancelled: Cancelar
    closed --> [*]: terminal
    cancelled --> [*]: terminal
```

- `closed` y `cancelled` son **terminales** (sin reapertura).
- Toda escritura exige **año abierto** (`409 school_year_closed`) y **lapso abierto** o con
  `force_open` (`409 academic_term_closed`).
- El peso solo existe en Bachillerato y la suma de evaluaciones no canceladas **no supera
  100 %** (`409 evaluation_weight_exceeded`).
- `evaluation_number` y `created_by` los deriva el servicio, no el cliente
  (`evaluations.rs:43-73`).
- En la UI el detalle de evaluación es solo lectura: hay `updateEvaluation` en el servicio
  pero **no hay UI de edición** (`flujos-ui-ux.md:1084-1096`).

### 3.3 Notas: append-only, con anulación y reemplazo

`backend/src/services/grading/grades.rs:1-5`:

- `student_evaluation_grades` es **append-only**: corregir una nota **anula** la vigente y
  crea otra fila apuntando a la anterior con `supersedes_grade_id`.
- **Nunca se usa `0` como nota**. Una nota anulada se **excluye del denominador** del lapso
  (no cuenta como cero), `calc.rs:28-45`.
- **Exactamente un tipo de indicador por régimen**: numérica (1.00–20.00), EBRA (`E/B/R/A`)
  o progreso descriptivo. Si se mezclan → `409 grade_regime_mismatch`.
- Solo se pueden cargar notas en evaluaciones `published` (`409 evaluation_not_published`).
- Anular exige motivo (`grade_already_voided` si ya está anulada).

> Fricción de UI conocida (`flujos-ui-ux.md:1108-1111`): el wizard de alta ofrece los tres
> tipos de nota a la vez y valida "exactamente uno", pero **no consulta el régimen**, así que
> en Primaria se puede enviar una numérica y recibir `409 grade_regime_mismatch`.

### 3.4 Cierre de lapso (`term_results`)

Según régimen (`backend/src/services/grading/term_results.rs:1-11, 84-119`):

- **Bachillerato:** promedio ponderado exacto sobre las notas válidas; exige que los pesos
  sumen exactamente 100 % (`409 evaluation_weights_incomplete`). El `CEIL` **no** se aplica
  aquí.
- **Primaria:** `ebra_mode` — síntesis por **moda** de los indicadores EBRA válidos; en
  empate gana la letra "mejor" según `E=4, B=3, R=2, A=1` (`calc.rs:47-87`). Sin
  indicadores válidos devuelve `None` y el estudiante se reporta como "sin notas válidas".
- **Preescolar:** persiste el `descriptive_summary` que envía el docente
  (`preschool::calculate_descriptive`).

El cálculo es un **upsert** por `(enrollment, course_subject, term)` dentro de una
transacción con `FOR UPDATE` sobre la materia (`term_results.rs:76-82`).

### 3.5 Cierre anual, literal integral y reparación

- **Bachillerato:** `regular_grade` = media exacta de los 3 `quantitative_final`;
  `final_grade = CEIL(regular_grade)` entero 1–20. `>= 10` → `passed`; `< 10` →
  `in_remediation`. La reparación (`POST /annual-results/{id}/remediation`) solo aplica
  aquí y solo desde `in_remediation`: `>= 10` → `passed_remediation`, `< 10` → `failed`, y
  `final_grade` pasa a `CEIL(remediation_grade)` (`reglas…md:158-162`, `calc.rs:102-129`).
- **Primaria:** se consolida el literal `A`–`E` promediando los valores `E=4, B=3, R=2, A=1`
  de **todas** las evaluaciones `published`/`closed` de los 3 lapsos, con umbrales
  `>=3.50 A`, `>=2.75 B`, `>=2.00 C`, `>=1.25 D`, resto `E` (`calc.rs:112-144`). `A..=D`
  → `passed`, `E` → `failed`. **Nunca hay reparación.**
- **Preescolar:** cierre descriptivo por lote, estado `promoted`.
- El **boletín** (`GET /enrollments/{id}/report-card`) expone 3 lapsos, el anual por materia,
  el promedio general (Bachillerato) y el literal integral (Primaria, calculado al vuelo).
  Si falta un lapso o una materia → `409 report_card_incomplete`.

---

## 4. Resumen: la diferencia de vista entre tipos de usuario

| | **Director / Coordinator** | **Administrative** | **Teacher (docente)** |
|---|---|---|---|
| **Filosofía** | Acceso total | Lee todo, escribe solo alumnos/representantes/matrículas | Acceso **acotado por asignación** |
| **GradingAccess** | `Full` | `ReadOnly` | `Teacher(scope)` |
| **Ve** | Todas las materias y todos los boletines | Todas las materias y todos los boletines | Solo sus asignaciones activas + las de su sección como guía |
| **Escribe notas/evaluaciones** | En todo | **Nunca** | Solo en materias con asignación activa |
| **Boletín** | Todos | Todos | Solo el de **su sección como guía** (403 si no) |
| **Empleados / usuarios** | ✅ gestiona | ❌ | ❌ (ni siquiera los ve) |
| **Señal visual** | — | botones "fantasma" que dan 403 | banners de alcance y `via_homeroom_view` |
| **Riesgo típico** | — | ve botones de escritura que fallan | ve botones de cierre de lapso/año que fallan 403 si es guía |

**En una frase:** director y coordinador son "admin total"; administrativo es "lector global
con permisos de secretaría"; el docente **no tiene un acceso global a calificaciones**, sino
un alcance construido a medida (asignaciones = lectura+escritura; guía = solo lectura), y su
pantalla se tiñe de carteles de "solo lectura" para que entienda por qué no puede tocar
ciertas celdas.

### 4.1 Ciclo típico de un docente en un lapso

(`flujos-ui-ux.md:1279-1293`)

```
/grading (picker: materia + lapso)
   → /grading/gradebook        edita celdas de evaluaciones publicadas (solo si can_write)
   → /grading/evaluations      crea y publica evaluaciones
   → /grading/grades           registra, corrige, anula notas
   → /grading/term-results     cierra el lapso
   → /grading/report-card      consulta el boletín (solo si es guía)
```

---

## 5. Fuentes verificadas

- `backend/src/core/authz.rs` — roles y permisos RBAC del backend.
- `backend/src/services/teaching/teacher_scope.rs` — resolución del alcance docente.
- `backend/src/services/grading/access.rs` — `GradingAccess` y banderas `can_write` /
  `via_homeroom_view` / `is_homeroom_of`.
- `backend/src/services/grading/{evaluations,grades,term_results,calc,report_card}.rs` —
  ciclo de evaluaciones, notas, cierre y cálculo de indicadores.
- `frontend/src/app/core/auth/permissions.ts` — espejo RBAC del frontend (solo navegación).
- `docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md` §3 — reglas de evaluación.
- `docs/flujos-ui-ux.md` §3, §11, §12 — matriz de vistas y flujos por rol.
