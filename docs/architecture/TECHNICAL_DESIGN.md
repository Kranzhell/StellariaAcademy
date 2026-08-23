# Diseño técnico de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Borrador vigente |
| Fecha | 2026-06-29 |
| Última revisión manual | 2026-06-29 |
| Audiencia | Desarrollo, revisión técnica y asistentes de IA |

## Alcance

Este documento describe por separado la arquitectura implementada y el diseño
objetivo de Stellaria Academy. Define límites, responsabilidades, flujos e
invariantes técnicas sin convertir elementos futuros en funcionalidad actual.

No sustituye:

- el inventario de código de [`MAP.md`](MAP.md);
- el detalle del esquema en
  [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md);
- el futuro contrato completo de endpoints en `API.md`;
- los ADR que justificarán decisiones arquitectónicas duraderas.

## Objetivos

- Mantener un monorepo con backend y frontend independientes.
- Desplegar una instancia aislada por institución.
- Evolucionar el backend como monolito modular.
- Versionar la API pública desde `/api/v1`.
- Mantener reglas de negocio en servicios e integridad estructural y de
  concurrencia en PostgreSQL.
- Permitir acceso futuro a personal, docentes, estudiantes y representantes.
- Conservar trazabilidad en operaciones académicas sensibles.

## Fuera de alcance

- Multi-tenancy dentro de una instancia.
- Trabajo offline o sincronización eventual.
- Alta disponibilidad y escalado horizontal en la primera etapa.
- Diseño visual y experiencia de usuario.
- Elección definitiva del servidor de archivos frontend.

## Contexto de ejecución

Cada instalación representa una institución y usa una base de datos PostgreSQL
propia. Backend y frontend pertenecen al mismo repositorio, pero mantienen
ciclos de dependencias y builds independientes.

La primera topología objetivo es de un solo nodo. Docker Compose es el mecanismo
de empaquetado previsto, pero aún no existe. La decisión entre servir Angular
desde Axum o desde un servidor dedicado queda abierta.

## Arquitectura actual

### Backend

El servidor Axum usa una arquitectura por capas:

1. `main.rs` carga configuración, conecta dependencias, crea `AppState` y
   registra rutas.
2. Los controladores extraen estado y JSON y delegan en servicios.
3. Los servicios validan y orquestan reglas de negocio y transacciones.
4. Los repositorios encapsulan consultas.
5. SeaORM representa el esquema PostgreSQL.
6. `core` concentra errores HTTP, JWT, estado y autenticación.

Los seis módulos (`identity`, `academic_calendar`, `directory`, `enrollments`,
`scheduling`, `grading`) están implementados y exponen su `pub fn router()`
desde `mod.rs`. El router agrega los seis bajo `/api/v1` en `main.rs`. El
contrato completo está en [`docs/reference/API.md`](../reference/API.md); el
resumen de permisos RBAC por módulo está en
[`docs/architecture/MAP.md`](MAP.md). `AuthUser` y `RequirePermission`
autentican y autorizan los 73 endpoints protegidos.

El bootstrap crea el primer usuario en una transacción y exige
`X-Bootstrap-Token` cuando `BOOTSTRAP_TOKEN` está configurado. El login verifica
un hash dummy cuando el correo no existe para reducir diferencias temporales,
solo emite JWT para usuarios activos e incrusta el rol derivado de
`employees.employee_type`.

La calidad se enforce desde el manifiesto: `backend/Cargo.toml` declara
`[lints.clippy] unwrap_used = "deny"`, lo que rechaza `unwrap()` en `src/`.
Las pruebas de integración usan `.expect("test assertion")` porque esperan
panic como señal de fallo, no devuelven `Result`. Los detectores de
`DbErr` (`is_unique_violation`, `is_exclusion_violation`, `constraint_name`)
inspeccionan tanto `DbErr::Query` como `DbErr::Exec` para que las
violaciones lanzadas por `sea_query::Query` (como `insert_user_with_password`)
se traduzcan al `Conflict` con código estable en lugar de un 500.

### Frontend

Angular está configurado como aplicación standalone con Router y SCSS. Solo
existen el componente raíz, la plantilla de Angular CLI, un arreglo de rutas
vacío y dos pruebas generadas. No hay cliente HTTP, estado de sesión, guards,
interceptores ni componentes funcionales.

### Persistencia

PostgreSQL contiene el modelo de los dominios previstos. Las migraciones son la
fuente ejecutable del esquema. Restricciones, claves compuestas, rangos y
exclusiones protegen invariantes que deben mantenerse incluso bajo
concurrencia.

