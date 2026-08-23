# Mapa técnico de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha de creación | 2026-06-28 |
| Última revisión manual | 2026-07-06 |
| Audiencia | Desarrolladores y asistentes de IA |

## Alcance

Este documento permite localizar el código mantenido manualmente y entender
cómo se conectan sus piezas. Registra entradas, módulos, rutas, controladores,
servicios, repositorios, DTOs, infraestructura compartida y el frontend.

Quedan fuera del mapa las entidades, relaciones, esquema, migraciones,
restricciones de PostgreSQL, dependencias y versiones del stack. Esos temas
corresponden a los futuros `DATABASE.md`, `ENVIRONMENT.md` y a `AGENTS.md`.

## Estado general

| Área | Estado | Descripción |
|---|---|---|
| Backend | Implementado | Los seis módulos (`identity`, `academic_calendar`, `directory`, `enrollments`, `scheduling`, `grading`) exponen su router, con CRUD completo, paginación cursor-based y permisos RBAC. |
| Frontend | Iteración 19 de Fase 4 (cerrada ✅) | Aplicación Angular standalone. Iteración 1: columna vertebral de auth (SessionService, authInterceptor, authGuard, errorInterceptor con manejo 401), feature `identity` (login + setup + account) y shell role-aware con nav filtrada por permisos. Iteración 2: migración del stack Angular Material + SCSS a Tailwind CSS v4 + `src/styles.css` plano con `@theme` y tokens semánticos. Iteración 3: theme custom "Stellaria" + Hallmark landing `/dashboard`. Iteración 4: `directory` read-only MVP. Iteración 5: `academic-calendar` read-only MVP. Iteración 6: `academic-calendar` reglas VE. Iteración 7: `directory` write MVP (create/edit/delete/link/unlink) sobre 4 entidades. Iteración 11: `grading` read-only scope-aware (3 listas + 3 details, badge `via_homeroom_view` por fila y por detail). Iteración 12: `enrollment` read-only MVP (5 entidades) + `scheduling` read-only MVP (2 entidades) + filtro homeroom Teacher client-side. Iteraciones 14–17: cierre del write MVP (`directory` migrado a `<stl-wizard-form-dialog>`, `enrollment` +5 modales + 4 details, `scheduling` +2 modales + 2 details, `grading` +3 modales). Suite final: 52 archivos / 375 tests. |
| Integración frontend/backend | Parcial | `identity` consume `/auth/login` y `/auth/bootstrap`. CORS configurado en el backend. La fuente de verdad para URLs HTTP es `docs/reference/API.md`; las rutas del frontend deben derivarse de ahí, nunca de suposiciones sobre el nombre del módulo. |
| Rutas protegidas | Implementadas | `AuthUser` y `RequirePermission` autentican y autorizan los 73 endpoints de los seis módulos. |
| Versionado de API | Implementado | La API pública se sirve bajo `/api/v1`; `main.rs` es composition root. |

El servicio de identidad también accede directamente a persistencia para
realizar el bootstrap dentro de una sola transacción. Los datos involucrados no
se detallan aquí.

## Mapa del repositorio

| Ruta | Estado | Responsabilidad |
|---|---|---|
| [`backend/src/main.rs`](../../backend/src/main.rs) | Implementado | Arranque, composición manual del router y cierre ordenado. |
| [`backend/src/lib.rs`](../../backend/src/lib.rs) | Implementado | Expone los módulos públicos del backend. |
| [`backend/src/config/`](../../backend/src/config/) | Implementado | Carga y valida configuración de ejecución. |
| [`backend/src/core/`](../../backend/src/core/) | Implementado | Errores, estado, JWT, autenticación, autorización (RBAC) y health checks. |
| [`backend/src/modules/`](../../backend/src/modules/) | Parcial | Dominios organizados por controlador, servicio, repositorio y DTO. |
| [`backend/src/entities/`](../../backend/src/entities/) | Generado | Modelos SeaORM; fuera del alcance detallado del mapa. |
| [`backend/migration/`](../../backend/migration/) | Implementado | Evolución de la base de datos; fuera del alcance del mapa. |
| [`frontend/src/`](../../frontend/src/) | Iteración 19 de Fase 4 (cerrada ✅) | Entrada, componente, configuración, rutas, columna vertebral de auth, feature `identity` (migrada a Tailwind), shell role-aware (migrado a Tailwind + `@angular/cdk/menu`), `directory` write MVP (4 entidades con create/edit/delete/link/unlink sobre `<stl-wizard-form-dialog>` + `<stl-confirm-dialog>`), `academic-calendar` con reglas VE, `grading` write MVP scope-aware (3 listas + 3 details + 3 create modals con badge `via_homeroom_view`), `enrollment` write MVP (5 entidades con create/edit/delete, filtro homeroom Teacher client-side) y `scheduling` write MVP (2 entidades con create/edit/delete y mapeo de EXCLUDE GIST codes via `scheduleOverlapCopy()`). La feature `teacher` sigue como scaffolding. |
| [`docs/legacy/`](../legacy/) | Histórico | Documentos previos a la reorganización documental; ver `docs/legacy/README.md`. |
| [`docs/architecture/`](./) | En construcción | Documentación arquitectónica mantenida. |
| [`docs/decisions/`](../decisions/) | Vigente | ADR numerados; comienza con la estructura documental aceptada. |
| [`docs/SECURITY.md`](../SECURITY.md) | Vigente | Política pública de reporte de vulnerabilidades. |
| [`docs/security/`](../security/) | En construcción | Guías internas de seguridad y hardening. |
| [`docs/runbooks/`](../runbooks/) | Pendiente | Destino de guías operativas. |
| [`tools/`](../../tools/) | Reservado | Prompts y scripts auxiliares; actualmente contiene placeholders. |

## Backend

### Composición y configuración

Archivo: [`backend/src/main.rs`](../../backend/src/main.rs)

| Función | Responsabilidad |
|---|---|
| `main` | Carga `.env`, configura trazas, valida configuración, conecta dependencias, construye `AppState`, registra rutas y sirve HTTP. |
| `shutdown_signal` | Espera `Ctrl+C` o `SIGTERM` en Unix para iniciar el cierre ordenado. |

Las rutas se registran manualmente en `main`; los módulos no agregan routers
propios.

Archivo:
[`backend/src/config/environment.rs`](../../backend/src/config/environment.rs)

| Elemento | Responsabilidad |
|---|---|
| `AppConfig` | Conserva configuración del servidor, JWT y pool. |
| `AppConfig::from_env` | Lee variables, aplica valores predeterminados y valida invariantes. |
| `parse_env_or` | Convierte una variable al tipo esperado o devuelve su valor predeterminado. |

Archivo: [`backend/src/config/database.rs`](../../backend/src/config/database.rs)

| Función | Responsabilidad |
|---|---|
| `connect` | Compone el pool y abre la conexión almacenada en `AppState`. |

El detalle de persistencia se documentará en `DATABASE.md` y `ENVIRONMENT.md`.

### Infraestructura compartida

Archivo: [`backend/src/core/errors.rs`](../../backend/src/core/errors.rs)

| Elemento | Responsabilidad |
|---|---|
| `AppError` | Unifica errores de aplicación, validación, autorización, conflicto y persistencia. |
| `AppError::into_response` | Traduce cada variante a estado HTTP y cuerpo JSON con mensaje público constante; detalles internos van a logs. |
| `is_unique_violation` | Detecta SQLSTATE 23505 en un `DbErr`. |
| `is_exclusion_violation` | Detecta SQLSTATE 23P01 (GiST) en un `DbErr`. |
| `constraint_name` | Extrae el nombre de la constraint violada desde un `DbErr`. |

Archivo: [`backend/src/core/state.rs`](../../backend/src/core/state.rs)

| Elemento | Responsabilidad |
|---|---|
| `AppState` | Comparte conexión, claves JWT y configuración con Axum. |
| `JwtKeys::new` | Deriva las claves desde el secreto, emisor y audiencia. |
| `JwtKeys::encoding` | Expone la clave para firmar tokens. |
| `JwtKeys::decoding` | Expone la clave para validar tokens. |
| `JwtKeys::issuer` | Expone el emisor para validar `iss`. |
| `JwtKeys::audience` | Expone la audiencia para validar `aud`. |

Archivo: [`backend/src/core/jwt.rs`](../../backend/src/core/jwt.rs)

| Elemento | Responsabilidad |
|---|---|
| `Claims` | Representa sujeto, correo, rol, emisor, audiencia, emisión, nbf, expiración y jti. |
| `Claims::new` | Construye claims y calcula la expiración. |
| `Claims::user_id` | Convierte `sub` a UUID. |
| `encode_token` | Firma claims con HS256. |
| `decode_token` | Valida firma, algoritmo, claims requeridos (`exp`, `sub`, `iss`, `aud`, `nbf`), emisor y audiencia. |

Archivo:
[`backend/src/core/extraction.rs`](../../backend/src/core/extraction.rs)

| Elemento | Responsabilidad |
|---|---|
| `AuthUser` | Transporta UUID, correo y rol extraídos de un JWT. Lo complementa `TeacherScope` (extractor en `core/scope.rs`) que para `Role::Teacher` resuelve `employee_id` vía `find_employee_by_user_id` y computa el alcance (D5 base + D5-bis homeroom-view) sobre `Grade*` y `schedule_slots` según [ADR-0009](../decisions/0009-teacher-scope-model.md) + [ADR-0010](../decisions/0010-teacher-scope-revision.md). |
| `AuthUser::from_request_parts` | Extrae el Bearer token, lo valida y construye `AuthUser`. |

Archivo:
[`backend/src/core/authz.rs`](../../backend/src/core/authz.rs)

| Elemento | Responsabilidad |
|---|---|
| `Role` | Rol derivado de `employees.employee_type`; mapea a permisos. |
| `Permission` | Permisos de aplicación (`AcademicCalendar*`, `Person*`, `Employee*`, `Student*`, `Guardian*`, etc.). |
| `PermissionMarker` | Trait marcador para permisos concretos usados por `RequirePermission`. |
| `RequirePermission<P>` | Extractor que exige autenticación y permiso; rechaza con 403 si no corresponde. |

Archivo:
[`backend/src/core/health.rs`](../../backend/src/core/health.rs)

| Elemento | Responsabilidad |
|---|---|
| `healthz` | Liveness: responde 200 sin depender de la base de datos. |
| `readyz` | Readiness: responde 200 si la base de datos responde; 503 si no. |

### Módulos funcionales

La declaración central está en
[`backend/src/modules/mod.rs`](../../backend/src/modules/mod.rs).

| Módulo | Estado | Responsabilidad actual o prevista |
|---|---|---|
| `identity` | Implementado | Bootstrap, autenticación y CRUD administrativo de usuarios. |
| `academic_calendar` | Implementado | Años escolares, lapsos y niveles académicos. |
| `directory` | Implementado | Personas, empleados, estudiantes y representantes. |
| `enrollments` | Implementado | Subjects, courses, course_subjects, teacher_assignments y enrollments. |
| `scheduling` | Implementado | Classrooms y schedule_slots. |
| `grading` | Implementado | Evaluations, student_evaluation_grades y term_subject_results. Los read endpoints (`list_evaluations`, `get_evaluation`, `list_grades`, `get_grade`, `list_term_results`, `get_term_result`) extraen `TeacherScope` y aplican el filtro D4 + D5 + D5-bis cerrado en Iteración 10 (`base_course_subject_ids` para evaluations; `base ∪ homeroom_view` con check de enrollment-status para grades y term-results). Las respuestas exponen `via_homeroom_view: bool` (Iteración 11) para que el frontend pueda etiquetar explícitamente las notas/resultados visibles solo por homeroom-view. Iteración 22 extiende la superficie de escritura del docente (ADR-0011): `create_grade`, `supersede_grade`, `create_term_result` validan que el contenido de la nota coincida con `course_subjects.grading_scale` (`400 scale_mismatch`) y que `evaluation.status = 'published'` para docentes (`403 evaluation_not_published`; `403 forbidden_homeroom_only` si la materia sólo entra por homeroom-view). Nuevo endpoint `GET /gradebook?course_subject_id&term_id` devuelve `{ course_subject, term, evaluations, enrollments, grades, term_result }` en una sola carga. |

Los módulos implementados exponen `pub fn router() -> Router<AppState>` desde su
`mod.rs`. No queda ningún módulo como stub; la fase 3 cerró `grading` y los
tests de integración cubren los seis módulos.

### Identidad: rutas y DTOs

