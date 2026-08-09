# Propuesta: modelo de cuenta para estudiantes y representantes

> **Aceptada como [ADR-0008](../decisions/0008-student-guardian-account-model.md) — Alternativa 2 (sin cuenta).**
>
> Esta propuesta queda como antecedente histórico. La decisión y sus
> consecuencias viven en el ADR; cualquier reapertura futura parte del ADR y
> vuelve a evaluar las cuatro alternativas documentadas aquí.

| Campo | Valor |
|---|---|
| Estado | Aceptada (movida a [ADR-0008](../decisions/0008-student-guardian-account-model.md)) |
| Fecha | 2026-06-29 |
| Aceptada | 2026-08-09 |
| Autor | opencode (borrador) |
| Audiencia | Decisión de producto y arquitectura |
| Ámbito | Módulos `identity`, `directory` y todos los que dependan de acceso autenticado de estudiantes o representantes |

## Contexto

El modelo actual de identidad y autorización de Stellaria Academy está
diseñado en torno al perfil `employees`:

- La tabla `users` permite `employee_id` nulo y no tiene claves foráneas
  hacia `students`, `guardians` ni `people` (ver
  [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md) sección
  "Identidad").
- El claim `role` del JWT se deriva de `employees.employee_type` durante el
  login (ver `backend/src/modules/identity/services.rs` y
  [`docs/architecture/TECHNICAL_DESIGN.md`](../../architecture/TECHNICAL_DESIGN.md)
  sección "Autenticación y autorización").
- Los permisos implementados en `core/authz.rs` se mapean únicamente desde
  `Role`, que a su vez viene de `EmployeeType` (ver
  [ADR-0003](../decisions/0003-minimal-rbac-model.md)).
- Los estudiantes y representantes existen como perfiles en `students` y
  `guardians` y se administran desde el módulo `directory`, pero no pueden
  autenticarse.

## Bloqueo

Cualquier ruta autenticada para estudiantes o representantes exige resolver
este modelo antes de poder implementar su autorización:

- `RequirePermission<...>` no es suficiente sin una `AuthUser` válida.
- El extractor `AuthUser` requiere un JWT emitido por
  `POST /api/v1/auth/login`, que solo emite tokens para usuarios existentes
  en `users` con un `employee_id` asociado y un rol derivado.
- La auditoría de calificaciones y de cambios académicos sensibles
  (mencionada en [`docs/security/hardening.md`](../security/hardening.md)
  sección "Logs y auditoría") necesita poder registrar al actor del
  cambio, lo que requiere una cuenta autoritativa o un marcador explícito
  del perfil que origina la acción.

El módulo `enrollments` (Fase 1 del roadmap) puede arrancar operando las
matrículas desde un directivo, coordinador o administrativo, por lo que el
bloqueo aparece cuando se requiere que un estudiante o representante haga
acciones por sí mismo:

- consultar sus propias notas (Fase 3);
- consultar sus propios horarios (Fase 2);
- ver la lista de sus representados (Fase 3);
- aprobar o recibir comunicaciones de evaluación.

## Alternativas evaluadas

### Alternativa 1 — Cuenta propia por persona

Cada estudiante o representante con derecho de acceso al sistema tiene su
propia fila en `users`, enlazada por FK a su perfil (`student_id` o
`guardian_id`).

**Descripción técnica:**

- `users` admite `employee_id` nulo **y** nuevas columnas opcionales
  `student_id UUID NULL REFERENCES students(id)` y
  `guardian_id UUID NULL REFERENCES guardians(id)`. La fila de `users`
  debe tener **exactamente una** de las tres FK (`employee_id`,
  `student_id`, `guardian_id`) — invariante que se valida con
  `CHECK` o trigger.
- El login detecta a qué perfil está asociada la cuenta y emite un claim
  `role` específico (`Student`, `Guardian`) además de los permisos
  correspondientes en `core/authz.rs` (`StudentReadSelf`,
  `GuardianReadRepresented`).
- Los servicios verifican que el usuario autenticado solo pueda acceder a
  datos del perfil al que está vinculado, lo que introduce un componente
  ABAC mínimo: el `subject` del JWT se compara con el `subject` del
  recurso solicitado.

**Pros:**

- Trazabilidad fuerte: cada acción queda asociada a una cuenta concreta.
- Permite construir la UI de "mis notas", "mis horarios", "mis
  representados" sin ambigüedad.
- Refuerza el principio "denegar por defecto" porque cada permiso se
  otorga explícitamente a un perfil vinculado.

**Contras:**

