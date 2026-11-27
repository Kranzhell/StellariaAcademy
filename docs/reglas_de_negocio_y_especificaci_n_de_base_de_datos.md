# Reglas de Negocio y Especificación de Base de Datos (`stellaria-core`)

* **Sistema:** Gestión Escolar para un único colegio (Sistema Educativo Venezolano).
* **Stack Backend:** Loco.rs 1.2.0 + SeaORM 2.0 + PostgreSQL estándar (**Cero Extensiones**).
* **Migraciones Base:** `m0001_baseline_schema` (esquema completo) y `m0002_seed_academic_levels` (catálogo oficial de 15 niveles).
* **Alcance vigente (ADR-0021):** solo Preescolar y Primaria están operativos. Bachillerato, la escala 1–20 y la reparación anual son **legacy del esquema, fuera del contrato y de la UI**. Las secciones que los describen se conservan como referencia histórica del DDL; no son comportamiento implementado.
* **Formato y fechas (ADR-0024):** documento canónico (`V`/`E` solo dígitos, `P` mayúsculas), teléfono con formato visual `0414-123.1234` / `+58 414-123.1234`, y reglas de edad y de rango de fechas detalladas en §2 y §4.1.

---

## 0. Política de Cero Extensiones en PostgreSQL

Queda prohibido el uso de `CREATE EXTENSION` en las migraciones. El esquema debe funcionar sobre una instalación estándar de PostgreSQL sin permisos de superusuario y ser $100\%$ compatible con la generación automática de entidades de `sea-orm-cli`:

1. **Sin `pgcrypto` ni `uuid-ossp`:** Los UUID se generan en la capa de aplicación en Rust (`uuid::Uuid::new_v4()`) o mediante la función nativa `gen_random_uuid()` (incluida de serie en PostgreSQL 13+).
2. **Sin `citext`:** La insensibilidad a mayúsculas/minúsculas en correos y documentos se resuelve normalizando el texto en Rust (`trim` + `to_lowercase` / `to_uppercase`) y aplicando índices únicos funcionales B-Tree estándar (`UNIQUE INDEX ... ON tabla (LOWER(columna))`).
3. **Sin `btree_gist` ni columnas generadas `daterange` / `int4range`:**
   * Se eliminan la extensión `btree_gist`, los constraints `EXCLUDE USING gist` y las columnas generadas `period daterange` y `time_minutes int4range` (las cuales rompen el tipado automático de `sea-orm-cli generate entity`).
   * En base de datos se mantienen los `CHECK (end_date >= start_date)` y `CHECK (ends_at > starts_at)` junto con índices compuestos B-Tree parciales (`WHERE deleted_at IS NULL`).
   * La validación de no solapamiento (en años escolares, lapsos y bloques de horario) se ejecuta en la capa de servicio dentro de una transacción usando la condición estándar de intersección de intervalos (`existing.start < new.end AND existing.end > new.start`), permitiendo devolver errores `ErrorDetail` descriptivos que indiquen exactamente qué curso, docente o aula presenta el choque.

---

## 1. Identidad, Autenticación y Seguridad (Loco.rs + RBAC)

### 1.1 Reglas de Negocio

1. **Colegio único (Sin registro público):** Ningún usuario externo puede auto-registrarse. Se eliminan por completo las rutas de registro, verificación de correo y enlaces mágicos (`register`, `verify`, `resend-verification-mail`, `magic-link`).
2. **Inicialización del Director (`POST /api/v1/auth/bootstrap`):**
   * Recibe `username`, `email`, `password` (mínimo 8), `first_names` y
     `last_names` (requeridos), y opcionalmente el par
     `document_type` + `document_number` (normalizado). Sin tokens previos.
     `username` es el alias de acceso de la cuenta, **no** el nombre de la
     persona.
   * Es estrictamente **idempotente**: si ya existe al menos un registro en
     `users`, devuelve `409 Conflict`.
   * En una sola transacción atómica crea la persona (heredando el email de
     acceso cuando no se envía otro), el empleado con
     `employee_type = 'director'` y `hired_on = CURRENT_DATE`, y el usuario ya
     vinculado por `employee_id`. **No existe wizard ni estado intermedio**: el
     Director nace completo y su primer login ya emite `role = "director"` con
     `employee_id`.
3. **Inicio de sesión (`POST /api/v1/auth/login`):**
   * Recibe `identifier` y `password`. `identifier` acepta el email o el alias de acceso (`username`); si contiene `@` se resuelve como email, en caso contrario como alias.
   * La búsqueda es case-insensitive (normalización en Rust) y mantiene respuesta genérica `401 invalid_credentials` junto con verificación Argon2 de relleno para no permitir enumeración de cuentas por tiempo.
