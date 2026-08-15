# Contexto de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-08-11 |
| Última revisión manual | 2026-08-15 (Iteración 19, cierre Fase 4) |

## Propósito

Stellaria Academy es un sistema de gestión académica para una institución
educativa. Cubre identidad de personas, calendario académico, oferta
académica, matrícula, evaluaciones, calificaciones, horarios y auditoría.

El producto se distribuirá para que distintas instituciones puedan instalarlo,
pero cada despliegue atenderá una sola institución y tendrá su propia base de
datos. No es una plataforma multi-tenant.

## Audiencia

Este documento ofrece contexto estable a desarrolladores, colaboradores
externos y asistentes de IA. No sustituye el diseño técnico, el mapa del
repositorio ni los documentos especializados.

## Alcance funcional

- Personas, empleados, estudiantes y representantes.
- Años escolares, lapsos, niveles y materias.
- Cursos o secciones, asignaciones docentes y matrículas.
- Evaluaciones, calificaciones trazables y cierre de lapsos.
- Aulas y horarios sin solapes.
- Auditoría de operaciones académicas.

El acceso futuro contempla personal directivo y administrativo, docentes,
estudiantes y representantes. La relación exacta entre cuentas, personas y
perfiles, así como el modelo combinado de roles y permisos, sigue abierta.

## Estado actual

- El backend Rust implementa los seis módulos de negocio: `identity`
  (bootstrap, login, CRUD de usuarios), `academic_calendar` (años
  escolares, lapsos y niveles), `directory` (personas, empleados,
  estudiantes y representantes), `enrollments` (materias, cursos,
  asignaciones, matrículas), `scheduling` (aulas y bloques horarios) y
  `grading` (evaluaciones, notas append-only y cierre de lapsos).
- La API está versionada bajo `/api/v1` con composición modular de routers.
  88 rutas de negocio (más `GET /healthz` y `GET /readyz`) documentadas en
  [`docs/reference/API.md`](docs/reference/API.md).
- RBAC por permiso con 30 marcadores (15 pares Manage/Read):
  `AcademicCalendar*`, `Person*`, `Employee*`, `Student*`, `Guardian*`,
  `Subject*`, `Course*`, `CourseSubject*`, `TeacherAssignment*`,
  `Enrollment*`, `Classroom*`, `Schedule*`, `Evaluation*`, `Grade*`,
  `User*`. Los endpoints de `term_subject_results` se protegen con
  `GradeManage/GradeRead` (no existe un `TermResultManage/Read` propio).
- Pruebas de integración del backend con testcontainers y PostgreSQL real
  para los seis módulos (240+ tests verdes).
- `backend/Cargo.toml` declara `[lints.clippy] unwrap_used = "deny"`; el
  `unwrap()` está prohibido en `src/`.
- **Fase 4 cerrada (2026-08-15, Iteración 19):** el frontend Angular
  (paquete npm `stellaria-web`) tiene read + write UI completos para los
  ocho features del scope (`identity`, `dashboard`, `teacher`,
  `academic-calendar`, `directory`, `enrollment`, `scheduling`,
  `grading`). Suite Vitest final: 52 archivos / 375 tests verde.
  Shared primitives estables: `<stl-text-input>`, `<stl-select>`,
  `<stl-date-input>`, `<stl-form-dialog>`, `<stl-wizard-form-dialog>`,
  `<stl-confirm-dialog>`, `<stl-avatar-pill>`, `<stl-coming-soon>`.
- Health checks `GET /healthz` y `GET /readyz` operativos.
- CORS está configurado en el backend; rate limiting y TLS siguen pendientes.
- El repositorio incluye un `docker-compose.yml` de desarrollo con PostgreSQL
  persistente y `backend/.env.example` con valores listos para copiar.
- No existen todavía Dockerfiles de producción.

Para el inventario actualizado del código, consultar
[`docs/architecture/MAP.md`](docs/architecture/MAP.md).

## Arquitectura y stack confirmados

| Área | Estado |
|---|---|
| Backend | Rust 2024, Axum 0.8.9, SeaORM 2.0.0-rc.41 y Tokio |
| Autenticación | Argon2 para contraseñas y JWT HS256 |
| Persistencia | PostgreSQL, una base de datos por institución |
| Frontend | Angular 22 standalone (paquete npm `stellaria-web`), Tailwind CSS v4 + `src/styles.css` plano, pnpm y Vitest |
| API | REST; versionado `/api/v1` definido como diseño objetivo |

