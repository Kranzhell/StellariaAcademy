# Tools — scripts de soporte

Scripts one-off para el ciclo de vida local del dev. **No forman parte
del runtime**: viven fuera de `backend/` y `frontend/` precisamente para
que se puedan ejecutar sin compilar nada.

## `scripts/seed-dev-data.mjs`

Seeder idempotente que llena la base de desarrollo con datos de
demostración realistas. Diseñado para correr contra un `docker compose
up` con sólo el bootstrap y los 14 niveles canónicos ya insertados.

### Qué inserta

| Entidad | Cantidad | Notas |
|---|---|---|
| `school_years` | 1 (ya estaba) | Marca `SY2026` como `is_current` |
| `academic_terms` | 3 (ya estaban) | Abre el Primer Lapso |
| `employees` | 7 nuevos | 1 coordinador, 5 docentes, 1 administrativa |
| `subjects` | 12 | Materias típicas del currículo VE |
| `classrooms` | 4 | 2 aulas regulares + lab + taller |
| `courses` | 5 | `1° grado A/B`, `3° grado A`, `1° año A`, `5° año A` |
| `course_subjects` | 32 | Distribución variable por nivel |
| `teacher_assignments` | 32 | Una asignación primaria por materia |
| `students` | 40 | 8 por curso, datosVenezolanos |
| `guardians` | 28 | 12 ocupaciones rotadas |
| `student_guardians` | 50 | 40 primarios + 10 secundarios |
| `enrollments` | 40 | Una matrícula activa por estudiante en `SY2026` |
| `schedule_slots` | 12 | Muestra lun–vie 7–9h |
| `evaluations` | 43 | 35 `published` + 8 `draft` |
| `student_evaluation_grades` | 175 | 5 notas por evaluación publicada |
| `term_subject_results` | 96 | Cierres de materia del Primer Lapso |
| `users` | 7 nuevos | Uno por cada empleado nuevo |

### Cómo lo corre uno

Pre-requisitos:

- Docker compose corriendo (`stellaria-postgres` arriba y saludable).
- Backend levantado (`cargo run` o binario equivalente) en
  `http://localhost:3000`.
- Al menos el usuario bootstrap (`prueba@prueba`) ya creado vía
  `/auth/setup`.
- `uv` en el `PATH` (se usa para hashear el Argon2id del reset de
  password, sin instalar dependencias globales).

```bash
node tools/scripts/seed-dev-data.mjs
```

Flags y env vars:

| Flag / env | Default | Efecto |
|---|---|---|
| `--reset-bootstrap` | off | Si el login con la password conocida falla, **resetea el hash** del Director a `CambiaMe-2026!` (usa `uv run --with argon2-cffi` para generar el Argon2id). |
| `API_BASE` | `http://localhost:3000/api/v1` | URL del backend. |
| `ADMIN_EMAIL` | `prueba@prueba` | Email del Director. |
| `ADMIN_PASSWORD` | `CambiaMe-2026!` | Password conocida para el seed. |
| `DB_CONTAINER` | `stellaria-postgres` | Nombre del container para `docker exec psql`. |
| `DB_USER` | `stellaria` | Usuario de la DB. |
| `DB_NAME` | `stellaria_academy` | Nombre de la DB. |

Idempotencia: cada paso busca por una clave natural (`(first_names,
last_names)` para empleados, `code` para materias/aulas,
`(school_year_id, academic_level_id, section)` para cursos,
`student_code` para estudiantes, etc.) y reutiliza el id existente si
lo encuentra. Los pasos sin clave natural (schedule, evaluaciones,
calificaciones, cierres de materia) se ejecutan siempre pero los
conflictos por unicidad (409) se tragan en silencio. **Re-correr el
script nunca rompe datos**.

### Credenciales que el script deja disponibles

Tras correr con éxito, todas estas cuentas existen con la misma
contraseña:

| Rol | Email | Password |
|---|---|---|
| Director (bootstrap) | `prueba@prueba` | `CambiaMe-2026!` |
| Coordinador | `pedro.suarez@stellaria.test` | `CambiaMe-2026!` |
| Docente (Matemática) | `maria.rodriguez@stellaria.test` | `CambiaMe-2026!` |
| Docente (Castellano) | `jose.perez@stellaria.test` | `CambiaMe-2026!` |
| Docente (Biología/CN) | `luis.martinez@stellaria.test` | `CambiaMe-2026!` |
| Docente (Sociales/GHYC) | `ana.gonzalez@stellaria.test` | `CambiaMe-2026!` |
| Docente (Inglés) | `carlos.lopez@stellaria.test` | `CambiaMe-2026!` |
| Administrativa | `rosa.castillo@stellaria.test` | `CambiaMe-2026!` |

### Filtros TeacherScope listos para probar

Una vez corrido el seed, se puede verificar el filtro `TeacherScope`
cerrando sesión con el Director y entrando con un docente:

- `carlos.lopez@stellaria.test` (5° año A): ve 6 cursos del Inglés.
  Como **homeroom de 5° año A**, también ve term_results de Matemática,
  Castellano, Biología, Física, Química, GHYC y FSN **sólo para 5° año
  A** — todos con la etiqueta `via_homeroom_view: true` (ADR-0010
  D5-bis).
- `maria.rodriguez@stellaria.test` (1° grado A homeroom + MAT en 3
  cursos): ve sus evaluaciones de Matemática, pero NO term_results de
  Castellano en 1° grado B (no es ni docente ni homeroom ahí).

### Por qué este script y no un fixture SQL

- **Las contraseñas se hashean correctamente** vía el mismo Argon2id
  con el que las verifica el backend (mismos parámetros).
- **Las constraints complejas disparan correctamente**: unique
  constraints parciales, EXCLUDE USING gist del schedule, validación
  anticipada de negocio (suma de pesos de evaluaciones, etc.). Si
  alguna vez rompe una migración, el seeder lo canta en vez de
  insertar basura silenciosamente.
- **No requiere recompilar el backend** ni mantener un crate nuevo
  sólo para fixtures.