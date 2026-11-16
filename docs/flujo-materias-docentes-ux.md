# Flujo UI/UX: Creación y Asignación de Materias y Docentes — SAGAC

> [!NOTE]
> Este documento describe el flujo completo de UI/UX para la creación de **materias**, la creación de **docentes** (empleados) y la **asignación de especialistas** a materias en los proyectos **SAGAC-WEB** (Angular 19+) y **SAGAC-API** (Rust/Rocket).

---

## Arquitectura General

```mermaid
flowchart TD
    subgraph Frontend["SAGAC-WEB (Angular)"]
        LOGIN["Login /login"]
        ADMIN["Admin Layout /admin"]
        SIDEBAR["Sidebar con navegación"]
        SUBJECTS["Materias /admin/subjects"]
        EMPLOYEES["Empleados /admin/employees"]
        COURSES["Cursos /admin/courses"]
        ASSIGNMENTS["Asignaciones /admin/assignments"]
    end

    subgraph Backend["SAGAC-API (Rust/Rocket)"]
        API_SUBJECTS["POST/GET/PUT/DELETE /academic/subjects"]
        API_STAFF["POST/GET/PUT/DELETE /staff"]
        API_COURSES["POST/GET/PUT /academic/courses"]
        API_ASSIGN["POST/GET/DELETE /academic/specialists"]
    end

    subgraph DB["PostgreSQL"]
        T_MATERIAS["materias"]
        T_EMPLEADOS["empleados"]
        T_CURSOS["cursos"]
        T_ASIG["asignacion_especialistas"]
    end

    LOGIN -->|authGuard + adminGuard| ADMIN
    ADMIN --> SIDEBAR
    SIDEBAR --> SUBJECTS
    SIDEBAR --> EMPLOYEES
    SIDEBAR --> COURSES
    SIDEBAR --> ASSIGNMENTS

    SUBJECTS --> API_SUBJECTS --> T_MATERIAS
    EMPLOYEES --> API_STAFF --> T_EMPLEADOS
    COURSES --> API_COURSES --> T_CURSOS
    ASSIGNMENTS --> API_ASSIGN --> T_ASIG
```

---

## 1. Navegación y Acceso

### Flujo de acceso al panel de administración

```mermaid
flowchart LR
    A["/login"] -->|Credenciales válidas| B["authGuard"]
    B -->|Rol ADMIN| C["adminGuard"]
    C --> D["/admin (MainLayout)"]
    D --> E["AdminLayoutComponent"]
    E --> F["Sidebar + router-outlet"]
```

El usuario **ADMIN** accede al sistema desde `/login`. Tras autenticarse, los guards (`authGuard` → `adminGuard`) validan el token JWT y el rol. Si es administrador, se carga el `MainLayoutComponent` con su sidebar interno (`AdminLayoutComponent`).

### Sidebar de Administración

La sidebar muestra las siguientes secciones en orden:

| # | Sección | Ruta | Componente |
|---|---------|------|------------|
| 1 | Dashboard | `/admin` | `DashboardComponent` |
| 2 | Años Escolares | `/admin/years` | `YearsComponent` |
| 3 | **Materias** | `/admin/subjects` | `SubjectsComponent` |
| 4 | **Cursos** | `/admin/courses` | `CoursesComponent` |
| 5 | **Empleados** | `/admin/employees` | `EmployeesComponent` |
| 6 | Estudiantes | `/admin/students` | `StudentsComponent` |
| 7 | Inscripciones | `/admin/enrollments` | `EnrollmentsComponent` |
| 8 | **Asignaciones** | `/admin/assignments` | `AssignmentsComponent` |
| 9 | Cuentas | `/admin/accounts` | `AccountsComponent` |

> [!IMPORTANT]
> Para que el flujo completo funcione, el orden lógico de configuración es: **Años Escolares → Materias → Empleados → Cursos → Asignaciones**.

---

