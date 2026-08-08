# Propuesta 0004: paginación cursor-based para listados de `directory`

| Campo            | Valor                                                                  |
|------------------|------------------------------------------------------------------------|
| Estado           | Pendiente de aceptación                                                |
| Fecha            | 2026-08-08                                                             |
| Ámbito           | Módulo `directory`, Iteración 4 de Fase 4 (frontend)                   |
| Decisiones       | 1 (cambio de contrato en 5 endpoints de listado)                       |

## Contexto

`directory` es el único módulo de los seis que expone listados sin paginar.
`GET /api/v1/people`, `/employees`, `/students`, `/guardians` y
`/students/{id}/guardians` devuelven `Vec<T>` plano, mientras los otros cinco
módulos (`identity`, `academic_calendar`, `enrollments`, `scheduling`,
`grading`) ya usan `Page<T> { items, next_cursor }` con cursor opaco
base64-URL-safe sobre `(created_at, id)`.

`docs/architecture/MAP.md` (línea 24) y `AGENTS.md` declaran que los seis
módulos exponen paginación cursor-based. Es un doc-drift: el resumen no
refleja la realidad del código de `directory`. Adicionalmente hay un drift
menor entre `MAP.md:27` (73 endpoints) y `TECHNICAL_DESIGN.md:73` (77
endpoints) que esta propuesta cierra al sincronizar las docs.

La implementación de la paginación cursor-based ya existe como patrón en
`backend/src/modules/enrollments/repositories.rs:37-67` (función
`list_subjects_paginated` y sus hermanas), y en
`backend/src/core/pagination.rs` (`Page<T>`, `PaginationParams`,
`encode_cursor`/`decode_cursor`, `build_page`). No hay diseño nuevo que
hacer; el trabajo es extender el patrón a `directory`.

## Decisión

Extender `directory` con la misma estrategia de paginación cursor-based
que `enrollments`:

1. **5 endpoints cambian de `Vec<T>` a `Page<T>`:**
   - `GET /api/v1/people`
   - `GET /api/v1/employees` (preserva `?employee_type=` como filtro
     adicional)
   - `GET /api/v1/students`
   - `GET /api/v1/guardians`
   - `GET /api/v1/students/{id}/guardians` (anidado, cursor sobre
     `(created_at, id)` de la fila de `student_guardians`)

2. **5 nuevos `List*Query` en `dto.rs`** con `#[serde(flatten)]
   PaginationParams` + filtros opcionales:
   - `ListPeopleQuery { #[serde(flatten)] pub pagination: PaginationParams }`
   - `ListEmployeesQuery { pub employee_type: Option<String>,
     #[serde(flatten)] pub pagination: PaginationParams }`
   - `ListStudentsQuery { #[serde(flatten)] pub pagination: PaginationParams }`
   - `ListGuardiansQuery { #[serde(flatten)] pub pagination: PaginationParams }`
   - `ListStudentGuardiansQuery { #[serde(flatten)] pub pagination: PaginationParams }`

3. **5 nuevas funciones en `repositories.rs`** con la firma
   `list_*_paginated<C: ConnectionTrait>(db, cursor: Option<(DateTime<Utc>, Uuid)>, fetch_limit: u64, ...filtros) -> Result<Vec<Model>, AppError>`,
   ordenadas por `(created_at DESC, id DESC)` y usando la misma expresión
   `Expr::cust_with_values("(table.created_at, table.id) < ($1::timestamptz, $2::uuid)", ...)`
   que `enrollments`. Las funciones viejas (`list_people`, `list_employees_with_person`,
   `list_students_with_person`, `list_guardians_with_person`,
   `list_guardians_for_student`) se eliminan — son código muerto tras el cambio.

4. **5 servicios modificados** (`list_people`, `list_employees`,
   `list_students`, `list_guardians`, `list_guardians_for_student`):
   ahora reciben el query struct, decodifican el cursor (si está),
   piden `effective_limit() + 1` filas al repositorio, y pasan el
   resultado por `core::pagination::build_page` con un closure
   `cursor_of = |item| (item.created_at, item.id)` para emitir
   `next_cursor` cuando hay más.