Archivo:
[`backend/src/modules/identity/controllers.rs`](../../backend/src/modules/identity/controllers.rs)

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/auth/bootstrap` | `bootstrap` | Pública (header `X-Bootstrap-Token` si `BOOTSTRAP_TOKEN` configurado) | Crea el primer usuario y responde `201`. |
| `POST /api/v1/auth/login` | `login` | Pública | Autentica y devuelve un JWT con rol. |

Archivo:
[`backend/src/modules/identity/dto.rs`](../../backend/src/modules/identity/dto.rs)

| Tipo | Dirección | Responsabilidad |
|---|---|---|
| `BootstrapRequest` | Entrada | Datos personales, laborales y credenciales iniciales. |
| `BootstrapResponse` | Salida | Identificadores creados y correo. |
| `LoginRequest` | Entrada | Correo y contraseña. |
| `LoginResponse` | Salida | Token, expiración, identidad básica y rol. |

Los campos y restricciones completos corresponden a `API.md`.

### Identidad: servicios

Archivo:
[`backend/src/modules/identity/services.rs`](../../backend/src/modules/identity/services.rs)

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `bootstrap_user` | Pública | Valida y crea el primer usuario y sus registros asociados en una transacción. |
| `login_user` | Pública | Verifica credenciales y estado activo; emite un JWT. |
| `dummy_hash` | Privada | Proporciona un hash constante para reducir diferencias temporales cuando no existe el usuario. |
| `insert_user_in_txn` | Privada | Inserta el usuario con conversiones explícitas de tipos PostgreSQL. |
| `validate_bootstrap_request` | Privada | Valida correo, contraseña, nombres y coherencia del documento. |
| `validate_login_request` | Privada | Valida los mínimos de la solicitud de acceso. |
| `parse_document_type` | Privada | Convierte `V`, `E` o `P` al tipo interno. |
| `parse_gender` | Privada | Convierte el género textual y aplica `unspecified` por defecto. |
| `hash_password` | Privada | Genera sal aleatoria y produce un hash Argon2. |
| `verify_password` | Privada | Verifica una contraseña contra un hash Argon2. |

### Identidad: repositorios

Archivo:
[`backend/src/modules/identity/repositories.rs`](../../backend/src/modules/identity/repositories.rs)

| Función | Responsabilidad |
|---|---|
| `find_user_by_email` | Busca un usuario por correo sin distinguir mayúsculas y minúsculas. |
| `find_user_with_role_by_email` | Busca el usuario con su `employee_type` (join `users → employees`) para derivar el rol. |
| `any_user_exists` | Comprueba si existe algún usuario usando la conexión normal. |
| `any_user_exists_in_txn` | Ejecuta la comprobación dentro de una transacción. |
| `email_taken_in_txn` | Comprueba dentro de una transacción si el correo ya está registrado. |

`any_user_exists` está disponible, pero el flujo actual utiliza la variante
transaccional.

### Calendario académico: rutas y DTOs

Reglas del sistema educativo venezolano aplicadas:
[`docs/decisions/0007-academic-calendar-venezuelan-rules.md`](../decisions/0007-academic-calendar-venezuelan-rules.md).

Archivo:
[`backend/src/modules/academic_calendar/controllers.rs`](../../backend/src/modules/academic_calendar/controllers.rs)

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/school-years` | `create_school_year` | `AcademicCalendarManage` | Crea un año escolar a partir de `year_start`. Auto-genera `code`/`name` y los 3 lapsos oficiales en la misma transacción. |
| `GET /api/v1/school-years` | `list_school_years` | `AcademicCalendarRead` | Lista años escolares con paginación cursor-based (`Page<SchoolYearResponse>`). |
| `GET /api/v1/school-years/{id}` | `get_school_year` | `AcademicCalendarRead` | Obtiene un año escolar por ID; 404 si no existe. |
| `PATCH /api/v1/school-years/{id}` | `update_school_year` | `AcademicCalendarManage` | Edita fechas, `is_current` y/o `is_archived`. |
| `POST /api/v1/school-years/{id}/terms` | `create_academic_term` | `AcademicCalendarManage` | Crea un lapse adicional dentro de un año (`term_number` 1–3). |
| `GET /api/v1/school-years/{id}/terms` | `list_academic_terms` | `AcademicCalendarRead` | Lista lapsos de un año con paginación cursor-based (`Page<AcademicTermResponse>`). |
| `GET /api/v1/school-years/{id}/terms/{termId}` | `get_academic_term` | `AcademicCalendarRead` | Obtiene un lapse por ID; 404 si no existe o no pertenece al año. |
| `PATCH /api/v1/school-years/{id}/terms/{termId}` | `update_academic_term` | `AcademicCalendarManage` | Edita fechas y flags de un lapse. |
| `POST /api/v1/academic-levels` | `create_academic_level` | `AcademicCalendarManage` | Crea un nivel académico (uso administrativo; el flujo normal no crea niveles — están sembrados canónicamente). |
| `GET /api/v1/academic-levels` | `list_academic_levels` | `AcademicCalendarRead` | Lista niveles académicos con paginación cursor-based (`Page<AcademicLevelResponse>`). |
| `GET /api/v1/academic-levels/{id}` | `get_academic_level` | `AcademicCalendarRead` | Obtiene un nivel académico por ID; 404 si no existe. |

Archivo:
[`backend/src/modules/academic_calendar/dto.rs`](../../backend/src/modules/academic_calendar/dto.rs)

| Tipo | Dirección | Responsabilidad |
|---|---|---|
| `CreateSchoolYearRequest` | Entrada | `year_start` + fechas opcionales + `override_is_current`. |
| `UpdateSchoolYearRequest` | Entrada | Fechas opcionales, `is_current` y `is_archived` opcionales. |
| `SchoolYearResponse` | Salida | Año escolar con estado actual y archivado. |
| `ListSchoolYearsQuery` | Entrada | `#[serde(flatten)] PaginationParams` para cursor-based. |
| `CreateAcademicTermRequest` | Entrada | Número (1–3), nombre opcional, fechas y banderas de apertura. |
| `UpdateAcademicTermRequest` | Entrada | Nombre, fechas y flags opcionales. |
| `AcademicTermResponse` | Salida | Lapso con `is_default` que marca los auto-creados. |
| `ListAcademicTermsQuery` | Entrada | `#[serde(flatten)] PaginationParams` para cursor-based. |
| `CreateAcademicLevelRequest` | Entrada | Número, nombre, etapa y escala de calificación. |
| `AcademicLevelResponse` | Salida | Nivel académico con `stage_order` y `is_active`. |
| `ListAcademicLevelsQuery` | Entrada | `#[serde(flatten)] PaginationParams` para cursor-based. |

### Calendario académico: servicios

Archivo:
[`backend/src/modules/academic_calendar/services.rs`](../../backend/src/modules/academic_calendar/services.rs)

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `default_lapso_dates` | Privada | Defaults oficiales VE (1 sep → 15 dic; 5 ene → 17 abr; 20 abr → 31 jul). |
| `create_school_year` | Pública | Valida `year_start`, genera `name`/`code`, decide `is_current` por override o fecha actual y auto-crea los 3 lapsos en la misma transacción. |
| `list_school_years` | Pública | Lista años con paginación cursor-based; retorna `Page<SchoolYearResponse>`. |
| `get_school_year` | Pública | Obtiene un año por ID; 404 si no existe. |
| `update_school_year` | Pública | Edita fechas y/o `is_current`/`is_archived`; usa transacción para desmarcar el vigente previo. |
| `create_academic_term` | Pública | Valida `term_number` 1–3, asigna nombre por defecto y traduce conflictos de solapamiento/unicidad. |
| `list_academic_terms` | Pública | Lista lapsos de un año con paginación cursor-based; 404 si el año no existe. |
| `get_academic_term` | Pública | Obtiene un lapse por ID; 404 si no pertenece al año. |
| `update_academic_term` | Pública | Edita fechas y flags de un lapse. |
| `create_academic_level` | Pública | Valida etapa y escala, asigna `stage_order` y traduce conflictos de `UNIQUE (stage, level_number)`. |
| `list_academic_levels` | Pública | Lista niveles con paginación cursor-based. |
| `get_academic_level` | Pública | Obtiene un nivel por ID; 404 si no existe. |
| `validate_school_year_request` | Privada | Valida `year_start` (2010–2100) y coherencia de fechas. |
| `validate_academic_term_request` | Privada | Valida `term_number` 1–3, fechas y longitud del nombre. |
| `parse_academic_stage` | Privada | Convierte texto a `AcademicStage` (preschool / primary / high_school). |
| `parse_grading_scale` | Privada | Convierte texto a `GradingScaleType` (3 valores canónicos). |
| `stage_order_for` | Privada | Devuelve el orden pedagógico de una etapa. |
| `default_lapso_name` | Privada | "Primer/Segundo/Tercer Lapso" según `term_number`. |
| `translate_school_year_db_err` | Privada | Traduce violaciones DB a `AppError::Conflict` con códigos estables. |
| `translate_academic_term_db_err` | Privada | Traduce violaciones DB a `AppError::Conflict` con códigos estables. |
| `translate_academic_level_db_err` | Privada | Traduce violaciones DB a `AppError::Conflict` con códigos estables. |

### Calendario académico: repositorios

Archivo:
[`backend/src/modules/academic_calendar/repositories.rs`](../../backend/src/modules/academic_calendar/repositories.rs)

| Función | Responsabilidad |
|---|---|
| `insert_school_year` | Inserta un año escolar. |
| `update_school_year` | Actualiza un año escolar (uso del PATCH). |
| `find_school_year_by_id` | Busca un año por id. |
| `find_current_school_year` | Busca el año marcado como actual. |
| `clear_current_school_year` | Desmarca el año actual previo (uso transaccional). |
| `list_school_years_paginated` | Lista años con paginación cursor-based `(created_at DESC, id DESC)`. |
| `insert_academic_term` | Inserta un lapse. |
| `update_academic_term` | Actualiza un lapse (uso del PATCH). |
| `find_academic_term_by_id` | Busca un lapse por id. |
| `list_terms_by_school_year_paginated` | Lista lapsos de un año con paginación cursor-based `(created_at DESC, id DESC)`. |
| `insert_academic_level` | Inserta un nivel académico. |
| `find_academic_level_by_id` | Busca un nivel académico por id. |
| `list_academic_levels_paginated` | Lista niveles con paginación cursor-based. |

Las funciones de inserción y búsqueda aceptan `impl ConnectionTrait` para operar
tanto con `DatabaseConnection` como con `DatabaseTransaction`.

### Directorio: rutas y DTOs

Archivo:
[`backend/src/modules/directory/controllers.rs`](../../backend/src/modules/directory/controllers.rs)

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/people` | `create_person` | `PersonManage` | Crea una persona sin perfil específico. |
| `GET /api/v1/people` | `list_people` | `PersonRead` | Lista personas activas con paginación cursor-based (`Page<PersonResponse>`). |
| `GET /api/v1/people/{id}` | `get_person` | `PersonRead` | Devuelve una persona activa por id. |
| `DELETE /api/v1/people/{id}` | `delete_person` | `PersonManage` | Borrado lógico de una persona. |
| `PATCH /api/v1/people/{id}` | `update_person` | `PersonManage` | Edita una persona. Todos los campos son opcionales (al menos uno requerido). Excluye `document_type`/`document_number` (iteración corta futura). Email vacío lo borra. |
| `POST /api/v1/employees` | `create_employee` | `EmployeeManage` | Crea persona + empleado. |
| `GET /api/v1/employees` | `list_employees` | `EmployeeRead` | Lista empleados activos con paginación cursor-based (`Page<EmployeeResponse>`), opcionalmente filtrados por `?employee_type=`. |
| `GET /api/v1/employees/{id}` | `get_employee` | `EmployeeRead` | Devuelve un empleado activo con su persona. |
| `DELETE /api/v1/employees/{id}` | `delete_employee` | `EmployeeManage` | Borrado lógico de un empleado. |
| `PATCH /api/v1/employees/{id}` | `update_employee` | `EmployeeManage` | Edita un empleado. Todos los campos son opcionales (al menos uno requerido). 409 `employee_code_taken` si choca con el código de otro empleado activo. |
| `POST /api/v1/students` | `create_student` | `StudentManage` | Crea persona + estudiante. |
| `GET /api/v1/students` | `list_students` | `StudentRead` | Lista estudiantes activos con paginación cursor-based (`Page<StudentResponse>`). |
| `GET /api/v1/students/{id}` | `get_student` | `StudentRead` | Devuelve un estudiante activo con su persona. |
| `DELETE /api/v1/students/{id}` | `delete_student` | `StudentManage` | Borrado lógico de un estudiante. |
| `PATCH /api/v1/students/{id}` | `update_student` | `StudentManage` | Edita un estudiante. Todos los campos son opcionales (al menos uno requerido). 409 `student_code_taken` si choca con el código de otro estudiante activo. |
| `POST /api/v1/guardians` | `create_guardian` | `GuardianManage` | Crea persona + representante. |
| `GET /api/v1/guardians` | `list_guardians` | `GuardianRead` | Lista representantes activos con paginación cursor-based (`Page<GuardianResponse>`). |
| `GET /api/v1/guardians/{id}` | `get_guardian` | `GuardianRead` | Devuelve un representante activo con su persona. |
| `DELETE /api/v1/guardians/{id}` | `delete_guardian` | `GuardianManage` | Borrado lógico de un representante. |
| `PATCH /api/v1/guardians/{id}` | `update_guardian` | `GuardianManage` | Edita un representante. El único campo editable es `occupation` (la persona asociada se edita vía `PATCH /people/{id}`). |
| `POST /api/v1/students/{id}/guardians` | `link_guardian` | `GuardianManage` | Asocia un representante existente a un estudiante. |
| `GET /api/v1/students/{id}/guardians` | `list_student_guardians` | `GuardianRead` | Lista los representantes vinculados a un estudiante con paginación cursor-based (`Page<StudentGuardianResponse>`). |
| `DELETE /api/v1/students/{student_id}/guardians/{guardian_id}` | `unlink_guardian` | `GuardianManage` | Elimina la relación estudiante-representante. |

El filtro `?employee_type=` de `GET /api/v1/employees` acepta `teacher`,
`administrative`, `director` y `coordinator` (definido en
`controllers.rs:55-58`). Los 5 listados del directorio aceptan los
parámetros de paginación `?cursor=` y `?limit=` (1..=100, default 20)
definidos en [`backend/src/core/pagination.rs`](../../backend/src/core/pagination.rs)
y devuelven la forma `Page<T> { items, next_cursor }`.

Archivo:
[`backend/src/modules/directory/dto.rs`](../../backend/src/modules/directory/dto.rs)

| Tipo | Dirección | Responsabilidad |
|---|---|---|
| `PersonInput` | Entrada | Campos comunes de persona (documento, nombre, apellido, email, etc.). |
| `CreateEmployeeRequest` | Entrada | Datos del empleado (código, tipo, etc.). |
| `CreateStudentRequest` | Entrada | Datos del estudiante (código, nivel, etc.). |
| `CreateGuardianRequest` | Entrada | Datos del representante (relación, etc.). |
| `LinkGuardianRequest` | Entrada | Asocia un representante a un estudiante. |
| `ListPeopleQuery` | Query | Embebe `PaginationParams` para `GET /api/v1/people`. |
| `ListEmployeesQuery` | Query | Embebe `PaginationParams` + `employee_type` para `GET /api/v1/employees`. |
| `ListStudentsQuery` | Query | Embebe `PaginationParams` para `GET /api/v1/students`. |
| `ListGuardiansQuery` | Query | Embebe `PaginationParams` para `GET /api/v1/guardians`. |
| `ListStudentGuardiansQuery` | Query | Embebe `PaginationParams` para `GET /api/v1/students/{id}/guardians`. |
| `PersonResponse` | Salida | Persona serializada. El campo `email` se devuelve como `None` por limitaciones de SeaORM con `citext`/`#[sea_orm(ignore)]`. |
| `EmployeeResponse` | Salida | Empleado con persona anidada. |
| `StudentResponse` | Salida | Estudiante con persona anidada. |
| `GuardianResponse` | Salida | Representante con persona anidada. |