4. **Recuperación de Contraseña (`forgot` y `reset`):**
   * Se conservan las rutas y la lógica nativa de Loco (`reset_token` y `reset_sent_at` con expiración de 30 minutos) para el personal del colegio.
   * En desarrollo y pruebas, el mailer de Loco opera en modo `stub` (sin requerir servidor SMTP externo).
5. **Derivación de Roles y Alcance (RBAC):**
   * Los 4 roles del sistema (`director`, `coordinator`, `teacher`, `administrative`) se derivan de `employees.employee_type`.
   * El JWT incluye los claims tipados: `sub` (UUID del usuario), `username`, `email`, `role` y `employee_id` (UUID del empleado vinculado; el bootstrap garantiza que todo usuario nace vinculado).

### 1.2 Reglas de Base de Datos (`users`)

* **Clave primaria:** `id uuid PRIMARY KEY` (reemplaza el `id i64` y el `pid uuid` nativos de Loco; `Authenticable::find_by_claims_key` busca directamente por `id`).
* **Columnas eliminadas del starter de Loco:** `pid`, `email_verification_token`, `email_verification_sent_at`, `email_verified_at`, `magic_link_token`, `magic_link_expiration`.
* **Columnas eliminadas del esquema legacy:** `external_auth_subject` y su constraint XOR. `password_hash` es `NOT NULL`.
* **Alias de acceso (`username`):** sustituye al antiguo `name` libre. Regla canónica: `varchar(32) NOT NULL`, 3–32 caracteres, empieza por letra ASCII y solo admite `[a-z0-9._]`, sin puntos consecutivos ni punto final. La normalización (`trim` + `to_lowercase`) y la validación viven en Rust; la base protege la forma con `chk_users_username_format` y la unicidad case-insensitive con `CREATE UNIQUE INDEX ux_users_username_lower ON users (LOWER(username))`.
* **Nombre de la persona:** no se almacena en `users`. La identidad legal/contacto vive en `people.first_names` y `people.last_names`; el bootstrap del Director la crea junto con la cuenta.
* **Normalización de email:** Todo email se guarda en minúsculas desde la aplicación y se protege en base de datos con `CREATE UNIQUE INDEX ux_users_email_lower ON users (LOWER(email))`.
* **Vínculo laboral:** `employee_id uuid UNIQUE NULL REFERENCES employees(id) ON DELETE RESTRICT`.

---

## 2. Calendario Académico Venezolano

### 2.1 Años Escolares (`school_years`)

1. **Generación automática de código y nombre:**
   * El usuario nunca escribe `code` ni `name` manualmente en formularios.
   * A partir del año de inicio (por ejemplo, `2026`), el sistema genera `code = "2026-2027"` y `name = "Año Escolar 2026-2027"`.
2. **Fechas por defecto:**
   * Propone por defecto inicio el **1 de septiembre** del año inicial (`YYYY-09-01`) y cierre el **31 de julio** del año siguiente (`(YYYY+1)-07-31`), permitiendo ajustar ambas fechas al crear o editar.
3. **Ciclo de vida y estados (`school_year_status`):**
   * Se modela mediante el enum `school_year_status`:
     * `planned` (Planificado): Permite configurar lapsos, cursos, horarios y pre-inscribir estudiantes antes de septiembre.
     * `active` (Activo): Año escolar en curso. **Solo puede existir un año escolar activo a la vez** (`CREATE UNIQUE INDEX ux_school_years_one_active ON school_years ((status)) WHERE status = 'active'`). Permite seguir inscribiendo estudiantes nuevos (ingresos tardíos o traslados).
     * `closed` (Cerrado): Año finalizado e histórico. Bloquea cualquier escritura o modificación en inscripciones, horarios y calificaciones.
   * Validación de fechas: `CHECK (end_date >= start_date)` en base de datos (red de seguridad para datos históricos) y `end_date > start_date` **estricto** en la API; `year_start` entre 2010 y 2100. Verificación de no solapamiento de fechas (`start_date < existing.end_date AND end_date > existing.start_date`) en el servicio para años no cerrados (`status != 'closed'`).

### 2.2 Lapsos Académicos (`academic_terms`)

