# Stellaria Academy API Reference

**Base URL:** `http://0.0.0.0:3000`

---

## General

- `Content-Type` debe ser `application/json` en toda peticion con cuerpo.
- Las respuestas de error tienen el formato:

```json
{
  "error": "<codigo>",
  "message": "<descripcion legible>"
}
```

### Codigos de error

| HTTP Status | code                  | Significado                                             |
|-------------|-----------------------|---------------------------------------------------------|
| 400         | `validation_error`    | Datos de entrada invalidos (vease `message`)             |
| 401         | `invalid_credentials` | Token ausente, expirado o credenciales incorrectas        |
| 403         | `inactive_user`       | El usuario existe pero su cuenta esta desactivada         |
| 409         | `bootstrap_done`      | Ya existe un usuario; bootstrap ya no esta disponible      |
| 409         | `email_taken`         | El email ya esta registrado                              |
| 500         | `internal_error`      | Error inesperado del servidor                            |
| 500         | `config_error`        | Error de configuracion en el servidor                    |

---

## Autenticacion

Todas las rutas protegidas requieren el header HTTP:

```
Authorization: Bearer <token>
```

El token se obtiene via `POST /auth/login`. Tiene una expiracion configurable (por defecto 24 horas, variable de entorno `JWT_EXPIRATION_HOURS`).

---

## Endpoints

### 1. Bootstrap (Inicializacion del sistema)

Crea el primer usuario del sistema. Solo funciona si no existe ningun usuario en la base de datos.

```
POST /auth/bootstrap
```

**Headers:** Ninguno (publico).

**Request Body:**

| Campo            | Tipo    | Requerido | Validaciones / Valores                                      |
|------------------|---------|-----------|--------------------------------------------------------------|
| `first_names`    | string  | SI        | 1-100 caracteres, sin espacios en blanco unicamente           |
| `last_names`     | string  | SI        | 1-100 caracteres, sin espacios en blanco unicamente           |
| `email`          | string  | SI        | Debe contener `@`, max 254 caracteres, case-insensitive       |
| `password`       | string  | SI        | Entre 8 y 128 caracteres                                     |
| `document_type`  | string? | NO        | `"V"`, `"E"`, `"P"` (debe ir junto con `document_number`)    |
| `document_number`| string? | NO        | Max 30 caracteres (debe ir junto con `document_type`)         |
| `gender`         | string? | NO        | `"male"`, `"female"`, `"other"`. Default: `"unspecified"`     |
| `phone`          | string? | NO        | Libre                                                        |
| `address`        | string? | NO        | Libre                                                        |
| `position`       | string? | NO        | Cargo del empleado (ej: `"Director"`, `"Coordinador"`)        |

**Ejemplo:**

```bash
curl -X POST http://0.0.0.0:3000/auth/bootstrap \
  -H "Content-Type: application/json" \
  -d '{
    "first_names": "Maria Elena",
    "last_names": "Gonzalez Lopez",
    "email": "maria.gonzalez@instituto.edu.ve",
    "password": "una-contrasenia-segura-2026",
    "document_type": "V",
    "document_number": "12345678",
    "gender": "female",
    "phone": "+584241234567",
    "address": "Av. Bolivar, Caracas",
    "position": "Director"
  }'
```

**Respuesta exitosa:** `201 Created`

```json
{
  "user_id": "a1b2c3d4-...",
  "employee_id": "e5f6g7h8-...",
  "person_id": "i9j0k1l2-...",
  "email": "maria.gonzalez@instituto.edu.ve"
}
```

**Posibles errores:**

| Status | code               | Causa                                                    |
|--------|--------------------|----------------------------------------------------------|
| 400    | `validation_error` | Campos invalidos (ver `message`)                          |
| 409    | `bootstrap_done`   | El sistema ya fue inicializado (existe al menos un user)   |
| 409    | `email_taken`      | El email ya esta en uso (respaldo en transaccion)          |

---

### 2. Login (Inicio de sesion)

Autentica un usuario y retorna un token JWT.

```
POST /auth/login
```

**Headers:** Ninguno (publico).

**Request Body:**

