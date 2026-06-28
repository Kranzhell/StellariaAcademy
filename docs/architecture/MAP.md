# Mapa técnico de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha de creación | 2026-06-28 |
| Última revisión manual | 2026-06-28 |
| Audiencia | Desarrolladores y asistentes de IA |

## Alcance

Este documento permite localizar el código mantenido manualmente y entender
cómo se conectan sus piezas. Registra entradas, módulos, rutas, controladores,
servicios, repositorios, DTOs, infraestructura compartida y el frontend.

Quedan fuera del mapa las entidades, relaciones, esquema, migraciones,
restricciones de PostgreSQL, dependencias y versiones del stack. Esos temas
corresponden a los futuros `DATABASE.md`, `ENVIRONMENT.md` y a `AGENTS.md`.

## Estado general

| Área | Estado | Descripción |
|---|---|---|
| Backend | Parcialmente implementado | Identidad está operativa; los demás dominios son stubs. |
| Frontend | Scaffolding | Aplicación Angular standalone sin funcionalidad de negocio. |
| Integración frontend/backend | No implementada | No hay cliente HTTP, proxy, CORS ni consumo de la API. |
| Rutas protegidas | Preparadas, no aplicadas | Existe `AuthUser`, pero ninguna ruta registrada lo utiliza. |

El servicio de identidad también accede directamente a persistencia para
realizar el bootstrap dentro de una sola transacción. Los datos involucrados no
se detallan aquí.

## Mapa del repositorio

| Ruta | Estado | Responsabilidad |
|---|---|---|
| [`backend/src/main.rs`](../../backend/src/main.rs) | Implementado | Arranque, composición manual del router y cierre ordenado. |
| [`backend/src/lib.rs`](../../backend/src/lib.rs) | Implementado | Expone los módulos públicos del backend. |
| [`backend/src/config/`](../../backend/src/config/) | Implementado | Carga y valida configuración de ejecución. |
| [`backend/src/core/`](../../backend/src/core/) | Implementado | Errores, estado, JWT y extracción de autenticación. |
| [`backend/src/modules/`](../../backend/src/modules/) | Parcial | Dominios organizados por controlador, servicio, repositorio y DTO. |
| [`backend/src/entities/`](../../backend/src/entities/) | Generado | Modelos SeaORM; fuera del alcance detallado del mapa. |
| [`backend/migration/`](../../backend/migration/) | Implementado | Evolución de la base de datos; fuera del alcance del mapa. |
| [`frontend/src/`](../../frontend/src/) | Scaffolding | Entrada, componente, configuración, rutas y pruebas iniciales. |
| [`backend/doc/`](../../backend/doc/) | Histórico | Referencias previas pendientes de validación. |
| [`docs/architecture/`](./) | En construcción | Documentación arquitectónica mantenida. |
| [`docs/decisions/`](../decisions/) | Vigente | ADR numerados; comienza con la estructura documental aceptada. |
| [`docs/SECURITY.md`](../SECURITY.md) | Vigente | Política pública de reporte de vulnerabilidades. |
| [`docs/security/`](../security/) | En construcción | Guías internas de seguridad y hardening. |
| [`docs/runbooks/`](../runbooks/) | Pendiente | Destino de guías operativas. |
| [`tools/`](../../tools/) | Reservado | Prompts y scripts auxiliares; actualmente contiene placeholders. |

## Backend

### Composición y configuración

Archivo: [`backend/src/main.rs`](../../backend/src/main.rs)

| Función | Responsabilidad |
|---|---|
| `main` | Carga `.env`, configura trazas, valida configuración, conecta dependencias, construye `AppState`, registra rutas y sirve HTTP. |
| `shutdown_signal` | Espera `Ctrl+C` o `SIGTERM` en Unix para iniciar el cierre ordenado. |

Las rutas se registran manualmente en `main`; los módulos no agregan routers
propios.

Archivo:
[`backend/src/config/environment.rs`](../../backend/src/config/environment.rs)

| Elemento | Responsabilidad |
|---|---|
| `AppConfig` | Conserva configuración del servidor, JWT y pool. |
| `AppConfig::from_env` | Lee variables, aplica valores predeterminados y valida invariantes. |
| `parse_env_or` | Convierte una variable al tipo esperado o devuelve su valor predeterminado. |

Archivo: [`backend/src/config/database.rs`](../../backend/src/config/database.rs)

| Función | Responsabilidad |
|---|---|
| `connect` | Compone el pool y abre la conexión almacenada en `AppState`. |

El detalle de persistencia se documentará en `DATABASE.md` y `ENVIRONMENT.md`.

### Infraestructura compartida

Archivo: [`backend/src/core/errors.rs`](../../backend/src/core/errors.rs)

