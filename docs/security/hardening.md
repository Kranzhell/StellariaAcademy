# Guía de seguridad y hardening de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Borrador vigente |
| Fecha | 2026-06-28 |
| Última revisión manual | 2026-06-28 |
| Clasificación | Documentación interna |

## Alcance

Esta guía separa controles implementados, objetivos aprobados y decisiones
abiertas. Complementa la política pública
[`../SECURITY.md`](../SECURITY.md).

## Principios

- Denegar por defecto.
- Autorizar cada operación protegida en el backend.
- Mantener secretos y credenciales fuera del código y los logs.
- Aplicar defensa en profundidad entre navegador, proxy, API y PostgreSQL.
- Registrar eventos relevantes sin conservar datos sensibles innecesarios.
- No presentar controles objetivo como implementados.

## Estado actual

### Implementado

- Hash Argon2 con sal aleatoria.
- Contraseñas entre 15 y 128 caracteres.
- Hash dummy y respuesta uniforme para credenciales inválidas.
- JWT HS256 con algoritmo fijado explícitamente.
- Claims `sub`, `email`, `role`, `iss`, `aud`, `iat`, `nbf`, `exp` y `jti`.
- Validación de firma, `sub`, `iss`, `aud`, `nbf` y `exp`, con 30 s de tolerancia.
- `JWT_SECRET` obligatorio, mínimo 32 caracteres y sin placeholders conocidos.
- Expiración predeterminada 8 h y máxima 24 h.
- `.env` ignorado por Git.
- Bootstrap transaccional, de un solo uso lógico y con `BOOTSTRAP_TOKEN` opcional.
- Respuesta 404 uniforme para bootstrap deshabilitado, token ausente/inválido o
  sistema ya inicializado.
- Errores de base de datos con mensaje público genérico; `AppError::Internal`
  no expone detalles al cliente.
- RBAC mínimo con `RequirePermission` sobre `employee_type` (ADR-0003).
- Rutas de calendario académico protegidas por autenticación y permisos.
- CORS configurable por entorno con allowlist (`CORS_ALLOWED_ORIGINS`).
- Health checks `/healthz` y `/readyz`.
- Pruebas de integración con testcontainers y PostgreSQL real (ADR-0004).

### No implementado

- ABAC parcial: ADR-0009 (Accepted, 2026-08-10) concreta la superficie de
  alcance por docente sobre `Grade*` + `schedule_slots`; ADR-0010
  (Accepted, 2026-08-11) sustituye D3 (la distinción guía/especialista
  se materializa en `courses.homeroom_teacher_id`, no se infiere por
  query) y extiende D5 con un permiso-de-scope read-only
  (homeroom-view) sobre `student_evaluation_grades` y
  `term_subject_results` para los homeroom-students del guía, sin
  añadir un nuevo `PermissionMarker` en `authz.rs`. La implementación
  efectiva del filtro (D4 + D5 + D5-bis) se cerró en Iteración 10
  (agosto 2026) con 27 specs de integración verdes; el extractor
  `TeacherScope` (`core/scope.rs`) aplica el filtro sobre los
  endpoints de `grading` y `schedule_slots`.
- Escritura de docente: ADR-0011 (Accepted, 2026-08-23) concede
  `EvaluationManage` y `GradeManage` al rol `Teacher` para sus
  `course_subjects`, acotado por `TeacherScope.base_course_subject_ids`
  y por `evaluation.status = 'published'`. La matriz RBAC se mantiene
  en 30 marcadores (sólo se reasignan dos celdas). El backend además
  valida que el contenido de la nota coincida con
  `course_subjects.grading_scale` y rechaza con `400 scale_mismatch`
  los envíos inconsistentes. Iteración 22 implementa el contrato;
  el homeroom-view sigue siendo read-only (`403 forbidden_homeroom_only`
  si un docente intenta escribir sobre una materia que sólo entra por
  homeroom-view). Vínculo de cuentas de estudiantes y representantes
  sigue cerrado por ADR-0008.