5. **5 handlers modificados** (`controllers.rs`): el extractor pasa de
   sin query (en 4 casos) o `Query<EmployeeFilter>` (en uno) a
   `Query<List*Query>`. La firma de retorno pasa de
   `Json<Vec<Response>>` a `Json<Page<Response>>`.

6. **`mod.rs` sin cambios** (las rutas no cambian; solo el tipo de
   respuesta).

## Criterios de aceptación numerados (a añadir a `TESTING.md`)

### Personas (`/people`)

1. `GET /api/v1/people` con menos de `DEFAULT_LIMIT` (20) personas activas
   responde `200` con `{ items: [...], next_cursor: null }` y `items` con
   todas las personas.
2. `GET /api/v1/people` con 21+ personas activas responde `200` con
   `items.length === 20` y `next_cursor` no nulo (cursor codifica el
   `(created_at, id)` de la última persona devuelta).
3. `GET /api/v1/people?cursor=<cursor>` devuelve la página siguiente
   (filas cuyo `(created_at, id)` es estrictamente menor que el cursor,
   según el orden `(created_at DESC, id DESC)`).
4. `GET /api/v1/people?limit=2` con 3 personas devuelve 2 elementos y
   `next_cursor`; la página siguiente con ese cursor devuelve la tercera.
5. `GET /api/v1/people?limit=2` con 2 personas devuelve 2 elementos y
   `next_cursor: null`.
6. `GET /api/v1/people?cursor=<inválido>` responde `400 validation_error`
   con `message: "invalid cursor"`.
7. Personas soft-deleted no aparecen en ningún listado (la condición
   `deleted_at IS NULL` se mantiene en el repositorio).

### Empleados (`/employees`)

8. `GET /api/v1/employees?employee_type=teacher` filtra por tipo y pagina
   con el mismo patrón 1–7.
9. `GET /api/v1/employees?employee_type=invalid` responde `400
   validation_error`.

### Estudiantes, representantes y link anidado

10. `/students`, `/guardians` y `/students/{id}/guardians` siguen el
    mismo patrón 1–7 que `/people`.

## Alternatives considered

### A. Mantener `Vec<T>` con `LIMIT` interno fijo (e.g. 1000)

- **Pros:** cero cambios en frontend, cero cambios de contrato.
- **Contras:** inconsistente con los otros 5 módulos; no resuelve el
  doc-drift entre `MAP.md`/`AGENTS.md` y el código; no escala si una
  institución acumula miles de personas; sigue obligando al frontend a
  tratar `directory` como caso especial.

### B. Paginación offset-based (`?page=1&size=20`)

- **Pros:** trivial de implementar y consumir.
- **Contras:** rompe la consistencia con los otros 5 módulos; OFFSET
  grande degrada el rendimiento en PostgreSQL; no permite cursors
  estables entre inserciones concurrentes (filas se desplazan); choca con
  la skill TDD que prefiere verificación por interfaz pública estable.

### C. Cambiar a `Page<T>` pero con `count` total

- **Pros:** el frontend podría mostrar "Mostrando 20 de 1347".
- **Contras:** añade una consulta extra (`SELECT COUNT(*)`) en cada
  listado; `enrollments` y los demás módulos no lo exponen (rompe la
  consistencia); se reabre en una fase posterior si la UI lo necesita.

## Implicaciones en el código

- `backend/src/modules/directory/dto.rs`: añadir 5 structs
  `List*Query`. Sin cambios en los structs de respuesta.
- `backend/src/modules/directory/repositories.rs`: añadir 5 funciones
  `list_*_paginated`. Las 5 funciones viejas de listado se eliminan.
- `backend/src/modules/directory/services.rs`: modificar las firmas de 5
  funciones `list_*` y los cuerpos. Reutilizar
  `core::pagination::build_page`.