### Directorio: servicios

Archivo:
[`backend/src/modules/directory/services.rs`](../../backend/src/modules/directory/services.rs)

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_person` | Pública | Crea persona validando duplicados de documento. |
| `list_people` | Pública | Lista personas no eliminadas lógicamente. |
| `get_person` | Pública | Devuelve una persona activa por id. |
| `delete_person` | Pública | Borrado lógico de persona por id. |
| `update_person` | Pública | Edita una persona; valida campos opcionales y delega email a `set_person_email` (citext) dentro de la misma transacción. |
| `create_employee` | Pública | Crea persona + empleado en transacción. |
| `list_employees` | Pública | Lista empleados activos con persona, filtrando opcionalmente por `employee_type`. |
| `get_employee` | Pública | Devuelve un empleado activo con su persona. |
| `delete_employee` | Pública | Borrado lógico de empleado por id. |
| `update_employee` | Pública | Edita un empleado; verifica `employee_code` contra UNIQUE antes de persistir (devuelve `employee_code_taken` si choca con otro activo). |
| `create_student` | Pública | Crea persona + estudiante en transacción. |
| `list_students` | Pública | Lista estudiantes activos con persona. |
| `get_student` | Pública | Devuelve un estudiante activo con su persona. |
| `delete_student` | Pública | Borrado lógico de estudiante por id. |
| `update_student` | Pública | Edita un estudiante; verifica `student_code` contra UNIQUE antes de persistir (devuelve `student_code_taken` si choca con otro activo). |
| `create_guardian` | Pública | Crea persona + representante en transacción. |
| `list_guardians` | Pública | Lista representantes activos con persona. |
| `get_guardian` | Pública | Devuelve un representante activo con su persona. |
| `delete_guardian` | Pública | Borrado lógico de representante por id. |
| `update_guardian` | Pública | Edita la `occupation` de un representante. |
| `link_guardian_to_student` | Pública | Asocia representante a estudiante validando duplicados y representante principal único. |
| `list_guardians_for_student` | Pública | Lista las relaciones estudiante-representante de un estudiante. |
| `unlink_guardian_from_student` | Pública | Elimina la relación estudiante-representante. |
| `resolve_or_create_person` | Privada | Resuelve `person_id` o crea una persona nueva dentro de una transacción. |
| `validate_person_input` | Privada | Valida documento, nombres, email y género. |
| `validate_employee_request` | Privada | Valida el DTO de creación de empleado. |
| `validate_student_request` | Privada | Valida el DTO de creación de estudiante. |
| `parse_document_type` | Privada | Convierte `"V"`, `"E"`, `"P"` al enum `DocumentType`. |
| `parse_gender` | Privada | Convierte el texto a `GenderType`; default `unspecified`. |
| `parse_employee_type` | Privada | Convierte el texto a `EmployeeType`. |
| `translate_person_db_err` | Privada | Traduce violaciones únicas a `person_document_taken`. |
| `translate_employee_db_err` | Privada | Traduce violaciones únicas a `employee_code_taken`. |
| `translate_student_db_err` | Privada | Traduce violaciones únicas a `student_code_taken`. |
| `translate_student_guardian_db_err` | Privada | Traduce violaciones únicas a `student_guardian_exists`. |
| `to_person_response` | Privada | Convierte `people::Model` a `PersonResponse`; el email queda `None` por ser `citext`/`#[sea_orm(ignore)]`. |
| `to_employee_response` | Privada | Compone `EmployeeResponse` con la persona anidada. |
| `to_student_response` | Privada | Compone `StudentResponse` con la persona anidada. |
| `to_guardian_response` | Privada | Compone `GuardianResponse` con la persona anidada. |
| `to_student_guardian_response` | Privada | Convierte `student_guardians::Model` a `StudentGuardianResponse`. |

### Directorio: repositorios

Archivo:
[`backend/src/modules/directory/repositories.rs`](../../backend/src/modules/directory/repositories.rs)

| Función | Responsabilidad |
|---|---|
| `insert_person` | Inserta persona. |
| `set_person_email` | Actualiza el email usando `Expr::cust_with_values("$1::citext", ...)` por ser `citext`/`#[sea_orm(ignore)]`. |
| `find_person_by_id` | Busca persona activa por id. |
| `list_people` | Lista personas no eliminadas lógicamente. |
| `soft_delete_person` | Borrado lógico de persona por id. |
| `update_person` | Actualiza una persona con un `ActiveModel` mutado por el servicio. |
| `count_people_by_document` | Cuenta personas activas con un par tipo/número de documento. |
| `insert_employee` | Inserta empleado. |
| `list_employees_with_person` | Lista empleados activos con persona usando `find_also_related`, opcionalmente filtrando por `employee_type`. |
| `find_employee_with_person_by_id` | Busca empleado activo con persona por id. |
| `soft_delete_employee` | Borrado lógico de empleado por id. |
| `update_employee` | Actualiza un empleado con un `ActiveModel` mutado por el servicio. |
| `count_employees_by_code` | Cuenta empleados activos con un código dado. |
| `insert_student` | Inserta estudiante. |
| `list_students_with_person` | Lista estudiantes activos con persona usando `find_also_related`. |
| `find_student_with_person_by_id` | Busca estudiante activo con persona por id. |
| `find_student_by_id` | Busca estudiante activo por id (sin persona). |
| `soft_delete_student` | Borrado lógico de estudiante por id. |
| `update_student` | Actualiza un estudiante con un `ActiveModel` mutado por el servicio. |
| `count_students_by_code` | Cuenta estudiantes activos con un código dado. |
| `insert_guardian` | Inserta representante. |
| `list_guardians_with_person` | Lista representantes activos con persona usando `find_also_related`. |
| `find_guardian_with_person_by_id` | Busca representante activo con persona por id. |
| `find_guardian_by_id` | Busca representante activo por id (sin persona). |
| `soft_delete_guardian` | Borrado lógico de representante por id. |
| `update_guardian` | Actualiza un representante con un `ActiveModel` mutado por el servicio. |
| `link_guardian` | Inserta relación `student_guardians`. |
| `list_guardians_for_student` | Lista las relaciones de un estudiante. |
| `unlink_guardian` | Elimina la relación estudiante-representante. |
| `count_primary_guardians_for_student` | Cuenta los representantes principales activos de un estudiante. |

Los repositorios usan exclusivamente SeaORM (`EntityTrait`, `QuerySelect`,
`find_also_related`, `update_many`, `delete_many`, `PaginatorTrait`, etc.). El
único `Expr::cust_with_values` es el cast a `citext` del email en
`set_person_email`, documentado en línea.

### Matrícula (enrollments): subjects — rutas y DTOs

Archivo:
[`backend/src/modules/enrollments/controllers.rs`](../../backend/src/modules/enrollments/controllers.rs)

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/subjects` | `create_subject` | `SubjectManage` | Crea una materia. |
| `GET /api/v1/subjects` | `list_subjects` | `SubjectRead` | Lista materias con paginación cursor y filtro `?is_specialty=`. |
| `GET /api/v1/subjects/{id}` | `get_subject` | `SubjectRead` | Devuelve una materia activa por id. |
| `DELETE /api/v1/subjects/{id}` | `delete_subject` | `SubjectManage` | Borrado lógico de una materia. |

Archivo:
[`backend/src/modules/enrollments/dto.rs`](../../backend/src/modules/enrollments/dto.rs)

| Tipo | Dirección | Responsabilidad |
|---|---|---|
| `CreateSubjectRequest` | Entrada | `code` opcional, `name`, `is_specialty`, `report_card_order`, `default_grading_scale`. |
| `SubjectResponse` | Salida | Materia con `id`, `code`, `name`, `is_specialty`, `report_card_order`, `default_grading_scale` (string), `created_at`, `updated_at`. |
| `ListSubjectsQuery` | Entrada | Embebe `PaginationParams` (`cursor`, `limit`) más `is_specialty`. |

Las respuestas paginadas usan `Page<T> { items, next_cursor }` definida en
[`backend/src/core/pagination.rs`](../../backend/src/core/pagination.rs). El cursor
es opaco (base64 URL-safe de `<RFC3339>|<uuid>`) y se consume con el mismo
`limit` que lo generó.

### Matrícula (enrollments): subjects — servicios

Archivo:
[`backend/src/modules/enrollments/services.rs`](../../backend/src/modules/enrollments/services.rs)

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_subject` | Pública | Valida, inserta y traduce conflictos únicos a `subject_code_taken` / `subject_name_taken`. |
| `list_subjects` | Pública | Lista paginada con cursor; solicita `limit + 1` y delega en `build_page`. |
| `get_subject` | Pública | Devuelve una materia activa por id; 404 si no existe. |
| `delete_subject` | Pública | Soft delete por id; 404 si ya estaba borrada. |
| `validate_subject_request` | Privada | Valida `name` 1–100 chars, `code` ≤ 30 chars, `report_card_order > 0`. |
| `parse_grading_scale` | Privada | Convierte `"quantitative_1_20"` / `"qualitative_letters_a_e"` / `"qualitative_descriptive_ebra"` al enum; default a `quantitative_1_20`. |
| `translate_subject_db_err` | Privada | Traduce `23505` con `ux_subjects_code_active` / `ux_subjects_name_active` a `AppError::Conflict`. |
| `to_subject_response` | Privada | Convierte `subjects::Model` a `SubjectResponse`. |

### Matrícula (enrollments): subjects — repositorios

Archivo:
[`backend/src/modules/enrollments/repositories.rs`](../../backend/src/modules/enrollments/repositories.rs)

| Función | Responsabilidad |
|---|---|
| `insert_subject` | Inserta una materia. |
| `find_subject_by_id` | Busca materia activa por id (filtra `deleted_at IS NULL`). |
| `list_subjects_paginated` | Lista materias activas con cursor `(created_at, id)`, filtro opcional `is_specialty`, orden DESC. |
| `soft_delete_subject` | Soft delete por id; devuelve `false` si no había fila activa. |

La paginación cursor usa
`Expr::cust_with_values("(subjects.created_at, subjects.id) < ($1::timestamptz, $2::uuid)", …)`
sobre las columnas `created_at` y `id`. El mismo helper se reutiliza en los
siguientes commits de Fase 1.

### Matrícula (enrollments): courses — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/courses` | `create_course` | `CourseManage` | Crea un curso (sección) para año y nivel. |
| `GET /api/v1/courses` | `list_courses` | `CourseRead` | Lista cursos con paginación cursor y filtros `?school_year_id=&academic_level_id=&homeroom_teacher_id=`. |
| `GET /api/v1/courses/{id}` | `get_course` | `CourseRead` | Devuelve un curso activo con `school_year` y `academic_level` anidados. |
| `DELETE /api/v1/courses/{id}` | `delete_course` | `CourseManage` | Borrado lógico. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateCourseRequest` | Entrada | `school_year_id`, `academic_level_id`, `section`, `homeroom_teacher_id?`, `max_capacity` (default 30). |
| `CourseResponse` | Salida | Curso con `school_year: SchoolYearSummary?` y `academic_level: AcademicLevelSummary?` anidados. |
| `SchoolYearSummary` | Salida | `id`, `code`, `name`. |
| `AcademicLevelSummary` | Salida | `id`, `level_number`, `name`. |
| `ListCoursesQuery` | Entrada | Embebe `PaginationParams` más `school_year_id?` y `academic_level_id?`. |

### Matrícula (enrollments): courses — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_course` | Pública | Valida, verifica existencia de `school_year` (no archivado), `academic_level` y `homeroom_teacher` (si se da), inserta y devuelve con relaciones cargadas. |
| `list_courses` | Pública | Lista paginada; carga `school_years` y `academic_levels` con dos queries batch para evitar N+1. |
| `get_course` | Pública | Devuelve un curso con relaciones cargadas. |
| `delete_course` | Pública | Soft delete; 404 si no existe. |
| `validate_course_request` | Privada | Valida `section` 1–10 chars y `max_capacity > 0`. |
| `translate_course_db_err` | Privada | Traduce `23505` con `ux_courses_year_level_section_active` a `AppError::Conflict`. |
| `to_course_response` | Privada | Compone `CourseResponse` con `school_year` y `academic_level` anidados. |

### Matrícula (enrollments): courses — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_course` | Inserta un curso. |
| `find_course_by_id` | Busca curso activo por id. |
| `find_school_year_active` | Busca año escolar no archivado. |
| `find_academic_level` | Busca nivel académico por id. |
| `find_employee_active` | Busca empleado activo por id. |
| `list_courses_paginated` | Lista cursos activos con cursor y filtros opcionales (`school_year_id`, `academic_level_id`, `homeroom_teacher_id`). |
| `list_school_years_by_ids` | Batch fetch de años escolares por id. |
| `list_academic_levels_by_ids` | Batch fetch de niveles académicos por id. |
| `soft_delete_course` | Soft delete de un curso. |

