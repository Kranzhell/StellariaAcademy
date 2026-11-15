# ADR-0004: Summaries legibles en respuestas de matrícula y horarios

## Status

Accepted

## Date

2026-11-15

## Context

La Etapa 3 del rediseño UI/UX exigía eliminar los UUIDs crudos de las pantallas
de matrícula y horarios: docente guía, docente asignado, estudiante, curso,
materia y aula debían mostrarse con su nombre humano. El contrato HTTP de
`/api/v1` enviaba entidades parciales que no permitían pintar esos nombres:

- `CourseResponse` solo exponía `homeroom_teacher_id` (sin nombre);
- `EmployeeSummary` (docente de una asignación) solo tenía `employee_code` y
  `employee_type`;
- `EnrollmentStudentSummary` solo tenía `student_code` y
  `EnrollmentCourseSummary` solo `section`;
- `CourseSubjectSummary` (materia de una asignación) no incluía su curso;
- `CourseSubjectSlotSummary` y `TeacherAssignmentSlotSummary` (bloques
  horarios) solo tenían UUIDs.

La alternativa de resolver los nombres en el frontend era inviable: el rol
`teacher` no tiene `employee.read` y `GET /employees` le responde `403`, por lo
que el Docente Guía no podría ver el nombre de sus propios colegas asignados.
Además, haría falta una petición por entidad (N+1) para cada listado.

El esquema de base de datos ya contiene toda la información
(`employees.person_id`, `students.person_id`, `courses.academic_level_id`,
`courses.school_year_id`, `course_subjects.subject_id`). No se requiere
migración.

## Decision

Enriquecer los DTOs de respuesta con joins de lectura, manteniendo el contrato
**aditivo** (ningún campo existente cambia de nombre ni de tipo):

1. `EmployeeSummary` añade `first_names` y `last_names` (nullable).
2. `CourseResponse` añade `homeroom_teacher: EmployeeSummary | null`.
3. `EnrollmentStudentSummary` añade `first_names` y `last_names`.
4. `EnrollmentCourseSummary` añade `academic_level_name` y
   `school_year_name`.
5. `CourseSubjectSummary` añade `course: EnrollmentCourseSummary | null`.
6. `CourseSubjectSlotSummary` añade `subject_name`.
7. `TeacherAssignmentSlotSummary` añade `first_names` y `last_names`.

Los servicios (`enrollments/{courses,teacher_assignments,enrollments}` y
`scheduling/slots`) precargan en lote cursos, niveles, años, personas,
materias y empleados mediante helpers compartidos (`CourseLookup`,
`PersonLookup`, `load_course_summary`, `load_employee_summary`,
`load_student_summary`) para evitar consultas por fila.

Se envían `first_names` y `last_names` por separado —igual que el boletín de
calificaciones— para que la UI componga «Apellidos, Nombres» con un helper
único (`core/utils/person-name.ts`).

## Consequences

- Las pantallas de cursos, asignaciones, matrículas y horarios muestran nombres
  sin llamar a `/employees`; el alcance `teacher` deja de depender de un
  permiso de directorio.
- Los listados resuelven las relaciones con un número constante de consultas
  por página (no N+1).
- El contrato HTTP crece de forma aditiva: los clientes anteriores siguen
  funcionando y no hay cambios de esquema ni de migraciones.
- Cualquier nuevo consumidor (boletín, reportes) puede reutilizar los mismos
  summaries en lugar de reintroducir UUIDs.
