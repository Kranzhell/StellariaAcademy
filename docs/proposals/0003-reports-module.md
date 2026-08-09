# Propuesta 0003: módulo de reportes

| Campo | Valor |
|---|---|
| Estado | Diferida |
| Fecha | 2026-06-29 |
| Ámbito | Módulo nuevo `reports/` |
| Programada para | Después de la Fase 4 (frontend Angular) |

## Contexto

Stellaria Academy cubre el ciclo completo de captura de datos académicos
(años, lapsos, materias, cursos, inscripciones, evaluaciones, notas,
resultados por lapso) pero **no expone ninguna API de generación de
reportes**. En producción se necesitan, como mínimo:

- Boletín de calificaciones por estudiante (trimestral o por lapso).
- Listado de estudiantes por curso y sección con sus notas vigentes.
- Reporte de auditoría académica (eventos en `academic_audit_logs` por
  rango de fechas, por actor, por entidad).
- Reporte de carga docente (horas asignadas vs. capacidad).
- Exportación a formatos amigables (PDF, Excel, CSV) para personal no
  técnico.

Esta propuesta se deja registrada y enlazada desde `ROADMAP.md` y
`CONTEXT.md` para que no se olvide al priorizar la Fase 4 (frontend).

## Decisión de diferimiento

El backend puede generar reportes sin necesidad de frontend, pero la
utilidad práctica es baja sin una UI que permita seleccionar parámetros
(rango de fechas, estudiante, sección, etc.). Por tanto, la decisión es
**construir el módulo de reportes después de la Fase 4**, cuando exista
una UI que pueda consumirlo.

Antes de la Fase 4, los datos son consultables a través de los endpoints
CRUD existentes y mediante consultas SQL directas (con `psql` o similar).

## Alcance tentativo (a detallar al retomar)

| Reporte | Descripción | Parámetros principales |
|---|---|---|
| Boletín de estudiante | Resumen de evaluaciones y resultado final por lapso. | `student_id`, `term_id?`, `school_year_id?`. |
| Listado de sección | Estudiantes del curso con sus notas vigentes. | `course_id`, `evaluation_id?`. |
| Carga docente | Asignaciones, evaluaciones creadas, carga total por docente. | `employee_id`, `school_year_id`. |
| Auditoría académica | Eventos de `academic_audit_logs` filtrados. | `entity_table?`, `action?`, `from?`, `to?`, `actor_employee_id?`. |
| Inscripciones por año | Listado de matrículas con estado y curso. | `school_year_id`, `status?`. |

## Decisiones pendientes

- **Motor de plantillas**: opciones razonables son `askama` (Rust, sin
  estado, type-safe), `handlebars` (más maduro, más flexible) o `tera`
  (similar a Jinja2, sintaxis familiar). La decisión depende de si se
  prefiere type-safety (askama) o flexibilidad (handlebars/tera).
- **Formato de salida**: PDF (`printpdf` o `weasyprint` vía proceso
  externo), Excel (`rust_xlsxwriter`), CSV (crate oficial `csv`).
  Probablemente se necesiten los tres.
- **Generación server-side vs. client-side**: server-side es preferible
  para PDFs (el cliente no debería tener acceso a la lógica de
  generación). Para CSV/Excel podría justificarse client-side, pero
  pierde el control de auditoría.
- **Almacenamiento temporal**: los reportes generados ¿se guardan en
  disco, en S3, o se sirven en línea? Si se guardan, ¿cuánto tiempo?
- **Concurrencia**: si dos usuarios piden el mismo reporte pesado al
  mismo tiempo, ¿se cachea, se sirve en paralelo, o se encola?
- **Datos masivos**: la consulta de auditoría sobre `academic_audit_logs`
  con miles de filas requiere paginación eficiente. Se debe reutilizar
  el helper de paginación cursor-based de `core/pagination.rs`.

## Dependencias nuevas pendientes

| Dependencia | Uso | Licencia |
|---|---|---|
| `askama` o similar | Plantillas HTML para boletines y reportes. | Apache-2.0 / MIT. |
| `printpdf` o `weasyprint` | Generación de PDF. | MIT / LGPL. |
| `rust_xlsxwriter` | Generación de XLSX. | MIT. |
| `csv` (oficial) | Generación de CSV. | MIT/Unlicense. |

Estas dependencias se añaden solo cuando se implemente el módulo, no
ahora.

## Riesgos identificados

| Riesgo | Mitigación |
|---|---|
| Olvido del módulo de reportes al planificar la Fase 4. | Esta propuesta está enlazada desde `ROADMAP.md` (línea explícita) y desde `CONTEXT.md` (sección de pendientes). |
| Decisión de motor de plantillas bloquea el inicio del módulo. | Reabrir la decisión al retomar; mientras tanto, no se añade ninguna dependencia. |
| Generación de PDF pesada afecta la latencia de la API. | Renderizado asíncrono con job + URL firmada; o cachear el PDF por `(parámetros, hash_de_contenido)`. |

## Decisiones relacionadas ya tomadas en el proyecto

- `academic_audit_logs` ya existe y se alimenta desde el módulo de
  `grading`. La propuesta de reportes puede consumirlo directamente sin
  migraciones.
- El helper de paginación cursor-based (`core/pagination.rs`) se
  reutiliza tal cual.
- `CONTEXT.md` ya declara "una sola persona por despliegue" y "escala
  modesta", lo que descarta requisitos de generación distribuida o
  batch de gran volumen.

## Referencias

- [`docs/architecture/ROADMAP.md`](../architecture/ROADMAP.md), Fase 4 (frontend) y nota sobre "pendiente post-Fase 4".
- [`docs/architecture/MAP.md`](../architecture/MAP.md), "Módulos funcionales".
- [`CONTEXT.md`](../../CONTEXT.md), sección "Decisiones abiertas" y "Pendientes".
- [`docs/decisions/0008-student-guardian-account-model.md`](../decisions/0008-student-guardian-account-model.md), antecedente aceptado a partir de la propuesta 0001.
- [`docs/proposals/0002-grading-pre-work.md`](0002-grading-pre-work.md), ejemplo de propuesta con decisiones formales.

## Acciones al retomar

1. Reabrir esta propuesta.
2. Decidir motor de plantillas y formatos.
3. Crear módulo `backend/src/modules/reports/` siguiendo el patrón de
   4 archivos (controllers, services, repositories, dto + mod.rs).
4. Diseñar los 5 reportes tentativos como endpoints separados.
5. Implementar con tests de integración con testcontainers.
6. Documentar en `MAP.md`, `API.md`, `TESTING.md`.
7. Cierre con un commit `docs` que actualice `ROADMAP.md` marcando el
   módulo como implementado.