### Matrícula (enrollments): course_subjects — rutas y DTOs

Sub-recurso de `/courses/{id}/subjects`.

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/courses/{course_id}/subjects` | `create_course_subject` | `CourseSubjectManage` | Agrega una materia al curso. |
| `GET /api/v1/courses/{course_id}/subjects` | `list_course_subjects` | `CourseSubjectRead` | Lista materias del curso con paginación. |
| `DELETE /api/v1/courses/{course_id}/subjects/{subject_id}` | `delete_course_subject` | `CourseSubjectManage` | Borrado lógico. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateCourseSubjectRequest` | Entrada | `subject_id`, `grading_scale?`, `weekly_hours?`, `report_card_order?`. |
| `CourseSubjectResponse` | Salida | `id`, `course_id`, `subject_id`, `grading_scale` (string), `weekly_hours`, `report_card_order?`, `subject: SubjectSummary?`. |
| `SubjectSummary` | Salida | `id`, `code?`, `name`. |
| `ListCourseSubjectsQuery` | Entrada | Embebe `PaginationParams`. |

### Matrícula (enrollments): course_subjects — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_course_subject` | Pública | Valida, verifica curso y materia activos, inserta y traduce conflictos únicos. |
| `list_course_subjects` | Pública | Lista paginada; carga `subjects` con query batch para evitar N+1. |
| `delete_course_subject` | Pública | Soft delete; 404 si el par no existe. |
| `validate_course_subject_request` | Privada | Valida `weekly_hours >= 0` y `report_card_order > 0`. |
| `translate_course_subject_db_err` | Privada | Traduce `23505` con `ux_course_subjects_course_subject_active` a `AppError::Conflict`. |
| `to_course_subject_response` | Privada | Compone `CourseSubjectResponse` con `subject` anidado. |

### Matrícula (enrollments): course_subjects — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_course_subject` | Inserta un `course_subjects`. |
| `find_course_subject` | Busca `course_subject` activo por id. |
| `find_course_subject_by_pair` | Busca por `(course_id, subject_id)`. |
| `list_course_subjects_paginated` | Lista paginada por `course_id` con cursor. |
| `list_subjects_by_ids` | Batch fetch de materias por id. |
| `soft_delete_course_subject` | Soft delete por id. |

### Matrícula (enrollments): teacher_assignments — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/teacher-assignments` | `create_teacher_assignment` | `TeacherAssignmentManage` | Crea una asignación docente. |
| `GET /api/v1/teacher-assignments` | `list_teacher_assignments` | `TeacherAssignmentRead` | Lista con paginación y filtros `?course_subject_id=&employee_id=`. |
| `GET /api/v1/teacher-assignments/{id}` | `get_teacher_assignment` | `TeacherAssignmentRead` | Devuelve con `course_subject` y `employee` anidados. |
| `DELETE /api/v1/teacher-assignments/{id}` | `delete_teacher_assignment` | `TeacherAssignmentManage` | Borrado lógico. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateTeacherAssignmentRequest` | Entrada | `course_subject_id`, `employee_id`, `role?`, `status?`, `valid_from?`, `valid_until?`, `workload_percentage?`. |
| `TeacherAssignmentResponse` | Salida | Asignación con `role`/`status` como string, `workload_percentage` como string decimal, `course_subject: CourseSubjectSummary?` y `employee: EmployeeSummary?`. |
| `CourseSubjectSummary` | Salida | `id`, `course_id`, `subject_id`. |
| `EmployeeSummary` | Salida | `id`, `employee_code?`, `employee_type` (string). |
| `ListTeacherAssignmentsQuery` | Entrada | Embebe `PaginationParams` más `course_subject_id?` y `employee_id?`. |

### Matrícula (enrollments): teacher_assignments — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_teacher_assignment` | Pública | Valida enums, fechas y workload; verifica `course_subject` y `employee` activos; inserta; traduce `23505` con índices únicos. |
| `list_teacher_assignments` | Pública | Lista paginada; carga `course_subjects` y `employees` con queries batch. |
| `get_teacher_assignment` | Pública | Devuelve con relaciones. |
| `delete_teacher_assignment` | Pública | Soft delete. |
| `parse_teacher_role` / `parse_teacher_status` | Privada | Texto → enum; default a `primary` / `active`. |
| `parse_workload` | Privada | `f64` → `Decimal(5,2)`; valida rango. |
| `validate_teacher_assignment_dates` | Privada | `valid_until >= valid_from`. |
| `translate_teacher_assignment_db_err` | Privada | Mapea `ux_teacher_assignments_one_primary_active` y `ux_teacher_assignments_no_duplicate_active` a códigos estables. |
| `to_teacher_assignment_response` | Privada | Compone respuesta con relaciones. |

### Matrícula (enrollments): teacher_assignments — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_teacher_assignment` | Inserta una asignación. |
| `find_teacher_assignment` | Busca activa por id. |
| `list_teacher_assignments_paginated` | Lista con cursor y filtros. |
| `list_course_subjects_by_ids` | Batch fetch de course_subjects. |
| `list_employees_by_ids` | Batch fetch de empleados. |
| `soft_delete_teacher_assignment` | Soft delete por id. |

### Matrícula (enrollments): enrollments — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/enrollments` | `create_enrollment` | `EnrollmentManage` | Crea una matrícula anual activa. |
| `GET /api/v1/enrollments` | `list_enrollments` | `EnrollmentRead` | Lista con paginación y filtros. |
| `GET /api/v1/enrollments/{id}` | `get_enrollment` | `EnrollmentRead` | Devuelve con `student` y `course` anidados. |
| `PATCH /api/v1/enrollments/{id}` | `patch_enrollment` | `EnrollmentManage` | Cambia el estado (máquina de transiciones). |
| `DELETE /api/v1/enrollments/{id}` | `delete_enrollment` | `EnrollmentManage` | Borrado lógico; libera slots únicos parciales. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateEnrollmentRequest` | Entrada | `student_id`, `school_year_id`, `course_id`, `enrollment_date?`. |
| `UpdateEnrollmentStatusRequest` | Entrada | `status` (string), `withdrawal_date?`. |
| `EnrollmentResponse` | Salida | Matrícula con `status` como string, `enrollment_date`, `withdrawal_date?`, `student: EnrollmentStudentSummary?` y `course: EnrollmentCourseSummary?`. |
| `EnrollmentStudentSummary` | Salida | `id`, `student_code?`. |
| `EnrollmentCourseSummary` | Salida | `id`, `section`, `school_year_id`, `academic_level_id`. |
| `ListEnrollmentsQuery` | Entrada | Embebe `PaginationParams` más `student_id?`, `school_year_id?`, `course_id?`, `status?`. |

### Matrícula (enrollments): enrollments — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_enrollment` | Pública | Valida `student`, `(course, school_year)` y traduce `23505` con índices únicos parciales. |
| `list_enrollments` | Pública | Lista paginada con filtros; carga `students` y `courses` con queries batch. |
| `get_enrollment` | Pública | Devuelve con relaciones. |
| `patch_enrollment` | Pública | Valida transición de la máquina de estados y aplica el cambio. |
| `delete_enrollment` | Pública | Soft delete. |
| `parse_enrollment_status` | Privada | Texto → enum. |
| `is_terminal_status` | Privada | `withdrawn`, `transferred`, `graduated`, `cancelled` son terminales. |
| `validate_enrollment_transition` | Privada | Aplica la máquina de estados; rechaza origen terminal y valida `withdrawal_date`. |
| `translate_enrollment_db_err` | Privada | Mapea `ux_enrollments_one_current_per_student_year` y `ux_enrollments_student_course_active` a `enrollment_already_exists`. |
| `to_enrollment_response` | Privada | Compone la respuesta con `student` y `course` anidados. |

**Máquina de estados:**

- Origen `active` o `repeating` → cualquier destino.
- Origen terminal (`withdrawn`, `transferred`, `graduated`,
  `cancelled`) → rechazado con `409
  enrollment_invalid_status_transition`.
- Mismo estado → `400 validation_error`.
- `withdrawn` requiere `withdrawal_date ≥ enrollment_date`.

### Matrícula (enrollments): enrollments — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_enrollment` | Inserta una matrícula. |
| `find_enrollment_by_id` | Busca activa por id. |
| `find_student_active` | Busca estudiante activo. |
| `find_course_with_school_year` | Verifica la FK compuesta `(course_id, school_year_id)`. |
| `list_enrollments_paginated` | Lista con cursor y filtros. |
| `update_enrollment_status` | Cambia `status` y opcionalmente `withdrawal_date`. |
| `list_students_by_ids` | Batch fetch de estudiantes. |
| `list_courses_by_ids` | Batch fetch de cursos. |
| `soft_delete_enrollment` | Soft delete por id. |

### Scheduling: classrooms — rutas y DTOs

Archivo:
[`backend/src/modules/scheduling/controllers.rs`](../../backend/src/modules/scheduling/controllers.rs)

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/classrooms` | `create_classroom` | `ClassroomManage` | Crea un aula. |
| `GET /api/v1/classrooms` | `list_classrooms` | `ClassroomRead` | Lista aulas con paginación cursor. |
| `GET /api/v1/classrooms/{id}` | `get_classroom` | `ClassroomRead` | Devuelve un aula activa por id. |
| `DELETE /api/v1/classrooms/{id}` | `delete_classroom` | `ClassroomManage` | Borrado lógico. |

Archivo:
[`backend/src/modules/scheduling/dto.rs`](../../backend/src/modules/scheduling/dto.rs)

| Tipo | Dirección | Responsabilidad |
|---|---|---|
| `CreateClassroomRequest` | Entrada | `code` (1–30), `name?` (≤ 100), `capacity?` (> 0). |
| `ClassroomResponse` | Salida | `id`, `code`, `name?`, `capacity?`, `created_at`, `updated_at`. |
| `ListClassroomsQuery` | Entrada | Embebe `PaginationParams`. |

### Scheduling: classrooms — servicios

Archivo:
[`backend/src/modules/scheduling/services.rs`](../../backend/src/modules/scheduling/services.rs)

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_classroom` | Pública | Valida, inserta y traduce `classrooms_code_key` a `classroom_code_taken`. |
| `list_classrooms` | Pública | Lista paginada. |
| `get_classroom` | Pública | Devuelve por id; 404 si no existe. |
| `delete_classroom` | Pública | Soft delete; 404 si no existía. |
| `validate_classroom_request` | Privada | Valida `code` 1–30, `name` ≤ 100, `capacity > 0`. |
| `translate_classroom_db_err` | Privada | `23505` con `classrooms_code_key` → `AppError::Conflict`. |
| `to_classroom_response` | Privada | Convierte `classrooms::Model` a `ClassroomResponse`. |

### Scheduling: classrooms — repositorios

Archivo:
[`backend/src/modules/scheduling/repositories.rs`](../../backend/src/modules/scheduling/repositories.rs)

| Función | Responsabilidad |
|---|---|
| `insert_classroom` | Inserta un aula. |
| `find_classroom_by_id` | Busca activa por id. |
| `list_classrooms_paginated` | Lista con cursor `(created_at, id)`. |
| `soft_delete_classroom` | Soft delete por id. |

### Scheduling: schedule_slots — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/schedule-slots` | `create_schedule_slot` | `ScheduleManage` | Crea un bloque horario. |
| `GET /api/v1/schedule-slots` | `list_schedule_slots` | `ScheduleRead` | Lista con paginación y filtros. |
| `GET /api/v1/schedule-slots/{id}` | `get_schedule_slot` | `ScheduleRead` | Devuelve con seis relaciones anidadas. |
| `DELETE /api/v1/schedule-slots/{id}` | `delete_schedule_slot` | `ScheduleManage` | Soft delete. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateScheduleSlotRequest` | Entrada | `school_year_id`, `term_id?`, `course_id`, `course_subject_id`, `teacher_assignment_id`, `classroom_id?`, `day_of_week`, `starts_at`, `ends_at`. |
| `ScheduleSlotResponse` | Salida | Bloque con seis resúmenes anidados (school_year, term, course, course_subject, teacher_assignment, classroom). |

### Scheduling: schedule_slots — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_schedule_slot` | Pública | Valida `day_of_week ∈ [1,7]`, `ends_at > starts_at`, y verifica las cinco FKs (school_year, term, course, course_subject, teacher_assignment) y opcionalmente classroom. Deriva `teacher_employee_id` desde la asignación. Traduce violaciones de los tres `EXCLUDE USING gist` a códigos estables. |
| `list_schedule_slots` | Pública | Lista paginada con hasta seis filtros; carga las seis relaciones con queries batch. |
| `get_schedule_slot` | Pública | Devuelve con relaciones. |
| `delete_schedule_slot` | Pública | Soft delete. |
| `validate_schedule_slot_request` | Privada | Valida `day_of_week` y orden de tiempos. |
| `translate_schedule_slot_db_err` | Privada | Mapea SQLSTATE `23P01` con cada constraint a `schedule_course_overlap` / `schedule_teacher_overlap` / `schedule_classroom_overlap`. |
| `to_schedule_slot_response` | Privada | Compone la respuesta con los seis resúmenes. |

### Scheduling: schedule_slots — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_schedule_slot` | Inserta un bloque. |
| `find_schedule_slot_by_id` | Busca activo por id. |
| `find_school_year_active` | Busca año escolar no archivado. |
| `find_course_with_school_year` | Verifica la FK compuesta `(course_id, school_year_id)`. |
| `find_term_belonging_to_school_year` | Verifica la FK compuesta `(term_id, school_year_id)`. |
| `find_course_subject_in_course` | Verifica la FK compuesta `(course_subject_id, course_id)`. |
| `find_teacher_assignment` | Busca asignación activa por id. |
| `find_course_by_id` / `find_course_subject` | Cargas en `assemble_schedule_slot_response`. |
| `list_schedule_slots_paginated` | Lista con cursor y hasta seis filtros. |
| `list_school_years_by_ids` / `list_terms_by_ids` / `list_courses_by_ids` / `list_course_subjects_by_ids` / `list_teacher_assignments_by_ids` / `list_classrooms_by_ids` | Batch fetches para evitar N+1. |
| `soft_delete_schedule_slot` | Soft delete por id. |