| Elemento | Responsabilidad |
|---|---|
| `AppError` | Unifica errores de aplicación, validación, configuración y persistencia. |
| `AppError::into_response` | Traduce cada variante a un estado HTTP y cuerpo JSON uniforme. |

Archivo: [`backend/src/core/state.rs`](../../backend/src/core/state.rs)

| Elemento | Responsabilidad |
|---|---|
| `AppState` | Comparte conexión, claves JWT y configuración con Axum. |
| `JwtKeys::new` | Deriva las claves desde el secreto. |
| `JwtKeys::encoding` | Expone la clave para firmar tokens. |
| `JwtKeys::decoding` | Expone la clave para validar tokens. |

Archivo: [`backend/src/core/jwt.rs`](../../backend/src/core/jwt.rs)

| Elemento | Responsabilidad |
|---|---|
| `Claims` | Representa sujeto, correo, emisión y expiración. |
| `Claims::new` | Construye claims y calcula la expiración. |
| `Claims::user_id` | Convierte `sub` a UUID. |
| `encode_token` | Firma claims con HS256. |
| `decode_token` | Valida firma, algoritmo, claims requeridos y expiración. |

Archivo:
[`backend/src/core/extraction.rs`](../../backend/src/core/extraction.rs)

| Elemento | Responsabilidad |
|---|---|
| `AuthUser` | Transporta UUID y correo extraídos de un JWT. |
| `AuthUser::from_request_parts` | Extrae el Bearer token, lo valida y construye `AuthUser`. |

### Módulos funcionales

La declaración central está en
[`backend/src/modules/mod.rs`](../../backend/src/modules/mod.rs).

| Módulo | Estado | Responsabilidad actual o prevista |
|---|---|---|
| `identity` | Implementado | Bootstrap inicial y autenticación. |
| `academic_calendar` | Stub | Años escolares, lapsos y materias globales. |
| `enrollments` | Stub | Inscripciones y asignaciones docentes. |
| `grading` | Stub | Evaluaciones, notas, correcciones y cierre de lapsos. |
| `scheduling` | Stub | Aulas y bloques horarios. |

Los módulos pendientes conservan `controllers.rs`, `services.rs`,
`repositories.rs` y `dto.rs`, pero solo contienen comentarios `TODO`.

### Identidad: rutas y DTOs

Archivo:
[`backend/src/modules/identity/controllers.rs`](../../backend/src/modules/identity/controllers.rs)

| Método y ruta | Función | Protección | Responsabilidad |
|---|---|---|---|
| `POST /auth/bootstrap` | `bootstrap` | Pública | Crea el primer usuario y responde `201`. |
| `POST /auth/login` | `login` | Pública | Autentica y devuelve un JWT. |

Archivo:
[`backend/src/modules/identity/dto.rs`](../../backend/src/modules/identity/dto.rs)

| Tipo | Dirección | Responsabilidad |
|---|---|---|
| `BootstrapRequest` | Entrada | Datos personales, laborales y credenciales iniciales. |
| `BootstrapResponse` | Salida | Identificadores creados y correo. |
| `LoginRequest` | Entrada | Correo y contraseña. |
| `LoginResponse` | Salida | Token, expiración e identidad básica. |

Los campos y restricciones completos corresponden a `API.md`.

### Identidad: servicios

Archivo:
[`backend/src/modules/identity/services.rs`](../../backend/src/modules/identity/services.rs)

| Función | Visibilidad | Responsabilidad |
|---|---|---|
| `bootstrap_user` | Pública | Valida y crea el primer usuario y sus registros asociados en una transacción. |
| `login_user` | Pública | Verifica credenciales y estado activo; emite un JWT. |
| `dummy_hash` | Privada | Proporciona un hash constante para reducir diferencias temporales cuando no existe el usuario. |
| `insert_user_in_txn` | Privada | Inserta el usuario con conversiones explícitas de tipos PostgreSQL. |
| `validate_bootstrap_request` | Privada | Valida correo, contraseña, nombres y coherencia del documento. |
| `validate_login_request` | Privada | Valida los mínimos de la solicitud de acceso. |
| `parse_document_type` | Privada | Convierte `V`, `E` o `P` al tipo interno. |
| `parse_gender` | Privada | Convierte el género textual y aplica `unspecified` por defecto. |
| `hash_password` | Privada | Genera sal aleatoria y produce un hash Argon2. |
| `verify_password` | Privada | Verifica una contraseña contra un hash Argon2. |

### Identidad: repositorios

Archivo:
[`backend/src/modules/identity/repositories.rs`](../../backend/src/modules/identity/repositories.rs)

| Función | Responsabilidad |
|---|---|
| `find_user_by_email` | Busca un usuario por correo sin distinguir mayúsculas y minúsculas. |
| `any_user_exists` | Comprueba si existe algún usuario usando la conexión normal. |
| `any_user_exists_in_txn` | Ejecuta la comprobación dentro de una transacción. |
| `email_taken_in_txn` | Comprueba dentro de una transacción si el correo ya está registrado. |