- Etiqueta homeroom-view en el frontend: ADR-0010 §D5-bis.3 exige que
  las notas / resultados visibles solo por homeroom-view se marquen
  explícitamente en la UI. Iteración 11 cerró el contrato añadiendo
  el campo `via_homeroom_view: bool` en `GradeResponse` y
  `TermResultResponse` (`grading/dto.rs`) y construyendo el feature
  `grading` en el frontend con badge `data-testid="homeroom-badge"` en
  las 3 listas y los 3 details cuando el flag es `true`.
- TLS, headers de seguridad, timeouts y rate limiting.
- Refresh tokens, revocación y logout en servidor.
- Auditoría de seguridad, recuperación de contraseña y MFA.
- Rotación de secretos y análisis automatizado de seguridad.
- Métricas, alertas y correlación de solicitudes.

## Contraseñas

Política objetivo mientras no exista MFA:

- mínimo 8 y máximo 128 caracteres;
- sin truncamiento silencioso;
- permitir frases y caracteres imprimibles;
- no imponer composición ni rotación periódica arbitrarias;
- forzar cambio ante exposición o compromiso.

El backend aplica un mínimo de 8 y máximo de 128. Esta política ya está
implementada y alineada con NIST SP 800-63B (mínimo 8) y con el riesgo
descrito en la matriz ("Contraseña mínima 8 sin MFA"). La defensa real
contra fuerza bruta descansa en Argon2 y en el rate limiting del
reverse proxy.

Argon2 se configurará explícitamente como Argon2id. Como base mínima, OWASP
recomienda 19 MiB, 2 iteraciones y paralelismo 1. Los parámetros se validarán
con benchmarks en el hardware de despliegue y no dependerán indefinidamente de
defaults de la biblioteca.

## Login

Se mantendrá la respuesta uniforme contra enumeración. Rate limit objetivo:

- 5 intentos por 15 minutos;
- clave compuesta por IP normalizada y correo normalizado;
- valores finales configurables por el operador;
- defensa adicional en el reverse proxy contra abuso distribuido.

Bloqueo temporal y recuperación de acceso siguen abiertos.

## Bootstrap

Diseño objetivo:

- `BOOTSTRAP_TOKEN` es opcional; si falta, el bootstrap remoto queda
  deshabilitado.
- La solicitud exige `X-Bootstrap-Token`.
- La comparación debe ser resistente a diferencias temporales.
- Token ausente o inválido, bootstrap deshabilitado o sistema inicializado
  responden el mismo `404`.
- No se devolverá `409 bootstrap_done`.
- Límite predeterminado: 3 intentos por hora e IP.
- El secreto se elimina o rota inmediatamente después de inicializar.

La restricción por red o una CLI local pueden reforzar el despliegue.

## JWT y sesión

### Estado actual

- Bearer HS256.
- Duración predeterminada 24 horas y máxima 720.
- Claims: `sub`, `email`, `iat`, `exp`.
- Sin refresh, revocación, `iss`, `aud`, `nbf` o `jti`.

### Objetivo

- Access token únicamente en memoria del frontend.
- Recargar o cerrar la aplicación elimina la sesión local.
- Duración predeterminada 8 horas y máxima 24.
- Sin refresh ni revocación en esta etapa.
- Claims obligatorios: `sub`, `iss`, `aud`, `iat`, `nbf`, `exp` y `jti`.
- `nbf` será igual a `iat`; `jti` será único por token.
- El backend no elegirá algoritmo desde el header recibido.
- La clave HMAC tendrá entropía suficiente, almacenamiento externo y
  procedimiento de rotación.

Si se persiste la sesión en el futuro, se usarán access tokens de 15–30 minutos
y refresh tokens rotatorios con detección de reutilización. El almacenamiento
en memoria reduce persistencia frente a XSS, pero no impide acciones desde un
contexto ya comprometido; requiere prevención de XSS y CSP.

## Autorización