### Grading: evaluations — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/evaluations` | `create_evaluation` | `EvaluationManage` | Crea una evaluación. |
| `GET /api/v1/evaluations` | `list_evaluations` | `EvaluationRead` | Lista con paginación y filtros. |
| `GET /api/v1/evaluations/{id}` | `get_evaluation` | `EvaluationRead` | Devuelve con `course_subject` y `term` anidados. |
| `DELETE /api/v1/evaluations/{id}` | `delete_evaluation` | `EvaluationManage` | Soft delete. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateEvaluationRequest` | Entrada | `course_subject_id`, `term_id`, `teacher_assignment_id?`, `evaluation_number`, `title`, `description?`, `weight_percentage?`, `due_on?`, `status?`. |
| `EvaluationResponse` | Salida | Con `status` (string), `weight_percentage?` (string), `course_subject: CourseSubjectEvalSummary?`, `term: TermEvalSummary?`. |
| `ListEvaluationsQuery` | Entrada | Embebe `PaginationParams` más `course_subject_id?`, `term_id?`, `status?`. |

### Grading: evaluations — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_evaluation` | Pública | Valida título, número, `weight_percentage`, FKs y suma de pesos (best-effort). Inserta. |
| `list_evaluations` | Pública | Lista paginada con filtros; carga `course_subjects` y `terms` con queries batch. |
| `get_evaluation` | Pública | Devuelve con relaciones. |
| `delete_evaluation` | Pública | Soft delete. |
| `validate_evaluation_request` / `parse_evaluation_status` / `parse_evaluation_weight` | Privada | Validaciones y parseo. |
| `translate_evaluation_db_err` | Privada | `23505` con `ux_evaluations_course_subject_term_number_active` → `evaluation_number_taken`. |
| `to_evaluation_response` | Privada | Compone la respuesta. |

**Validación de suma de pesos (best-effort):** `sum_active_weights` consulta
las evaluaciones activas del mismo `(course_subject_id, term_id)` y
rechaza con `400 validation_error` si la nueva suma supera 100. Sin
constraint declarativa (ver `docs/proposals/0002-grading-pre-work.md`).

### Grading: evaluations — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_evaluation` / `find_evaluation_by_id` | CRUD básico. |
| `find_course_subject_active` / `find_term_by_id` / `find_teacher_assignment_active` | Validaciones de FK. |
| `sum_active_weights` | Suma los `weight_percentage` activos para un par `(course_subject, term)`. Una sola query + agregación en memoria. |
| `list_evaluations_paginated` | Lista con cursor y filtros. |
| `list_course_subjects_by_ids` / `list_terms_by_ids` | Batch fetches para evitar N+1. |
| `soft_delete_evaluation` | Soft delete por id. |

### Grading: student_evaluation_grades — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/grades` | `create_grade` | `GradeManage` | Crea una nota activa. |
| `GET /api/v1/grades` | `list_grades` | `GradeRead` | Lista notas activas con paginación y filtros. |
| `GET /api/v1/grades/{id}` | `get_grade` | `GradeRead` | Devuelve con la evaluación anidada. |
| `PATCH /api/v1/grades/{id}` | `supersede_grade` | `GradeManage` | Corrección append-only: anula y crea nueva fila. |
| `DELETE /api/v1/grades/{id}` | `void_grade` | `GradeManage` | Anulación. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateGradeRequest` | Entrada | `enrollment_id`, `course_subject_id`, `evaluation_id`, `quantitative_grade?` o `qualitative_grade?` (exacto uno). |
| `SupersedeGradeRequest` | Entrada | Igual + `reason` obligatorio. |
| `GradeResponse` | Salida | Con `quantitative_grade?`/`qualitative_grade?` como string, `supersedes_grade_id?`, `evaluation: EvaluationSummaryForGrade?`. |
| `EvaluationSummaryForGrade` | Salida | `id`, `title`, `evaluation_number`. |
| `ListGradesQuery` | Entrada | Embebe `PaginationParams` más `enrollment_id?`, `evaluation_id?`, `course_subject_id?`. |
| `AuditEntry` | Helper | Estructura para insertar en `academic_audit_logs` dentro de la misma transacción. |

### Grading: student_evaluation_grades — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_grade` | Pública | Valida tipo de nota (cuantitativo o cualitativo, no ambos), FKs, e inserta. Emite `audit action="create"`. |
| `list_grades` | Pública | Lista paginada con hasta tres filtros; carga `evaluations` con query batch. |
| `get_grade` | Pública | Devuelve con la evaluación anidada. |
| `supersede_grade` | Pública | PATCH: dentro de una transacción, anula la nota vigente, crea la nueva con `supersedes_grade_id` y emite `audit action="supersede"` con `before_data` y `after_data`. |
| `void_grade_endpoint` | Pública | DELETE: dentro de una transacción, marca `voided_at`, `voided_by_employee_id`, `void_reason` y emite `audit action="void"`. |
| `parse_grade_value` / `parse_qualitative_grade` | Privada | Parseo y validación de rango. |
| `translate_grade_db_err` | Privada | `23505` con `ux_grades_current_per_enrollment_evaluation` → `grade_already_exists`. |
| `to_grade_response` / `grade_to_audit_json` | Privada | Conversión a respuesta y a JSON de auditoría. |

**Patrón append-only:** una corrección nunca modifica la fila vigente;
la nueva nota se enlaza por `supersedes_grade_id`. La regla de unicidad
parcial `ux_grades_current_per_enrollment_evaluation WHERE voided_at IS NULL`
permite crear la nueva fila con el mismo `(enrollment_id,
evaluation_id)` porque la anterior queda anulada dentro de la misma
transacción.

**Auditoría transaccional:** el servicio propaga `DatabaseTransaction`
hasta el repositorio de auditoría (`insert_audit_log`), garantizando
que un fallo de constraint entre la mutación y el insert de auditoría
hace rollback completo (no hay fila huérfana en `academic_audit_logs`
ni fila mutada sin su evento).

### Grading: student_evaluation_grades — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_grade` | Inserta una nota. |
| `find_grade_by_id` | Busca por id (incluso anuladas). |
| `find_active_grade_for_pair` | Busca la nota activa (no anulada) para `(enrollment, evaluation)`. |
| `find_enrollment_active` / `find_evaluation_by_id` / `find_employee_active` | Validaciones de FK. |
| `list_grades_paginated` | Lista con cursor y filtros. |
| `list_evaluations_by_ids` | Batch fetch de evaluaciones. |
| `void_grade` | Anula una nota. |
| `insert_audit_log` | Inserta en `academic_audit_logs` dentro de la transacción dada. |

### Grading: term_subject_results — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/term-results` | `create_term_result` | `GradeManage` | Crea un resultado de materia por lapso. |
| `GET /api/v1/term-results` | `list_term_results` | `GradeRead` | Lista resultados abiertos con paginación y filtros. |
| `GET /api/v1/term-results/{id}` | `get_term_result` | `GradeRead` | Devuelve con `enrollment`, `course_subject` y `term` anidados. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateTermResultRequest` | Entrada | `enrollment_id`, `course_subject_id`, `term_id`, `quantitative_final?` o `qualitative_final?`, `closed_by_employee_id?`. |
| `TermResultResponse` | Salida | Con `quantitative_final?`/`qualitative_final?` como string, `enrollment: EnrollmentSummaryForResult?`, `course_subject: CourseSubjectEvalSummary?`, `term: TermEvalSummary?`. |
| `EnrollmentSummaryForResult` | Salida | `id`, `student_id`. |
| `ListTermResultsQuery` | Entrada | Embebe `PaginationParams` más `enrollment_id?`, `course_subject_id?`, `term_id?`. |

### Grading: term_subject_results — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_term_result` | Pública | Valida tipo (cuantitativo o cualitativo, no ambos), FKs, e inserta. Emite `audit action="create"`. |
| `list_term_results` | Pública | Lista paginada con hasta tres filtros; carga `enrollments`, `course_subjects` y `terms` con queries batch. |
| `get_term_result` | Pública | Devuelve con las tres relaciones. |
| `translate_term_result_db_err` | Privada | `23505` con `ux_term_subject_results` → `term_result_already_exists`. |
| `to_term_result_response` / `term_result_to_audit_json` | Privada | Conversión a respuesta y a JSON de auditoría. |

### Grading: term_subject_results — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_term_result` | Inserta un resultado. |
| `find_term_result_by_id` | Busca por id. |
| `find_term_result_by_triple` | Verifica unicidad de `(enrollment_id, course_subject_id, term_id)`. |
| `list_term_results_paginated` | Lista con cursor y filtros. |
| `list_enrollments_by_ids` | Batch fetch de matrículas. |

### Auditoría académica (`academic_audit_logs`)

Tabla ya existente en el esquema inicial; los servicios de `grading`
y `identity` la alimentan con `entity_table` ∈ {`evaluation`,
`student_evaluation_grade`, `term_subject_result`, `user`} y `action` ∈
{`create`, `update`, `soft_delete`, `supersede`, `void`, `block`,
`password_reset`}. Inserción transaccional propagando
`DatabaseTransaction` desde el servicio hasta el repositorio
`insert_audit_log` (definido en [`core/audit.rs`](../../backend/src/core/audit.rs)).
Decisión de diseño para `grading` en
[`docs/proposals/0002-grading-pre-work.md`](../proposals/0002-grading-pre-work.md).
Decisión para `user` (extender la misma tabla vs. `security_audit_logs`
separada) queda pendiente para Fase 5.

### Identity: users — rutas y DTOs

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /api/v1/users` | `create_user` | `UserManage` | Crea un usuario para un empleado existente. |
| `GET /api/v1/users` | `list_users` | `UserRead` | Lista con paginación y filtros. |
| `GET /api/v1/users/{id}` | `get_user` | `UserRead` | Devuelve con `employee` anidado. |
| `PATCH /api/v1/users/{id}` | `update_user` | `UserManage` | Cambia `email` y/o `status`. |
| `DELETE /api/v1/users/{id}` | `delete_user` | `UserManage` | Soft delete: `status = 'blocked'`. |
| `POST /api/v1/users/{id}/password` | `admin_reset_password` | `UserManage` | Reset de contraseña con auditoría. |

| Tipo DTO | Dirección | Responsabilidad |
|---|---|---|
| `CreateUserRequest` | Entrada | `employee_id`, `email`, `password`, `status?`. |
| `UpdateUserRequest` | Entrada | `email?` y/o `status?` (al menos uno). |
| `AdminResetPasswordRequest` | Entrada | `new_password`. |
| `UserResponse` | Salida | Con `status` como string, `employee: UserEmployeeSummary?`. |
| `ListUsersQuery` | Entrada | Embebe `PaginationParams` más `status?`, `email?`, `employee_id?`. |

### Identity: users — servicios

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `create_user` | Pública | Valida email y contraseña, valida `employee_id` activo, inserta con `citext` para email, emite `audit action="create"`. |
| `list_users` | Pública | Lista paginada con hasta tres filtros; carga `employees` con query batch. |
| `get_user` | Pública | Devuelve con `employee` anidado. |
| `update_user` | Pública | PATCH: dentro de una transacción, actualiza `email` o `status` y emite `audit action="update"` con `before_data` y `after_data`. |
| `delete_user` | Pública | Soft block: dentro de una transacción, marca `status = blocked` y emite `audit action="block"`. Impide auto-bloqueo del director. |
| `admin_reset_password` | Pública | Reset: dentro de una transacción, actualiza `password_hash` y emite `audit action="password_reset"`. |

### Identity: users — repositorios

| Función | Responsabilidad |
|---|---|
| `insert_user_with_password` | Inserta con `citext` para email. Reutilizada por `bootstrap_user` y `create_user`. |
| `find_user_by_id` | Busca por id. |
| `email_taken_excluding` | Verifica unicidad de email excluyendo un id (para PATCH). |
| `find_employee_active` | Valida FK. |
| `list_users_paginated` | Lista con cursor y filtros. |
| `list_employees_by_ids` | Batch fetch. |
| `update_user_email` / `update_user_status` / `update_user_password` | Updates transaccionales. |

## Frontend

> Nombre del paquete npm y del proyecto Angular: `stellaria-web` (carpeta
> local `frontend/`). Angular CLI 22 con componentes standalone, lazy
> loading por dominio y `provideHttpClient` + interceptores funcionales.
> El frontend consume el backend en `http://localhost:3000` (dev) o
> `/api/v1` (prod) sin proxy de desarrollo; CORS está configurado en
> backend (`CORS_ALLOWED_ORIGINS`).

### Composición raíz

| Archivo | Responsabilidad |
|---|---|
| [`frontend/src/main.ts`](../../frontend/src/main.ts) | `bootstrapApplication` con `appConfig`. |
| [`appConfig`](../../frontend/src/app/app.config.ts) | Providers: router, `provideHttpClient(withInterceptors([baseUrl, auth, error]))`, manejo global de errores. Angular Animations se retiró en Iteración 2 al migrar de Angular Material a Tailwind v4. |
| [`routes`](../../frontend/src/app/app.routes.ts) | Lazy children: `ShellComponent` con router-outlet + 7 `loadChildren` (`dashboard`, `identity`, `teacher`, `academic-calendar`, `directory`, `enrollment`, `scheduling`, `grading`). Wildcard `**` resuelve via `wildcardRedirectGuard` a `/dashboard` si hay sesión o `/identity/login` si no. |
| [`App`](../../frontend/src/app/app.ts) | Componente standalone raíz con `<router-outlet />`. |
| [`index.html`](../../frontend/src/index.html) | Shell HTML. Incluye `<meta name="color-scheme" content="light dark">` para que el navegador pinte el canvas en el tema correcto antes de cargar CSS. |
| [`styles.css`](../../frontend/src/styles.css) | Estilos globales (entry point único). `@import "tailwindcss"` + `@theme` con la paleta literal (brand/neutral/status) en `oklch` y `@layer base` con los tokens semánticos (`--color-text`, `--color-surface`, `--color-accent`, etc.) y override automático `@media (prefers-color-scheme: dark)`. |