1. **Creación automática de los 3 lapsos:**
   * En el sistema educativo venezolano **siempre existen exactamente 3 lapsos** (`term_number` del 1 al 3).
   * Al crear un `school_year`, el backend inserta automáticamente dentro de la misma transacción los 3 registros en `academic_terms` con sus nombres (`"Primer Lapso"`, `"Segundo Lapso"`, `"Tercer Lapso"`) y fechas tentativas por defecto:
     * **1.er Lapso:** `01-09-YYYY` al `15-12-YYYY` (`is_default = true`).
     * **2.do Lapso:** `07-01-(YYYY+1)` al `15-04-(YYYY+1)`.
     * **3.er Lapso:** `16-04-(YYYY+1)` al `15-07-(YYYY+1)`.
   * **No existe endpoint ni formulario en UI para crear o eliminar lapsos**; únicamente se permite editar sus fechas de inicio/fin y su estado de apertura (`is_open`, `force_open`).
2. **Invariantes de Base de Datos y Dominio:**
   * `CHECK (term_number BETWEEN 1 AND 3)` y `CHECK (end_date >= start_date)`; la API exige `end_date > start_date` estricto (ADR-0024).
   * `UNIQUE (school_year_id, term_number)` y `UNIQUE (id, school_year_id)`.
   * Al actualizar las fechas de un lapso, el servicio valida que los 3 lapsos del mismo `school_year_id` estén contenidos dentro del rango del año escolar y no se solapen entre sí (`term1.end_date < term2.start_date < term2.end_date < term3.start_date`).

### 2.3 Etapas y Niveles Académicos (`academic_levels`)

1. **Etapas en el ENUM (`academic_stage`):**
   * `preschool` (Educación Inicial / Preescolar) — vigente.
   * `primary` (Educación Primaria) — vigente.
   * `high_school` (Educación Media General / Media Técnica - Bachillerato) — **legacy**: el valor sigue en el ENUM por `m0001`, pero la API no lo lista ni lo acepta (ADR-0021).
   * No existen etapas como "educación temprana" o "educación media intermedia".
2. **Catálogo cerrado de 15 niveles (`m0002_seed_academic_levels`):**
   * Los niveles no se crean ni se nombran manualmente desde formularios. Se siembran los **15 niveles posibles** con UUIDs fijos:
     * **Preescolar (`preschool`):** `1.er Nivel`, `2.do Nivel`, `3.er Nivel` (`level_number` 1 al 3, `is_active = true`).
     * **Primaria (`primary`):** `1.er Grado` a `6.to Grado` (`level_number` 1 al 6, `is_active = true`).
      * **Bachillerato (`high_school`):** `1.er Año` a `6.to Año` — **legacy**, sembrados por `m0002` y apagados por `m0004`; hoy fuera del contrato (ADR-0021).
    * El colegio únicamente activa o desactiva (`is_active`) los niveles que imparte, dentro de Preescolar y Primaria.
3. **Escala atada a la etapa:**
   * El usuario **no elige la escala de calificación** al configurar niveles ni materias; el régimen de evaluación viene determinado obligatoriamente por la etapa (`academic_stage`).
4. **Alcance cerrado (ADR-0021):**
   * Solo se imparten Preescolar y Primaria. `GET /academic-levels` filtra en SQL los niveles `high_school`; su detalle y edición por URL responden `404`. Un nivel vigente inactivo responde `409 academic_level_inactive`.
   * Los niveles sembrados no se borran y el esquema no se migra: las columnas y valores de ENUM legacy quedan sin uso y el contrato se cierra en código (ver ADR-0008 y ADR-0012 como histórico).

---

## 3. Régimen de Evaluación, Calificaciones y Reparación

El sistema implementa dos modelos de evaluación mutuamente excluyentes según la etapa del nivel académico (ADR-0021):

| Etapa (`academic_stage`) | Evaluaciones de Lapso | Cierre de Lapso (`term_subject_results`) | Cierre Anual / Boletín Final (`annual_subject_results`) | ¿Puede aplazar? |
| :--- | :--- | :--- | :--- | :--- |
| **`preschool`** | Indicadores descriptivos (`descriptive_progress_type`) + observación | Resumen descriptivo por lapso | Informe descriptivo anual (Promovido siempre) | **No** (Promoción automática) |
| **`primary`** | Escala `qualitative_ebra` (`E, B, R, A`) | Moda / síntesis `qualitative_ebra` (`E, B, R, A`) | Escala literal `qualitative_final_letter` (`A, B, C, D, E`) | **Sí** (Letra `E` aplaza) |

### 3.1 Reglas de Preescolar (`preschool`)