`any_user_exists` está disponible, pero el flujo actual utiliza la variante
transaccional.

## Frontend

> Nombre del paquete npm y del proyecto Angular: `stellaria-web` (carpeta
> local `frontend/`).

| Archivo o símbolo | Estado | Responsabilidad |
|---|---|---|
| [`frontend/src/main.ts`](../../frontend/src/main.ts) | Scaffolding | Ejecuta `bootstrapApplication`. |
| [`appConfig`](../../frontend/src/app/app.config.ts) | Scaffolding | Registra manejo global de errores y Router. |
| [`routes`](../../frontend/src/app/app.routes.ts) | Vacío | Arreglo de rutas sin entradas. |
| [`App`](../../frontend/src/app/app.ts) | Scaffolding | Componente standalone raíz y título provisional (`stellaria-web`). |
| [`app.html`](../../frontend/src/app/app.html) | Placeholder | Plantilla de Angular CLI y `router-outlet`. |
| [`app.scss`](../../frontend/src/app/app.scss) | Vacío | Estilos del componente raíz. |
| [`styles.scss`](../../frontend/src/styles.scss) | Vacío | Estilos globales. |

Pruebas en
[`frontend/src/app/app.spec.ts`](../../frontend/src/app/app.spec.ts):

| Prueba | Responsabilidad |
|---|---|
| `should create the app` | Comprueba que el componente raíz se instancia. |
| `should render title` | Comprueba el título provisional del scaffolding. |

No existen aún pantallas funcionales, servicios, formularios, guards,
interceptores, cliente HTTP, rutas de negocio, Angular Material/CDK ni
integración con el backend.

## Guía rápida de navegación

| Necesidad | Punto de entrada |
|---|---|
| Modificar rutas HTTP | [`backend/src/main.rs`](../../backend/src/main.rs) y el controlador del dominio |
| Cambiar autenticación | [`identity/services.rs`](../../backend/src/modules/identity/services.rs) |
| Cambiar consultas de identidad | [`identity/repositories.rs`](../../backend/src/modules/identity/repositories.rs) |
| Cambiar payloads de identidad | [`identity/dto.rs`](../../backend/src/modules/identity/dto.rs) |
| Agregar un error | [`core/errors.rs`](../../backend/src/core/errors.rs) |
| Proteger un handler | [`core/extraction.rs`](../../backend/src/core/extraction.rs) |
| Cambiar JWT | [`core/jwt.rs`](../../backend/src/core/jwt.rs) |
| Cambiar configuración | [`config/environment.rs`](../../backend/src/config/environment.rs) |
| Agregar una ruta Angular | [`app.routes.ts`](../../frontend/src/app/app.routes.ts) |
| Cambiar proveedores Angular | [`app.config.ts`](../../frontend/src/app/app.config.ts) |
| Consultar entidades o esquema | [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md) |
| Consultar contratos HTTP | Futuro `docs/reference/API.md` |

## Mantenimiento

Debe actualizarse este mapa en el mismo cambio que:

- agregue, elimine o cambie una ruta backend o frontend;
- cambie la responsabilidad o estado de un módulo;
- agregue o elimine controladores, servicios, repositorios, DTOs o funciones
  relevantes;
- agregue componentes, servicios, formularios, guards, interceptores o
  integraciones frontend;
- cambie la relación entre capas.

No se asigna un responsable nominal: quien cambie la estructura debe actualizar
el mapa y su fecha de última revisión manual.

## Decisiones confirmadas

- El mapa sirve como índice técnico para desarrolladores e IA.
- Registra nombre, responsabilidad y enlace, sin copiar firmas.
- Incluye funciones privadas relevantes.
- Excluye entidades, migraciones, esquema y paquetes.
- Considera histórica la documentación de `backend/doc/` hasta validarla.
- No incorpora diagramas; los flujos se describen en los documentos de diseño.

## Suposiciones

- Los comentarios `TODO` representan intención, no funcionalidad disponible.
- La división actual de cuatro archivos seguirá siendo la base de los módulos
  hasta que una decisión posterior la cambie.

## Pendientes

- Crear `API.md` para contratos HTTP completos.
- Actualizar el mapa cuando el frontend tenga funcionalidad.
- Validar y migrar, archivar o retirar la documentación histórica.

## Riesgos y deuda técnica

- La documentación histórica puede divergir del código.
- Los dominios stub pueden confundirse con funcionalidad si se omite su estado.
- Frontend y backend todavía no tienen integración definida.
- Hay infraestructura de autenticación para rutas, pero ningún endpoint
  protegido que demuestre su uso.
