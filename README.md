# Stellaria

Sistema integral de gestión escolar para **Preescolar y Primaria**, con API y SPA servidas por un mismo binario.
Diseñado para operar incluso **100 % offline en red local**, sin depender de servicios externos.

![Rust](https://img.shields.io/badge/Rust-%2B1.92-orange?style=flat-square)
![Loco](https://img.shields.io/badge/Loco-1.3-blue?style=flat-square)
![SeaORM](https://img.shields.io/badge/SeaORM-2.0-blue?style=flat-square)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-18-blue?style=flat-square)
![Typst](https://img.shields.io/badge/Typst-0.15-8b5cf6?style=flat-square)
![Angular](https://img.shields.io/badge/Angular-22.2-red?style=flat-square)
![Tailwind](https://img.shields.io/badge/Tailwind-4.3-06b6d4?style=flat-square)
![Vitest](https://img.shields.io/badge/Vitest-4.0-yellow?style=flat-square)
![Licencia](https://img.shields.io/badge/license-AGPL--3.0-green?style=flat-square)

## Qué incluye

- **Calendario escolar:** años, lapsos y cierre seguro de lapso y año con promoción.
- **Directorio:** estudiantes, representantes y personal con credenciales de acceso.
- **Académico:** cursos, secciones, pensum heredado y asignación de especialistas.
- **Matrículas:** altas, retiros, traslados, cambio de sección y promoción masiva de año con vista previa.
- **Evaluación:** planillas por etapa. Preescolar usa indicadores descriptivos (Iniciado / En Proceso / Consolidado) y observación; Primaria usa la escala EBRA (`E/B/R/A`) en los lapsos y la escala literal `A–E` en el boletín final.
- **Boletines:** PDF nativos generados con Typst, individuales y por lote.
- **Horarios:** bloques, aulas y detección de solapamientos por curso, docente o aula.
- **Acceso:** cuatro roles derivados del tipo de empleado (director, coordinador, docente y administrativo), con auditoría de las acciones sensibles.

## Arquitectura y stack

Backend Rust con Loco y SeaORM sobre PostgreSQL; frontend Angular standalone compilado y servido por el mismo binario en producción. Las reglas de negocio viven en servicios de dominio independientes de HTTP, con DTOs explícitos y migraciones SeaORM como fuente del esquema.

| Capa | Tecnología | Versión |
|---|---|---|
| Backend | Loco | 1.3 |
| ORM | SeaORM | 2.0 |
| Base de datos | PostgreSQL (sin extensiones) | 18 |
| Motor de boletines | Typst | 0.15 |
| Frontend | Angular | 22.2.7 |
| Estilos | Tailwind CSS | 4.3.3 |
| Tests de frontend | Vitest | 4.0.8 |
| Lenguaje | Rust | ≥ 1.92 |

## Inicio rápido

### Docker Compose

```bash
cp .env.prod.example .env.prod          # rellenar JWT_SECRET y contraseñas
chmod 600 .env.prod
openssl rand -base64 32                 # pegar el resultado en JWT_SECRET
tools/scripts/build-docker.sh --tag stellaria-academy:local
docker compose --env-file .env.prod -f docker-compose.prod.yml up -d --wait
```

La app queda en `127.0.0.1:3000`. Para levantar el stack de prueba con datos de demostración y ejecutar el smoke E2E:

```bash
RUN_SEED=true tools/scripts/smoke-docker.sh   # up → smoke → down (publica 3100:3000)
```

### Desarrollo local

```bash
docker compose up -d                    # PostgreSQL 18 en :5432
cp backend/.env.example backend/.env

cd backend
cargo loco db reset                     # aplica m0001–m0007
cargo loco task seed                    # colegio de demostración
cargo loco start                        # API en :3000
```

Credenciales del seed: `director` / `Stellaria2026!` (el resto de cuentas por rol se muestran en el log de la tarea).

Frontend, en otra terminal:

```bash
cd frontend
pnpm install --frozen-lockfile
pnpm start                              # http://localhost:4200 (proxy/CORS al backend)
```

Smoke del servidor único (requiere base sembrada y build de Angular):

```bash
cd frontend && pnpm build && cd ..
tools/scripts/smoke.sh
BASE_URL=http://127.0.0.1:3000 tools/scripts/smoke.sh   # contra un servidor ya levantado
```

Compuertas de verificación: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test` en `backend/`; `pnpm test` y `pnpm build` en `frontend/`.

## Estructura y documentación

```text
.
├── backend/         API Loco + SeaORM, migraciones, seed y motor Typst
├── frontend/        App Angular standalone (stellaria-web)
├── tools/scripts/   smoke E2E, build Docker, backup y restauración
├── docker/          Dockerfiles y entrypoint del runtime Alpine
├── docs/            reglas de negocio, guías y decisiones arquitectónicas
└── LICENSE          texto íntegro de la GNU AGPL-3.0
```

- [Reglas de negocio y especificación de base de datos](docs/reglas_de_negocio_y_especificaci_n_de_base_de_datos.md)
- [Registro de decisiones arquitectónicas (ADR)](docs/decisions/)
- [Guía de despliegue Docker local](docs/despliegue-docker-local.md)
- [Operación en LAN](docs/operacion-lan.md) · [Pruebas locales](docs/pruebas-locales.md)
- [Convenciones del repositorio](AGENTS.md)

## Licencia y soporte comercial

Stellaria es software libre publicado bajo la **GNU Affero General Public License v3.0** (`AGPL-3.0-only`). Puedes usar, estudiar, modificar y redistribuir el código respetando el texto íntegro de [`LICENSE`](LICENSE); la AGPL exige además ofrecer el código fuente a quienes utilicen el software a través de una red.

Para instituciones educativas que prefieran delegar la operación, hay disponibilidad de soporte, implementación guiada, personalización —incluidas plantillas de boletines— y licenciamiento comercial. Consulta al mantenedor del repositorio para alcance y condiciones.