## Diseño objetivo del backend

### Monolito modular

El backend seguirá siendo una sola unidad de despliegue y una sola base de
datos. Los dominios serán `identity`, `academic_calendar`, `directory`,
`enrollments`, `grading` y `scheduling`.

Cada módulo mantendrá cuatro responsabilidades:

- `controllers.rs`: handlers HTTP delgados;
- `dto.rs`: contratos serializables de entrada y salida;
- `services.rs`: reglas de negocio, autorización y transacciones;
- `repositories.rs`: consultas y persistencia del dominio.

`mod.rs` de cada dominio compondrá y expondrá su `Router<AppState>`. No debe
contener reglas de negocio.

### Composition root y versionado

`main.rs` será el composition root: inicializará infraestructura y montará el
router raíz, pero no enumerará cada endpoint.

El router raíz anidará un router de API bajo `/api/v1`. El router v1 combinará
los routers de dominio, manteniendo los prefijos dentro de cada módulo. Axum
permite dividir una aplicación con `Router::nest` y exige que los routers
combinados compartan el mismo tipo de estado.

Rutas objetivo iniciales:

- `/api/v1/auth/bootstrap`;
- `/api/v1/auth/login`.

La compatibilidad temporal de `/auth/*` queda abierta. Hasta resolverla, el
cambio a `/api/v1` debe considerarse incompatible.

Referencias oficiales:

- [Axum `Router`](https://docs.rs/axum/0.8.9/axum/struct.Router.html)
- [Axum `State`](https://docs.rs/axum/0.8.9/axum/extract/struct.State.html)
- [Repositorio oficial de Axum](https://github.com/tokio-rs/axum/tree/axum-v0.8.9)

### Estado compartido

`AppState` seguirá conteniendo únicamente dependencias compartidas y clonables:
conexión SeaORM, claves JWT y configuración. Los módulos recibirán el estado
mediante el extractor `State`.

No se añadirá mutabilidad global por defecto. Cualquier recurso mutable futuro
debe justificar su sincronización y usar primitivas `Send + Sync` adecuadas al
runtime multihilo.

### Controladores

Los handlers deben:

- usar extractores tipados;
- mantener los extractores que consumen el body al final;
- delegar lógica y transacciones en servicios;
- devolver `Result<_, AppError>`;
- aplicar `AuthUser` en operaciones autenticadas.

No deben contener consultas, reglas de dominio ni decisiones de autorización.

### Servicios

Los servicios son responsables de:

- validar reglas que requieren contexto de negocio;
- verificar autorización;
- coordinar repositorios;
- delimitar transacciones;
- traducir conflictos esperables a errores de aplicación.

Las validaciones duplicadas por dominio podrán extraerse solo cuando exista una
abstracción estable; no se anticipará una capa genérica.

### Repositorios

Los repositorios encapsularán consultas SeaORM y SQL específico. No decidirán
permisos ni reglas de negocio. Las operaciones que deban compartir atomicidad
aceptarán una transacción proporcionada por el servicio.

El uso de SQL explícito seguirá permitido cuando SeaORM no represente
correctamente tipos o expresiones de PostgreSQL. El motivo debe quedar
documentado junto al código.

### Errores

`AppError` seguirá siendo la frontera común de errores HTTP. Cada variante debe
tener código estable, estado HTTP coherente y mensaje seguro.

- Los detalles internos se registran con `tracing`, no se exponen al cliente.
- Las operaciones falibles devuelven `Result` y propagan errores con `?`.
- No se usarán `unwrap` ni `expect` en rutas de producción.
- Los conflictos de restricciones conocidos se traducirán a errores de
  dominio; los desconocidos responderán como error interno.

### Middleware e infraestructura HTTP

El router utilizará middleware Tower/Tower HTTP con orden explícito:

- trazas HTTP;
- CORS;
- límites o timeout cuando se definan;
- rate limiting cuando exista una política.

CORS será configurable por entorno. Producción permitirá únicamente orígenes,
métodos y headers necesarios; no se usará una política global permisiva.

La terminación TLS se delegará inicialmente al componente de entrada del
despliegue. Ese componente todavía no está decidido.

### Autenticación y autorización

La autenticación actual usa JWT HS256 y Argon2. `AuthUser` será el extractor
común de rutas protegidas. El diseño objetivo fija contraseña mínima de 8 y
máxima de 128 (alineada con NIST SP 800-63B), access token en memoria,
expiración predeterminada de 8 horas y máxima de 24, además de claims
`iss`, `aud`, `nbf` y `jti`. No habrá refresh ni revocación en la primera
etapa.

La autorización objetivo combinará roles y permisos. **El modelo de
alcance por docente está implementado** (Iteración 10 del roadmap):
[ADR-0009](../decisions/0009-teacher-scope-model.md) (Accepted,
2026-08-10) y [ADR-0010](../decisions/0010-teacher-scope-revision.md)
(Accepted, 2026-08-11) fijan la superficie y la semántica;
`core/scope.rs` implementa la extracción `TeacherScope` que para
`Role::Teacher` resuelve `employee_id` y computa el alcance sobre
`Grade*` y `schedule_slots`. `Director` y `Coordinator` conservan
visión global por su rol; `Administrative` no se filtra. La matriz
RBAC se mantiene en 30 marcadores (sin nuevos `PermissionMarker`);
el filtro homeroom-view es un filtro de scope read-only sobre
`student_evaluation_grades` y `term_subject_results` para los
estudiantes con `enrollments` activa en el curso homeroom del guía.
El resto del ABAC (alcance sobre `Enrollment*`, `Student*`, u otros
recursos) queda abierto.

**Iteración 11** añadió el campo `via_homeroom_view: bool` en
`GradeResponse` y `TermResultResponse` para que el frontend pueda
etiquetar explícitamente las notas/resultados visibles solo por
homeroom-view (ADR-0010 §D5-bis.3) y construyó el feature read-only
`grading` en el frontend que consume este campo. La detección del
homeroom-view se hace en backend con `compute_via_homeroom_view(scope, cs_id)`:
`true` solo para `Role::Teacher` con `course_subject_id` en
`homeroom_only_course_subject_ids`. Para superusuarios y administrativos
siempre es `false`.

**Iteración 22** extiende la superficie del docente: el rol `Teacher`
recibe `EvaluationManage` y `GradeManage` para sus
`course_subjects`, sujeto a `TeacherScope.base_course_subject_ids` y
a `evaluation.status = 'published'`. Esta pieza la cierra
[ADR-0011](../decisions/0011-teacher-can-write-grades.md)
(Accepted, 2026-08-23) sin introducir un nuevo `PermissionMarker`
(la matriz RBAC sigue en 30 marcadores; sólo se reasignan dos
celdas rol→permiso). El backend además valida que el contenido de la
nota coincida con `course_subjects.grading_scale` y rechaza con
`400 scale_mismatch` los envíos inconsistentes. El homeroom-view
sigue siendo estrictamente read-only: un docente que ve una materia
sólo por guía pero no la imparte recibe `403 forbidden_homeroom_only`
si intenta escribir.

No debe inferirse autorización únicamente desde un texto enviado por el
cliente. El módulo `directory` implementa permisos separados para
personas, empleados, estudiantes y representantes (`PersonManage`,
`EmployeeRead`, etc.) como primer paso del modelo RBAC.

El acceso de estudiantes y representantes requiere una decisión de modelo. La
tabla `users` permite que `employee_id` sea nulo, pero actualmente no enlaza una
cuenta directamente con `students`, `guardians` o `people`. Esta decisión debe
resolverse antes de diseñar sus rutas autenticadas.

El bootstrap objetivo requerirá `X-Bootstrap-Token` cuando
`BOOTSTRAP_TOKEN` esté configurado; sin configuración quedará deshabilitado.
Token ausente o inválido y sistema ya inicializado devolverán la misma respuesta
`404`. Login y bootstrap estarán sujetos a los límites definidos en
[`../security/hardening.md`](../security/hardening.md).

## Diseño objetivo del frontend

### Organización

Angular continuará con componentes standalone y routing. La estructura objetivo
será orientada a funcionalidades:

- `core`: configuración HTTP, sesión, autenticación, guards e interceptores;
- `shared`: componentes y utilidades reutilizables sin reglas de dominio;
- `features/identity`;
- `features/academic-calendar`;
- `features/directory`;
- `features/enrollments`;
- `features/grading`;
- `features/scheduling`.

Las rutas funcionales se cargarán de forma diferida cuando aporten una frontera
real. Los servicios de presentación no duplicarán reglas autoritativas del
backend.

### Integración HTTP

El frontend consumirá `/api/v1` mediante una URL base configurable por
entorno. Un interceptor añadirá el Bearer token cuando corresponda y un guard
controlará navegación, sin considerarse una frontera de seguridad.

El backend será siempre responsable de autenticación, autorización y
validación. CORS permitirá el origen del frontend en cada entorno.

### UI pendiente

Angular Material y CDK son objetivos pendientes. No deben importarse ni
documentarse como instalados hasta que aparezcan en el manifiesto.

**Cierre Fase 4 (2026-08-15, Iteración 19):** la sustitución de Angular
Material + SCSS multi-archivo por Tailwind CSS v4 + `src/styles.css`
único se cerró en Iter 2 de Fase 4. `@angular/material` y
`@angular/animations` están desinstalados; `@angular/cdk` se mantiene
únicamente para `CdkMenu` y `cdk-overlay` base. `provideAnimationsAsync()`
se quitó de `app.config.ts`. Los iconos se renderizan con la fuente web
`Material Symbols Outlined` (Google Fonts) vía
`<span class="material-symbols-outlined">…</span>`.

## Diseño de datos e integridad

PostgreSQL es la autoridad para:

- claves y relaciones;
- unicidad;
- coherencia referencial;
- rangos académicos sin solapamiento;
- horarios sin conflictos bajo concurrencia;
- una sola nota vigente por evaluación y matrícula.

Los servicios deben validar anticipadamente para producir mensajes útiles, pero
siempre deben manejar el conflicto final devuelto por PostgreSQL.

Las calificaciones se corrigen de forma append-only: se anula la fila vigente y
se crea otra enlazada. Los registros académicos sensibles deben producir
auditoría dentro de la misma transacción cuando se implemente ese flujo.

## Dependencias entre dominios

El orden técnico recomendado es:

1. `identity`;
2. `academic_calendar`;
3. `enrollments`;
4. `grading` y `scheduling` en paralelo.

Calendario define años, lapsos, niveles y materias. Matrícula depende de
calendario e identidad para crear cursos, asignaciones y matrículas.
Calificaciones depende de matrículas y lapsos. Horarios depende de cursos,
asignaciones, aulas y restricciones de concurrencia, pero no de calificaciones.

## Requisitos no funcionales

### Escala

Se diseña para una institución por despliegue y carga modesta. El pool actual
usa 20 conexiones máximas y 2 mínimas por defecto. No se diseñará escalado
horizontal hasta disponer de métricas y requisitos.

### Disponibilidad

No hay alta disponibilidad. La API requiere PostgreSQL y falla rápido al
arrancar si no puede conectarse. Reinicios y despliegues pueden producir
indisponibilidad.

### Respaldo y recuperación

No existe procedimiento definido. El respaldo, restauración y eventual PITR
serán operados sobre PostgreSQL. El procedimiento, objetivos RPO/RTO y pruebas
de restauración quedan pendientes.

### Offline

No se soporta. El frontend no será PWA en esta etapa y no mantendrá una réplica
local de datos académicos.

### Observabilidad

Se conservarán logs estructurados con `tracing` y trazas HTTP. No existen
todavía métricas, alertas, correlación de solicitudes ni health/readiness
checks; se consideran pendientes operativos.

## Prácticas de implementación

### Rust

- Preferir préstamos (`&T`, `&str`, `&[T]`) a clones innecesarios.
- Mantener errores tipados con `thiserror`.
- Ejecutar `cargo fmt`, `cargo check` y
  `cargo clippy --all-targets --all-features --locked -- -D warnings`.
- Documentar APIs públicas y explicar errores, panics e invariantes.
- Sustituir comentarios `TODO` permanentes por issues referenciados.
- Perfilar antes de optimizar; no introducir abstracciones por rendimiento sin
  medición.

### Axum

- Mantener handlers delgados y extractores tipados.
- Componer routers de dominio con estado uniforme.
- Aplicar middleware en la frontera mínima necesaria.
- Mantener explícito el orden de layers.
- Probar routers a través de su interfaz HTTP.

### Trazabilidad con pruebas

Las funcionalidades nuevas deben partir de criterios de aceptación numerados.
Las pruebas deben verificar comportamiento mediante interfaces públicas. La
estrategia, herramientas y umbrales se definirán en `TESTING.md`; este
documento no fija una cobertura porcentual.

## Evolución y compatibilidad

- Los cambios incompatibles se introducen en una nueva versión de API.
- Las versiones anteriores solo se conservarán si existe una política explícita
  de soporte.
- Los DTO de API no deben exponerse como modelos de persistencia.
- Los cambios de esquema se realizan mediante migraciones reversibles cuando
  sea técnicamente seguro.
- `MAP.md`, este documento y los contratos afectados se actualizan en el mismo
  cambio.

## Decisiones confirmadas

- Monolito modular y una base de datos por institución.
- API REST versionada bajo `/api/v1` (ADR-0002).
- Routers compuestos por módulo con `main.rs` como composition root (ADR-0002).
- CORS configurable para la integración web (implementado con allowlist).
- RBAC mínimo basado en `employee_type` con `RequirePermission` (ADR-0003).
- Modelo de alcance por docente sobre `Grade*` y `schedule_slots`,
  con `Director` y `Coordinator` idénticos como superusuarios y un solo
  `Role::Teacher` (ADR-0009), revisión D3 (fuente de verdad explícita
  `courses.homeroom_teacher_id`) y extensión D5 (homeroom-view
  read-only) según ADR-0010.
- Pruebas de integración con testcontainers y PostgreSQL real (ADR-0004).
- Componentes Angular standalone organizados por funcionalidad.
- PostgreSQL como autoridad final de integridad.
- Angular Material/CDK y Docker Compose como objetivos, no estado actual.
- Sin diagramas embebidos; la arquitectura se expresa en texto y tablas.
- Token frontend solo en memoria, sin refresh ni revocación inicialmente.
- TLS obligatorio mediante reverse proxy y CORS mediante allowlist.
- JWT con claims `iss`, `aud`, `nbf`, `jti`; expiración default 8 h, máximo 24 h.
- Bootstrap con `BOOTSTRAP_TOKEN` opcional y respuesta 404 uniforme.
- Contraseña mínima 8 caracteres (alineada con NIST SP 800-63B).
- Health checks `/healthz` y `/readyz` implementados.

## Suposiciones confirmadas

- La escala inicial es modesta y single-node.
- No existe requisito de alta disponibilidad.
- No habrá soporte offline.
- `grading` y `scheduling` pueden avanzar en paralelo después de
  `enrollments`.

## Decisiones abiertas

- Modelo RBAC: el RBAC mínimo de ADR-0003 cubre los 30 marcadores y
  ADR-0009 + ADR-0010 fijan la superficie de alcance por docente sobre
  `Grade*` + `schedule_slots`, con la extensión read-only
  homeroom-view sobre `student_evaluation_grades` y
  `term_subject_results` para los homeroom-students del guía. La
  implementación efectiva del filtro (D4 + D5 + D5-bis) está
  cerrada en Iteración 10, y el frontend `grading` en Iteración 11
  consume el campo `via_homeroom_view` para etiquetar explícitamente
  las notas/resultados visibles solo por homeroom-view. Queda abierta
  la decisión de ampliar el alcance a `Enrollment*` / `Student*` u
  otros recursos.
- Servir Angular con Axum o con un servidor dedicado.
- Política de rate limiting y timeouts.
- Métricas y correlación de solicitudes.
- RPO, RTO, frecuencia de respaldo y proceso de restauración.
- Almacenamiento de auditoría de seguridad.

## Pendientes

El orden, la agrupación y los criterios de salida de los pendientes abiertos
viven en [`ROADMAP.md`](ROADMAP.md). Este documento se centra en el estado
y el diseño técnico; el roadmap fija la secuencia de trabajo.

Recordatorio de los pendientes relevantes para este documento:

- Resolver identidad no-empleado antes de implementar acceso de estudiantes y
  representantes.
- Definir la topología de producción antes de crear Dockerfiles.
- Crear `DEPLOYMENT.md`.

`enrollments` (sujeto, curso, course_subject, teacher_assignment,
enrollment), `scheduling` (classroom, schedule_slot) y `grading`
(evaluation, student_evaluation_grade, term_subject_result) ya están
implementados y cubiertos por pruebas de integración; su estado vive
ahora en `MAP.md` y `ROADMAP.md`.

## Riesgos y deuda técnica

- Las cuentas no tienen un vínculo definido con estudiantes o representantes.
- Los módulos pendientes solo expresan intención mediante comentarios `TODO`.
- El cambio de rol no surte efecto hasta el próximo login (sin revocación).
- Rate limiting no implementado; depende del reverse proxy.
- No existen pruebas backend.
- No hay CORS, rate limiting, health checks ni estrategia de respaldo.
- La documentación histórica puede divergir del código ejecutable.
