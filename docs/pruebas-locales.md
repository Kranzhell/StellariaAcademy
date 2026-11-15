# Pruebas locales — usuarios, roles y recetas

Guía para probar Stellaria Academy en local “como si fueras” el director, un
docente, el coordinador o un administrativo. La base de desarrollo se siembra
con la tarea `cargo loco task seed`, que crea todas las cuentas y un colegio
completo (Preescolar, Primaria y Bachillerato).

> **Contraseña compartida por todas las cuentas de demostración:**
> `Stellaria2026!`
>
> El login acepta **usuario o email** en el campo `identifier`.

---

## 1. Levantar el entorno de desarrollo

### 1.1 Requisitos

| Herramienta | Versión / nota |
|---|---|
| Rust | toolchain estable (`rustup`), con `rustfmt` y `clippy` |
| PostgreSQL | 18 (docker compose o instancia local), **sin extensiones** |
| Node.js | 24 |
| pnpm | 11.20 (`packageManager` está fijado en `frontend/package.json`) |

No hace falta instalar `cargo-loco` globalmente: `backend/.cargo/config.toml`
define el alias `loco = "run --"`, así que `cargo loco …` funciona dentro de
`backend/` usando el propio binario del proyecto.

### 1.2 Base de datos

```bash
# Desde la raíz del repo (PostgreSQL 18 en :5432)
docker compose up -d
docker compose ps            # espera el healthcheck "healthy"
```

Credenciales por defecto: usuario `stellaria`, contraseña `stellaria`, base
`stellaria_academy`. Si ya tienes un PostgreSQL escuchando en
`localhost:5432` con ese usuario/clave, puedes omitir `docker compose up -d`.

Copiar el contrato de entorno es opcional en desarrollo:

```bash
cp backend/.env.example backend/.env
```

Los valores por defecto de `config/development.yaml` ya apuntan a la base
local; el binario carga `.env` con `dotenvy` si existe.

### 1.3 Backend (primera vez)

```bash
cd backend
cargo loco db reset          # recrea el schema y aplica m0001/m0002/m0003
cargo loco task seed         # siembra el colegio de demostración
cargo loco start             # API en http://localhost:3000
```

- En desarrollo `auto_migrate: true`: al arrancar se aplican migraciones
  pendientes, pero `db reset` es necesario para partir de cero.
- `cargo loco doctor` diagnostica base de datos y entorno; `cargo loco routes`
  lista las rutas registradas.
- Para el día a día sin borrar datos: `cargo loco db migrate` y luego
  `cargo loco start` (ver §1.6).

### 1.4 Frontend

```bash
cd frontend
pnpm install                 # primera vez o si cambió pnpm-lock.yaml
pnpm start                   # SPA en http://localhost:4200
```

En desarrollo el frontend consume la API en `:3000`
(`frontend/src/environments/environment.development.ts`); CORS ya permite
`http://localhost:4200`. No uses `cargo loco start` como SPA en dev: el
servidor único con estáticos es el modo producción (§6).

### 1.5 Verificación rápida

Con el backend levantado:

```bash
curl -s http://localhost:3000/healthz                 # {"ok":true}
curl -s http://localhost:3000/readyz                  # ping a la BD

curl -s -X POST http://localhost:3000/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"identifier":"director","password":"Stellaria2026!"}'
```

Luego abre `http://localhost:4200` e inicia sesión con `director` /
`Stellaria2026!`.

| Servicio | URL | Notas |
|---|---|---|
| API | `http://localhost:3000` | `/healthz`, `/readyz`, `/api/v1/*` |
| SPA (dev) | `http://localhost:4200` | `pnpm start`, proxy por CORS |
| SPA + API (prod local) | `http://localhost:3000` | requiere `pnpm build` (§6) |

### 1.6 Flujo diario (sin borrar datos)

```bash
git pull

# Terminal 1
cd backend
cargo loco db migrate        # aplica migraciones nuevas, conserva datos
cargo loco start

# Terminal 2
cd frontend
pnpm install --frozen-lockfile
pnpm start
```

Solo usa `cargo loco db reset && cargo loco task seed` cuando quieras volver
al escenario demo desde cero (§5).

### 1.7 Detener el entorno

- `Ctrl+C` en cada terminal para backend y frontend.
- `docker compose stop` pausa PostgreSQL conservando el volumen.
- `docker compose down` lo detiene conservando datos; `docker compose down -v`
  **borra** el volumen (base de datos incluida).

---

## 2. Cuentas sembradas

