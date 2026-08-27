# Variables de entorno de Stellaria Academy

| Campo | Valor |
|---|---|
| Estado | Vigente |
| Fecha | 2026-06-28 |
| Última revisión manual | 2026-06-28 |
| Audiencia | Desarrolladores, operadores y asistentes de IA |

## Alcance

Describe las variables de entorno que el backend (`stellaria-core`) lee al
arrancar mediante `AppConfig::from_env` en
[`backend/src/config/environment.rs`](../../backend/src/config/environment.rs).
El archivo `.env` es gitignored y se carga con `dotenvy::dotenv()`.

La fuente ejecutable es el código; este documento es un índice. Si hay
contradicción, prevalece `environment.rs`.

## Conexión a la base de datos

| Variable | Requerido | Default | Descripción |
|---|---|---|---|
| `DATABASE_URL` | Sí | — | Connection string de PostgreSQL. La base requiere la extensión `btree_gist` (creada por la migración). `gen_random_uuid()` es built-in desde PG 13. |
| `DB_MAX_CONNECTIONS` | No | `20` | Conexiones máximas del pool. |
| `DB_MIN_CONNECTIONS` | No | `2` | Conexiones mínimas del pool. Error si supera `DB_MAX_CONNECTIONS`. |
| `DB_CONNECT_TIMEOUT_SECS` | No | `10` | Timeout de conexión en segundos. |
| `DB_IDLE_TIMEOUT_SECS` | No | `600` | Timeout de inactividad de conexión en segundos. |

El servidor falla al arrancar si no puede alcanzar PostgreSQL.

## Base de datos de desarrollo con Docker Compose

El repositorio incluye un [`docker-compose.yml`](../../docker-compose.yml) que
levanta PostgreSQL 18 con un volumen persistente montado en
`/var/lib/postgresql` (formato requerido por las imágenes oficiales de
PostgreSQL 18+). Las credenciales por defecto son:

| Variable | Valor |
|---|---|
| `POSTGRES_USER` | `stellaria` |
| `POSTGRES_PASSWORD` | `stellaria` |
| `POSTGRES_DB` | `stellaria_academy` |
| Puerto expuesto | `5432` |

Comandos:

```bash
# Levantar la base de datos (en segundo plano)
docker compose up -d

# Verificar que responde
docker compose exec postgres pg_isready -U stellaria -d stellaria_academy

# Ejecutar migraciones
cd backend
cargo run -p migration -- up

# Detener (los datos se conservan en el volumen)
docker compose stop

# Destruir contenedor y volumen (¡pierdes datos!)
docker compose down -v
```

El archivo [`backend/.env.example`](../../backend/.env.example) contiene los
valores de desarrollo que apuntan a este contenedor. Cópialo a
`backend/.env` antes de arrancar el servidor:

```bash
cp backend/.env.example backend/.env
```

> **Seguridad:** las credenciales del ejemplo son solo para desarrollo local.
> En producción usa contraseñas generadas, un `JWT_SECRET` aleatorio de al menos
> 32 caracteres y rota o elimina `BOOTSTRAP_TOKEN` después del primer uso.

| Variable | Requerido | Default | Descripción |
|---|---|---|---|
| `JWT_SECRET` | Sí | — | Clave HMAC-SHA256. Mínimo 32 caracteres. Rechazada si coincide con placeholders conocidos (`changeme`, `secret`, `supersecret`, etc.). |
| `JWT_ISSUER` | Sí | — | Identificador del emisor del token (`iss`). |
| `JWT_AUDIENCE` | Sí | — | Audiencia esperada del token (`aud`). El backend valida que el token la contenga. |
| `JWT_EXPIRATION_HOURS` | No | `8` | Horas de validez del token. Rango permitido: 1 a 24. |

El token es un JWT HS256 con claims `sub`, `email`, `role`, `iss`, `aud`, `iat`,
`nbf`, `exp` y `jti`. No hay refresh ni revocación en esta etapa.

## Bootstrap

| Variable | Requerido | Default | Descripción |
|---|---|---|---|
| `BOOTSTRAP_TOKEN` | No | — | Secreto opcional para el bootstrap remoto. Si no se establece, el endpoint `/api/v1/auth/bootstrap` responde `404`. Si se establece, la solicitud debe incluir el header `X-Bootstrap-Token` con un valor que coincida en comparación resistente a diferencias temporales. Se recomienda rotar o eliminar este valor después de inicializar el sistema. |

## Servidor HTTP

| Variable | Requerido | Default | Descripción |
|---|---|---|---|
| `SERVER_HOST` | No | `0.0.0.0` | IP donde escucha el servidor. |
| `SERVER_PORT` | No | `3000` | Puerto donde escucha el servidor. |

Axum escucha HTTP plano. La terminación TLS es responsabilidad de un reverse
proxy obligatorio; el puerto interno no debe exponerse directamente a Internet.

## CORS

| Variable | Requerido | Default | Descripción |
|---|---|---|---|
| `CORS_ALLOWED_ORIGINS` | No | `http://localhost:4200` | Lista de orígenes permitidos separada por comas. El wildcard `*` se rechaza en producción. Ejemplo: `https://app.stellaria.edu,https://admin.stellaria.edu`. |

Métodos permitidos: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`. Headers permitidos:
`Content-Type`, `Authorization`. Las credenciales de navegador están
deshabilitadas porque el token se mantiene en memoria.

## Aplicación

| Variable | Requerido | Default | Descripción |
|---|---|---|---|
| `APP_ENV` | No | `development` | Entorno de ejecución. `production` activa validaciones estrictas (rechazo de `*` en CORS). |

## Ejemplo de `.env`

```env
DATABASE_URL=postgres://stellaria:stellaria@localhost:5432/stellaria_academy
JWT_SECRET=dev-secret-replace-this-in-production-32chars
JWT_ISSUER=stellaria-dev
JWT_AUDIENCE=stellaria-web-dev
JWT_EXPIRATION_HOURS=8
SERVER_HOST=0.0.0.0
SERVER_PORT=3000
CORS_ALLOWED_ORIGINS=http://localhost:4200
APP_ENV=development
BOOTSTRAP_TOKEN=dev-bootstrap-token
```

## Referencias

- [`backend/src/config/environment.rs`](../../backend/src/config/environment.rs)
- [`docs/security/hardening.md`](../security/hardening.md)
- [`docs/decisions/0002-api-versioning-and-modular-router-composition.md`](../decisions/0002-api-versioning-and-modular-router-composition.md)