### `core/` — infraestructura de presentación (sin reglas de dominio)

| Carpeta / archivo | Responsabilidad |
|---|---|
| `core/auth/permissions.ts` | Espejo de `core/authz.rs` del backend. Tipos `Role` (`director`, `coordinator`, `administrative`, `teacher`) y `Permission` (30 marcadores). Función pura `roleHasPermission(role, perm)` que replica `Role::has_permission` del backend. La autoridad sigue siendo el servidor. |
| `core/auth/auth.guard.ts` | `CanActivateFn` (`authGuard`) que redirige a `/identity/login?returnUrl=…` si no hay sesión. NO es frontera de seguridad. |
| `core/auth/wildcard-redirect.guard.ts` | `CanActivateFn` (`wildcardRedirectGuard`) que resuelve rutas desconocidas: logueado → `/dashboard`, no logueado → `/identity/login`. Evita bucles con un usuario autenticado que escribe una URL mal. |
| `core/auth/role.guard.ts` | `CanActivateFn` (`roleGuard`) para RBAC de UI. Stub por ahora (devuelve `true`); se cablea con `permissions.ts` cuando aparezca la primera feature con sub-rutas por rol. |
| `core/auth/auth.interceptor.ts` | `HttpInterceptorFn` que añade `Authorization: Bearer <token>` cuando `SessionService` tiene token. |
| `core/session/session.service.ts` | `SessionService` (`@Service()`) — token, identidad y expiración en memoria (signals). `start(response)` y `clear()`. Computed `isLoggedIn` y `role`. `hasPermission(perm)` y `hasAnyPermission(perms)` derivados del rol y de `permissions.ts`. Sin persistencia: cerrar tab descarta la sesión. |
| `core/http/base-url.interceptor.ts` | Prefija `environment.apiBaseUrl` a las requests relativas; respeta URLs absolutas. |
| `core/http/error.interceptor.ts` | Mapea el body del backend a `AppError` (`{ error, message }`). En 401, fuera de `/auth/login` y `/auth/bootstrap`, limpia la sesión y redirige a `/identity/login?returnUrl=…`. |
| `core/errors/app-error.ts` | Interfaz `AppError` espejo del contrato de error del backend. |

### `layout/`

| Archivo | Responsabilidad |
|---|---|
| `layout/shell/shell.component.ts` | `ShellComponent` standalone. Header sticky con Tailwind utilities que renderiza el wordmark SVG (compartido desde `shared/wordmark`), la nav filtrada por permisos (`computed(() => NAV_ITEMS.filter(...))` a partir de `SessionService.hasAnyPermission`) y un avatar pill (compartido desde `shared/avatar-pill`) con menú de usuario (`Mi cuenta` / `Cerrar sesión`) implementado con `@angular/cdk/menu`. Iconos con Material Symbols Outlined vía `<span class="material-symbols-outlined">`. `<router-outlet />` en `<main>`. Layout responsivo: en desktop (md+) la nav es horizontal; en mobile se reemplaza por un botón hamburguesa que abre un `stl-bottom-sheet` con los items en vertical. El menú CdkMenu solo muestra el rol (sin email redundante). |

### `shared/` — componentes dumb reutilizados entre features

Creada en Iteración 3 cuando apareció el primer caso real de reuso
(`ComingSoonComponent` se usa por las 6 features placeholder). Antes
AGENTS.md la diferia; ahora la convención es: si un componente se usa
en dos o más features, sube aquí.

| Carpeta / archivo | Responsabilidad |
|---|---|
| `shared/wordmark/wordmark.component.{ts,html,scss}` | `WordmarkComponent` (`stl-wordmark`). Isotipo SVG inline de constelación (5 puntos conectados) + wordmark. Tamaños `sm` (header, 28px) y `lg` (hero, 96px). Mismo lockup en ambos: "Stellaria Academy" con texto uniforme, color solo del icono en `--color-accent`. Tier A CSS art, sin assets externos. |
| `shared/avatar-pill/avatar-pill.component.{ts,html,scss}` | `AvatarPillComponent` (`stl-avatar-pill`). Iniciales derivadas del email y fondo derivado de un hash determinista sobre una paleta cerrada de 4 tonos brand, todos con contraste WCAG AA (≥4.5:1). Tooltip al hover centrado bajo el avatar con tiempo relativo (formato `en X min`, `en X h Y min`, `mañana HH:MM`); atributo `title` HTML con la fecha absoluta completa. |
| `shared/password-input/password-input.component.{ts,html,scss}` | `PasswordInputComponent` (`stl-password-input`). Implementa `ControlValueAccessor` para enchufarse en formularios reactivos via `formControlName`. Botón de revelado (icono ojo). |
| `shared/coming-soon/coming-soon.component.{ts,html,scss}` | `ComingSoonComponent` (`stl-coming-soon`). Estado vacío compartido por las features restantes en scaffolding (`teacher` — sin feature implementado, sigue como `home` placeholder). Recibe `@Input() featureName`, `featureDescription`, `icon`. Incluye badge `Próximamente` en `--color-accent-warm` y enlace de vuelta a `/dashboard`. |
| `shared/select/select.component.{ts,html,scss}` | `SelectComponent` (`stl-select`). `ControlValueAccessor` para `<select>` nativos reutilizable. Estados `default` / `focus` / `error` / `disabled` / `required` con `[invalid]` y `[touched]` explícitos. Usado por todos los modales de creación y edición de los 6 features implementados. |
| `shared/date-input/date-input.component.{ts,html,scss}` | `DateInputComponent` (`stl-date-input`). `ControlValueAccessor` con calendario popover custom (drill-down days → months → years, locale es-VE, ISO `YYYY-MM-DD` ↔ display `DD/MM/AAAA`, teclado completo, min/max). Reemplaza el `<input type='date'>` nativo. |
| `shared/form-dialog/form-dialog.component.{ts,html,scss}` | `FormDialogComponent` (`stl-form-dialog`). Wrapper signal-based de `<dialog>` con `open/formId/submitting/errorMessage` inputs y `openChange/cancel` outputs. Footer override via `[customFooter]: TemplateRef<unknown> \| null` (sustituye a la antigua proyección `[stlDialogFooter]` que tenía bug en `contentChildren`). Animación de entrada/salida, banner de error en header, scroll interno solo en body, mobile bottom-sheet a < 640px. |
| `shared/wizard-steps/wizard-steps.component.{ts,html,scss}` | `WizardStepsComponent` (`stl-wizard-steps`). Stepper dumb con círculos numerados + labels + conector `-`. Inputs `steps` + `currentIndex`. El paso activo tiene `bg-(--color-accent)` y `aria-current="step"`. |
| `shared/wizard-form-dialog/wizard-form-dialog.component.{ts,html,scss}` | `WizardFormDialogComponent` (`stl-wizard-form-dialog`). Wrapper sobre `<stl-form-dialog>` para wizards de 2-3 pasos. Combina `<stl-wizard-steps>` como stepper al tope + footer propio con navegación Atrás / Cancelar / Siguiente\|Crear (pasado al form-dialog via `[customFooter]`). El consumer sigue siendo dueño del FormGroup y la validación per-step; el dialog emite `next` / `previous` / `submit` / `cancel` / `openChange`. Usado por los 4 create forms de `directory` + 5 de `enrollment` + 3 de `grading` + 1 de `scheduling` (schedule-slots). |
| `shared/text-input/text-input.component.{ts,html,scss}` | `TextInputComponent` (`stl-text-input`). Input base reutilizable. Implementa `ControlValueAccessor` para enchufarse en formularios reactivos via `formControlName` o `[formControl]`. Cubre estados visuales `default` / `focus` / `error` / `disabled` / `required`. Acepta `[invalid]` y `[touched]` como inputs explícitos (el padre tiene acceso al FormControl y evita el ciclo de inyección `ControlValueAccessor <-> NgControl`). A11y automática: `aria-describedby` cuando hay helper text, `aria-invalid` cuando `invalid && touched`. Aparece 4 veces en los listados de `directory` (búsqueda). |
| `shared/bottom-sheet/bottom-sheet.component.{ts,html,scss}` | `BottomSheetComponent` (`stl-bottom-sheet`). Panel deslizante desde abajo con backdrop semitransparente. Recibe `[open]` y emite `(closed)`. Animaciones fadeIn/slideUp en CSS. Usado por el shell para la nav mobile. Reutilizable para futuros menús mobile (filtros, command palette). |

### `features/<domain>/` — una carpeta por dominio backend

Cada dominio expone su propio `Routes` y se carga en lazy. La
estructura sigue los principios **LIFT** (Locate, Identify, Flat,
T-DRY) de John Papa: una carpeta por dominio, contenido plano, sin
subcarpetas por tipo (`pages/`, `components/`, `service/`). Las
subcarpetas se crean solo cuando el feature crece más allá de ~7
archivos, según la regla "flat as long as we can" de Papa.

Reglas de crecimiento (LIFT):

- **Sub-componentes del dominio** van como `features/<domain>/<sub-name>/<sub-name>.component.{ts,html,scss}` (carpeta por sub-componente, no `components/`).
- **Más páginas** siguen el mismo patrón (`<page-name>/<page-name>.component.*`).
- **DTOs/tipos del dominio** van en `features/<domain>/<domain>.types.ts` (un solo archivo plano) hasta que crezca a +7 tipos, momento en que se crea `features/<domain>/models/`.
- **Código reutilizado entre features** sube a `core/` (infra singleton) o `shared/` (componentes dumb); `shared/` no se crea hasta que exista el primer caso real.

Dominios activos: `identity`, `teacher`, `academic-calendar`, `directory`,
`enrollment`, `scheduling`, `grading`. El nombre de carpeta y de path
Angular es singular; la URL del backend (`/api/v1/<recurso>`) puede ir
en plural según el recurso (ver [`API.md`](../reference/API.md)). El
service de cada dominio mapea internamente al path plural del backend
cuando difiera (p. ej. `TeacherService` apunta a `/api/v1/teachers`,
filtro `?employee_type=teacher`).

**Regla de URL (crítica):** antes de escribir cualquier URL en un servicio Angular, verificar la ruta contra [`API.md`](../reference/API.md) Y contra el `router()` real del backend (`backend/src/modules/<domain>/mod.rs`). **El nombre del módulo en la carpeta no implica un prefijo en la URL.** El único contrato son las rutas definidas en `mod.rs`. Ver [`debt/0002-url-mismatch-frontend-backend-academic-calendar.md`](../debt/0002-url-mismatch-frontend-backend-academic-calendar.md) para el historial completo.

#### `features/identity/` — implementada (login + setup + account protegido)

| Archivo | Responsabilidad |
|---|---|
| `identity.routes.ts` | `path: 'account'` → `AccountComponent` con `canActivate: [authGuard]`. `path: 'login'` y `path: 'setup'` públicos. Wildcard `**` redirige a `login`. |
| `identity.service.ts` | `IdentityService` (`@Service()`) con `bootstrap(req)` y `login(req)` contra `POST /auth/bootstrap` y `POST /auth/login`. |
| `identity.types.ts` | DTOs espejo de `backend/src/modules/identity/dto.rs`: `BootstrapRequest`, `BootstrapResponse`, `LoginRequest`, `LoginResponse`. |
| `account/account.component.{ts,html,scss}` | `AccountComponent` (`stl-identity-account`). Página "Mi cuenta": identidad actual, rol (badge en `--color-accent-warm-soft`), expiración de sesión. Aquí vivirá el CRUD de usuarios en iteraciones futuras. |
| `login/login.component.{ts,html,scss}` | `LoginComponent` (`stl-identity-login`). Formulario reactivo (email + contraseña) con clases Tailwind, `<select>` nativos y `<stl-password-input>` con toggle de revelado. Hero con `<stl-wordmark size="lg">` y tagline "Gestión escolar sin fricción". Al éxito, llama `session.start(response)` y navega al `returnUrl` o `/dashboard`. Si ya hay sesión, redirige al `returnUrl`. |
| `setup/setup.component.{ts,html,scss}` | `SetupComponent` (`stl-identity-setup`). Wizard de 3 pasos para la configuración inicial (crea el primer Director): (1) Identidad: nombres, apellidos, documento (tipo + número como par, con validator cruzado), género; (2) Contacto: cargo, teléfono, dirección; (3) Cuenta: email, contraseña (8–128 chars), token opcional. Stepper arriba con `aria-current="step"`. Validación por step: solo se avanza si los required del actual son válidos. Campos opcionales llevan sufijo `(opcional)` en su label. Al éxito, redirige a `/identity/login?bootstrapped=1`. Si ya hay sesión, redirige a `/dashboard`. |

#### `features/dashboard/` — landing post-login

| Archivo | Responsabilidad |
|---|---|
| `dashboard.routes.ts` | `path: ''` → `HomeComponent` con `canActivate: [authGuard]`. |
| `home/home.component.{ts,html,scss}` | `DashboardHomeComponent` (`stl-dashboard-home`). Saludo personalizado (derivado del local-part del email), h1 "Tu espacio de trabajo" en `font-display text-4xl md:text-5xl`, y una rejilla de 7 accesos directos (los 6 módulos de dominio + "Mi cuenta"). Cada tarjeta se filtra con `SessionService.hasAnyPermission`; los usuarios ven solo los módulos de su rol. Hover simplificado: solo el borde cambia a `--color-accent` (sin shadow ni cambio de color del icono). |