* Se evalúa de forma formativa y descriptiva. Nunca se asignan números ni letras de aplazamiento (`A-E`).
* Los indicadores utilizan un estado de progreso constructivo (`descriptive_progress_type`: `initiated` / Iniciado, `in_progress` / En Proceso, `consolidated` / Consolidado) acompañado de la observación redactada por el docente (`observation`).

### 3.2 Reglas de Primaria (`primary`)

* **Separación estricta de escalas cualitativas en dos enums distintos:**
  1. **Durante los 3 lapsos (`qualitative_ebra`):** Todas las evaluaciones y cierres de lapso usan exclusivamente los valores:
     * `E` = Excelente
     * `B` = Bien
     * `R` = Regular
     * `A` = Aceptable
  2. **Boletín Final Anual (`qualitative_final_letter`):** Se aplica **únicamente al finalizar los 3 lapsos** para la evaluación definitiva del curso. Utiliza la escala oficial venezolana de la `A` a la `E` (**no existe la letra `F`**):
     * Se calcula promediando porcentualmente las letras `E, B, R, A` obtenidas en todas las evaluaciones a lo largo de los 3 lapsos (por ejemplo, si el estudiante obtiene `E` en más del $90\%$ de las evaluaciones totales del año, su boletín final refleja la letra `A`).
     * La letra `E` en el boletín final indica que no alcanzó las competencias mínimas (aplazado).

### 3.3 Modelo cuantitativo y reparación — legacy (fuera de alcance)

> ADR-0021 retiró Bachillerato, la escala 1–20, los pesos porcentuales y la
> reparación anual del dominio, los contratos HTTP y la UI. El DDL conserva
> columnas (`quantitative_grade`, `quantitative_final`, `remediation_*`,
> `weight_percentage`) y valores de ENUM (`quantitative_1_20`,
> `in_remediation`, `passed_remediation`) sin uso; los CHECKs siguen vigentes
> para datos históricos. `GET /academic-levels` no devuelve niveles de esa
> etapa y ningún servicio produce filas cuantitativas. Esta sección se
> mantiene solo como referencia del esquema `m0001`.

---

## 4. Directorio, Inscripciones, Horarios y Reglas Generales de Esquema

### 4.1 Directorio (`people`, `employees`, `students`, `guardians`, `student_guardians`)

* **Normalización de documentos (`people`):**
  * `document_type`: enum `V`, `E`, `P`.
  * En aplicación: `V` y `E` conservan solo dígitos (sin puntos ni espacios); `P` se convierte a mayúsculas sin espacios. El valor canónico viaja en el `FormControl` y en el payload; la máscara de la UI formatea solo la presentación (`1.234.567`, `14.820.310`) — ADR-0024.
  * En base de datos: índice único parcial `ux_people_document_active ON people (document_type, LOWER(document_number)) WHERE deleted_at IS NULL AND document_number IS NOT NULL`.
* **Teléfono (`people.phone`):** se guarda `trim` con la estructura escrita por el usuario. Formato visual venezolano `0414-123.1234` o `+58 414-123.1234`; se admiten `-`, `.` y espacio como separadores por compatibilidad con datos existentes (`0424-1234567`). El backend valida la forma (ADR-0024).
* **Fechas de personas (ADR-0024):**
  * `birth_date` nunca futura. Estudiantes: de 2 a 18 años. Empleados: al menos 18 años en `hired_on`, o respecto a hoy si no hay `hired_on`.
  * `admission_date` y `hired_on`: como máximo `hoy + 1 año` (permite preinscripción y contratación del año escolar entrante; bloquea fechas absurdas como 2030).
* **Código de empleado (`employees.employee_code`):**
  * Se mantiene **nullable** (o autogenerado internamente) con índice único parcial `WHERE deleted_at IS NULL AND employee_code IS NOT NULL`. No debe ser obligatorio manual para no entorpecer el alta inicial del Director.
* **Parentesco (`student_guardians.relationship`):**
  * Se tipa con el enum `guardian_relationship_type`: `mother`, `father`, `grandparent`, `sibling`, `tutor`, `other`.
* **Emails independientes:**
  * El bootstrap del Director copia inicialmente `users.email` hacia `people.email`; a partir de ahí son independientes (`users.email` es credencial de acceso única, `people.email` es dato de contacto).
* **Alias y nombre de persona independientes:**
  * `users.username` es la credencial pública de acceso (login/UI); `people.first_names` y `people.last_names` son la identidad de la persona. No se reutiliza el alias como nombre legal ni se agrega un `display_name` ambiguo (ver ADR-0001).

