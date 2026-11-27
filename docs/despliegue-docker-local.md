# Despliegue Docker local y prueba tras VS Code Port Forwarding (Etapa 13)

El binario Loco sirve la SPA de Angular y la API en el **mismo puerto**. La
imagen final es `alpine:3.24` + binario musl estático; PostgreSQL 18 corre en un
servicio aparte. No hay secretos en la imagen y el contenedor corre como usuario
sin privilegios (`10001:10001`).

## Requisitos

- Docker daemon accesible; si acabas de añadir tu usuario al grupo `docker`,
  vuelve a entrar en sesión o ejecuta `newgrp docker`.
- Docker Compose (`docker compose` o `docker-compose`) y Buildx opcional.
- Node 26 LTS y pnpm 12.18.0 para el build local.
- Rust ≥ 1.92 (en el entorno de referencia, 1.100.0).
- `x86_64-unknown-linux-musl` y `musl-gcc`:
  ```bash
  sudo pacman -S --needed musl
  rustup target add x86_64-unknown-linux-musl
  ```
  Alternativa sin musl en el host: `tools/scripts/build-docker.sh --multistage`.
- `curl`, `jq` y `openssl` para el smoke.

## 1. Preparar el entorno

```bash
cp .env.prod.example .env.prod
chmod 600 .env.prod
openssl rand -base64 32        # pegar el resultado en JWT_SECRET
```

Edita `.env.prod`:

- `POSTGRES_PASSWORD` y `DATABASE_URL` deben coincidir (si la contraseña lleva
  caracteres reservados de URL, usa percent-encoding).
- `JWT_SECRET` debe ser base64 estándar y decodificar a al menos 32 bytes; la
  app falla en el arranque si no es así.
- `RUN_SEED=false` es el default: deja de sembrar credenciales demo. Ponlo a
  `true` solo en el primer arranque con volumen vacío si quieres el colegio de
  demostración (`director` / `Stellaria2026!`). `smoke-docker.sh` lo fuerza
  para su propio stack, sin tocar tu `.env.prod`.
- `BOOTSTRAP_ENABLED=false` es el default: el alta inicial
  (`POST /api/v1/auth/bootstrap`) responde `403 bootstrap_disabled` y
  `GET /api/v1/auth/public-context` devuelve `setup_available: false`. Para
  crear al Director por primera vez, ponlo a `true`, arranca, completa el alta
  y **vuelve a `false`** antes de exponer el servicio. En Docker la variable se
  pasa al servicio `app` de `docker-compose.prod.yml` (sección `environment`).
- `APP_PORT=3000`; `APP_BIND=127.0.0.1` es suficiente para Port Forwarding.
- `TZ=America/Caracas` viene con `tzdata` en la imagen.

CORS está desactivado en producción: no hay que configurar dominios ni túneles.

## 2. Construir la imagen

```bash
tools/scripts/build-docker.sh --tag stellaria-academy:local
```

El script:

1. compila Angular (`pnpm install --frozen-lockfile && pnpm build`, sin source
   maps y con `apiBaseUrl: '/api/v1'`);
2. compila Rust con `--release --target x86_64-unknown-linux-musl`, el perfil
   `strip + lto thin + codegen-units = 1` y `RUSTFLAGS=-C target-feature=+crt-static`.
   `musl-gcc` se usa solo como compilador C; no se fija como linker porque su
   ELF no-PIE estático hace *segfault* en Alpine 3.24 (el linker por defecto de
   Rust genera static-PIE);
3. verifica que el binario es estático (`ldd` → *not a dynamic executable*);
4. empaqueta solo los artefactos en `.docker-build/`;
5. construye con `docker/Dockerfile.runtime` y reporta el tamaño exacto.

Opciones útiles: `--skip-web`, `--skip-rust`, `--no-cache`, `--prune`,
`--multistage` (para máquinas limpias), `--gnu` (fallback con glibc).

Para verificar que el contexto no incluye documentación ni secretos:

```bash
docker build --check -f Dockerfile .     # si tu Docker soporta --check
# El .dockerignore excluye docs/, .git/, .env*, target/, node_modules/ y tools/.
```

## 3. Levantar y verificar

```bash
docker compose --env-file .env.prod -f docker-compose.prod.yml config -q
RUN_SEED=true tools/scripts/smoke-docker.sh
```