## 2. Creación de Materias (`/admin/subjects`)

### Vista principal

La pantalla muestra:
- **Encabezado**: Título "Materias" + botón `Nueva Materia` (icono `+`)
- **Tabla de datos** con columnas: Nombre, Tipo (badge), Acciones (editar/eliminar)
- **Estado vacío**: Mensaje "No hay materias registradas"
- **Loading**: Spinner centrado mientras carga

### Flujo paso a paso

```mermaid
flowchart TD
    A["Vista: Lista de Materias"] -->|Click 'Nueva Materia'| B["openModal()"]
    B --> C["Modal: formulario reactivo"]
    C --> D{"¿Formulario válido?"}
    D -->|No| E["Botón 'Guardar' deshabilitado"]
    D -->|Sí| F["Click 'Guardar'"]
    F --> G["saveSubject()"]
    G -->|Nuevo| H["POST /academic/subjects"]
    G -->|Edición| I["PUT /academic/subjects/:id"]
    H --> J["Cerrar modal + recargar lista"]
    I --> J
    J --> A
```

### Modal de creación/edición

El modal contiene un formulario reactivo con **2 campos**:

| Campo | Tipo | Validación | Descripción |
|-------|------|------------|-------------|
| `nombre` | `input text` | Requerido (max 50 chars en backend) | Nombre de la materia (ej: "Matemáticas") |
| `es_especialidad` | `checkbox` | Ninguna (default: `false`) | Marca si la materia es impartida por un especialista |

> [!TIP]
> El campo `es_especialidad` es clave para el sistema. Las materias marcadas como **especialidad** aparecerán en la pantalla de **Asignaciones** para ser vinculadas a docentes especialistas. Las materias regulares son impartidas por el docente guía del curso.

### Acciones sobre materias existentes

Cada fila de la tabla tiene dos botones de acción:

- **Editar** (ícono lápiz): Abre el modal con `patchValue()` cargando los datos actuales
- **Eliminar** (ícono papelera): Muestra un `confirm()` nativo del navegador: *"¿Eliminar la materia 'X'?"*. Si acepta → `DELETE /academic/subjects/:id`

### Endpoints API involucrados

| Método | Endpoint | Payload | Descripción |
|--------|----------|---------|-------------|
| `GET` | `/academic/subjects` | — | Lista todas las materias |
| `POST` | `/academic/subjects` | `{ nombre, es_especialidad }` | Crea una materia |
| `PUT` | `/academic/subjects/:id` | `{ nombre?, es_especialidad? }` | Actualiza una materia |
| `DELETE` | `/academic/subjects/:id` | — | Elimina una materia (soft delete) |

### Modelo de datos (Backend)

```
Tabla: materias
├── id: i32 (PK, auto)
├── nombre: String
├── es_especialidad: Option<bool>
├── orden_boletin: Option<i32>
├── created_at: Option<DateTime>
├── updated_at: Option<DateTime>
└── deleted_at: Option<DateTime>   ← soft delete
```

---

## 3. Creación de Docentes/Empleados (`/admin/employees`)

### Vista principal

La pantalla muestra:
- **Encabezado**: Título "Empleados" + botón `Nuevo Docente` (icono `+`)
- **Barra de notificaciones**: Alertas temporales (5s) de éxito/error que se auto-descartan
- **Toolbar de búsqueda y filtro**:
  - Input de búsqueda (por cédula, nombre o cargo)
  - Select de filtro por tipo: Todos | Docente | Administrativo | Obrero
- **Tabla de datos** con columnas: Cédula, Nombre, Tipo (badge con color), Cargo, Acciones

### Flujo con wizard de 3 pasos