| Usuario | Email | Rol | Qué imparte / ve |
|---|---|---|---|
| `director` | director@stellaria.edu.ve | director | Todo el colegio |
| `coordinador` | coordinador@stellaria.edu.ve | coordinator | Todo el colegio |
| `administrativo` | administrativo@stellaria.edu.ve | administrative | Lectura general + gestión de estudiantes/representantes/matrículas |
| `docente.preescolar` | preescolar@stellaria.edu.ve | teacher | Preescolar 3.º A: Lengua, Matemática y Ciencias; guía del curso |
| `docente.primaria` | primaria@stellaria.edu.ve | teacher | Primaria 4.º B: 4 materias regulares; lectura de Inglés/Ed. Física como guía |
| `docente.ingles` | ingles@stellaria.edu.ve | teacher | Inglés en Primaria B y Bachillerato C; Ed. Física en Primaria |
| `docente.matematica` | matematica@stellaria.edu.ve | teacher | Matemática en 3.er año C |
| `docente.lengua` | lengua@stellaria.edu.ve | teacher | Lengua y Literatura en 3.er año C |
| `docente.ciencias` | ciencias@stellaria.edu.ve | teacher | Ciencias Naturales en 3.er año C |
| `docente.historia` | historia@stellaria.edu.ve | teacher | Historia de Venezuela en 3.er año C; Profesor Guía de la sección |

### Escenario académico sembrado

- Año escolar **2026-2027 activo**, con los **3 lapsos abiertos**.
- Cursos: Preescolar 3.º A, Primaria 4.º B y Bachillerato 3.er año C.
- 9 estudiantes (`PRE-00x`, `PRI-00x`, `BAC-00x`), cada uno con representante
  vinculado y matrícula activa.
- Aulas, bloques horarios, evaluaciones publicadas, notas por régimen
  (descriptivo, EBRA y numérico), cierres de lapso y cierres anuales.
- En Bachillerato: `BAC-001` y `BAC-002` aprobados; `BAC-003` quedó en
  reparación y la aprobó con 12.50 (`passed_remediation`).
- En Primaria el literal integral del boletín es `A`; el promedio general de
  Bachillerato es `14.00`.

---

## 3. Probar desde la web

1. Abre `http://localhost:4200`.
2. Inicia sesión con `director` / `Stellaria2026!`.
3. Para cambiar de persona: cierra sesión (o usa una ventana incógnita / otro
   perfil) y entra con otra cuenta. El rol viaja en el JWT (`role`) y se deriva
   de `employees.employee_type`; el token dura 8 h por defecto.

Los endpoints que alimentan las pantallas son `GET /api/v1/my-scope` (home de
calificaciones), `GET /api/v1/gradebook` (matriz), `GET
/api/v1/enrollments/{id}/report-card` (boletín), además de los CRUD de
calendario, directorio, matrículas y horarios.

### Matriz de alcance verificada

| Usuario | Materias en `my-scope` | `can_write` |
|---|---|---|
| director / coordinador | 14 (todo el año activo) | 0 en la UI (acceso total por API; el gradebook queda en solo lectura salvo asignación docente) |
| administrativo | 14 (todo el año activo) | 0 (solo lectura) |
| docente.preescolar | 3 | 3 |
| docente.primaria | 6 | 4 (las otras 2 son lectura como guía) |
| docente.ingles | 3 | 3 |
| docente.matematica | 1 | 1 |
| docente.lengua | 1 | 1 |
| docente.ciencias | 1 | 1 |
| docente.historia | 5 (toda su sección) | 1 (Historia; el resto lo ve como guía) |

Prueba sugerida del filtro `TeacherScope`:

- `docente.historia` → gradebook de **Matemática**: aviso de “vista de Docente
  Guía” y matriz bloqueada (`via_homeroom_view = true`, `can_write = false`).
- `docente.matematica` → gradebook de **Historia**: `403 forbidden`.
- `docente.primaria` → sus 4 materias regulares editables; Inglés y Ed. Física
  en solo lectura como guía.

---

## 4. Probar la API con `curl`

### 4.1 Login y alcance

```bash
TOKEN=$(curl -s -X POST http://localhost:3000/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"identifier":"docente.matematica","password":"Stellaria2026!"}' \
  | python3 -c 'import sys,json; print(json.load(sys.stdin)["token"])')

curl -s http://localhost:3000/api/v1/my-scope \
  -H "Authorization: Bearer $TOKEN" | python3 -m json.tool
```

`my-scope` devuelve `id` de cada materia de curso y sus `available_terms`. Con
esos ids puedes pedir el gradebook:

```bash
read CS TERM <<< "$(curl -s http://localhost:3000/api/v1/my-scope \
  -H "Authorization: Bearer $TOKEN" \
  | python3 -c 'import sys,json; s=json.load(sys.stdin)["course_subjects"][0]; print(s["id"], s["available_terms"][0]["id"])')"

curl -s "http://localhost:3000/api/v1/gradebook?course_subject_id=$CS&term_id=$TERM" \
  -H "Authorization: Bearer $TOKEN" | python3 -m json.tool
```

### 4.2 Boletín de una matrícula

Como director/coordinador (o como docente guía del curso):