#### Resto de features — scaffolding

Plantilla por dominio (estado actual, un solo placeholder):

| Archivo / carpeta | Responsabilidad |
|---|---|
| `features/<domain>/<domain>.routes.ts` | `default export` de `Routes` con `loadComponent` al `HomeComponent`. |
| `features/<domain>/<domain>.service.ts` | Cliente HTTP del dominio (`<Domain>Service`). Stub; un método por endpoint cuando se implemente. |
| `features/<domain>/home/home.component.ts` | `HomeComponent` (`stl-<domain>-home`) que renderiza `<stl-coming-soon>` con copy e icono del dominio. Sin HTML/SCSS propios: el componente se declara con un template inline. |

> **Iteraciones 11–17**: `grading` (Iter 11), `enrollment` (Iter 12 +
> 15) y `scheduling` (Iter 12 + 16) salieron de scaffolding en sus
> respectivas iteraciones y se documentan en sus sub-secciones. Solo
> `teacher` sigue como scaffolding.

#### `features/directory/` — implementada (write MVP, Iteración 7)

Feature cerrada en Iteración 7: read-only MVP (Iter 4) + flujos de
escritura (create / edit / delete / link / unlink). Decisiones de
alcance y contratos PATCH en
[`docs/reference/API.md`](../reference/API.md) y
[`docs/decisions/0008-account-model-students-guardians.md`](../decisions/0008-account-model-students-guardians.md).

| Archivo / carpeta | Responsabilidad |
|---|---|
| `directory.routes.ts` | `default export` de `Routes` con `canActivate: [authGuard]` en la raíz y 9 rutas hijas: `''` (home), `people` + `people/:id`, `employees` + `employees/:id`, `students` + `students/:id`, `guardians` + `guardians/:id`. |
| `directory.types.ts` | DTOs espejo de `backend/src/modules/directory/dto.rs`: `PersonInput`, `PersonResponse`, `Create*Request`, `*Response`, `Update*Request`, `LinkGuardianRequest`, `StudentGuardianResponse` y los params de paginación cursor-based. `Page<T>` declarado localmente (mismo shape que `core::pagination::Page` en backend). |
| `directory.service.ts` | `DirectoryService` (`@Service()`) con 21 métodos HTTP (5 listados paginados con cursor, 4 creates, 4 updates, 4 soft-deletes, 4 gets, 1 link, 1 unlink, 1 nested list). El query string se construye omitiendo claves vacías o `undefined` (`buildParams` privado). |
| `directory.service.spec.ts` | Spec con `HttpTestingController` cubriendo los 21 endpoints + el helper de params. |
| `home/home.component.{ts,html,scss}` | `HomeComponent` (`stl-directory-home`). Landing con macroestructura Ecosystem Index: 4 superficies de descubrimiento (Personas / Empleados / Estudiantes / Representantes) cada una con icono Material Symbols, copy honesto (sin métricas inventadas) y `routerLink` a su listado. Header con banda tintada en `--color-accent-warm-soft`. |
| `<entity>/list/<entity>-list.component.{ts,html,scss}` | Listado paginado de la entidad con cabecera `+ Crear <entidad>` que abre `<stl-form-dialog>` (creación inline con FormGroup reactivo). Carga la primera página en el constructor, soporta `Load more` con cursor, filtra client-side por `<stl-text-input>`. Sub-nav de 4 tabs con la activa en warm-amber. |
| `<entity>/detail/<entity>-detail.component.{ts,html,scss}` | Vista de lectura con cabecera de acciones: `Editar` (PATCH vía `<stl-form-dialog>` con form prefillado) y `Eliminar` (`<stl-confirm-dialog>` `confirmTone='danger'` → soft-delete + navegación al listado). Recibe `id` por signal input (`input<string>`); el `effect` interno recarga al cambiar `id`. `StudentDetailComponent` añade gestión de representantes vinculados (Vincular + lista con botón unlink). El campo `email` se muestra como `no disponible` (el backend siempre devuelve `null` por `citext`/`#[sea_orm(ignore)]`). |

#### `features/academic-calendar/` — implementada (Iteración 6, reglas VE)

Contrato alineado con el sistema educativo venezolano — ver
[`docs/decisions/0007-academic-calendar-venezuelan-rules.md`](../decisions/0007-academic-calendar-venezuelan-rules.md).

| Archivo / carpeta | Responsabilidad |
|---|---|
| `academic-calendar.routes.ts` | `default export` de `Routes` con `canActivate: [authGuard]` en la raíz y 5 rutas hijas: `''` (home), `school-years` + `school-years/:id`, `academic-levels` + `academic-levels/:id`. |
| `academic-calendar.types.ts` | DTOs espejo de `backend/src/modules/academic_calendar/dto.rs` con el contrato VE: `CreateSchoolYearRequest { year_start, ... }`, `UpdateSchoolYearRequest`, `UpdateAcademicTermRequest`, `AcademicTermResponse.is_default`, `AcademicLevelResponse.stage_order/is_active`. Tipos `AcademicStage` y `GradingScale`. Constantes `STAGE_LABEL` y `GRADING_SCALE_LABEL` para mostrar etiquetas legibles. |
| `academic-calendar.service.ts` | `AcademicCalendarService` (`@Service()`) con 10 métodos HTTP: 4 sobre school-years (list/get/create/update), 4 sobre terms (list/create/update; get fue eliminado como dead code), 3 sobre academic-levels. |
| `academic-calendar.service.spec.ts` | Spec con `HttpTestingController` cubriendo los 10 endpoints + helper de params. |
| `home/home.component.{ts,html,scss}` | `HomeComponent` (`stl-academic-calendar-home`). Landing con macroestructura Bento Grid: 2 superficies de descubrimiento (Años escolares / Niveles académicos) cada una con icono Material Symbols, copy honesto y `routerLink` a su listado. Header con banda tintada en `--color-accent-warm-soft`. Los lapsos no tienen ruta propia porque viven anidados dentro del detalle de cada año. |
| `school-years/list/school-years-list.component.{ts,html,scss}` | `SchoolYearsListComponent` (`stl-school-years-list`). Listado paginado con cursor. Modal de creación guiado por selector de año (chips `año actual / +1 / +2`); pre-rellena `code`/`name` y fechas con defaults VE; muestra preview de los 3 lapsos que se crearán. Sub-nav de 2 chips (Años / Niveles). Empty state con CTA "Crear el primer año escolar". |
| `school-years/detail/school-year-detail.component.{ts,html,scss}` | `SchoolYearDetailComponent` (`stl-school-year-detail`). Detalle del año escolar con edición inline: fechas del año (`PATCH /school-years/{id}`) y fechas por lapso (`PATCH /school-years/{id}/terms/{termId}`). Botón "Marcar/Quitar como vigente". Muestra badges `Actual` / `Archivado` / `Inactivo` y `Predeterminado` por lapso. |
| `academic-levels/list/academic-levels-list.component.{ts,html,scss}` | `AcademicLevelsListComponent` (`stl-academic-levels-list`). Listado paginado con cursor agrupado por etapa (Preescolar → Primaria → Bachillerato) en orden pedagógico. Muestra la etiqueta humana de la escala de calificación (no el enum crudo). Sin form de creación: los niveles son seed canónico. |
| `academic-levels/detail/academic-level-detail.component.{ts,html,scss}` | `AcademicLevelDetailComponent` (`stl-academic-detail`). Detalle del nivel con `stageLabel[stage]` y `gradingScaleLabel[scale]`. |

#### `features/grading/` — implementada (write MVP, Iteración 17) + gradebook (Iteración 22)

Feature cerrada en Iter 17 sobre la base scope-aware del backend (Iter 11
con `via_homeroom_view` per ADR-0010 §D5-bis.3). Backend ya tenía full
CRUD (12 endpoints en `grading` controllers); frontend añade los 3 modales
de creación (evaluations 3-step, grades 3-step, term-results 2-step)
reusando `<stl-wizard-form-dialog>` y la cascada lazy de dependencias
vía `valueChanges`. Iteración 22 (ADR-0011) extiende la superficie del
docente: `create_grade`, `supersede_grade` y `create_term_result` validan
`course_subjects.grading_scale` (rechazan `400 scale_mismatch` ante
inconsistencias) y restringen la escritura a `evaluation.status =
'published'` (devuelven `403 evaluation_not_published` a un docente que
intenta cargar contra una evaluación en `draft`/`closed`/`cancelled`).
Se añade además el endpoint `GET /api/v1/grading/gradebook` que devuelve
la matriz `{ course_subject, term, evaluations, enrollments, grades,
term_result }` en una sola carga. El home del feature se vuelve
stage-aware (banner contextual según la(s) etapa(s) del alcance del
docente) y añade un CTA primario "Abrir libro de calificaciones" que
abre un picker de `course_subject + term` y navega a la ruta
`gradebook`. Iteración 23 reemplaza el placeholder de `gradebook/` por
el componente compartido `<stl-gradebook>` con matriz editable y
retira las 6 components de listas/details.

| Archivo / carpeta | Responsabilidad |
|---|---|
| `grading.routes.ts` | `default export` de `Routes` con `canActivate: [authGuard]` en la raíz. Iter 22: rutas `''` (home) y `'gradebook'`. Iter 23 retiene las dos anteriores y retira `evaluations`/`evaluations/:id`, `grades`/`grades/:id`, `term-results`/`term-results/:id`. |
| `grading.types.ts` | DTOs espejo de `backend/src/modules/grading/dto.rs` con el campo `via_homeroom_view: bool` en `GradeResponse` y `TermResultResponse`, y los nuevos tipos `Stage` + `GradingScale` propagados desde `enrollment.types.ts`. Tipos union `EvaluationStatus` (`draft`/`published`/`closed`/`cancelled`) y `QualitativeGrade` (`E`/`B`/`R`/`A`/`C`/`D`). |
| `grading.service.ts` | `GradingService` (`@Service()`) con 13 endpoints HTTP (Iter 22 añade `getGradebook`). Helper `buildParams` que omite `null`/`undefined`/`''`. |
| `utils/grading-presentation.ts` | Helpers de display compartidos por listas y details: `evaluationStatusLabel/Tone`, `qualitativeGradeLabel/Tone`, `quantitativeGradeTone` (rango VE 0–20: rojo < 10, ámbar 10–14, verde ≥ 15), `formatGrade` compuesto (`15.50 (B)` cuando hay ambas), `formatDate` es-VE, `formatDateTime` es-VE. Iter 22 añade `STAGE_LABEL_VE` y `STAGE_TONE` que también viven en `academic-calendar.types.ts`. |
| `home/home.component.{ts,html,scss}` | `HomeComponent` (`stl-grading-home`). Landing con banner contextual stage-aware (`data-testid="scope-banner"` + `data-testid="stage-banner"`) y CTA primario "Abrir libro de calificaciones" que abre un picker inline (selects de `course_subject` + `term`) y navega a `/grading/gradebook`. Sub-nav estilo directorio (3 chips: Evaluaciones / Notas / Resultados por lapso) con `data-testid` para los specs. Tres target cards con icono Material Symbols. |
| `gradebook/gradebook.component.{ts,html,scss,spec.ts}` | `GradebookComponent` (`stl-gradebook`). Iter 22: placeholder que carga `grading.getGradebook(...)` y renderiza un `<pre>` JSON con el payload para validar el contrato backend. Iter 23: matriz editable con sticky header (estudiantes), sticky left column (evaluaciones + "Resultado del lapso"), celdas según `course_subject.grading_scale` (`<input type="number">` para `quantitative_1_20`, `<stl-select>` para `qualitative_*`), autosave por celda en `(blur)` o `(keydown.enter)`, `Esc` revierte, estados `idle/dirty/saving/saved/error` vía `data-state`. ARIA grid pattern (`role="grid"`/`row`/`gridcell`); sin `<table>`. |
| `evaluations/list/evaluations-list.component.{ts,html,scss,spec.ts}` | `EvaluationsListComponent` (`stl-evaluations-list`). Listado paginado con cursor, búsqueda client-side sobre título, load-more, empty / no-matches diferenciado. Cada card muestra título, badge de status con tone, `#evaluation_number` y `due_on` (si existe). **Iter 23 retira este archivo.** |
| `evaluations/detail/evaluation-detail.component.{ts,html,scss,spec.ts}` | `EvaluationDetailComponent` (`stl-evaluation-detail`). Detalle con `dl` (lapso, materia, peso, fechas, descripción). Botón "Eliminar" (solo `EvaluationManage`) con `stl-confirm-dialog` y banner `role="alert"` para errores. Sin badge homeroom-view (per ADR-0010: evaluations son base-only). **Iter 23 retira este archivo.** |
| `grades/list/grades-list.component.{ts,html,scss,spec.ts}` | `GradesListComponent` (`stl-grades-list`). Listado paginado con cursor, búsqueda client-side sobre título + observación, load-more, empty / no-matches. Cada card muestra la nota en `size-12` con tone cuantitativo o cualitativo, título de evaluación, `graded_at`, observación en cursiva, y badge `data-testid="homeroom-badge"` cuando `grade.via_homeroom_view` es true. **Iter 23 retira este archivo.** |
| `grades/detail/grade-detail.component.{ts,html,scss,spec.ts}` | `GradeDetailComponent` (`stl-grade-detail`). Detalle con la nota en `size-14`, evaluación, registrada, badge homeroom-view. Acciones (solo `GradeManage` y `!voided_at`): "Corregir" abre `stl-form-dialog` con toggle cuantitativa/cualitativa + observación + motivo required; "Anular" abre `stl-form-dialog` con footer custom danger. Muestra panel `--color-danger-soft` con `void_reason` cuando `voided_at != null`. **Iter 23 retira este archivo.** |
| `term-results/list/term-results-list.component.{ts,html,scss,spec.ts}` | `TermResultsListComponent` (`stl-term-results-list`). Listado paginado con cursor, búsqueda client-side sobre número/nombre del lapso, load-more, empty / no-matches. Card con la nota, `termLabel` (`Lapso N · name`), `calculated_at` y badge homeroom-view. **Iter 23 retira este archivo.** |
| `term-results/detail/term-result-detail.component.{ts,html,scss,spec.ts}` | `TermResultDetailComponent` (`stl-term-result-detail`). Detalle con la nota, `termLabel`, badge homeroom-view. Muestra panel "Cerrado" con `closed_by_employee_id` y `closed_at` cuando corresponde. Sin acciones de escritura (la creación se cubre en una iteración futura). **Iter 23 retira este archivo.** |

