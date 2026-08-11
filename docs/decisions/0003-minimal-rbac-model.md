# ADR-0003: Modelo RBAC mínimo basado en `employee_type`

## Status

Accepted (ampliado por ADR-0009)

## Date

2026-06-28

## Context

El backend dispone de un extractor `AuthUser` que autentica mediante JWT, pero no
existe autorización: ninguna ruta verifica permisos y `AuthUser` solo transporta
identidad. La guía de [`hardening.md`](../security/hardening.md) exige
explícitamente *"No se publican rutas de negocio antes de definir permisos"* y
marca la ausencia de autorización como riesgo de severidad crítica.

El modelo de cuentas para estudiantes y representantes sigue abierto
([`CONTEXT.md`](../../CONTEXT.md), decisiones abiertas) y el modelo combinado
RBAC/ABAC completo es una decisión no resuelta. Sin embargo, el dominio
`academic_calendar` es operativa directiva y no requiere acceso de estudiantes ni
representantes, por lo que un modelo mínimo basta para desbloquear su
implementación.

La tabla `employees` dispone de la columna `employee_type`
(`director`, `coordinator`, `administrative`, `teacher`) y `users` se vincula
opcionalmente con `employees` mediante `employee_id`. El login actual ya carga el
usuario; ampliarlo para leer `employee_type` no requiere cambios de esquema.

## Decision

1. Se adopta un modelo **RBAC mínimo**: el rol se deriva de
   `employees.employee_type` en el momento del login y se incrusta como claim
   `role` en el JWT firmado por el servidor.
2. El cliente nunca envía el rol; este proviene exclusivamente de datos
   confiables del servidor.
3. El mapeo `employee_type` → conjunto de `Permission` se define en código
   (`core/authz.rs`), no en base de datos.
4. Se añade un extractor `RequirePermission<P>` que combina `AuthUser` con la
   verificación del claim `role`; devuelve `AppError::Forbidden` (403) si el rol
   no dispone del permiso requerido.
5. Los permisos iniciales cubren solo `academic_calendar`:
   - `AcademicCalendarManage` (escritura): `director`, `coordinator`.
   - `AcademicCalendarRead` (lectura): todos los roles autenticados.
6. ABAC, permisos granulares por recurso, revocación por permiso individual y el
   vínculo de cuentas de estudiantes y representantes quedan **fuera de alcance**
   y se tratan como decisión abierta posterior.

## Alternatives considered

### Usar `AuthUser` como única barrera (cualquier autenticado)

- Advantages:
  - Mínimo esfuerzo; desbloquea dominios inmediatamente.
- Disadvantages:
  - Contradice `hardening.md`, que prohíbe publicar rutas de negocio sin
    permisos definidos.
  - Cualquier usuario autenticado (incluido un docente) podría mutar el calendario
    académico.
  - Genera deuda de seguridad crítica.
- Reason not chosen:
  - El riesgo de seguridad es inaceptable y la guía interna lo prohíbe.

### Diseñar RBAC/ABAC completo antes de cualquier dominio

- Advantages:
  - Sin deuda; modelo definitivo.
  - Resuelve también el acceso de estudiantes y representantes.
- Disadvantages:
  - Requiere resolver el vínculo de cuentas con `students`/`guardians`, que es una
    decisión bloqueante adicional.
  - Retrasa considerablemente el primer dominio de negocio.
  - Introduce complejidad no justificada por `academic_calendar`, que solo
    involucra personal directivo.
- Reason not chosen:
  - El alcance de `academic_calendar` no justifica esperar al modelo completo; un
    RBAC mínimo satisface el requisito de seguridad y permite avanzar.

### Persistir roles y permisos en tablas de base de datos

- Advantages:
  - Permite administración dinámica de permisos sin redeploy.
  - Base para ABAC futuro.
- Disadvantages:
  - Requiere migraciones nuevas y un esquema de administración de roles aún no
    diseñado.
  - Cada request necesitaría una consulta a la base para resolver permisos,
    añadiendo latencia y complejidad.
  - El conjunto de permisos actuales es pequeño y estable.
- Reason not chosen:
  - Prematura para el alcance actual; el mapeo en código es suficiente y reversible
    mediante un ADR futuro.

## Consequences

### Positive

- Las rutas de negocio pueden publicarse con autorización verificada en el
  backend.
- El rol viaja en el JWT firmado, evitando una consulta a la base por request.
- El modelo es simple de auditar: el mapeo `employee_type` → `Permission` está en
  un único archivo.
- Sienta la base para evolucionar hacia ABAC sin reescribir los extractores.

### Negative

- El cambio de rol de un usuario no surte efecto hasta el próximo login (no hay
  revocación de token en esta etapa).
- No soporta permisos por recurso individual (ABAC); cualquier `director` puede
  gestionar todo el calendario académico.
- Añadir un nuevo `employee_type` o permiso requiere cambios en código y
  redeploy.

### Risks and mitigations

- Risk: un token con rol antiguo sigue siendo válido tras un cambio de rol.
  Mitigation: la expiración predeterminada del JWT se reduce a 8 horas
  (ADR-0004 de hardening JWT); documentar la limitación y planear revocación en
  una etapa posterior.
- Risk: alguien forgea el claim `role` desde el cliente.
  Mitigation: el claim se incrusta server-side en un JWT firmado HS256; el
  extractor valida la firma antes de leer el rol.
- Risk: el modelo mínimo se confunde con el modelo definitivo.
  Mitigation: este ADR declara explícitamente el alcance limitado y las
  decisiones abiertas restantes.

## Implementation notes

- `login_user` en `identity/services.rs` hace join `users → employees` para
  obtener `employee_type` y lo añade como claim `role` en `Claims`.
- `core/authz.rs` define `Role`, `Permission` y el mapeo.
- `RequirePermission<P>` implementa `FromRequestParts<AppState>`.
- Los handlers de `academic_calendar` usan `RequirePermission<...>` como
  extractor adicional.
- ABAC completo y cuentas de estudiantes/representantes se registran como
  decisiones abiertas en `TECHNICAL_DESIGN.md`.

## References

- [ADR-0009 — Modelo de alcance para docentes](./0009-teacher-scope-model.md)
  (Accepted, 2026-08-10) — complementa este ADR concretando la superficie
  del filtro `Grade*` + `schedule_slots` para el rol `Teacher` y
  manteniendo el modelo de un solo rol `Teacher`. Resumen de
  decisiones: **D1** Director ≡ Coordinator como superusuarios; **D2**
  un solo `EmployeeType::Teacher`; **D3** distinción
  docente-guía/especialista solo inferible por query; **D4** filtro
  sobre `evaluations`, `student_evaluation_grades`,
  `term_subject_results`, `schedule_slots`; **D5** visibilidad =
  `course_subjects` con asignación activa; **D6** capacidades
  declaradas, estrategia de implementación diferida; **D7** JWT
  intacto + lookup de `employee_id` por request.
- [`docs/security/hardening.md`](../security/hardening.md)
- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md)
- [`CONTEXT.md`](../../CONTEXT.md)
- [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md)