```mermaid
flowchart TD
    A["Vista: Lista de Empleados"] -->|Click 'Nuevo Docente'| B["openModal()"]
    B --> C["Wizard Paso 1: Identidad"]
    C -->|Validación OK + click 'Siguiente'| D["Wizard Paso 2: Contacto"]
    D -->|Click 'Siguiente'| E["Wizard Paso 3: Confirmación"]
    E -->|Click 'Guardar'| F["saveEmployee()"]
    F -->|Nuevo| G["POST /staff"]
    F -->|Edición| H["PUT /staff/:id"]
    G --> I["Notificación 'Empleado creado' + cerrar modal + recargar"]
    H --> I
    I --> A
```

### Paso 1 — Identidad Laboral

| Campo | Tipo | Validación | Descripción |
|-------|------|------------|-------------|
| `cedulaPrefix` | `select` | Requerido | Prefijo: `V-` o `E-` |
| `cedulaNumber` | `input text` | Requerido, solo números | Número de cédula |
| `tipo` | `select` | Requerido | Tipo: Docente, Administrativo, Obrero |
| `nombres` | `input text` | Requerido | Nombres del empleado |
| `apellidos` | `input text` | Requerido | Apellidos del empleado |

> [!IMPORTANT]
> Para avanzar al paso 2, deben estar completos: cédula, nombres, apellidos y tipo. El botón "Siguiente" se deshabilita si falta alguno (`canMoveNext()`).

### Paso 2 — Contacto y Cargo

| Campo | Tipo | Validación | Descripción |
|-------|------|------------|-------------|
| `email` | `input email` | Opcional | Email del empleado |
| `telefono` | `input text` | Opcional | Teléfono |
| `fecha_nacimiento` | `input text` + Pikaday | Opcional | Datepicker con librería Pikaday |
| `cargo` | `input text` | Opcional | Cargo (ej: "Profesor de Aula") |
| `genero` | `select` | Opcional | Masculino / Femenino |
| `direccion` | `textarea` | Opcional | Dirección (span 2 columnas) |

### Paso 3 — Confirmación

Se muestra un resumen en **dos tarjetas (cards)** lado a lado:

````carousel
**Tarjeta 1: Identidad**
- Cédula: V-12345678
- Nombre: Juan Pérez
- Tipo: DOCENTE
<!-- slide -->
**Tarjeta 2: Contacto**
- Email: juan@example.com
- Teléfono: 0414-1234567
- Cargo: Profesor de Aula
````

### Barra de acciones del wizard

```
[Cancelar]   [← Atrás]   [Siguiente →]   o   [Guardar]
```

- **Cancelar**: Cierra el modal (protegido si está guardando)
- **Atrás**: Retrocede un paso
- **Siguiente**: Avanza un paso (solo si validación OK)
- **Guardar**: Solo visible en paso 3, envía el formulario

### Acciones sobre empleados existentes

- **Editar**: Abre el wizard con datos precargados (`patchValue()`)
- **Eliminar**: `confirm()` nativo → `DELETE /staff/:id`

### Filtrado y búsqueda

```mermaid
flowchart LR
    INPUT["Input de búsqueda"] --> SIGNAL["searchQuery signal"]
    SELECT["Select de tipo"] --> FILTER["typeFilter signal"]
    SIGNAL --> COMPUTED["filteredEmployees (computed)"]
    FILTER --> COMPUTED
    COMPUTED -->|Filtrado reactivo| TABLE["Tabla renderizada"]
```

El filtrado es **100% reactivo en el frontend** usando `computed()` signals de Angular. No hace llamadas adicionales al API.

### Endpoints API involucrados

| Método | Endpoint | Query Params | Descripción |
|--------|----------|--------------|-------------|
| `GET` | `/staff` | `?tipo=DOCENTE&search=...` | Lista empleados con filtros |
| `POST` | `/staff` | Body: `CreateEmployeeDto` | Crea un empleado |
| `PUT` | `/staff/:id` | Body: `UpdateEmployeeDto` | Actualiza un empleado |
| `DELETE` | `/staff/:id` | — | Elimina un empleado |

### Modelo de datos (Backend)