### 4.2 Horarios (`schedule_slots`) sin `btree_gist`

* **Retiro de Aulas (ADR-0022):** la tabla `classrooms`, la columna
  `schedule_slots.classroom_id` y el índice `idx_schedule_slots_classroom_time`
  permanecen en `m0001` como esquema legado. `classroom_id` ya era nullable; no
  hay `m0007` y el contrato, los permisos y la UI no exponen aulas.
* **Estructura limpia en `schedule_slots`:**
  * Se elimina la columna generada `time_minutes int4range` y se conservan `starts_at` y `ends_at` (`TIME` o minutos `SMALLINT` del día) con `CHECK (ends_at > starts_at)` y `CHECK (day_of_week BETWEEN 1 AND 7)`.
  * Se mantienen las 3 claves foráneas compuestas para integridad referencial:
    1. `(course_subject_id, course_id) REFERENCES course_subjects(id, course_id)`
    2. `(teacher_assignment_id, teacher_employee_id, course_subject_id) REFERENCES teacher_assignments(id, employee_id, course_subject_id)`
    3. `(term_id, school_year_id) REFERENCES academic_terms(id, school_year_id)`
* **Índices B-Tree parciales para validación rápida de choques (`WHERE deleted_at IS NULL`):**
  1. **Por Curso:** `idx_schedule_slots_course_time ON schedule_slots (school_year_id, course_id, day_of_week, starts_at, ends_at) WHERE deleted_at IS NULL`
  2. **Por Docente:** `idx_schedule_slots_teacher_time ON schedule_slots (school_year_id, teacher_employee_id, day_of_week, starts_at, ends_at) WHERE deleted_at IS NULL`
* **Validación transaccional en servicio:** Antes de insertar o actualizar un bloque horario, el servicio verifica con los 2 índices vigentes (`starts_at < new_ends_at AND ends_at > new_starts_at`) que no exista solapamiento en el mismo `school_year_id` y `day_of_week` (considerando `term_id` si aplica), devolviendo `course_schedule_conflict` o `teacher_schedule_conflict`. Se bloquean con `FOR UPDATE` curso y empleado en orden fijo.
* **Docente deducido:** `POST /schedule-slots` no necesita `teacher_assignment_id`: el servicio resuelve la asignación `primary` activa del `course_subject_id` (garantizada por `ux_teacher_assignments_one_primary_active`) y deriva de ella `teacher_employee_id`. Sin asignación activa: `409 teacher_assignment_not_active`. En Preescolar y Primaria el bloque es anual (`term_id = null`).

### 4.3 Catálogo Consolidado de Enums en PostgreSQL

 1. `document_type`: `'V'`, `'E'`, `'P'`
 2. `gender_type`: `'male'`, `'female'`, `'other'`, `'unspecified'`
 3. `employee_type`: `'director'`, `'coordinator'`, `'teacher'`, `'administrative'`
 4. `user_status`: `'active'`, `'inactive'`, `'blocked'`
 5. `guardian_relationship_type`: `'mother'`, `'father'`, `'grandparent'`, `'sibling'`, `'tutor'`, `'other'`
 6. `school_year_status`: `'planned'`, `'active'`, `'closed'`
  7. `academic_stage`: `'preschool'`, `'primary'`, `'high_school'` *(legacy, no expuesto — ADR-0021)*
  8. `grading_regime_type`: `'descriptive'`, `'qualitative_primary'`, `'quantitative_1_20'` *(legacy, no producido)*
 9. `descriptive_progress_type`: `'initiated'`, `'in_progress'`, `'consolidated'`
10. `qualitative_ebra`: `'E'`, `'B'`, `'R'`, `'A'` *(exclusivo para evaluaciones y lapsos de Primaria)*
11. `qualitative_final_letter`: `'A'`, `'B'`, `'C'`, `'D'`, `'E'` *(exclusivo para boletín final anual de Primaria)*
 12. `annual_result_status`: `'in_progress'`, `'promoted'`, `'passed'`, `'in_remediation'`, `'passed_remediation'`, `'failed'` *(los dos estados de reparación son legacy)*
13. `enrollment_status`: `'active'`, `'withdrawn'`, `'transferred'`, `'promoted'`, `'repeating'`, `'graduated'`, `'cancelled'`
14. `teacher_assignment_status`: `'active'`, `'inactive'`
15. `teacher_assignment_role`: `'primary'`, `'co_teacher'`, `'assistant'`, `'substitute'`
16. `evaluation_status`: `'draft'`, `'published'`, `'closed'`, `'cancelled'`