`smoke-docker.sh` hace `up -d --wait`, espera a los healthchecks, ejecuta
`tools/scripts/smoke.sh` contra `http://127.0.0.1:3100` (publica `3100:3000`
para no chocar con un servidor local) y al terminar baja el stack sin borrar el
volumen `stellaria-academy-prod-pgdata`. usa `--port` o `SMOKE_PORT` para otro
puerto.

Comprobaciones incluidas:

- `/`, `/grading/gradebook` → 200 con `index.html`.
- `/api/v1/does-not-exist` → 404 JSON en todos los verbos.
- `/_health`, `/healthz`, `/readyz`.
- Login `director` / `Stellaria2026!` y `/auth/current` (el script fuerza
  `RUN_SEED=true` solo durante la prueba).
- Logo: `PUT` → `GET` con `ETag` → `If-None-Match` → `304`. El logo original se
  restaura al final.
- PDF individual `/enrollments/{id}/report-card/pdf?term_id=...`: `%PDF-`,
  `application/pdf` y `Content-Disposition: attachment`.
- PDF de lote `/courses/{id}/report-cards/pdf?term_id=...`: comprueba el render
  multi-página de Typst dentro de Alpine, con `read_only: true` y `tmpfs: /tmp`.

Para dejar el stack levantado y jugar con la UI:

```bash
tools/scripts/smoke-docker.sh --keep
# o, si ya está levantado:
BASE_URL=http://127.0.0.1:3100 tools/scripts/smoke.sh
```

## 4. Compartir con VS Code Port Forwarding

1. Con el stack levantado, abre el panel **PORTS** de VS Code.
2. **Forward a Port** → `3000` (o el valor de `APP_PORT`).
3. Clic derecho sobre el puerto → **Port Visibility → Public**.
4. Copia la URL `https://<túnel>` y ábrela en otro navegador/dispositivo.
5. Comprueba login, descarga del boletín y vista de identidad del plantel.
   SPA y API van por el mismo origen: no hay CORS ni recompilación.
6. Al terminar: vuelve el puerto a **Private**, detén el forwarding y baja el
   stack.

> Un puerto `Public` con datos demo deja accesibles las credenciales
> `director` / `Stellaria2026!` a quien tenga la URL. Úsalo solo para la prueba.

## 5. Limpieza

```bash
docker compose --env-file .env.prod -f docker-compose.prod.yml down
docker image prune -f
docker builder prune -f
docker images stellaria-academy:local --format '{{.Repository}}:{{.Tag}} {{.Size}}'
docker image inspect stellaria-academy:local --format '{{.Size}}'
```

`down` conserva el volumen de PostgreSQL. Para empezar de cero con otra demo:

```bash
tools/scripts/smoke-docker.sh --reset    # equivale a down -v antes de up
```

No ejecutar `docker volume prune` ni `docker system prune --volumes` si quieres
conservar la base.

## Troubleshooting

| Síntoma | Causa / solución |
|---|---|
| `permission denied while trying to connect to the Docker API` | usuario fuera del grupo `docker`: `newgrp docker` o reiniciar sesión |
| `docker: 'compose' is not a docker command` | instalar `docker-compose` o el plugin de Compose |
| `musl-gcc: not found` | `sudo pacman -S musl` o usar `--multistage` |
| `static path are not found` al arrancar | falta `pnpm build` o las variables `STATIC_DIR`/`STATIC_INDEX` |
| login 401 | base sin seed: `RUN_SEED=true` con volumen vacío, o `cargo loco task seed` |
| `health: starting/unhealthy` | revisar `docker compose logs app postgres`; `/readyz` exige BD viva |
| `409 report_card_incomplete` | el seed demo no está completo; ejecuta con `--reset` |
| puerto ocupado | cambiar `APP_PORT` en `.env.prod` y reenviar ese puerto en VS Code |
| CORS en consola | asegúrate de usar la imagen reconstruida con `cors.enable: false` |

## Referencias

- `docs/operacion-lan.md` — hoja rápida para el técnico del colegio (arranque,
  día a día, backups y recuperación de contraseña).
- ADR-0017 — empaquetado Docker y despliegue tras reverse proxy.
- `tools/scripts/README.md` — detalle de scripts y variables.
