# ADR-0017: Empaquetado Docker ultraligero y despliegue de prueba tras reverse proxy

## Status

Accepted

## Date

2026-11-19

## Context

La Etapa 12 dejó un servidor único funcional: el binario Loco sirve la SPA de
Angular y la API en el mismo puerto, con boletines Typst en memoria e identidad
del plantel configurable. Para compartir un despliegue de prueba hacía falta una
imagen Docker reproducible, pequeña y que no dependiera de secretos ni de un
origen fijo.

El repositorio solo tenía un `docker-compose.yml` de desarrollo para PostgreSQL.
No había Dockerfile. La configuración de producción servía el bundle desde una
ruta relativa al repositorio y exigía un `CORS_ALLOWED_ORIGIN` fijo, incompatible
con un túnel HTTPS de VS Code Port Forwarding cuyo dominio cambia por sesión.

El host de desarrollo dispone de Node 26 LTS, pnpm 12.18.0, Rust 1.100.0 y
glibc 2.44. El target `x86_64-unknown-linux-musl` no venía instalado.

## Decision

- **Build local en dos fases**: `pnpm build` y `cargo build --release` se ejecutan
  en el host; `tools/scripts/build-docker.sh` empaqueta solo el binario,
  `backend/config/production.yaml` y `frontend/dist/stellaria-web/browser` en
  `.docker-build/`. El contexto de Docker contiene únicamente esos artefactos.
- **Binario musl estático como camino principal**. El Dockerfile runtime usa
  `alpine:3.24`, usuario sin privilegios `10001:10001`, `tzdata` con
  `TZ=America/Caracas` y `ca-certificates`. Existe un runtime gnu de respaldo
  (`debian:trixie-slim` + BusyBox para `wget`), precedido de una comprobación de
  la versión máxima de símbolos `GLIBC_*`.
- **`[profile.release]` con `strip = true`, `lto = "thin"` y
  `codegen-units = 1`** para reducir el binario sin cambiar la semántica de
  Typst.
- **Dockerfile multi-stage alternativo**: `node:26-slim` con pnpm 12.18.0 para
  la SPA, `rust:1.100-slim-trixie` con `musl-tools` para la API, y el mismo
  runtime Alpine. Instalaciones apt con `--no-install-recommends` y limpieza de
  `/var/lib/apt/lists/*` en la misma capa. No se usa en CI en esta etapa.
- **CORS desactivado en producción**. SPA y `/api/v1` comparten origen; el
  frontend usa `apiBaseUrl: '/api/v1'`. Así el mismo artefacto sirve tras
  cualquier dominio o túnel sin recompilar. CORS sigue activo en desarrollo.
- **Rutas estáticas por entorno**: `STATIC_DIR` y `STATIC_INDEX` con defaults
  relativos para ejecutar desde `backend/`, y rutas absolutas dentro del
  contenedor. `must_exist: true` falla rápido si falta el bundle.
- **Healthchecks**: se reutilizan `/healthz` y `/readyz` (este último con ping a
  PostgreSQL) en lugar de añadir un endpoint nuevo. Docker usa `/readyz`.
- **Entrypoint no-root**: `docker/entrypoint.sh` ejecuta `db migrate`, aplica
  `task seed` solo si `RUN_SEED=true` (warn y continúa si la base ya está
  sembrada) y hace `exec` del servidor.
- **Orquestación**: `docker-compose.prod.yml` con `postgres:18-alpine`, volumen
  en `/var/lib/postgresql`, `depends_on: service_healthy`, app en
  `127.0.0.1:${APP_PORT:-3000}:3000`, `read_only: true`, `tmpfs: /tmp`,
  `cap_drop: ALL` y `restart: unless-stopped`. No se publica PostgreSQL.
