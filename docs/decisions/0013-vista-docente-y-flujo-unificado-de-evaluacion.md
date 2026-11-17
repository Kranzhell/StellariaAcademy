# ADR-0013: Separación real de la vista docente y unificación del flujo de evaluación

## Status

Accepted

## Date

2026-11-16

## Context

Tras la Etapa 8 (`ADR-0012`) el backend ya tenía un `TeacherScope` correcto para
calificaciones (`asignación directa = lectura + escritura`; `guía = solo lectura`),
pero la experiencia seguía siendo defective en tres frentes:

1. `GET /courses` y `GET /enrollments` devolvían el colegio completo también a
   un docente; las pantallas de matrícula aplicaban un recorte client-side
   parcial (solo cursos `homeroom`) que no cubría a especialistas ni a
   auxiliares/suplentes.
2. El shell y el dashboard eran casi idénticos para los cuatro roles: un
   docente veía Calendario, Personas, Materias, Asignaciones y Aulas, y seis
   listados sueltos bajo `/grading`.
3. Calificar exigía cuatro pantallas: crear en `draft`, publicar en el detalle,
   cargar notas en el `gradebook` y cerrar el lapso en `term-results`. Además,
   una evaluación publicada no se podía editar ni borrar, lo que chocaba con
   cualquier intento de auto-publicación.

## Decision

1. **Recorte en servidor de listados.** `GET /courses` y `GET /enrollments`
   extraen `CurrentUser`; cuando el rol es `teacher`, restringen la consulta
   paginada a `TeacherScope::visible_course_ids()`: cursos del equipo de aula
   (guía, auxiliar, suplente) **más** cursos donde el docente tiene una
   asignación directa activa. El filtrado client-side se elimina. Los roles
   globales no se recortan.
2. **Selectores por alcance.** Un `GradingScopeService` alimenta los selectores
   de `/grading`: para `teacher`, desde `GET /my-scope` con `can_write` y la
   bandera derivada `via_homeroom_view = !can_write`; para los roles globales,
   desde los catálogos completos. La Planilla muestra un toggle explícito para
   incluir materias de especialidad de la sección en modo solo lectura y
   sincroniza `?course_subject_id=&term_id=`. En boletines se usa `/courses`
   (ya recortado) filtrado por `homeroom_teacher_id === employee_id`, porque
   `my-scope` no expone el cargo de guía.
3. **Navegación y dashboard por rol.** El shell declara `roles` por ítem de nav:
   docente ve Panel, Planilla, Mi Curso/Estudiantes, Mi Horario y Boletines;
   administrativo ve Directorio, Matrículas, Horarios y Boletines; dirección y
   coordinación conservan el menú completo. `/dashboard` renderiza un Panel del
   Docente con tres perfiles (guía, especialista y apoyo) alimentado por
   `my-scope` + sus cursos. Los listados avanzados de `/grading` quedan tras un
   `roleGuard` que avisa con toast y redirige a `/grading/gradebook`.
4. **Evaluación publicada en un paso.** `CreateEvaluationRequest` acepta
   `auto_publish: bool` (`#[serde(default)]`, ausente = `draft` por
   retrocompatibilidad). Con `true`, la evaluación nace `published` con
   `published_at`, de modo que la Planilla la crea y califica sin salir.
   Una evaluación `published` puede editarse (título, descripción, fecha,
   asignación y peso); los estados terminales `closed`/`cancelled` siguen
   intactos. El borrado se permite en `draft` y en `published` **sin notas**;
   si existe cualquier fila en `student_evaluation_grades` responde
   `409 evaluation_has_grades` (integridad append-only).
5. **Planilla Todo-en-Uno.** `gradebook` incorpora selectores, alta de
   indicadores ya publicados, acciones por columna (editar, cerrar, eliminar),
   consolidación del lapso (modal descriptivo para Preescolar, cálculo EBRA
   para Primaria) y la columna "Definitiva del Lapso".
6. **Cierre anual sin Bachillerato en la UI.** Se ocultan reparación y
   promedios `1–20` en listado y detalle de resultados anuales. El motor y los
   endpoints de reparación **no se tocan** (doctrina de la Etapa 6).

## Consequences

- Un docente ya no puede seleccionar un curso ajeno ni una materia donde solo
  tiene vista de guía como opción de escritura: la autoridad es el backend en
  los listados y `TeacherScope` en grading; la UI solo refleja el alcance.
- La creación automática en `published` acorta el flujo docente a una sola
  pantalla; los clientes heredados que omiten `auto_publish` siguen recibiendo
  `draft`.
- `evaluation_has_grades` pasa a formar parte del contrato de errores 409 y del
  vocabulario de `AGENTS.md`.
- El modal de resúmenes descriptivos y el de consolidación viven ahora en la
  Planilla; `term-results` queda como vista administrativa avanzada.
- No hay migraciones nuevas: todo se resuelve con SeaORM, DTOs y UI.
