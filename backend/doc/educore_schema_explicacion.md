# Rediseño del esquema académico Stellaria Academy

## 1. Análisis y rediseño del esquema académico

## Fallos y áreas de mejora del esquema original

El esquema original parte de una intención correcta: separar años escolares, lapsos, cursos, materias, profesores, matrículas, evaluaciones y notas. También intenta usar índices parciales para soportar borrado lógico y algunos triggers para proteger reglas de negocio. Sin embargo, tiene varios problemas estructurales importantes:

### 1. Uso excesivo de triggers para reglas que deberían modelarse mejor

El esquema original usa triggers para:

- Crear automáticamente lapsos.
- Actualizar `updated_at`.
- Validar que la suma de evaluaciones no supere 100%.
- Validar que un estudiante calificado pertenezca al curso correcto.
- Limitar profesores activos según etapa académica.

El problema no es que los triggers sean “malos”, sino que están resolviendo inconsistencias provocadas por el modelo. Por ejemplo, `student_marks` referencia `enrollment_id` y `evaluation_id`, pero el modelo no fuerza declarativamente que ambos pertenezcan al mismo curso. Eso se puede mejorar con claves foráneas compuestas y redundancia controlada.

En el nuevo diseño, las reglas que PostgreSQL puede garantizar declarativamente se mueven a `FOREIGN KEY`, `UNIQUE`, `CHECK`, índices parciales y `EXCLUDE CONSTRAINT`. Las reglas agregadas complejas, como “la suma de pesos por lapso no puede superar 100%”, se dejan documentadas como invariantes de aplicación o migración adicional con trigger específico, porque PostgreSQL no puede expresar sumas entre múltiples filas usando solo constraints estándar.

### 2. Identificadores `SERIAL`

El esquema original usa `SERIAL` e `BIGSERIAL`. En PostgreSQL moderno es preferible usar:

- `UUID DEFAULT gen_random_uuid()` para entidades de negocio expuestas al backend.
- `BIGINT GENERATED ... AS IDENTITY` solo para secuencias internas de alto volumen.

Para un backend Rust/Axum/SeaORM, `UUID` es amigable, evita enumeración de IDs y funciona bien con APIs distribuidas.

### 3. Tipos de fecha sin zona horaria

El esquema usa `timestamp without time zone`. Para auditoría y eventos de sistema, lo correcto es `timestamptz`. Las fechas académicas como inicio/fin de lapso sí pueden seguir siendo `date`.

Nuevo criterio:

- `date`: calendario académico.
- `time`: horarios dentro del día.
- `timestamptz`: auditoría, creación, cierre, emisión de notas.

### 4. Falta de normalización entre persona, empleado y estudiante

`employees` y `students` duplican nombres, documento, fecha de nacimiento, género y datos personales. Esto complica integridad y evolución futura.

Nuevo diseño:

- `people`: datos civiles/personales comunes.
- `students`: perfil estudiantil.
- `employees`: perfil laboral.
- `users`: cuenta de acceso vinculada opcionalmente a empleado.

Esto permite que una persona sea empleado, representante o incluso estudiante en otro contexto sin duplicar identidad.

### 5. Roles como texto libre

`users.role character varying(50)` no garantiza catálogo válido ni permisos granulares. En el nuevo esquema se evita codificar RBAC completo dentro del modelo académico, pero se deja `users` preparado para integrarse con Logto/Auth externo mediante `external_auth_subject`.

Los permisos granulares deberían vivir en el proveedor de identidad o en un módulo RBAC/ABAC separado, no mezclados con calificaciones y matrículas.

### 6. Integridad débil entre matrícula, curso, evaluación y nota

En el esquema original, una nota puede apuntar a una evaluación de otro curso y se corrige con trigger. En el rediseño:

- `enrollments` contiene `school_year_id` y `course_id`.
- `course_subjects` representa la materia dentro de una sección.
- `evaluations` cuelga de `course_subjects`.
- `student_evaluation_grades` incluye `enrollment_id`, `course_subject_id` y `evaluation_id`.
- Una FK compuesta fuerza que la evaluación pertenezca al mismo `course_subject_id`.

La consistencia queda mucho más declarativa y menos dependiente de lógica procedural.

### 7. Borrado lógico aplicado de forma inconsistente

El esquema original usa `deleted_at` en muchas tablas, incluyendo notas. Para datos académicos, especialmente notas, el borrado lógico puede ser insuficiente o peligroso si permite “editar la historia”.

Nuevo criterio:

- Catálogos y entidades operativas pueden usar `deleted_at`.
- Las notas emitidas son inmutables a nivel de diseño: no tienen `updated_at` ni `deleted_at`.
- Para corregir una nota, se crea una nueva versión y se anula la anterior usando `voided_at`, `void_reason` y `supersedes_grade_id`.

Esto preserva trazabilidad académica.

### 8. Falta de control declarativo de solapamiento de horarios

El esquema original no modela horarios. El rediseño introduce `schedule_slots` con:

- Día de semana.
- Hora inicio/fin.
- Rango generado `int4range` en minutos.
- Exclusiones GiST para evitar solapes de:
  - Aula.
  - Profesor.
  - Curso/sección.

Esto permite que PostgreSQL bloquee solapamientos aun ante concurrencia.

### 9. Falta de índices compuestos alineados con consultas reales

El esquema original tiene algunos índices de FK, pero faltan índices compuestos para consultas típicas:

- Matrículas por año escolar y estado.
- Cursos por año escolar y nivel.
- Evaluaciones por materia-curso-lapso.
- Notas vigentes por evaluación.
- Horarios por profesor, curso y aula.

El nuevo DDL incluye índices compuestos y parciales.

---

## Decisiones principales del nuevo diseño

### UUID como clave primaria

Se usa `uuid DEFAULT gen_random_uuid()` para la mayoría de entidades. Ventajas:

- No expone cardinalidad del sistema.
- Es cómodo para APIs REST/JSON.
- Mapea bien en Rust usando `uuid::Uuid`.
- SeaORM soporta UUID mediante `uuid` con las features adecuadas.

### `citext` para correos electrónicos

Se mantiene `citext` para emails porque evita duplicados por mayúsculas/minúsculas:

- `Admin@dominio.com`
- `admin@dominio.com`

deben considerarse iguales.

En SeaORM se puede mapear como `String`; la diferencia está en PostgreSQL.

### ENUMs nativos

Se usan ENUMs para estados relativamente estables:

- Género.
- Tipo de documento.
- Estado de matrícula.
- Estado de asignación docente.
- Tipo de escala de calificación.
- Nota cualitativa.
- Rol docente dentro de una asignación.

Ventaja: integridad fuerte y valores limitados.

Consideración SeaORM: cada ENUM debe mapearse con `DeriveActiveEnum`. Si el equipo quiere mayor flexibilidad operativa, estos ENUMs podrían sustituirse por tablas catálogo, pero para un MVP académico estable los ENUMs son razonables.

### Separación entre `subjects`, `courses` y `course_subjects`

Una materia global como “Matemática” vive en `subjects`.

Una sección concreta como “2026-2027 / 3er año / A” vive en `courses`.

La materia impartida dentro de una sección vive en `course_subjects`.

Esto evita duplicidad y permite asignar:

- Evaluaciones.
- Docentes.
- Horarios.
- Escala de calificación.

a la combinación real curso-materia.

### Matrícula por año escolar

`enrollments` tiene `school_year_id` además de `course_id`. Es una redundancia controlada para poder declarar reglas útiles:

- Un estudiante no puede tener más de una matrícula activa/promovida en el mismo año escolar.
- La matrícula pertenece al mismo año escolar que el curso mediante FK compuesta.

### Historial de notas inmutable

`student_evaluation_grades` no está pensada para actualizarse. Cada corrección debe crear una nueva fila.

Se usa:

- `voided_at`: anula una nota anterior.
- `voided_by_employee_id`: quién la anuló.
- `void_reason`: motivo.
- `supersedes_grade_id`: relación con la versión previa.

Además, un índice único parcial garantiza que solo exista una nota vigente por `enrollment_id + evaluation_id`.

### Prevención de solapamiento de horarios

`schedule_slots` usa una columna generada:

`time_minutes int4range`

que convierte `starts_at` y `ends_at` a minutos desde medianoche.

Con `EXCLUDE USING gist`, PostgreSQL impide:

- Un profesor en dos clases al mismo tiempo.
- Un aula con dos clases al mismo tiempo.
- Un curso/sección con dos materias al mismo tiempo.

Esto es más robusto que validarlo solo en Rust porque también protege ante concurrencia.

### Periodos académicos como rangos

`school_years` y `academic_terms` generan columnas `daterange` para detectar solapamientos.

Esto permite evitar años escolares superpuestos con una constraint GiST.

Para lapsos, se garantiza unicidad por año y número de lapso. La validación de que el lapso esté dentro del año escolar no se puede expresar con FK estándar porque compara contra fechas de otra tabla; debe validarse en aplicación o con trigger si se desea reforzar a nivel DB.