- `backend/src/modules/directory/controllers.rs`: cambiar los extractores
  y los retornos de 5 handlers.
- `backend/src/modules/directory/mod.rs`: sin cambios.
- `backend/tests/directory.rs`: actualizar las aserciones que asumen
  array directo (AC-12 `list_students_should_return_200_with_person_data`
  ahora inspecciona `json["items"]`) y añadir los nuevos casos de los
  criterios 1–10.
- `docs/reference/TESTING.md`: añadir los criterios 1–10 al final.
- `docs/reference/API.md`: actualizar la sección `directory` con la nueva
  forma de respuesta (`Page<T>`) en los 5 endpoints listados.
- `docs/architecture/MAP.md`: sincronizar la descripción del módulo y
  cerrar el drift `73 vs 77 endpoints`.
- `AGENTS.md`: sincronizar la línea sobre los seis módulos con paginación
  cursor-based.

## Compatibilidad

Cambio incompatible con cualquier consumidor existente de los 5 endpoints
(breaking change en el shape del body de respuesta). El frontend aún no
consume `directory` (estado de scaffolding al cierre de Iteración 3), por
lo que no hay clientes que migrar.

## Decisiones abiertas que no se resuelven aquí

- Búsqueda por texto (`?search=`): se cubre en un ticket independiente
  cuando la UI de `directory` lo necesite (Iteración 4 Fase 4 ya lo
  asume via `<stl-text-input>` en el list-view).
- Ordenamiento configurable (`?sort=`): fuera de alcance. Se mantiene
  `created_at DESC, id DESC` igual que los otros 5 módulos.
- Endpoints `count_*` para el frontend: si la UI de la Iteración 4 los
  pide para mostrar totales, se añaden en un commit aparte con su
  propia propuesta.

## Riesgos identificados

| Riesgo                                                                                       | Mitigación                                                                                       |
|----------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------|
| Tests existentes asumen `Vec<T>` y fallan al migrar a `Page<T>`.                             | Actualizar las aserciones en el mismo commit por endpoint; ningún test viejo queda sin revisar.   |
| Cursores mal formados llegan de clientes buggy y podrían tumbar la query.                    | `decode_cursor` ya emite `400 validation_error` (`core/pagination.rs:62-76`); se añade AC-6.       |
| Doc-drift `73 vs 77` endpoints en `MAP.md` / `TECHNICAL_DESIGN.md` queda sin cerrar.         | Sincronización en el mismo PR; se elige el conteo real (77) como fuente de verdad.               |
| Una institución pequeña no nota la necesidad inmediata y la PR se percibe como sobre-ingeniería. | Argumento de consistencia con los otros 5 módulos y eliminación del doc-drift; no es solo escala. |

## Referencias

- [`docs/architecture/ROADMAP.md`](../architecture/ROADMAP.md), Fase 4
  Iteración 4 (esta propuesta es prerrequisito del trabajo UI).
- [`docs/architecture/MAP.md`](../architecture/MAP.md), secciones
  `directory` y `Backend`.
- [`docs/reference/TESTING.md`](../reference/TESTING.md), criterios de
  aceptación y patrón testcontainers.
- [`docs/decisions/0004-backend-test-strategy.md`](../decisions/0004-backend-test-strategy.md),
  ADR de estrategia de tests.
- [`backend/src/core/pagination.rs`](../../backend/src/core/pagination.rs),
  `Page<T>`, `PaginationParams`, `encode_cursor`/`decode_cursor`,
  `build_page`.
- [`backend/src/modules/enrollments/repositories.rs`](../../backend/src/modules/enrollments/repositories.rs:37-67),
  patrón de paginación cursor-based a replicar.
- [`backend/src/modules/enrollments/services.rs`](../../backend/src/modules/enrollments/services.rs),
  uso de `build_page` y construcción del `Page<T>`.
- Skill TDD del repositorio (`.agents/skills/tdd/SKILL.md`), ciclos
  verticales un test → una implementación.