### 4.4 Índices y Paginación

* Se eliminan los 14 índices compuestos de paginación por cursor `(created_at DESC, id DESC)` del esquema anterior y se reemplazan por índices simples orientados a paginación `page/page_size` de Loco, conservando los índices parciales `WHERE deleted_at IS NULL` y las cláusulas `INCLUDE` en lecturas críticas.
* Las tablas inmutables o de reemplazo histórico (`student_guardians`, `student_evaluation_grades`, `term_subject_results`, `annual_subject_results`, `academic_audit_logs`) no llevan `deleted_at` ni trigger `updated_at` por diseño (auditoría append-only).

---

## 5. Modelo Pedagógico Docente, `TeacherScope` y Horarios por Etapa

La distinción operativa depende del `academic_stage` del nivel asociado al curso (`courses.academic_level_id → academic_levels.stage`). Estas reglas **no modifican** `m0001_baseline_schema`: se implementan en la capa de servicios y en las autorizaciones (Fases 4, 5 y 6).

### 5.1 Modelo Pedagógico por Etapa: Docente de Aula, Especialista y Profesor Guía

#### A. Preescolar (`preschool`) y Primaria (`primary`) — Modelo de Docente de Aula + Especialistas

* **Docente de Aula (`courses.homeroom_teacher_id`):** Es el maestro integral titular de la sección.
* **Auto-asignación en materias regulares (`subjects.is_specialty = false`):**
  * Al asignar un `homeroom_teacher_id` a un curso de Preescolar o Primaria, el servicio debe crear automáticamente (dentro de la misma transacción) un registro en `teacher_assignments` con `role = 'primary'` y `status = 'active'` para cada `course_subject` activa del curso cuya materia tenga `is_specialty = false` y que aún no tenga un titular `primary` activo.
  * Igualmente, si el curso ya tiene `homeroom_teacher_id` y se le agrega una nueva `course_subject` con `is_specialty = false` sin especificar docente, se auto-asigna al `homeroom_teacher_id` como `primary`.
* **Materias de Especialidad (`subjects.is_specialty = true`):**
  * Asignaturas como Inglés, Educación Física, Música o Informática (`is_specialty = true`) **nunca** se auto-asignan al Docente de Aula. Quedan sin docente titular hasta que se asigne explícitamente al Docente Especialista en `teacher_assignments` (quien puede ser titular de esa materia en múltiples grados y secciones).
* **Excepciones manuales:**
  * Aunque una materia sea `is_specialty = false`, un coordinador o director puede reemplazar manualmente el `teacher_assignment` (`primary`) de esa `course_subject` puntual por otro docente sin alterar el `courses.homeroom_teacher_id` de la sección.
* **Regla de Reemplazo de Docente de Aula a mitad de año:**
  * Si en un curso de Preescolar o Primaria se cambia el `homeroom_teacher_id` de un empleado `A` a un empleado `B`, el servicio debe ejecutar en una sola transacción:
    1. Pasar a `status = 'inactive'` (y fijar `valid_until = CURRENT_DATE`) todas las `teacher_assignments` activas donde el empleado `A` sea `primary` dentro de ese curso en materias con `is_specialty = false`.
    2. Crear las nuevas `teacher_assignments` con `role = 'primary'`, `status = 'active'` y `valid_from = CURRENT_DATE` para el empleado `B` en esas mismas `course_subjects` (preservando intactas las asignaciones de los especialistas).

#### B. Bachillerato (`high_school`) — legacy, fuera de alcance (ADR-0021)

* **Sin auto-asignación:** En Bachillerato nunca se auto-asignan materias al `homeroom_teacher_id`. Toda `course_subject` requiere asignación explícita de su profesor especialista en `teacher_assignments`.
* **Profesor Guía (`courses.homeroom_teacher_id`):** Cumple funciones de coordinación y seguimiento estudiantil de la sección. Solo puede dictar y calificar materias en esa sección si además tiene su propio registro activo en `teacher_assignments` para la `course_subject` correspondiente.

### 5.2 Alcance de Permisos Docentes (`TeacherScope` y `via_homeroom_view` — Fases 5 y 6)

* **Alcance Base (Lectura y Escritura):**
  * Determinado exclusivamente por las filas en `teacher_assignments` con `status = 'active'` y `deleted_at IS NULL` para el `employee_id` del usuario autenticado.
  * Un docente **únicamente** puede crear, publicar, cerrar o cancelar evaluaciones (`evaluations`), cargar o anular calificaciones (`student_evaluation_grades`), registrar evaluaciones descriptivas de preescolar y calcular resultados en las `course_subjects` donde tenga asignación activa.