### Environments

| Archivo | `apiBaseUrl` |
|---|---|
| `src/environments/environment.ts` | `/api/v1` (producción, mismo origen vía reverse proxy). |
| `src/environments/environment.development.ts` | `http://localhost:3000/api/v1` (desarrollo, CORS lo permite). |

`angular.json` activa el reemplazo de archivos en la configuración
`development` (fileReplacements); no se usa `proxy.conf.json`.

### Path aliases

Configurados en `frontend/tsconfig.json` (`compilerOptions.paths`, sin
`baseUrl` —deprecado en TS 6.0; los paths se resuelven relativo al
`tsconfig.json`):

| Alias | Resuelve a |
|---|---|
| `@app/*` | `src/app/*` |
| `@core/*` | `src/app/core/*` |
| `@features/*` | `src/app/features/*` |
| `@layout/*` | `src/app/layout/*` |
| `@shared/*` | `src/app/shared/*` |
| `@env/*` | `src/environments/*` |

El builder `@angular/build:application` (esbuild) los lee
nativamente. `@shared/*` se añadió en Iteración 3 cuando apareció
el primer caso real de reuso (`ComingSoonComponent`); antes AGENTS.md
lo diferia. Los `loadComponent`/`loadChildren` de `app.routes.ts` y de
los `*.routes.ts` de cada feature siguen usando paths relativos
cortos a la carpeta del feature.

### Sistema de estilos — Tailwind v4 + tokens semánticos

Iteración 2 sustituyó el stack Angular Material + SCSS multi-archivo
por Tailwind CSS v4 con un único entry point `src/styles.css`.

- `tailwindcss` 4.x + `@tailwindcss/postcss` + `postcss` declarados
  como `devDependencies`. El pipeline corre vía `postcss.config.mjs`.
- `@angular/material` y `@angular/animations` están desinstalados.
  `@angular/cdk` se conserva solo para `CdkMenu` y `cdk-overlay`
  base (estilos mínimos en `styles.css` para
  `.cdk-overlay-container` / `.cdk-overlay-backdrop` /
  `.cdk-overlay-pane`).
- Iconos: fuente web `Material Symbols Outlined` (Google Fonts),
  consumida vía `<span class="material-symbols-outlined">…</span>`
  (declarada en `index.html`).
- Tokens definidos en `src/styles.css` con dos bloques:
  1. **`@theme { … }`** — paleta literal (Tier 1) en `oklch`
     (brand/neutral/success/warning/danger/info), `font-sans`,
     `font-display` (Instrument Serif para titulares), `font-mono`,
     sombras multi-capa. Cada `--color-*` se expone automáticamente
     como utilidad Tailwind (`bg-brand-600`, `text-danger-500`, …).
  2. **`@layer base { :root { … } }`** — tokens semánticos (Tier 2)
     que apuntan a la paleta: `--color-text`, `--color-text-muted`,
     `--color-surface`, `--color-surface-raised`,
     `--color-surface-sunken`, `--color-border`,
     `--color-border-strong`, `--color-accent`,
     `--color-accent-hover`, `--color-accent-contrast`,
     `--color-accent-warm`, `--color-accent-warm-soft`,
     `--color-focus-ring`. Con `@media (prefers-color-scheme: dark)`
     se hace override en bloque. Cuando exista el shell de
     preferencias, este bloque se sustituirá por un toggle manual de
     dos estados con persistencia en `localStorage` y un inline
     script anti-FOUC en `index.html`.

El theme custom "Stellaria" (Iteración 3) preserva el brand purple
como voz primaria y añade un segundo accent warm (amber 60°) para
highlights secundarios. La tipografía display usa Instrument Serif
(roman, no italic) para crear jerarquía real entre los h1 y el body
en Inter. Detalle del flujo de Hallmark en `.hallmark/log.json`.
- Los componentes referencian los tokens con `var(--…)` desde
  utilities arbitrarias (`bg-(--color-surface)`,
  `text-(--color-text)`, `border-(--color-border)`) o con utility
  classes que Tailwind v4 genera desde `@theme` (`text-danger-500`,
  `bg-brand-600`). Esto satisface la regla de Hallmark de "locked
  tokens" sin improvisar valores inline.
- `angular.json` declara `styles: ["src/styles.css"]`. No hay
  `stylePreprocessorOptions.includePaths` (no existen partials
  compartidos). Cada componente conserva su `styleUrl` `.scss`
  mínimo (4 kB budget) con sólo las reglas `:host` y los
  `@media` que necesita; las utilities Tailwind van en el template
  HTML. El schematic `@schematics/angular:component` sigue
  configurado con `style: "scss"` y `type: "component"`.
- Soporte responsive mobile-first integrado en Tailwind (breakpoints
  `sm` 640 / `md` 768 / `lg` 1024 / `xl` 1280). Las páginas se
  verifican a 320 / 375 / 414 / 768 px; los grids colapsan a una
  columna por debajo de `md` cuando hace falta.

### Convenciones de nomenclatura

Configuradas en `angular.json` (`schematics` + `prefix`):
- `prefix: "stl"` — el prefijo del selector de cada componente generado es `stl-` (`stl-root`, `stl-shell`, `stl-identity-login`, `stl-identity-account`, `stl-dashboard-home`, etc.).
- `type: "component"` para `@schematics/angular:component` (con `style: scss`).
- `type: "service"` para `@schematics/angular:service`.

Convención resultante: `hola.component.ts` con clase `HolaComponent`,
`hola.service.ts` con clase `HolaService`. Los schematics de `guard`,
`interceptor`, `directive`, `pipe` y `resolver` no aceptan la opción
`type` globalmente: sus archivos se generan con el kebab-case simple
del schematic (p. ej. `auth.guard.ts`, `error.interceptor.ts`) y se
renombran manualmente cuando hace falta mantener simetría.

Los `HomeComponent` de cada feature usan selectores únicos con el
formato `stl-<domain>-home` (p. ej. `stl-dashboard-home`,
`stl-academic-calendar-home`). Los componentes de `shared/` usan
el prefijo de su dominio compartido (`stl-wordmark`, `stl-avatar-pill`,
`stl-password-input`, `stl-coming-soon`). Se evita el genérico
`stl-home` para que no colisionen cuando dos dominios se monten en el
mismo árbol (vía `router-outlet` anidado o vistas adyacentes).

La raíz `app.ts` se mantiene sin sufijo por excepción deliberada del
scaffolding de Angular CLI 22 (no se renombra a `app.component.ts`).

### Pruebas

Cobertura Vitest de la columna vertebral de auth (los specs viven
junto a los archivos que prueban, con el sufijo `.spec.ts`):

| Spec | Qué cubre |
|---|---|
| [`app.spec.ts`](../../frontend/src/app/app.spec.ts) | El componente raíz se instancia y el template contiene `<router-outlet />`. |
| [`core/auth/permissions.spec.ts`](../../frontend/src/app/core/auth/permissions.spec.ts) | Espejo del RBAC: Director/Coordinator tienen todo; Administrative tiene read-all + manage de Students/Guardians/Enrollments; Teacher es read-only sin `EmployeeRead` ni `UserRead`. |
| [`core/auth/auth.guard.spec.ts`](../../frontend/src/app/core/auth/auth.guard.spec.ts) | `authGuard` permite navegar con sesión; redirige a `/identity/login?returnUrl=…` sin sesión. |
| [`core/auth/wildcard-redirect.guard.spec.ts`](../../frontend/src/app/core/auth/wildcard-redirect.guard.spec.ts) | `wildcardRedirectGuard` resuelve a `/dashboard` con sesión, `/identity/login` sin sesión. |
| [`core/session/session.service.spec.ts`](../../frontend/src/app/core/session/session.service.spec.ts) | `start`/`clear` dejan al servicio en el estado correcto; `hasPermission`/`hasAnyPermission` reflejan el rol actual. |
| [`features/identity/identity.service.spec.ts`](../../frontend/src/app/features/identity/identity.service.spec.ts) | `bootstrap` y `login` envían POST a las URLs correctas con el cuerpo correcto y devuelven la respuesta del backend (con `HttpTestingController`). |
| [`shared/avatar-pill/avatar-pill.component.spec.ts`](../../frontend/src/app/shared/avatar-pill/avatar-pill.component.spec.ts) | `formatRelative`: null → null; pasado → "Expirada"; <60 min → "en X min"; <24 h → "en X h Y min"; <48 h → "mañana HH:MM". |

Las features que no son `identity` aún no tienen specs (no tienen
comportamiento). Se añadirán specs a medida que se implemente cada
feature, con al menos un componente crítico por dominio.

### Pendiente de implementación

- CRUD de las 5 features restantes (`teacher`, `academic-calendar`,
  `directory`, `enrollment`, `scheduling`, `grading`).
- Componentes `shared/` adicionales (tabla con paginación por cursor,
  formulario reactivo base) — surgen cuando la primera feature los
  necesite; los actuales (`wordmark`, `avatar-pill`, `password-input`,
  `coming-soon`, `bottom-sheet`) ya cubren los patrones reusables
  del login/setup y del shell.
- `role.guard.ts` cableado con `permissions.ts` para sub-rutas por rol.
- Toggle manual de tema claro/oscuro con persistencia.
- Olvidé mi contraseña: el botón ya está como placeholder deshabilitado
  en login; requiere endpoint del backend + feature `recovery`.

## Guía rápida de navegación

| Necesidad | Punto de entrada |
|---|---|
| Modificar rutas HTTP | `mod.rs` del dominio y [`backend/src/main.rs`](../../backend/src/main.rs) |
| Cambiar autenticación | [`identity/services.rs`](../../backend/src/modules/identity/services.rs) |
| Cambiar autorización | [`core/authz.rs`](../../backend/src/core/authz.rs) |
| Cambiar consultas de identidad | [`identity/repositories.rs`](../../backend/src/modules/identity/repositories.rs) |
| Cambiar payloads de identidad | [`identity/dto.rs`](../../backend/src/modules/identity/dto.rs) |
| Cambiar directorio (personas/empleados/estudiantes/representantes) | [`directory/services.rs`](../../backend/src/modules/directory/services.rs) |
| Cambiar subjects, courses, course_subjects, teacher_assignments o enrollments | [`enrollments/services.rs`](../../backend/src/modules/enrollments/services.rs) |
| Cambiar consultas de directorio | [`directory/repositories.rs`](../../backend/src/modules/directory/repositories.rs) |
| Agregar un error | [`core/errors.rs`](../../backend/src/core/errors.rs) |
| Proteger un handler | [`core/authz.rs`](../../backend/src/core/authz.rs) (`RequirePermission`) |
| Cambiar JWT | [`core/jwt.rs`](../../backend/src/core/jwt.rs) |
| Cambiar configuración | [`config/environment.rs`](../../backend/src/config/environment.rs) |
| Agregar una ruta Angular | [`app.routes.ts`](../../frontend/src/app/app.routes.ts) y `features/<domain>/<domain>.routes.ts` |
| Cambiar proveedores Angular | [`app.config.ts`](../../frontend/src/app/app.config.ts) |
| Cambiar el cliente HTTP (base URL, interceptores) | `core/http/*.interceptor.ts` y `src/environments/environment*.ts` |
| Consultar entidades o esquema | [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md) |
| Consultar contratos HTTP | [`docs/reference/API.md`](../reference/API.md) |

## Mantenimiento

Debe actualizarse este mapa en el mismo cambio que:

- agregue, elimine o cambie una ruta backend o frontend;
- cambie la responsabilidad o estado de un módulo;
- agregue o elimine controladores, servicios, repositorios, DTOs o funciones
  relevantes;
- agregue componentes, servicios, formularios, guards, interceptores o
  integraciones frontend;
- cambie la relación entre capas.

No se asigna un responsable nominal: quien cambie la estructura debe actualizar
el mapa y su fecha de última revisión manual.

## Decisiones confirmadas

- El mapa sirve como índice técnico para desarrolladores e IA.
- Registra nombre, responsabilidad y enlace, sin copiar firmas.
- Incluye funciones privadas relevantes.
- Excluye entidades, migraciones, esquema y paquetes.
- Considera histórica la documentación de `docs/legacy/` hasta validarla.
- No incorpora diagramas; los flujos se describen en los documentos de diseño.

## Suposiciones

- Los comentarios `TODO` representan intención, no funcionalidad disponible.
- La división actual de cuatro archivos seguirá siendo la base de los módulos
  hasta que una decisión posterior la cambie.

## Pendientes

 - Completar la funcionalidad de las 6 features (clientes HTTP,
   páginas, formularios, navegación interna).
 - Validar y migrar, archivar o retirar la documentación histórica.

## Riesgos y deuda técnica

- La documentación histórica puede divergir del código.
- Los dominios stub pueden confundirse con funcionalidad si se omite su estado.
- Frontend y backend todavía no tienen integración definida.
- Hay infraestructura de autenticación para rutas, pero ningún endpoint
  protegido que demuestre su uso.