```bash
DIRECTOR=$(curl -s -X POST http://localhost:3000/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"identifier":"director","password":"Stellaria2026!"}' \
  | python3 -c 'import sys,json; print(json.load(sys.stdin)["token"])')

COURSE=$(curl -s http://localhost:3000/api/v1/my-scope \
  -H "Authorization: Bearer $DIRECTOR" \
  | python3 -c 'import sys,json; print(json.load(sys.stdin)["course_subjects"][0]["course_id"])')

ENROLLMENT=$(curl -s "http://localhost:3000/api/v1/enrollments?course_id=$COURSE&page=1&page_size=20" \
  -H "Authorization: Bearer $DIRECTOR" \
  | python3 -c 'import sys,json; print(json.load(sys.stdin)["items"][0]["id"])')

curl -s "http://localhost:3000/api/v1/enrollments/$ENROLLMENT/report-card" \
  -H "Authorization: Bearer $DIRECTOR" | python3 -m json.tool
```

### 4.3 Comprobar RBAC

```bash
# Sin token → 401
curl -i http://localhost:3000/api/v1/school-years

# Docente de otra materia → 403 (matematica pidiendo el gradebook de Historia)
curl -i "http://localhost:3000/api/v1/gradebook?course_subject_id=<CS_HISTORIA>&term_id=<TERM_ID>" \
  -H "Authorization: Bearer $TOKEN"
```

`401` significa token ausente/expirado; `403` significa autenticado pero fuera
del alcance de esa materia.

---

## 5. Reiniciar la demo

```bash
cd backend
cargo loco db reset          # borra y vuelve a migrar la base de desarrollo
cargo loco task seed         # siembra el escenario completo
```

- `db reset` afecta **solo** la base de desarrollo configurada en
  `DATABASE_URL`; no toca las bases efímeras de tests.
- La tarea `seed` falla de forma explícita si la base ya tiene usuarios:
  primero hay que resetear. No es idempotente.
- El log de la tarea lista todas las credenciales (misma contraseña para todas).

---

## 6. Modo servidor único (producción local)

En desarrollo la SPA vive en `:4200`. Para probar el binario sirviendo **API +
SPA** en el mismo origen y puerto:

```bash
cd frontend && pnpm build
cd ../backend && LOCO_ENV=production cargo loco start
# http://localhost:3000  (SPA + /api/v1)
```

Requiere `PORT`, `DATABASE_URL`, `JWT_SECRET`, `HOST`, `CORS_ALLOWED_ORIGIN` y
`MAILER_*` en el entorno. Alternativa automatizada (levanta el binario, valida
SPA, API, catch-all de errores y login del director):

```bash
tools/scripts/smoke.sh
```

---

## 7. Auditoría de lo que haces

Las acciones críticas que ejecutes con estas cuentas (transiciones de año,
`force_open`, cambio de docente de aula, asignaciones docentes, anulación de
notas, reparaciones y cierres anuales) se registran en `academic_audit_logs`
con `actor_user_id`, `actor_employee_id`, `action`, snapshots
`before_data`/`after_data` y `reason`. Si tienes `psql` a mano:

```sql
SELECT occurred_at, actor_user_id, action, entity_table, reason
FROM academic_audit_logs
ORDER BY occurred_at DESC
LIMIT 20;
```

---

## 8. Problemas frecuentes

| Síntoma | Causa / solución |
|---|---|
| `login` responde `401 invalid_credentials` | Usuario/email o contraseña incorrectos; usa `Stellaria2026!` o resiembra. |
| `401` en cualquier endpoint | Falta `Authorization: Bearer <token>` o el JWT expiró (8 h). |
| `403 forbidden` | Autenticado, pero sin asignación activa ni guía sobre esa materia. |
| La tarea `seed` responde “database already has users” | Corre `cargo loco db reset` antes. |
| `connection refused` en `localhost:5432` | PostgreSQL no está arriba: `docker compose up -d` o revisa el servicio local. |
| `Address already in use` en `:3000` / `:4200` | Otro proceso ocupa el puerto: `PORT=3001 cargo loco start` o `pnpm start --port 4201`. |
| `cargo loco: no such command` | Ejecútalo desde `backend/` (el alias vive en `backend/.cargo/config.toml`). |
| `pnpm: command not found` | Instala pnpm 11 (`corepack enable` o `npm i -g pnpm@11`). |
| Migraciones pendientes o schema desviado tras `git pull` | `cargo loco db migrate`; si el entorno está roto, `db reset` (solo dev). |
| El frontend no conecta | ¿Backend en `:3000`? ¿Abriste `:4200` (dev), no `:3000`? |
| En producción el boot falla por estáticos | Falta `pnpm build` en `frontend/`; `must_exist: true` falla rápido. |
| `can_write = false` para director | Comportamiento decidido: la matriz del gradebook solo se edita con asignación docente activa, aunque la API le permita escribir. |