El modelo combinado RBAC/ABAC se resuelve por etapas. ADR-0003 fija el
RBAC mínimo (30 marcadores Manage/Read) y [ADR-0009](../decisions/0009-teacher-scope-model.md)
+ [ADR-0010](../decisions/0010-teacher-scope-revision.md) concretan la
superficie de ABAC para `Role::Teacher` (filtro sobre `Grade*` y
`schedule_slots`, sin homeroom-view para `schedule_slots`); la matriz
RBAC se mantiene en 30 marcadores. El extractor `TeacherScope`
implementa la regla: D5 base (teacher_assignments activas + año
activo) + D5-bis (homeroom-view sobre `student_evaluation_grades` y
`term_subject_results` con verificación de enrollment-status). El
resto del ABAC queda como decisión abierta para iteraciones
futuras.

- `AuthUser` autentica, pero no concede permisos.
- Cada endpoint no público autoriza en el backend.
- Guards Angular no son una frontera de seguridad.
- No se publican rutas de negocio antes de definir permisos.
- Los permisos provienen de datos confiables del servidor.
- Los cambios de rol o permiso se auditan.

Debe resolverse el vínculo entre cuentas, estudiantes y representantes
(ADR-0008 lo difiere al primer release).

## CORS

El backend incorporará `CorsLayer` con:

- `CORS_ALLOWED_ORIGINS`, lista separada por comas;
- `http://localhost:4200` permitido en desarrollo;
- rechazo de `*` en producción;
- métodos y headers mínimos, incluido `Authorization`;
- credenciales de navegador deshabilitadas mientras se use Bearer en memoria.

CORS no sustituye autenticación.

## Transporte y proxy

- Axum escucha HTTP plano dentro de la red del despliegue.
- Un reverse proxy obligatorio termina TLS.
- Nginx, Traefik y Caddy siguen como alternativas.
- El proxy redirige HTTP a HTTPS y emite HSTS después de verificar HTTPS.
- También limita requests, aplica timeouts y solo confía headers reenviados por
  proxies conocidos.
- El puerto interno de Axum no se expone directamente a Internet.

## Logs y auditoría

Nunca registrar contraseñas, hashes, JWT, cookies, `Authorization`,
`JWT_SECRET`, `BOOTSTRAP_TOKEN`, `DATABASE_URL` ni payloads personales
completos.

Usar UUID, acción, resultado, timestamp, componente y correlación como datos
mínimos. Sanitizar entradas para evitar inyección de logs.

Eventos mínimos:

- intentos y finalización de bootstrap;
- login exitoso o fallido, bloqueos y recuperación;
- cambios de contraseña, roles y permisos;
- emisión, corrección y anulación de notas;
- acceso a datos sensibles;
- cambios de configuración de seguridad.

Debe decidirse si extender `academic_audit_logs` o crear
`security_audit_logs`. Auditoría y mutación deben compartir transacción cuando
formen una sola operación.

## Errores

`AppError::Internal(String)` actualmente devuelve su texto al cliente y puede
revelar detalles internos. El objetivo es:

- mensaje público constante;
- causa completa solo en logs seguros;
- identificador de correlación;
- errores de configuración nunca expuestos al cliente;
- respuestas de autenticación indistinguibles cuando corresponda.

## Datos, respaldos y dependencias

- Consultas parametrizadas y cuenta PostgreSQL con privilegios mínimos.
- Respaldos cifrados y acceso restringido.
- RPO, RTO, retención y pruebas de restauración aún por definir.
- `Cargo.lock` y `pnpm-lock.yaml` versionados.
- Auditoría de dependencias Rust y pnpm en CI.
- Dependabot, secret scanning y alertas habilitados cuando estén disponibles.
- Acciones y scripts de terceros fijados a versiones revisadas.

## Matriz de riesgos