- Complejidad de contraseñas y recuperación para cientos o miles de
  cuentas. Argon2 sigue siendo válido, pero la superficie de soporte
  aumenta.
- Riesgo de cuentas inactivas o duplicadas si un estudiante cambia de
  institución o si un representante tiene varios hijos.
- El modelo RBAC debe extenderse significativamente (`Student*`,
  `Guardian*` ya existen a nivel de *gestión*; ahora hacen falta
  variantes *self*).
- La auditoría de calificaciones debe poder registrar al propio estudiante
  cuando consulta, no solo al docente que las carga.

**Impacto en `DATABASE.md`:** nueva migración con FKs adicionales a
`students` y `guardians`, restricción `CHECK` o trigger para "exactamente
uno", índices únicos parciales sobre `users.student_id` y
`users.guardian_id` activos.

**Impacto en `TECHNICAL_DESIGN.md`:** actualización de la sección
"Autenticación y autorización" para reflejar el modelo combinado RBAC/ABAC
y resolver la decisión abierta "Modelo de cuenta para estudiantes y
representantes".

**Complejidad estimada:** alta. Cambia el modelo de identidad completo y
obliga a revisar todos los endpoints que actualmente asumen que el actor
es un empleado.

### Alternativa 2 — Sin cuenta (datos de solo lectura para personal)

Los estudiantes y representantes siguen siendo perfiles de directorio
administrados por el personal, pero **no** se autentican nunca en el
sistema. Toda la información a la que tienen derecho (notas, horarios,
asistencia) se entrega por canales fuera de la aplicación (impresos,
correos, llamadas) o, eventualmente, por una vista pública de solo
lectura sin autenticación para los casos en que la dirección lo autorice.

**Descripción técnica:**

- No se modifica `users` ni `authz`.
- Los servicios de la Fase 3 (`grading`) y Fase 2 (`scheduling`)
  exponen vistas administrativas que el personal usa para responder
  consultas.
- Si más adelante se requiere que un representante descargue un boletín,
  se genera un PDF firmado o un enlace temporal firmado por el
  directivo, sin cuenta persistente.

**Pros:**

- Mínimo viable: la app funciona desde el primer release con solo
  personal autenticado.
- Cero superficie de ataque para cuentas de estudiantes/representantes.
- El modelo RBAC/ABAC completo sigue siendo un pendiente futuro sin
  bloquear el producto.
- Cumple con el principio del proyecto: "una sola persona, un solo rol
  autoritativo" en esta etapa.

**Contras:**

- La UX es peor: el representante no puede consultar "en línea" el
  progreso del estudiante.
- Si la dirección decide exponer un portal de representantes más
  adelante, hay que revisar el modelo desde cero.
- No cubre escenarios donde la normativa local exija acceso directo del
  estudiante a su información.

**Impacto en `DATABASE.md`:** ninguno inmediato.

**Impacto en `TECHNICAL_DESIGN.md`:** se cierra la decisión abierta con
esta alternativa; el modelo combinado RBAC/ABAC se mantiene como
pendiente para una fase posterior.

**Complejidad estimada:** muy baja. No requiere migración ni cambios de
código en esta fase.

### Alternativa 3 — Magic link / acceso por correo

Los estudiantes y representantes reciben un enlace firmado de un solo uso
por correo cuando necesitan hacer una acción concreta (consultar notas,
autorizar una evaluación). El enlace caduca a los pocos minutos y el
acceso resultante es de solo lectura y específico para esa tarea.

**Descripción técnica:**

- `magic_link_tokens` (nueva tabla): token, propósito, expiración, uso,
  perfil asociado.
- Endpoint `POST /api/v1/auth/magic-link/request` (público, con rate
  limit estricto) que envía el correo.
- Endpoint `GET /api/v1/auth/magic-link/redeem?token=...` que emite un
  JWT de corta duración (15–30 min) y scope limitado
  (`GradeReadSelf`, `ScheduleReadSelf`).
- El personal sigue autenticándose con usuario y contraseña como hoy.

**Pros:**

- Evita contraseñas para perfiles que probablemente no las recordarían
  o las compartirían.
- Cada acción queda trazada a un correo verificado.
- Compatible con MFA posterior (el correo ya está validado).

**Contras:**

- Requiere infraestructura de envío de correo electrónico
  transaccional, con configuración SPF/DKIM/DMARC.
- El representante sin correo (escenario común en algunas comunidades)
  queda excluido.
- El modelo sigue sin ser "una cuenta" en sentido estricto, lo que
  dificulta la auditoría continua.
- Coste operativo de mantener la entrega de correo fiable.