| Campo      | Tipo   | Requerido | Validaciones                           |
|------------|--------|-----------|----------------------------------------|
| `email`    | string | SI        | No vacio, debe contener `@`            |
| `password` | string | SI        | Max 128 caracteres                     |

**Ejemplo:**

```bash
curl -X POST http://0.0.0.0:3000/auth/login \
  -H "Content-Type: application/json" \
  -d '{
    "email": "maria.gonzalez@instituto.edu.ve",
    "password": "una-contrasenia-segura-2026"
  }'
```

**Respuesta exitosa:** `200 OK`

```json
{
  "token": "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJhMWIyYzNkNC0uLi4iLCJlbWFpbCI6Im1hcmlhLkBpbnN0aXR1dG8uZWR1LnZlIiwiZXhwIjoxNzQ5MjAwMDAwLCJpYXQiOjE3NDkxMTM2MDB9.xxx",
  "expires_at": "2026-06-07T12:00:00Z",
  "user_id": "a1b2c3d4-...",
  "email": "maria.gonzalez@instituto.edu.ve"
}
```

| Campo         | Descripcion                                                       |
|---------------|-------------------------------------------------------------------|
| `token`       | Token JWT HS256. Usar en el header `Authorization: Bearer <token>` |
| `expires_at`  | Fecha/hora UTC de expiracion en formato ISO 8601                   |
| `user_id`     | UUID del usuario autenticado                                       |
| `email`       | Email del usuario (coincide con el del login)                      |

**Posibles errores:**

| Status | code                 | Causa                                          |
|--------|----------------------|------------------------------------------------|
| 400    | `validation_error`   | Email vacio o password excede 128 caracteres      |
| 401    | `invalid_credentials`| Email no encontrado o password incorrecto          |
| 403    | `inactive_user`      | El usuario existe pero su cuenta no esta activa    |

---

## Uso del token en rutas protegidas

Una vez obtenido el token, toda ruta protegida requiere:

```
Authorization: Bearer eyJhbGciOi...
```

**Ejemplo generico:**

```bash
curl -X GET http://0.0.0.0:3000/some-protected-endpoint \
  -H "Authorization: Bearer eyJhbGciOi..."
```

Si el token esta ausente, malformado, expirado o la firma no coincide, la API responde:

```
401 Unauthorized
{
  "error": "invalid_credentials",
  "message": "Invalid credentials"
}
```

---

## Configuracion via variables de entorno

| Variable                | Default      | Descripcion                                        |
|-------------------------|--------------|----------------------------------------------------|
| `DATABASE_URL`          | **requerido** | Connection string de PostgreSQL                     |
| `JWT_SECRET`            | **requerido** | Clave HMAC-SHA256 de al menos 32 caracteres          |
| `JWT_EXPIRATION_HOURS`  | `24`         | Horas de validez del token (1 a 720)                |
| `SERVER_HOST`           | `0.0.0.0`    | IP donde escucha el servidor                        |
| `SERVER_PORT`           | `3000`       | Puerto donde escucha el servidor                    |
| `DB_MAX_CONNECTIONS`    | `20`         | Conexiones maximas del pool                         |
| `DB_MIN_CONNECTIONS`    | `2`          | Conexiones minimas del pool                         |
| `DB_CONNECT_TIMEOUT_SECS` | `10`       | Timeout de conexion en segundos                     |
| `DB_IDLE_TIMEOUT_SECS`  | `600`        | Timeout de inactividad de conexion en segundos       |

El servidor rechaza iniciar si `JWT_SECRET` es un placeholder conocido (`changeme`, `secret`, `supersecret`, etc.) o tiene menos de 32 caracteres.

---

## Notas de seguridad

- **Rate limiting:** No implementado aun. En produccion colocar un reverse proxy (nginx, traefik) con rate limiting sobre `/auth/*`.
- **CORS:** No configurado. Si el frontend corre en navegador, anadir `tower-http::CorsLayer` en `main.rs`.
- **Bootstrap:** El endpoint `/auth/bootstrap` permanece expuesto tras el primer uso. Considerar deshabilitarlo con un guard condicional o mediante firewall.