* **Alcance de Docente Guía (`via_homeroom_view` — Solo Lectura):**
  * Si el docente autenticado es el `courses.homeroom_teacher_id` de un curso activo, adquiere permiso de **solo lectura** (`via_homeroom_view = true`) sobre el libro de calificaciones (`gradebook`), resultados por lapso (`term_subject_results`), resultados anuales (`annual_subject_results`) y progreso descriptivo de **todas** las materias (`course_subjects`) de los alumnos inscritos en esa sección, aunque no las dicte.
  * **Invariante de seguridad:** `via_homeroom_view` jamás habilita escritura sobre evaluaciones, notas ni horarios de materias donde el guía no tenga `teacher_assignment` activo.

### 5.3 Reglas de Horarios y Anti-Solapamiento por Etapa (`schedule_slots` — Fase 5)

* **Desacoplamiento entre Horarios y Evaluación:**
  * La carga de evaluaciones y notas depende únicamente de `course_subjects` y `teacher_assignments`, nunca de la existencia previa de `schedule_slots`.
* **Uso de Horarios según Etapa (ADR-0021 y ADR-0022):**
  * Bachillerato está fuera del contrato; no se cargan bloques para esa etapa.
  * En **Preescolar y Primaria**, dado que el Docente de Aula trabaja por jornada continua con su grupo, el registro de `schedule_slots` para materias regulares (`is_specialty = false`) es opcional; el colegio puede cargar solo los bloques horarios donde intervienen **Especialistas** (`is_specialty = true`) o el horario completo si así lo desea. El bloque es anual (`term_id = null`).
* **Validación Transaccional Anti-Solapamiento (`existing.starts_at < new.ends_at AND existing.ends_at > new.starts_at`):**
  * Se ejecuta en el servicio antes de insertar o actualizar un `schedule_slot` activo (`deleted_at IS NULL`) para el mismo `school_year_id`, `day_of_week` (y `term_id` si ambos tienen lapso o al menos uno es anual `term_id IS NULL`):
    1. **`course_schedule_conflict`:** El mismo `course_id` no puede tener dos bloques solapados.
    2. **`teacher_schedule_conflict`:** El mismo `teacher_employee_id` no puede estar asignado a dos bloques solapados en ningún curso del colegio. En Primaria/Preescolar, durante el bloque de un especialista (`is_specialty = true`), el `teacher_employee_id` del slot es el especialista, por lo que el Docente de Aula queda libre en esa franja sin generar falso conflicto.
  * El solapamiento por aula se retiró: `classroom_id` queda como dato legado sin efecto en la validación.

### 5.4 Secciones Automáticas y Pensum por Nivel (Fase 5)

* **La sección no se elige en formularios.** `courses.section` se deriva dentro de la transacción del alta a partir de los cursos hermanos del mismo `(school_year_id, academic_level_id)`:
  1. **Sin hermanos** → el curso nace `U` (Única).
  2. **Un único hermano `U`** → ese curso se renombra a `A` conservando su `id` (y por tanto matrículas, asignaciones y horarios) y el nuevo nace `B`.
  3. **Dos o más hermanos** → una `U` legada se normaliza a la primera letra libre y el nuevo curso toma la siguiente.
  4. **Sin letras libres** → `409 course_max_sections_reached`.