---

## Extensiones PostgreSQL utilizadas

### `pgcrypto`

Usada para `gen_random_uuid()`.

Valor frente a solución estándar:

- Evita depender de generación de UUID en la aplicación.
- Simplifica inserts desde SQL, migraciones y pruebas.
- Es una extensión estándar y ampliamente usada en PostgreSQL moderno.

### `citext`

Usada para correos electrónicos case-insensitive.

Valor frente a solución estándar:

- Evita tener que crear índices funcionales con `lower(email)`.
- Hace que la comparación sea naturalmente insensible a mayúsculas.
- Reduce bugs de login y duplicidad de cuentas.

Alternativa estándar: `text` + `UNIQUE INDEX ON lower(email)`. Funciona, pero es más propenso a errores si alguien consulta sin `lower()`.

### `btree_gist`

Necesaria para usar `EXCLUDE CONSTRAINT` combinando igualdad sobre UUID/int y solapamiento sobre rangos.

Valor frente a solución estándar:

- Permite constraints declarativas contra solapamiento.
- Protege correctamente bajo concurrencia.
- Evita implementar validaciones frágiles en aplicación.

Sin `btree_gist`, habría que usar triggers o locks manuales para horarios, lo cual es más propenso a errores.

---

## Consideraciones para SeaORM 2.0

### UUID

En SeaORM, las columnas UUID deben mapearse normalmente como:

`uuid::Uuid`

Asegurar features:

- `sea-orm` con soporte PostgreSQL.
- crate `uuid`.

### ENUMs

Los ENUMs PostgreSQL deben representarse con `DeriveActiveEnum`.

Ejemplo conceptual:

`enrollment_status` -> enum Rust `EnrollmentStatus`.

Conviene mantener los valores SQL en `snake_case` para facilitar mapeos consistentes.

### `citext`

SeaORM puede tratar `citext` como `String`. La migración debe crear la extensión antes de crear tablas.

### Columnas generadas `daterange` e `int4range`

SeaORM no necesita escribir estas columnas. Se recomienda:

- No incluirlas como campos activos modificables.
- O mapearlas como columnas ignoradas/custom si se genera entidad automáticamente.
- Usarlas principalmente para constraints e índices internos.

### Índices parciales

SeaORM puede no generar cómodamente todos los índices parciales avanzados desde macros de entidad. Recomendación:

- Mantener este DDL como migración SQL manual.
- Usar SeaORM para CRUD y queries.
- No depender de entity generation para recrear constraints avanzadas.

### Relaciones compuestas

El modelo usa algunas FK compuestas para garantizar integridad real:

- `courses(id, school_year_id)`
- `course_subjects(id, course_id)`
- `evaluations(id, course_subject_id)`

SeaORM soporta relaciones, pero las compuestas requieren más cuidado. Para simplificar en el dominio Rust:

- Usar `id` como FK principal en entidades.
- Mantener las columnas redundantes para integridad.
- Validar en servicios que los valores redundantes se asignen correctamente.

### Notas inmutables

La capa de repositorio debería evitar updates directos sobre `student_evaluation_grades`.

Patrón recomendado:

- Insertar nota inicial.
- Para corrección:
  1. Marcar nota vigente con `voided_at`.
  2. Insertar nueva nota con `supersedes_grade_id`.
  3. Ejecutar ambas operaciones en una transacción.

Aunque el DDL no incluye triggers por la restricción del pedido, en producción se recomienda reforzar esta inmutabilidad con permisos SQL o triggers `BEFORE UPDATE/DELETE`.

### Suma de pesos de evaluaciones

La regla “los pesos de evaluaciones por curso/materia/lapso no deben superar 100%” no puede garantizarse con `CHECK`, `UNIQUE` o FK estándar porque depende de sumar múltiples filas.

Opciones:

1. Validarlo en aplicación dentro de transacción `SERIALIZABLE`.
2. Crear un trigger específico con lock por `course_subject_id + term_id`.
3. Modelar plantillas cerradas de evaluación y permitir publicación solo cuando sumen 100%.

En este DDL se deja `weight_percentage BETWEEN 0 AND 100`, pero la suma total debe ser validada fuera de estructura pura.

### Capacidad máxima del curso

La regla “no exceder `max_capacity`” también depende de contar filas en `enrollments`. Debe validarse en aplicación o trigger transaccional. El esquema sí provee índices para hacerlo eficientemente.