**Impacto en `DATABASE.md`:** nueva tabla `magic_link_tokens` y
eventuales campos `email_verified_at` en `students` y `guardians`.

**Impacto en `TECHNICAL_DESIGN.md`:** añade una rama de autenticación
alternativa; mantiene el modelo RBAC/ABAC como pendiente.

**Complejidad estimada:** media. No rompe el modelo actual, pero añade
una superficie de autenticación, código de envío de correo y monitoreo
de entregabilidad.

### Alternativa 4 — Cuenta familiar con perfiles

Una sola cuenta de `users` agrupa a todos los representantes de un
mismo núcleo familiar y a los estudiantes asociados. La cuenta tiene una
contraseña y, al iniciar sesión, ve un selector de perfil para actuar en
nombre de cada representado o de sí mismo.

**Descripción técnica:**

- `users` se asocia a `guardians` (uno o varios) y, transitivamente, a
  los `students` relacionados por `student_guardians`.
- Al hacer login, la respuesta incluye los perfiles accesibles
  (`subjects: [{ kind: "guardian", id, students: [...] }, ...]`) y el
  frontend pide cuál usar.
- La acción se autoriza contra el perfil elegido, no contra la cuenta
  subyacente.

**Pros:**

- Una sola contraseña por familia, fácil de recordar.
- Refleja la realidad organizativa: la familia, no el individuo, suele
  ser la unidad de gestión.
- El representante puede ver a todos sus hijos con un único acceso.

**Contras:**

- La auditoría es ambigua: ¿quién hizo la acción, la persona A o la B
  de la misma cuenta?
- La UI es más compleja: requiere selector de perfil en cada operación
  sensible.
- El modelo RBAC se complica al tener que distinguir "la cuenta" del
  "perfil activo".
- Conflictos en familias extensas o con custodia compartida.

**Impacto en `DATABASE.md`:** la relación pasa de "una cuenta ↔ un
perfil" a "una cuenta ↔ varios perfiles" y se requiere un campo activo
en el JWT.

**Impacto en `TECHNICAL_DESIGN.md`:** cambios profundos en la
sección de autenticación y autorización; introduce el concepto de
"perfil activo" como claim adicional.

**Complejidad estimada:** muy alta. Cambia el modelo de auditoría y la
UX por completo.

## Recomendación tentativa

**Recomiendo la Alternativa 2 (sin cuenta) para el primer release**, con
la Alternativa 1 (cuenta propia) planificada para una fase posterior si
la dirección de la institución lo requiere. Razones:

1. **Coincide con la decisión confirmada de una sola persona por
   despliegue y escala modesta** (ver
   [`CONTEXT.md`](../../CONTEXT.md) sección "Restricciones y supuestos
   operativos"). El personal de la institución es el actor natural del
   sistema en esta etapa.
2. **No introduce dependencias externas** (correo transaccional) ni
   nuevos vectores de seguridad en el MVP.
3. **Mantiene el modelo RBAC actual intacto**, evitando reescribir
   `core/authz.rs`, `AuthUser` y la auditoría.
4. **Es reversible**: si en una fase posterior se requiere la
   Alternativa 1, la migración es aditiva (nuevas columnas en `users`,
   nuevos permisos) y no destructiva sobre los datos existentes.
5. **Reduce la deuda de seguridad** documentada en
   `hardening.md` (recuperación de contraseña, MFA, bloqueo de
   cuentas), que tendría que resolverse por cada nuevo actor que se
   autentique.

Cuando la dirección de la institución solicite acceso directo de
estudiantes o representantes, se reabre esta propuesta y se promueve
un ADR que registre la decisión y la migración asociada.

## Decisión abierta

- ¿Se confirma la Alternativa 2 (sin cuenta) como modelo del primer
  release?
- ¿O se prefiere una de las otras tres alternativas?
- ¿La dirección de la institución ha expresado ya una preferencia que
  invalide la recomendación?

## Referencias

- [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md), sección
  "Identidad".
- [`docs/architecture/TECHNICAL_DESIGN.md`](../../architecture/TECHNICAL_DESIGN.md),
  sección "Autenticación y autorización" y "Decisiones abiertas".
- [`docs/security/hardening.md`](../security/hardening.md), sección
  "Autorización" y "Logs y auditoría".
- [`docs/decisions/0003-minimal-rbac-model.md`](../decisions/0003-minimal-rbac-model.md).
- [`CONTEXT.md`](../../CONTEXT.md), secciones "Decisiones confirmadas" y
  "Decisiones abiertas".