`@angular/cdk` se conserva solo para `CdkMenu` y `cdk-overlay`; `@angular/material`
y `@angular/animations` fueron retirados en la Iteración 2 de Fase 4 al migrar
de Angular Material + SCSS multi-archivo a Tailwind v4. Docker Compose y la
topología de producción son objetivos pendientes de implementación, no
componentes actuales.

## Restricciones y supuestos operativos

- Escala prevista modesta: una institución por despliegue.
- No hay alta disponibilidad; backend y PostgreSQL operarán inicialmente en un
  despliegue de un solo nodo.
- El backend falla al iniciar si no puede alcanzar PostgreSQL.
- Respaldo, restauración y recuperación a un punto en el tiempo serán
  responsabilidades operativas de PostgreSQL; aún no tienen procedimiento.
- No se soporta trabajo offline: no hay PWA, caché local ni sincronización.
- La aplicación requiere PostgreSQL disponible para autenticarse y operar.

## Secuencia funcional objetivo

1. Identidad.
2. Calendario académico.
3. Matrículas y asignaciones docentes.
4. Evaluación y horarios, que pueden avanzar en paralelo después de matrícula.

Esta secuencia se deriva de las dependencias actuales del dominio y sirve como
orientación técnica, no como cronograma.

## Fuentes de verdad

- [`AGENTS.md`](AGENTS.md): stack, comandos y convenciones.
- [`docs/architecture/MAP.md`](docs/architecture/MAP.md): estructura y estado
  del código.
- [`docs/architecture/TECHNICAL_DESIGN.md`](docs/architecture/TECHNICAL_DESIGN.md):
  diseño actual, diseño objetivo y decisiones abiertas.
- [`docs/SECURITY.md`](docs/SECURITY.md): política pública de reporte.
- [`docs/security/hardening.md`](docs/security/hardening.md): controles,
  riesgos y objetivos de seguridad.
- [`backend/doc/DATABASE.md`](backend/doc/DATABASE.md): índice del diseño,
  invariantes y política de migraciones.
- [`backend/migration/`](backend/migration): esquema ejecutable.

Los archivos históricos previos viven ahora en [`docs/legacy/`](docs/legacy/).
Se conservan solo como referencia de auditoría.

## Nombre del proyecto y repositorio

- El nombre lógico del proyecto es **Stellaria Academy**.
- El frontend se publica como paquete npm `stellaria-web` y como proyecto
  Angular del mismo nombre (carpeta local `frontend/`).
- El crate de Rust del backend se llama `stellaria-core` y se conserva
  intencionalmente; no se renombra.
- El remote de Git apunta actualmente a `git@github.com:Kranzhell/stellaria-core.git`.
  Al migrar el repositorio en GitHub, el remote objetivo será
  `git@github.com:Kranzhell/stellaria-academy.git`. Hasta que se haga la
  migración, el remote real queda sin cambios.

## Decisiones confirmadas

- Un despliegue representa una institución.
- Cada institución usa su propia base de datos.
- La API objetivo estará versionada.
- La integración desde navegador usará CORS configurable.
- PostgreSQL protege integridad estructural y concurrencia; los servicios
  aplican reglas de negocio y producen errores comprensibles.
- El token frontend se mantendrá solo en memoria.
- TLS será terminado por un reverse proxy obligatorio.
- Los estudiantes y representantes **no tienen cuenta** en el primer release
  de la app; sus perfiles se administran por personal autenticado. Toda
  entrega de información (notas, horarios, asistencia) se hace por canales
  fuera de la aplicación. Ver
  [`docs/decisions/0008-student-guardian-account-model.md`](docs/decisions/0008-student-guardian-account-model.md).

## Decisiones abiertas

- Topología para servir el frontend en producción.
- Objetivos formales de disponibilidad, respaldo y recuperación.
- Política de compatibilidad al migrar rutas actuales a `/api/v1`.
- Alcance ABAC para `Enrollment*` / `Student*` / otros recursos del rol
  `Teacher` (ADR-0009 fija la superficie mínima sobre `Grade*` +
  `schedule_slots`, revisada y extendida en ADR-0010 con
  homeroom-view read-only sobre `student_evaluation_grades` y
  `term_subject_results`; la implementación efectiva del filtro
  D4 + D5 + D5-bis se cerró en Iteración 10 con 27 specs verdes, y
  el frontend `grading` que consume el campo `via_homeroom_view` se
  cerró en Iteración 11).
- Almacenamiento de auditoría de seguridad.
- Habilitar cuentas para estudiantes o representantes en releases futuros
  (reabre la decisión, no destructivo; ver ADR-0008, sección "Reversibilidad").