| Riesgo | Severidad | Estado | Componente | Tratamiento |
|---|---|---|---|---|
| Ausencia de autorización | Crítica | Mitigado | Backend | RBAC mínimo implementado (ADR-0003); ABAC parcial sobre `Grade*` + `schedule_slots` decidido por ADR-0009 e implementado en Iteración 10 (filtro D4 + D5 + D5-bis con 27 specs de integración). Frontend `grading` consume el filtro y etiqueta explícitamente las filas visibles solo por homeroom-view (Iteración 11, ADR-0010 §D5-bis.3). El docente con `Role::Teacher` puede escribir evaluaciones y notas en sus `course_subjects` desde Iteración 22 (ADR-0011), acotado por `TeacherScope.base_course_subject_ids` y por `evaluation.status = 'published'`; las solicitudes inconsistentes con `course_subjects.grading_scale` reciben `400 scale_mismatch` y las que entran sólo por homeroom-view reciben `403 forbidden_homeroom_only`. La matriz RBAC sigue en 30 marcadores. |
| Bootstrap público sin secreto | Alta | Mitigado | Identidad | `BOOTSTRAP_TOKEN` opcional, 404 uniforme y comparación constant-time. |
| Detalles internos en respuestas | Alta | Mitigado | Errores | `AppError` separa mensaje público de causa interna en logs. |
| JWT hasta 720 h sin revocación | Alta | Mitigado | JWT | Máximo 24 h, claims `iss/aud/nbf/jti` implementados. |
| Sin rate limiting | Alta | Abierto | Auth/proxy | Aplicar límites en reverse proxy. |
| Sin TLS | Alta | Abierto | Despliegue | Reverse proxy obligatorio. |
| Sin auditoría de seguridad | Alta | Abierto | Auditoría | Definir almacenamiento y eventos. |
| Contraseña mínima 8 sin MFA | Media | Parcialmente mitigado | Identidad | Mínimo 8 implementado; Argon2 y rate limiting del proxy cubren fuerza bruta. MFA pendiente. |
| CORS ausente | Media | Mitigado | HTTP | Allowlist por entorno implementada. |
| Token frontend sin estrategia implementada | Media | Mitigación definida | Frontend | Mantener en memoria. |
| Sin recuperación segura | Media | Abierto | Identidad | Diseñar antes de implementar. |
| Sin backups/RPO/RTO | Media | Abierto | Operación | Crear runbook y probar restauración. |

## Verificación mínima

- Pruebas de éxito, rechazo y límites.
- Logs y respuestas sin secretos.
- CORS probado con orígenes permitidos y rechazados.
- Tokens expirados, prematuros, con emisor/audiencia incorrectos y firma
  inválida.
- Rate limiting sin bypass trivial.
- Restauración de respaldo validada.
- Dependencias y código analizados con herramientas disponibles.

## Decisiones confirmadas

- Política pública y hardening interno separados.
- Reportes mediante GitHub Private Vulnerability Reporting.
- Contraseña objetivo 8–128 sin MFA (alineada con NIST SP 800-63B).
- Token frontend solo en memoria.
- JWT sin refresh/revocación, default 8 h y máximo 24 h.
- Claims objetivo `iss`, `aud`, `nbf` y `jti`.
- Bootstrap con secreto y respuesta 404 indistinguible.
- CORS por allowlist; wildcard prohibido en producción.
- TLS y HSTS en reverse proxy.
- Auditoría para identidad, permisos y registros académicos sensibles.

## Decisiones abiertas

- Implementación del filtro de alcance ABAC para `Teacher` sobre
  `Grade*` y `schedule_slots` (ADR-0009 fija la superficie, la
  estrategia concreta — extractor / middleware / repo — queda para la
  iteración de código).
- Vínculo de cuentas de estudiantes y representantes.
- Almacenamiento de auditoría de seguridad.
- Tecnología del reverse proxy.
- Bloqueo y recuperación de cuentas.
- RPO, RTO y retención.
- Política futura de refresh y revocación.

## Referencias

- [OWASP Authentication](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html)
- [OWASP Password Storage](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)
- [OWASP REST Security](https://cheatsheetseries.owasp.org/cheatsheets/REST_Security_Cheat_Sheet.html)
- [OWASP Logging](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html)
- [Tower HTTP `CorsLayer`](https://docs.rs/tower-http/0.7.0/tower_http/cors/struct.CorsLayer.html)