```
Tabla: empleados
├── id: i32 (PK, auto)
├── nombres: String
├── apellidos: String
├── cedula: Option<String> (unique)
├── fecha_nacimiento: Option<Date>
├── genero: Option<String>
├── direccion: Option<Text>
├── telefono: Option<String>
├── email: Option<String>
├── tipo: String  ← "DOCENTE" | "ADMINISTRATIVO" | "OBRERO"
├── cargo: Option<String>
├── especialidad: Option<String>
├── created_at / updated_at / deleted_at
└── Relaciones:
    ├── has_many → asignacion_especialistas
    ├── has_many → cursos (como profesor_guia)
    └── has_one → usuarios
```

---

## 4. Creación de Cursos (`/admin/courses`)

### Vista principal

- **Encabezado**: Título "Cursos" + botón `Nuevo Curso`
- **Tabla**: Grado, Sección, Año Escolar, Profesor Guía, Acciones

### Modal de creación/edición

| Campo | Tipo | Validación | Descripción |
|-------|------|------------|-------------|
| `grado_id` | `select` | Requerido | Lista de grados (1° a 6° primaria) |
| `seccion` | `input text` | Requerido, maxlength 1 | Sección (A, B, C...) |
| `anio_escolar_id` | `select` | Requerido | Año escolar disponible |
| `profesor_guia_id` | `select` | Requerido | **Docente guía** del listado de empleados tipo DOCENTE |

> [!IMPORTANT]
> Al crear un curso se le asigna un **docente guía** (`profesor_guia_id`). Este docente es responsable de las materias regulares (no especialidad) del curso. Los selects se alimentan de datos precargados: grados (catálogo fijo 1-6), años escolares, y docentes filtrados por `tipo: DOCENTE`.

### Flujo

```mermaid
flowchart TD
    A["Vista: Lista de Cursos"] -->|Click 'Nuevo Curso'| B["openModal()"]
    B --> C["Modal con 4 selects"]
    C --> D["Seleccionar Grado + Sección + Año + Profesor Guía"]
    D --> E{"Formulario válido?"}
    E -->|Sí| F["saveCourse() → POST /academic/courses"]
    F --> G["Cerrar modal + recargar"]
    G --> A
```

---

## 5. Asignación de Especialistas (`/admin/assignments`)

> [!IMPORTANT]
> Esta es la pantalla donde se **vincula un docente con una materia de especialidad** para un año escolar específico. Es el punto central del flujo de asignación.

### Vista principal

- **Encabezado**: Título "Asignaciones de Especialistas" + botón `+ Nueva`
- **Tabla**: Especialista (nombre), Materia (nombre), Año, Acciones (eliminar)
- La tabla se carga para el **año escolar activo**

### Precondiciones para crear una asignación

Para que el modal funcione correctamente, deben existir previamente:

```mermaid
flowchart LR
    A["1. Año Escolar creado y activo"] --> D["Asignación posible"]
    B["2. Materias de especialidad creadas"] --> D
    C["3. Docentes registrados (tipo DOCENTE)"] --> D
```

### Modal de nueva asignación

| Campo | Tipo | Datos cargados de | Descripción |
|-------|------|-------------------|-------------|
| `profesor_id` | `select` | `GET /staff?tipo=DOCENTE` | Docente a asignar |
| `materia_id` | `select` | `GET /academic/subjects` (filtrado `es_especialidad=true`) | Materia de especialidad |
| `anio_escolar_id` | `select` | `GET /academic/years` | Año escolar (preseleccionado el activo) |

### Flujo completo de asignación

```mermaid
flowchart TD
    A["Vista: Asignaciones"] -->|Click '+ Nueva'| B["openModal()"]
    B --> C["Cargar datos paralelos"]
    C --> D["Staff tipo DOCENTE"]
    C --> E["Materias con es_especialidad=true"]
    C --> F["Años escolares"]
    D & E & F --> G["Modal: 3 selects"]
    G --> H["Seleccionar Profesor + Materia + Año"]
    H --> I["saveAssignment()"]
    I --> J["POST /academic/specialists"]
    J -->|Body: profesor_id, materia_id, anio_escolar_id| K["Registro en asignacion_especialistas"]
    K --> L["Cerrar modal + recargar tabla para ese año"]
    L --> A
```