* **La `U` está reservada**: las secciones numeradas son `A`–`T` y `V`–`Z`; un grado admite como máximo 26 secciones contando la única.
* **Borrado:** si tras el soft-delete queda una sola sección activa del `(año, nivel)` y su letra no es `U`, se renumera a `U` en la misma transacción.
* **Concurrencia:** la numeración bloquea la fila del año escolar y luego los cursos hermanos (`FOR UPDATE`, orden fijo por `id`). `ux_courses_year_level_section_active` queda como red de seguridad.
* **`PATCH /courses/{id}`** solo edita `max_capacity`, `homeroom_teacher_id`, `assistant_teacher_id` y `substitute_teacher_id` (los tres docentes son tri-estado); la sección no es editable.
* **Equipo de aula y exclusividad:** Guía, Auxiliar, Suplente y Especialista son mutuamente excluyentes por docente en el mismo año escolar. Los tres cargos de aula se blindan con índices únicos parciales (`ux_courses_one_{homeroom,assistant,substitute}_per_year`); un conflicto responde `409 teacher_already_assigned_in_year`. Auxiliar y Suplente no generan `teacher_assignments` ni acceso a notas.
* **Herencia del pensum:** al crear una sección se copian `subject_id`, `weekly_hours` y `report_card_order` de la sección hermana con más materias activas del mismo año; si no hay fuente en el año, del curso del mismo `academic_level_id` en el año escolar inmediatamente anterior. En Preescolar/Primaria la auto-asignación del Docente de Aula cubre después las materias regulares heredadas; las especialidades quedan para asignación manual. No se copian asignaciones docentes.
* **Sin excepciones por curso:** el pensum se administra por materia y etapa. Se retiró `propagate_to_siblings`; `course-detail` es solo lectura y no permite agregar, editar ni quitar materias individuales. Las materias de una sección se heredan o se pueblan desde el catálogo al crear el curso.
* **Etapas de materia (`subjects.applies_to_preschool` / `applies_to_primary`):** el catálogo declara sus etapas en columnas; `code` es un mnemónico limpio sin sufijos. Al menos una etapa debe estar activa. El backfill de `m0004` derivó los flags de los antiguos sufijos `.PRE`/`.PRI`, marcó las globales sin token como ambas etapas y dejó las exclusivas `BAC*` inertes (`false/false`).
* **Validación y filtrado:** crear/editar materia exige al menos una etapa (`400 validation_error`); `GET /subjects?stage=preschool|primary` filtra en SQL por las columnas y `stage=high_school` responde `400 validation_error`. El filtro es una ayuda de UX: no bloquea asociar una materia fuera de alcance a un curso.

## 6. Etapa 9 — Alcance estricto de listados y ciclo de evaluación unificado

* **Alcance de `GET /courses` y `GET /enrollments`:** ambos endpoints extraen el
  `CurrentUser`. Si el rol es `teacher`, la paginación se restringe en SQL a
  `TeacherScope::visible_course_ids()`: cursos del equipo de aula (guía,
  auxiliar o suplente) y cursos donde el docente tiene asignación directa
  activa. Un `course_id` ajeno devuelve resultados vacíos, nunca datos de otro
  docente. Los roles `director`, `coordinator` y `administrative` no se
  recortan. La UI ya no filtra client-side estas listas.
* **Evaluaciones ya publicadas en un paso:** `POST
  /course-subjects/{id}/evaluations` admite `auto_publish: true` (`#[serde(default)]`:
  si se omite, se mantiene `draft` por compatibilidad). Con `true`, la
  evaluación nace `published` con `published_at = now` y admite notas de
  inmediato. El flujo docente se resuelve en la Planilla: crear indicador →
  cargar notas → consolidar lapso.
* **Edición y borrado:** una evaluación `published` puede editarse (título,
  descripción, fecha de entrega, asignación y peso, con las validaciones de
  régimen y lapso abierto). Los estados `closed` y `cancelled` son terminales y
  no se editan. El borrado (soft-delete) se permite en `draft` y en `published`
  **si y solo si** no existe ningún registro en `student_evaluation_grades`
  para esa evaluación; con notas responde `409 evaluation_has_grades` y la
  alternativa es cerrar o cancelar la evaluación. La integridad append-only de
  notas no cambia.
* **Cierre de lapso desde la Planilla:** el mismo endpoint
  `POST /course-subjects/{id}/terms/{term_id}/results/calculate` atiende el
  botón «Consolidar / Cerrar Lapso». Preescolar exige un resumen descriptivo por
  estudiante activo (modal en la Planilla); Primaria calcula la moda EBRA; el
  resultado se muestra en la columna «Definitiva del Lapso» al final de la
  grilla.
* **Calificaciones en dos ítems (ADR-0021):** el menú de oficina contiene solo
  «Auditoría de notas» (`/grading`) y «Boletines» (`/grading/report-card`).
  La Planilla es detalle de la auditoría con breadcrumb «Auditoría de notas ›
  Planilla» y botón «← Volver a Auditoría» exclusivo de roles globales.
  Las URLs `/grading/term-results*` y `/grading/annual-results*` redirigen a
  `/grading`; las vistas Angular se eliminaron. Los GET de resultados del
  backend se conservan como lecturas puras de Preescolar/Primaria.
* **Cierre anual:** se dispara al cerrar el año escolar (después de consolidar
  los lapsos abiertos, en la misma transacción) y se expone de forma idempotente
  en `POST /school-years/{id}/annual-results/calculate` para Dirección y
  Coordinación. El boletín usa el literal `A`–`E` de Primaria y el informe
  descriptivo de Preescolar; no hay reparación ni promedios `1–20`.