- **Verificación**: `tools/scripts/smoke.sh` acepta `BASE_URL` para atacar un
  servidor ya levantado y comprueba SPA, 404 JSON de API, login, boletín
  individual, **boletín de lote multi-página**, logo con `ETag`/`304` y
  restauración del logo original. `tools/scripts/smoke-docker.sh` orquesta up,
  smoke, tamaño de imagen y down sin borrar el volumen.
- **Zona horaria**: `TZ=America/Caracas` con `tzdata` en la imagen para que
  fechas de boletines y ventanas de lapsos usen hora local.
- **pnpm 12.18.0** fijado en `packageManager`, Docker y CI. CI también pasa a
  Node 26; el job de build Docker en CI queda fuera de esta etapa.

## Alternatives considered

### `scratch` o `gcr.io/distroless/static`

- Advantages: base de imagen aún menor.
- Disadvantages: no tienen `/bin/sh`, por lo que no se puede ejecutar el
  entrypoint con migraciones/seed ni un healthcheck basado en `wget`.
- Reason not chosen: se prioriza operabilidad con un solo contenedor.

### Runtime gnu con glibc del host

- Advantages: no requiere instalar musl.
- Disadvantages: la glibc del host es 2.44, más nueva que la de imágenes ligeras
  estables; riesgo de símbolos no disponibles y runtime mayor.
- Reason not chosen: musl es el camino principal; gnu queda como fallback con
  comprobación explícita.

### CORS con comodín u origen del túnel

- Advantages: permite clientes cross-origin y evita tocar la config.
- Disadvantages: el dominio del túnel cambia por sesión y un comodín ensancha la
  superficie sin necesidad; el SPA es mismo origen.
- Reason not chosen: desactivar CORS en producción es más simple y seguro.

### SPA embebida en el binario (`embedded_assets`)

- Advantages: una sola capa y un solo artefacto.
- Disadvantages: cualquier cambio de frontend obliga a recompilar Rust y crece
  el binario.
- Reason not chosen: se mantiene separación entre build de Angular y de Rust.

## Consequences

### Positive

- Imagen final mínima, sin secretos, sin toolchains ni cachés de build.
- El mismo artefacto funciona detrás de cualquier proxy o túnel HTTPS→HTTP.
- Migraciones y seed reproducibles con una sola variable (`RUN_SEED`).
- El smoke demo prueba que Typst compila PDF individual y lote dentro del
  runtime Alpine y con sistema de archivos de solo lectura.

### Negative

- El build local depende de musl y del target Rust instalado.
- LTO con `codegen-units = 1` aumenta el tiempo de compilación release.
- CORS desactivado impide clientes web cross-origin sin reconfigurar.
- `RUN_SEED` no es idempotente; el entrypoint avisa y continúa.
- Un túnel `Public` expone credenciales de demostración.

### Risks and mitigations

- Risk: fallo de compatibilidad glibc en el fallback. Mitigation: gate con
  `objdump -T` y recomendación de musl o multi-stage.
- Risk: volume de PostgreSQL 18 montado en la ruta antigua. Mitigation:
  `/var/lib/postgresql` (padre de `18/docker`).
- Risk: build multi-stage en CI sin caché. Mitigation: queda fuera de esta
  etapa; el Dockerfile existe para máquinas limpias.
- Risk: `read_only` + `tmpfs` rompe alguna escritura oculta. Mitigation: el
  smoke ejercita migraciones, seed, PDF y logo dentro del contenedor.

## References

- `tools/scripts/build-docker.sh`, `tools/scripts/smoke.sh`,
  `tools/scripts/smoke-docker.sh`
- `Dockerfile`, `.dockerignore`, `docker/Dockerfile.runtime*`,
  `docker/entrypoint.sh`
- `docker-compose.prod.yml`, `.env.prod.example`
- `backend/Cargo.toml`, `backend/config/production.yaml`
- `frontend/angular.json`, `frontend/src/environments/environment.ts`
- ADR-0015 (boletines Typst), ADR-0016 (identidad del plantel)