### Eliminación de asignación

- Botón **X** rojo en la fila → `confirm('¿Eliminar?')` → `DELETE /academic/specialists/:id`
- Tras eliminar, recarga las asignaciones del mismo año escolar

### Modelo de datos (Backend)

```
Tabla: asignacion_especialistas
├── id: i32 (PK, auto)
├── anio_escolar_id: Option<i32>  ← FK → anios_escolares
├── materia_id: Option<i32>       ← FK → materias
├── profesor_id: Option<i32>      ← FK → empleados
├── carga_horaria: Option<i32>
├── created_at / updated_at / deleted_at
└── UNIQUE KEY: (anio_escolar_id, materia_id)
    ↑ Solo un especialista por materia por año
```

### Endpoints API

| Método | Endpoint | Payload | Descripción |
|--------|----------|---------|-------------|
| `GET` | `/academic/years/:yearId/specialists` | — | Lista asignaciones del año |
| `POST` | `/academic/specialists` | `{ profesor_id, materia_id, anio_escolar_id }` | Crea asignación |
| `DELETE` | `/academic/specialists/:id` | — | Elimina asignación |

---

## 6. Flujo Completo End-to-End

El siguiente diagrama muestra el **orden recomendado de configuración** para que todo el sistema funcione correctamente:

```mermaid
flowchart TD
    subgraph Paso1["Paso 1: Configuración Base"]
        A["Crear Año Escolar\n/admin/years"] --> B["Activar el año"]
    end

    subgraph Paso2["Paso 2: Catálogos"]
        C["Crear Materias\n/admin/subjects"]
        D["Registrar Docentes\n/admin/employees"]
    end

    subgraph Paso3["Paso 3: Estructura Académica"]
        E["Crear Cursos\n/admin/courses\n(Grado + Sección + Docente Guía)"]
    end

    subgraph Paso4["Paso 4: Asignación"]
        F["Asignar Especialistas\n/admin/assignments\n(Docente + Materia Especialidad + Año)"]
    end

    subgraph Paso5["Paso 5: Inscripción"]
        G["Inscribir Estudiantes\n/admin/enrollments"]
    end

    Paso1 --> Paso2 --> Paso3 --> Paso4 --> Paso5
```

### Relación entre docentes y los dos tipos de asignación

```mermaid
flowchart LR
    DOCENTE["Docente\n(empleado tipo DOCENTE)"]

    DOCENTE -->|"profesor_guia_id\n(1 por curso)"| CURSO["Curso\n(Grado + Sección)"]
    CURSO -->|"Imparte materias\nregulares del curso"| MAT_REG["Materias Regulares\n(es_especialidad = false)"]

    DOCENTE -->|"asignacion_especialistas\n(profesor_id)"| ASIG["Asignación"]
    ASIG -->|"materia_id"| MAT_ESP["Materia Especialidad\n(es_especialidad = true)"]
    ASIG -->|"anio_escolar_id"| YEAR["Año Escolar"]
```

> [!TIP]
> **Docente Guía** = profesor asignado al curso (1:1 con el curso), imparte las materias regulares.
> **Docente Especialista** = profesor asignado a una materia de especialidad (N:M a través de `asignacion_especialistas`), imparte esa materia a todos los cursos del año.

---

## 7. Patrones UI/UX Utilizados

### Componentes DaisyUI / Tailwind

