# ADR-0008 — Modelo de cuenta para estudiantes y representantes

- Estado: Aceptado
- Fecha: 2026-08-09
- Decisor: Producto + dirección técnica
- Contexto: Cierre de la decisión abierta arrastrada desde Fase 0; pre-work de Iteración 7 (`directory` CRUD-write)

## Contexto

El modelo de identidad actual de Stellaria Academy está construido alrededor del
perfil `employees`:

- La tabla `users` permite `employee_id` nulo pero no tiene claves foráneas
  hacia `students`, `guardians` ni `people` (ver
  [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md), sección "Identidad").
- El claim `role` del JWT se deriva de `employees.employee_type` en el login
  (ver `backend/src/modules/identity/services.rs`).
- Los permisos implementados en `core/authz.rs` se mapean únicamente desde
  `Role`, que a su vez viene de `EmployeeType` (ADR-0003).
- Los estudiantes y representantes existen como perfiles en `students` y
  `guardians` y se administran desde el módulo `directory`, pero hoy **no
  pueden autenticarse** y, por tanto, no pueden operar sobre el sistema.

La propuesta original
[`0001-student-guardian-account-model.md`](../proposals/0001-student-guardian-account-model.md)
(2026-06-29) registró el bloqueo, evaluó cuatro alternativas (cuenta propia,
sin cuenta, magic link, cuenta familiar) y quedó pendiente de aceptación.

## Decisión

Para el **primer release** de Stellaria Academy, **los estudiantes y
representantes no tienen cuenta en el sistema**. Sus perfiles
(`students`, `guardians`, `student_guardians`) son administrados íntegramente
por personal autenticado (directivos, docentes, administrativos,
coordinadores). Toda la información a la que tienen derecho (notas, horarios,
asistencia, boletines) se entrega fuera de la aplicación — impresos,
correos, llamadas — o, eventualmente, mediante un documento temporal
generado por el directivo (PDF firmado o enlace de un solo uso) sin cuenta
persistente.

Las cuatro alternativas evaluadas se documentan en la propuesta archivada;
aquí solo registramos la aceptación y sus consecuencias.

### Reversibilidad

Esta decisión es **estricta para el primer release** y **no destructiva**.
Si la dirección de la institución solicita acceso directo de estudiantes o
representantes, se reabre la discusión y la migración resultante es
**aditiva**: nuevas columnas opcionales en `users`, nuevos permisos `self`
(`StudentReadSelf`, `GuardianReadRepresented`), y un componente ABAC mínimo
que compara el `subject` del JWT con el `subject` del recurso solicitado.
Ninguno de los datos de `students`, `guardians` o `student_guardians` se
vería afectado.

## Consecuencias

### Positivas

- La app funciona desde el primer release con **solo personal autenticado**;
  el modelo de identidad (`users`, `AuthUser`, `Role`, RBAC) se mantiene
  intacto y no requiere migración.
- **Cero superficie de ataque** adicional: no hay contraseñas, ni
  recuperación, ni MFA, ni bloqueo de cuentas para estudiantes o
  representantes.
- La deuda de seguridad documentada en
  [`../security/hardening.md`](../security/hardening.md) (recuperación de
  contraseña, MFA, bloqueo) **no crece** con cada nuevo actor que se
  autentique.
- Coherente con la decisión confirmada de "una sola persona por despliegue y
  escala modesta" ([`../../CONTEXT.md`](../../CONTEXT.md), sección
  "Restricciones y supuestos operativos").
- Coherente con el principio "una sola persona, un solo rol autoritativo"
  que rige esta etapa del proyecto.

### Negativas

- La UX para representantes es peor: **no pueden consultar en línea** el
  progreso del estudiante. Toda consulta pasa por el personal o por un
  canal externo.
- Si la dirección pide un portal de representantes después del primer
  release, hay que **reabrir el modelo desde cero** y diseñar la migración.
- **No cubre** escenarios donde la normativa local exija acceso directo
  del estudiante a su información; ese caso debe evaluarse con producto
  antes del release si surge.
- El link `student_guardians` y los datos de representantes siguen siendo
  válidos y útiles para el personal, pero **no abren una puerta de acceso**
  por sí mismos.

## Alcance por módulo

| Módulo | Impacto de esta decisión |
|---|---|
| `identity` | Sin cambios. Sigue emitiendo JWT solo para usuarios con `employee_id`. |
| `directory` | CRUD-write sobre `students`, `guardians` y `student_guardians` sigue siendo válido (el personal los administra). El frontend los expone como datos administrados, no como cuentas. |
| `enrollments` | Sin cambios. Las matrículas se operan desde personal. |
| `scheduling` | Sin cambios. Los horarios se consultan desde personal. |
| `grading` | Sin cambios. Las notas las carga el docente; la entrega al estudiante se hace por canales externos. |
| Frontend `directory` | Los formularios de crear/editar estudiante y representante no incluyen campos de credenciales. La UI puede mostrar el documento/link temporal generado por el directivo cuando exista. |

## Pendiente a futuro (no implementar)

Si la dirección lo solicita, reabrir la propuesta y evaluar de nuevo las
cuatro alternativas documentadas, probablemente decantándose por la
**Alternativa 3 (magic link)** por menor superficie de ataque que la
Alternativa 1 y sin requerir el modelo familiar de la Alternativa 4. Este
camino está fuera del alcance del primer release.

## Referencias

- [`../proposals/0001-student-guardian-account-model.md`](../proposals/0001-student-guardian-account-model.md)
  — propuesta original con las cuatro alternativas evaluadas; queda como
  antecedente histórico.
- [`../../CONTEXT.md`](../../CONTEXT.md), secciones "Decisiones confirmadas"
  y "Restricciones y supuestos operativos".
- [`../decisions/0003-minimal-rbac-model.md`](0003-minimal-rbac-model.md) —
  RBAC mínimo vigente; el componente ABAC completo se difiere a una fase
  posterior si surge la necesidad.
- [`../architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md),
  sección "Autenticación y autorización".
- [`../security/hardening.md`](../security/hardening.md), sección
  "Autorización" y "Logs y auditoría".
- [`../../backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md), sección
  "Identidad".