| Patrón | Componente | Uso |
|--------|------------|-----|
| Modal | `.modal.modal-open > .modal-box` | Formularios de creación/edición |
| Backdrop | `.modal-backdrop` | Cerrar modal al hacer click fuera |
| Tabla | `.table` / `.table-zebra` | Listados de datos |
| Badges | `.badge.badge-primary` / `.badge-secondary` | Tipos de materia y empleado |
| Wizard Steps | `.steps.steps-horizontal` | Formulario multi-paso de empleados |
| Alerts | `.alert.alert-success/error/info` | Notificaciones temporales (5s) |
| Loading Spinner | `.loading.loading-spinner` | Estados de carga |
| Cards | `.card.bg-base-200` | Resumen de confirmación en wizard |
| Form Controls | `.form-control`, `.input`, `.select`, `.textarea` | Campos de formulario |
| Fieldsets | `.fieldset > .fieldset-legend` | Agrupación de campos en wizard |

### Patrones Angular

| Patrón | Uso |
|--------|-----|
| **Signals** (`signal()`, `computed()`) | Estado reactivo local del componente |
| **Reactive Forms** (`FormBuilder`, `formGroup`) | Validación y manejo de formularios |
| **`firstValueFrom()`** | Conversión de Observable a Promise para async/await |
| **Lazy Loading** (`loadComponent()`) | Carga diferida de cada sección |
| **`ChangeDetectionStrategy.OnPush`** | Detección de cambios optimizada |
| **Guards** (`authGuard`, `adminGuard`) | Protección de rutas |

---

## 8. Archivos Clave del Proyecto

### Frontend (SAGAC-WEB)

| Archivo | Propósito |
|---------|-----------|
| [`subjects.component.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/subjects/subjects.component.ts) | Lógica de materias |
| [`subjects.component.html`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/subjects/subjects.component.html) | Template de materias |
| [`employees.component.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/employees/employees.component.ts) | Lógica de empleados (wizard) |
| [`employees.component.html`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/employees/employees.component.html) | Template de empleados |
| [`courses.component.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/courses/courses.component.ts) | Lógica de cursos |
| [`courses.component.html`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/courses/courses.component.html) | Template de cursos |
| [`assignments.component.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/assignments/assignments.component.ts) | Lógica de asignaciones |
| [`assignments.component.html`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/components/assignments/assignments.component.html) | Template de asignaciones |
| [`admin-api.service.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/services/admin-api.service.ts) | Servicio API del admin |
| [`api.service.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/core/services/api.service.ts) | Servicio API base (HTTP) |
| [`models.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/core/data/models.ts) | Interfaces TypeScript |
| [`admin.models.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/models/admin.models.ts) | Modelos exclusivos de admin |
| [`admin.routes.ts`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/admin.routes.ts) | Rutas del módulo admin |
| [`admin-layout.component.html`](file:///home/kohl/Documentos/TEG/SAGAC-WEB/src/app/domains/admin/pages/admin-layout.component.html) | Sidebar de navegación |

### Backend (SAGAC-API)

| Archivo | Propósito |
|---------|-----------|
| [`materias.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/entities/materias.rs) | Entidad SeaORM de materias |
| [`empleados.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/entities/empleados.rs) | Entidad SeaORM de empleados |
| [`cursos.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/entities/cursos.rs) | Entidad SeaORM de cursos |
| [`asignacion_especialistas.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/entities/asignacion_especialistas.rs) | Entidad SeaORM de asignaciones |
| [`academic/routes.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/modules/academic/routes.rs) | Handlers Rocket de materias/cursos/asignaciones |
| [`academic/services.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/modules/academic/services.rs) | Lógica de negocio académica |
| [`academic/dtos.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/modules/academic/dtos.rs) | DTOs de validación y respuesta |
| [`staff/routes.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/modules/staff/routes.rs) | Handlers Rocket de empleados |
| [`staff/services.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/modules/staff/services.rs) | Lógica de negocio de personal |
| [`staff/dtos.rs`](file:///home/kohl/Documentos/TEG/SAGAC-API/src/modules/staff/dtos.rs) | DTOs de validación de empleados |
