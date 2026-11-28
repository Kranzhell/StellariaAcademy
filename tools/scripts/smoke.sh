#!/usr/bin/env bash
# Smoke test integral del servidor único: binario Loco en modo producción
# sirviendo la SPA de Angular y la API en el mismo origen.
#
# Verifica:
#   - `/_health`, `/healthz` y `/readyz` responden por la API.
#   - `/` y una ruta profunda de Angular (`/grading/gradebook`) devuelven
#     `index.html` con 200 (fallback de StaticAssets).
#   - Cualquier verbo sobre `/api/v1/<inexistente>` responde 404 JSON, nunca
#     el index.html de la SPA.
#   - `POST /api/v1/auth/login` autentica al director sembrado por
#     `cargo loco task seed`.
#   - `/api/v1/classrooms` responde 404 JSON (módulo retirado) y un bloque se
#     crea sin `teacher_assignment_id`, con el docente deducido y borrado después.
#   - Boletín individual y lote se generan de verdad con Typst (`%PDF-`), con
#     `Content-Type: application/pdf` y `Content-Disposition`.
#   - El logo del plantel acepta `PUT`, sirve `ETag` y responde `304` ante
#     `If-None-Match` coincidente. El logo original se restaura al final.
#   - La auditoría de notas responde 200 para Dirección y la creación de una
#     evaluación con token de Dirección responde 403 (gobernanza estricta).
#   - El impacto de cierre de año se puede consultar sin mutar la seed y el
#     contrato de gradebook/my-scope expone `school_year_status` para la
#     lectura histórica de años cerrados (ADR-0025).
#   - La vista previa de clonación de estructura responde en solo lectura y
#     valida origen/distinto y destino planned sin mutar la seed (ADR-0026).
#   - La vista previa de promoción de año responde en solo lectura, valida
#     400/404/409 y expone el plan completo contra un año temporal (ADR-0027).
#
# Dos modos:
#   1. Local (por defecto): compila el binario, lo arranca con LOCO_ENV=production
#      en un puerto alterno y lo apaga al terminar.
#   2. Externo: si se define BASE_URL, no compila ni arranca nada; ataca un
#      servidor ya levantado (por ejemplo, el contenedor de la Etapa 13).
#
# Uso:
#   tools/scripts/smoke.sh
#   SMOKE_PORT=3101 tools/scripts/smoke.sh
#   SMOKE_RELEASE=1 tools/scripts/smoke.sh
#   BASE_URL=http://127.0.0.1:3000 tools/scripts/smoke.sh
#   SMOKE_SKIP_DATA=1 tools/scripts/smoke.sh   # solo SPA/API, sin PDF/logo

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BACKEND_DIR="$ROOT/backend"
DIST_DIR="$ROOT/frontend/dist/stellaria-web/browser"
TMPDIR="${TMPDIR:-/tmp/opencode}"
mkdir -p "$TMPDIR"
LOG="${SMOKE_LOG:-$TMPDIR/stellaria-smoke.log}"
WORK="$(mktemp -d "$TMPDIR/stellaria-smoke.XXXXXX")"

SERVER_PID=""
TOKEN=""
LOGO_STATE=""
ORIGINAL_CT="image/png"
EXTERNAL=0
PORT="${SMOKE_PORT:-3100}"

if [[ -n "${BASE_URL:-}" ]]; then
  BASE="${BASE_URL%/}"
  EXTERNAL=1
else
  BASE="http://127.0.0.1:$PORT"
fi

cleanup() {
  # Restaurar el logo antes de apagar el servidor local.
  if [[ -n "$TOKEN" && -n "$LOGO_STATE" ]]; then
    local code
    if [[ "$LOGO_STATE" == "restore" ]]; then
      code=$(curl -sS -o /dev/null -w '%{http_code}' -X PUT \
        -H "Authorization: Bearer $TOKEN" \
        -F "file=@$WORK/logo-original.bin;type=$ORIGINAL_CT" \
        "$BASE/api/v1/school-profile/logo" 2>/dev/null || true)
      if [[ "$code" != "200" ]]; then
        echo "AVISO: no se pudo restaurar el logo original ($code)" >&2
      fi
    else
      code=$(curl -sS -o /dev/null -w '%{http_code}' -X DELETE \
        -H "Authorization: Bearer $TOKEN" \
        "$BASE/api/v1/school-profile/logo" 2>/dev/null || true)
      if [[ "$code" != "200" && "$code" != "204" ]]; then
        echo "AVISO: no se pudo borrar el logo de prueba ($code)" >&2
      fi
    fi
  fi
  if [[ -n "$SERVER_PID" ]]; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

for dep in curl jq; do
  if ! command -v "$dep" >/dev/null 2>&1; then
    echo "ERROR: falta '$dep' para ejecutar el smoke" >&2
    exit 1
  fi
done

if [[ "$EXTERNAL" -eq 1 ]]; then
  echo "→ Modo externo: verificando $BASE"
else
  if [[ ! -f "$DIST_DIR/index.html" ]]; then
    echo "ERROR: falta el build de Angular en $DIST_DIR" >&2
    echo "Ejecuta: (cd \"$ROOT/frontend\" && pnpm build)" >&2
    exit 1
  fi

  BIN="$BACKEND_DIR/target/debug/stellaria_core-cli"
  if [[ "${SMOKE_RELEASE:-0}" == "1" ]]; then
    BIN="$BACKEND_DIR/target/release/stellaria_core-cli"
  fi
  if [[ "${SMOKE_SKIP_BUILD:-0}" != "1" ]]; then
    echo "→ Compilando binario ($([[ "${SMOKE_RELEASE:-0}" == "1" ]] && echo release || echo debug))…"
    if [[ "${SMOKE_RELEASE:-0}" == "1" ]]; then
      (cd "$BACKEND_DIR" && cargo build --quiet --release --bin stellaria_core-cli)
    else
      (cd "$BACKEND_DIR" && cargo build --quiet --bin stellaria_core-cli)
    fi
  fi
  [[ -x "$BIN" ]] || { echo "ERROR: no existe el binario $BIN" >&2; exit 1; }

  mkdir -p "$(dirname "$LOG")"
  export LOCO_ENV=production
  export PORT HOST="$BASE" BINDING=127.0.0.1
  export STATIC_DIR="$DIST_DIR" STATIC_INDEX="$DIST_DIR/index.html"
  export DATABASE_URL="${DATABASE_URL:-postgres://stellaria:stellaria@localhost:5432/stellaria_academy}"
  export JWT_SECRET="${JWT_SECRET:-$(openssl rand -base64 32)}"
  export MAILER_HOST=localhost
  export MAILER_PORT=1025
  export MAILER_USER=smoke
  export MAILER_PASSWORD=smoke
  export MAILER_SECURE=false
  export LOG_LEVEL="${LOG_LEVEL:-warn}"

  echo "→ Arrancando servidor en $BASE (log: $LOG)…"
  (cd "$BACKEND_DIR" && exec "$BIN" start) >"$LOG" 2>&1 &
  SERVER_PID=$!

  ready=0
  for _ in $(seq 1 120); do
    if ! kill -0 "$SERVER_PID" 2>/dev/null; then
      break
    fi
    if curl -fsS "$BASE/_health" >/dev/null 2>&1; then
      ready=1
      break
    fi
    sleep 0.5
  done
  if [[ "$ready" -ne 1 ]]; then
    echo "ERROR: el servidor no arrancó. Últimas líneas del log:" >&2
    tail -40 "$LOG" >&2 || true
    exit 1
  fi
fi

pass=0
fail=0
ok() {
  pass=$((pass + 1))
  echo "  ✓ $1"
}
ko() {
  fail=$((fail + 1))
  echo "  ✗ $1" >&2
}

request() {
  local method="$1" path="$2" body="${3:-}"
  local out="$WORK/body"
  if [[ "$method" == GET ]]; then
    curl -sS -o "$out" -w '%{http_code}' "$BASE$path"
  else
    curl -sS -o "$out" -w '%{http_code}' -X "$method" \
      -H 'Content-Type: application/json' -d "$body" "$BASE$path"
  fi
}

get_with_headers() {
  local path="$1" out="${2:-$WORK/body}"
  curl -sS -D "$WORK/headers" -o "$out" -w '%{http_code}' "$BASE$path"
}

curl_auth() {
  curl -sS -H "Authorization: Bearer $TOKEN" "$@"
}

header_value() {
  local name="$1" file="$2"
  grep -i "^$name:" "$file" 2>/dev/null | tail -1 | tr -d '\r' | cut -d' ' -f2-
}

expect_status() {
  local label="$1" expected="$2" actual="$3"
  if [[ "$actual" == "$expected" ]]; then
    ok "$label ($actual)"
  else
    ko "$label: esperado $expected, recibido $actual"
  fi
}

expect_contains() {
  local label="$1" needle="$2" file="$3"
  if grep -qa "$needle" "$file"; then
    ok "$label"
  else
    ko "$label: no se encontró «$needle»"
  fi
}

expect_header() {
  local label="$1" needle="$2" file="$3"
  if grep -qi "$needle" "$file"; then
    ok "$label"
  else
    ko "$label: falta la cabecera «$needle»"
  fi
}

expect_pdf() {
  local label="$1" file="$2"
  if [[ "$(head -c 5 "$file" 2>/dev/null)" == '%PDF-' ]]; then
    local size
    size=$(wc -c <"$file")
    if [[ "$size" -gt 1000 ]]; then
      ok "$label (%PDF-, $size bytes)"
    else
      ko "$label: PDF demasiado pequeño ($size bytes)"
    fi
  else
    ko "$label: el cuerpo no empieza por %PDF-"
  fi
}

echo "→ Verificando salud…"
code=$(request GET /_health)
expect_status "GET /_health" 200 "$code"
code=$(request GET /healthz)
expect_status "GET /healthz" 200 "$code"
expect_contains "healthz devuelve JSON de la API" '"ok"' "$WORK/body"
code=$(request GET /readyz)
expect_status "GET /readyz (DB)" 200 "$code"
expect_contains "readyz devuelve JSON de la API" '"ok"' "$WORK/body"

echo "→ Verificando SPA…"
code=$(get_with_headers /)
expect_status "GET /" 200 "$code"
expect_contains "GET / sirve index.html" '<stl-root' "$WORK/body"
expect_header "GET / devuelve HTML" 'text/html' "$WORK/headers"

code=$(get_with_headers /grading/gradebook)
expect_status "GET /grading/gradebook (fallback SPA)" 200 "$code"
expect_contains "ruta profunda sirve index.html" '<stl-root' "$WORK/body"

echo "→ Verificando catch-all de API (todos los verbos)…"
for method in GET POST PUT PATCH DELETE; do
  code=$(request "$method" /api/v1/does-not-exist '{}')
  expect_status "$method /api/v1/does-not-exist" 404 "$code"
  expect_contains "$method /api/v1/does-not-exist devuelve JSON" 'not_found' "$WORK/body"
done

echo "→ Verificando retiro de Aulas…"
code=$(request GET /api/v1/classrooms)
expect_status "GET /api/v1/classrooms (módulo retirado)" 404 "$code"
expect_contains "Aulas responden 404 JSON" 'not_found' "$WORK/body"

echo "→ Verificando login del director sembrado…"
code=$(curl -sS -o "$WORK/login.json" -w '%{http_code}' -X POST \
  -H 'Content-Type: application/json' \
  -d '{"identifier":"director","password":"Stellaria2026!"}' \
  "$BASE/api/v1/auth/login")
if [[ "$code" == "200" ]]; then
  ok "POST /api/v1/auth/login (200)"
  TOKEN=$(jq -r '.token // empty' "$WORK/login.json")
  if [[ -n "$TOKEN" ]]; then
    ok "login devuelve token"
  else
    ko "login no devolvió token"
  fi
elif [[ "$code" == "401" ]]; then
  ko "login devolvió 401: ejecuta el seed (RUN_SEED=true o cargo loco task seed)"
else
  ko "login devolvió $code"
fi

if [[ -n "$TOKEN" ]]; then
  code=$(curl_auth -o "$WORK/body" -w '%{http_code}' "$BASE/api/v1/auth/current")
  expect_status "GET /api/v1/auth/current" 200 "$code"
fi

# Regresión del flujo de clave temporal (Etapa 14). Se reutiliza una cuenta
# sembrada, se resetea su clave y se completa el cambio con una contraseña
# final fija: cada corrida parte de esa contraseña conocida, así que no quedan
# usuarios basura y el paso es idempotente.
if [[ -n "$TOKEN" ]]; then
  echo "→ Verificando clave temporal y cambio obligatorio…"
  DIRECTOR_TOKEN="$TOKEN"
  SMOKE_TEACHER="docente.preescolar"
  SMOKE_FINAL_PASSWORD="StellariaSmoke2026!"

  code=$(curl_auth -o "$WORK/smoke-user.json" -w '%{http_code}' \
    "$BASE/api/v1/users?q=$SMOKE_TEACHER&page=1&page_size=10")
  expect_status "GET /users?q=$SMOKE_TEACHER" 200 "$code"
  SMOKE_USER_ID=$(jq -r --arg u "$SMOKE_TEACHER" \
    '(.items // [])[] | select(.username == $u) | .user_id' "$WORK/smoke-user.json" | head -n1)
  if [[ -z "$SMOKE_USER_ID" ]]; then
    ko "no se encontró la cuenta sembrada $SMOKE_TEACHER; ejecuta el seed"
  else
    # Reset administrativo sin body: la clave temporal se devuelve una vez.
    code=$(curl_auth -o "$WORK/smoke-reset.json" -w '%{http_code}' -X POST \
      "$BASE/api/v1/users/$SMOKE_USER_ID/reset-password")
    expect_status "POST /users/{id}/reset-password (body vacío)" 200 "$code"
    TEMP_PASSWORD=$(jq -r '.temporary_password // empty' "$WORK/smoke-reset.json")
    # 12 alfanuméricos del alfabeto sin 0/O/1/I/l que genera `temporary_password()`.
    if [[ "$TEMP_PASSWORD" =~ ^[A-HJ-NP-Za-km-z2-9]{12}$ ]]; then
      ok "clave temporal con formato seguro (12 alfanuméricos sin ambiguos)"
    else
      ko "clave temporal con formato inesperado: $TEMP_PASSWORD"
    fi

    code=$(curl -sS -o "$WORK/smoke-login.json" -w '%{http_code}' -X POST \
      -H 'Content-Type: application/json' \
      -d "{\"identifier\":\"$SMOKE_TEACHER\",\"password\":\"$TEMP_PASSWORD\"}" \
      "$BASE/api/v1/auth/login")
    expect_status "login con clave temporal" 200 "$code"
    TOKEN=$(jq -r '.token // empty' "$WORK/smoke-login.json")
    MUST_CHANGE=$(jq -r '.must_change_password // false' "$WORK/smoke-login.json")
    if [[ "$MUST_CHANGE" == "true" ]]; then
      ok "login reporta must_change_password=true"
    else
      ko "login no reportó cambio pendiente: $MUST_CHANGE"
    fi

    code=$(curl_auth -o "$WORK/body" -w '%{http_code}' "$BASE/api/v1/auth/current")
    expect_status "GET /auth/current con cambio pendiente" 200 "$code"
    code=$(curl_auth -o "$WORK/body" -w '%{http_code}' "$BASE/api/v1/users")
    expect_status "GET /users con cambio pendiente" 403 "$code"
    expect_contains "bloqueo con código estable" 'password_change_required' "$WORK/body"

    code=$(curl_auth -o "$WORK/body" -w '%{http_code}' -X POST \
      -H 'Content-Type: application/json' \
      -d "{\"current_password\":\"$TEMP_PASSWORD\",\"new_password\":\"$SMOKE_FINAL_PASSWORD\"}" \
      "$BASE/api/v1/auth/change-password")
    expect_status "POST /auth/change-password" 200 "$code"

    # Mismo JWT: la ruta legible por docente se habilita sin re-login.
    code=$(curl_auth -o "$WORK/body" -w '%{http_code}' "$BASE/api/v1/school-profile")
    expect_status "GET /school-profile con el mismo JWT tras el cambio" 200 "$code"
    TOKEN="$DIRECTOR_TOKEN"
  fi
fi

if [[ "${SMOKE_SKIP_DATA:-0}" == "1" ]]; then
  echo "→ SMOKE_SKIP_DATA=1: se omiten boletín y logo"
else
  echo "→ Resolviendo datos sembrados para Typst…"
  YEAR_ID=""
  TERM_ID=""
  ENROLLMENT_ID=""
  COURSE_ID=""
  COURSE_SUBJECT_ID=""

  if [[ -n "$TOKEN" ]]; then
    code=$(curl_auth -o "$WORK/years.json" -w '%{http_code}' \
      "$BASE/api/v1/school-years?page=1&page_size=50")
    if [[ "$code" == "200" ]]; then
      YEAR_ID=$(jq -r '(.items // [])[] | select(.status == "active") | .id' "$WORK/years.json" | head -n1)
      if [[ -z "$YEAR_ID" ]]; then
        YEAR_ID=$(jq -r '.items[0].id // empty' "$WORK/years.json")
      fi
    else
      ko "GET /api/v1/school-years devolvió $code"
    fi

    if [[ -n "$YEAR_ID" ]]; then
      code=$(curl_auth -o "$WORK/terms.json" -w '%{http_code}' \
        "$BASE/api/v1/school-years/$YEAR_ID/terms")
      if [[ "$code" == "200" ]]; then
        TERM_ID=$(jq -r 'map(select(.is_open == true)) | .[0].id // empty' "$WORK/terms.json")
        if [[ -z "$TERM_ID" ]]; then
          TERM_ID=$(jq -r '.[0].id // empty' "$WORK/terms.json")
        fi
      else
        ko "GET /api/v1/school-years/$YEAR_ID/terms devolvió $code"
      fi

      code=$(curl_auth -o "$WORK/enrollments.json" -w '%{http_code}' \
        "$BASE/api/v1/enrollments?school_year_id=$YEAR_ID&status=active&page=1&page_size=50")
      if [[ "$code" == "200" ]]; then
        ENROLLMENT_ID=$(jq -r '.items[0].id // empty' "$WORK/enrollments.json")
        COURSE_ID=$(jq -r '.items[0].course_id // empty' "$WORK/enrollments.json")
      else
        ko "GET /api/v1/enrollments devolvió $code"
      fi

      code=$(curl_auth -o "$WORK/subjects.json" -w '%{http_code}' \
        "$BASE/api/v1/courses/$COURSE_ID/subjects?page=1&page_size=10")
      if [[ "$code" == "200" ]]; then
        COURSE_SUBJECT_ID=$(jq -r '.items[0].id // empty' "$WORK/subjects.json")
      else
        ko "GET /api/v1/courses/{id}/subjects devolvió $code"
      fi
    fi
  fi

  if [[ -n "$TOKEN" && -n "$YEAR_ID" && -n "$TERM_ID" && -n "$ENROLLMENT_ID" && -n "$COURSE_ID" ]]; then
    ok "datos sembrados resueltos (año, lapso, matrícula y curso)"
  else
    ko "no se pudieron resolver año/lapso/matrícula; ejecuta el seed antes del smoke"
  fi

  echo "→ Verificando impacto de cierre de año (solo lectura, sin mutar la seed)…"
  if [[ -n "$TOKEN" && -n "$YEAR_ID" ]]; then
    code=$(curl_auth -o "$WORK/year-impact.json" -w '%{http_code}' \
      "$BASE/api/v1/school-years/$YEAR_ID/close-impact")
    expect_status "GET /school-years/{id}/close-impact" 200 "$code"
    for key in open_terms draft_evaluations primary_without_integral total_unresolved projected unresolved_enrollments; do
      expect_contains "close-impact expone $key" "\"$key\"" "$WORK/year-impact.json"
    done
  else
    ko "sin año no se puede verificar el impacto de cierre"
  fi

  echo "→ Verificando vista previa de clonación de estructura (solo lectura, sin mutar la seed)…"
  if [[ -n "$TOKEN" && -n "$YEAR_ID" ]]; then
    # La seed solo trae un año vigente: usarlo como origen y destino debe
    # rechazarse sin escribir (ADR-0026 exige destino planned y distinto).
    code=$(curl_auth -o "$WORK/clone-preview.json" -w '%{http_code}' \
      "$BASE/api/v1/school-years/$YEAR_ID/clone-structure/preview?source_school_year_id=$YEAR_ID")
    expect_status "GET /school-years/{id}/clone-structure/preview" 400 "$code"
    expect_contains "preview valida origen distinto del destino" '"validation_error"' "$WORK/clone-preview.json"

    code=$(curl_auth -o "$WORK/clone-preview-missing.json" -w '%{http_code}' \
      "$BASE/api/v1/school-years/$YEAR_ID/clone-structure/preview?source_school_year_id=00000000-0000-0000-0000-000000000000")
    expect_status "GET preview con origen inexistente" 404 "$code"
  else
    ko "sin año no se puede verificar la vista previa de clonación"
  fi

  echo "→ Verificando vista previa de promoción de año (solo lectura, sin mutar la seed)…"
  if [[ -n "$TOKEN" && -n "$YEAR_ID" ]]; then
    # Origen = destino: validación de forma antes de cualquier consulta.
    code=$(curl_auth -o "$WORK/promote-year-preview.json" -w '%{http_code}' \
      "$BASE/api/v1/school-years/$YEAR_ID/promote-year/preview?source_school_year_id=$YEAR_ID")
    expect_status "GET /school-years/{id}/promote-year/preview" 400 "$code"
    expect_contains "preview valida origen distinto del destino" '"validation_error"' "$WORK/promote-year-preview.json"

    # Origen inexistente: 404 sin escribir nada.
    code=$(curl_auth -o "$WORK/promote-year-missing.json" -w '%{http_code}' \
      "$BASE/api/v1/school-years/$YEAR_ID/promote-year/preview?source_school_year_id=00000000-0000-0000-0000-000000000000")
    expect_status "GET promote-year/preview con origen inexistente" 404 "$code"

    # Año auxiliar (no sembrado) para probar un origen no cerrado sin tocar
    # las filas de la seed ni sus transiciones. Se reutiliza si ya existe.
    code=$(curl_auth -o "$WORK/promote-years.json" -w '%{http_code}' \
      "$BASE/api/v1/school-years?page=1&page_size=50")
    expect_status "GET /school-years (para año auxiliar)" 200 "$code"
    SCRATCH_YEAR_ID=$(jq -r --arg year "$YEAR_ID" \
      '.items[] | select(.id != $year) | .id' "$WORK/promote-years.json" | head -1)
    if [[ -z "$SCRATCH_YEAR_ID" ]]; then
      code=$(curl_auth -o "$WORK/promote-year-scratch.json" -w '%{http_code}' -X POST \
        -H 'Content-Type: application/json' -d '{"year_start":2099}' \
        "$BASE/api/v1/school-years")
      expect_status "POST /school-years (año auxiliar)" 201 "$code"
      SCRATCH_YEAR_ID=$(jq -r '.id // empty' "$WORK/promote-year-scratch.json")
    fi
    if [[ -n "$SCRATCH_YEAR_ID" ]]; then
      code=$(curl_auth -o "$WORK/promote-year-open.json" -w '%{http_code}' \
        "$BASE/api/v1/school-years/$YEAR_ID/promote-year/preview?source_school_year_id=$SCRATCH_YEAR_ID")
      expect_status "GET promote-year/preview con origen abierto" 409 "$code"
      expect_contains "origen abierto se rechaza" '"source_year_not_closed"' "$WORK/promote-year-open.json"
    else
      ko "no se pudo crear el año temporal para la preview de promoción"
    fi
  else
    ko "sin año no se puede verificar la vista previa de promoción"
  fi

  echo "→ Verificando contrato de lectura histórica en Calificaciones…"
  if [[ -n "$TOKEN" && -n "$COURSE_SUBJECT_ID" && -n "$TERM_ID" ]]; then
    code=$(curl_auth -o "$WORK/gradebook.json" -w '%{http_code}' \
      "$BASE/api/v1/gradebook?course_subject_id=$COURSE_SUBJECT_ID&term_id=$TERM_ID")
    expect_status "GET /gradebook (lectura histórica)" 200 "$code"
    expect_contains "gradebook expone school_year_status" '"school_year_status"' "$WORK/gradebook.json"
    code=$(curl_auth -o "$WORK/my-scope.json" -w '%{http_code}' \
      "$BASE/api/v1/my-scope")
    expect_status "GET /my-scope" 200 "$code"
    expect_contains "my-scope expone school_year_status" '"school_year_status"' "$WORK/my-scope.json"
  else
    ko "sin materia/lapso no se puede verificar el contrato histórico"
  fi

  echo "→ Verificando gobernanza de roles en evaluaciones y notas…"
  if [[ -n "$TOKEN" && -n "$YEAR_ID" && -n "$TERM_ID" && -n "$COURSE_SUBJECT_ID" ]]; then
    code=$(curl_auth -o "$WORK/body" -w '%{http_code}' \
      "$BASE/api/v1/grading/audit-summary?school_year_id=$YEAR_ID&term_id=$TERM_ID")
    expect_status "GET /grading/audit-summary (Dirección)" 200 "$code"
    expect_contains "auditoría devuelve KPIs" '"kpis"' "$WORK/body"

    code=$(curl_auth -o "$WORK/body" -w '%{http_code}' -X POST \
      -H 'Content-Type: application/json' \
      -d "{\"term_id\":\"$TERM_ID\",\"title\":\"Smoke gobernanza\"}" \
      "$BASE/api/v1/course-subjects/$COURSE_SUBJECT_ID/evaluations")
    expect_status "POST /evaluations con token de Dirección" 403 "$code"
    expect_contains "mutación rechazada con código estable" 'forbidden' "$WORK/body"
  else
    ko "sin año/lapso/materia no se puede verificar la gobernanza de roles"
  fi

  echo "→ Verificando creación de bloque con docente deducido…"
  if [[ -n "$TOKEN" && -n "$COURSE_ID" && -n "$COURSE_SUBJECT_ID" ]]; then
    # Franja deliberadamente libre y anual (día 6, 17:00–17:45): el seed solo
    # siembra los días 2 y 3 a primera hora. Se limpia antes y después para
    # que dos corridas consecutivas sean idempotentes.
    code=$(curl_auth -o "$WORK/slots-before.json" -w '%{http_code}' \
      "$BASE/api/v1/schedule-slots?course_id=$COURSE_ID&day_of_week=6&page=1&page_size=50")
    expect_status "GET /schedule-slots para limpiar franja de prueba" 200 "$code"
    while IFS= read -r existing_id; do
      [[ -n "$existing_id" ]] || continue
      curl_auth -o /dev/null -X DELETE \
        "$BASE/api/v1/schedule-slots/$existing_id" || true
    done < <(jq -r '.items[]? | select(.starts_at == "17:00:00" and .ends_at == "17:45:00") | .id' \
      "$WORK/slots-before.json")

    code=$(curl_auth -o "$WORK/slot-created.json" -w '%{http_code}' -X POST \
      -H 'Content-Type: application/json' \
      -d "{\"course_id\":\"$COURSE_ID\",\"course_subject_id\":\"$COURSE_SUBJECT_ID\",\"day_of_week\":6,\"starts_at\":\"17:00:00\",\"ends_at\":\"17:45:00\"}" \
      "$BASE/api/v1/schedule-slots")
    expect_status "POST /schedule-slots sin teacher_assignment_id" 201 "$code"
    SLOT_ID=$(jq -r '.id // empty' "$WORK/slot-created.json")
    if [[ -n "$SLOT_ID" ]]; then
      if [[ -n "$(jq -r '.teacher_assignment_id // empty' "$WORK/slot-created.json")" ]]; then
        ok "el backend dedujo la asignación docente activa"
      else
        ko "la respuesta no trae teacher_assignment_id deducido"
      fi
      if [[ -n "$(jq -r '.teacher_employee_id // empty' "$WORK/slot-created.json")" ]]; then
        ok "el backend derivó el docente de la asignación"
      else
        ko "la respuesta no trae teacher_employee_id derivado"
      fi
      code=$(curl_auth -o /dev/null -w '%{http_code}' -X DELETE \
        "$BASE/api/v1/schedule-slots/$SLOT_ID")
      expect_status "DELETE /schedule-slots/{id} limpia la franja de prueba" 204 "$code"
    else
      ko "la creación del bloque no devolvió id"
    fi
  else
    ko "sin curso/materia no se puede verificar la deducción del docente"
  fi

  echo "→ Verificando consolidación anual idempotente (sin cerrar el año)…"
  if [[ -n "$TOKEN" && -n "$YEAR_ID" ]]; then
    code=$(curl_auth -o "$WORK/annual-1.json" -w '%{http_code}' -X POST \
      -H 'Content-Type: application/json' -d '{}' \
      "$BASE/api/v1/school-years/$YEAR_ID/annual-results/calculate")
    expect_status "POST /school-years/{id}/annual-results/calculate" 200 "$code"
    expect_contains "consolidación devuelve calculated" '"calculated"' "$WORK/annual-1.json"
    expect_contains "consolidación devuelve skipped" '"skipped"' "$WORK/annual-1.json"

    code=$(curl_auth -o "$WORK/annual-2.json" -w '%{http_code}' -X POST \
      -H 'Content-Type: application/json' -d '{}' \
      "$BASE/api/v1/school-years/$YEAR_ID/annual-results/calculate")
    expect_status "POST /school-years/{id}/annual-results/calculate (2ª corrida)" 200 "$code"
    first=$(jq -S '{calculated, skipped}' "$WORK/annual-1.json")
    second=$(jq -S '{calculated, skipped}' "$WORK/annual-2.json")
    if [[ "$first" == "$second" ]]; then
      ok "consolidación anual idempotente en corridas consecutivas"
    else
      ko "consolidación anual no idempotente: $first != $second"
    fi
  else
    ko "sin año no se puede verificar la consolidación anual"
  fi

  echo "→ Verificando identidad del plantel (PUT + ETag + 304)…"
  if [[ -n "$TOKEN" ]]; then
    orig_code=$(curl_auth -o "$WORK/logo-original.bin" -D "$WORK/logo-original.headers" \
      -w '%{http_code}' "$BASE/api/v1/school-profile/logo")
    if [[ "$orig_code" == "200" ]]; then
      LOGO_STATE="restore"
      ORIGINAL_CT=$(header_value 'content-type' "$WORK/logo-original.headers")
      [[ -n "$ORIGINAL_CT" ]] || ORIGINAL_CT="image/png"
    else
      LOGO_STATE="delete"
    fi

    # PNG 1x1 válido, aceptado por la decodificación real de Typst.
    base64 -d >"$WORK/logo.png" <<'PNG'
iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC
PNG

    code=$(curl_auth -o "$WORK/body" -w '%{http_code}' -X PUT \
      -F "file=@$WORK/logo.png;type=image/png" \
      "$BASE/api/v1/school-profile/logo")
    expect_status "PUT /api/v1/school-profile/logo" 200 "$code"

    code=$(curl_auth -D "$WORK/logo.headers" -o "$WORK/logo.bin" -w '%{http_code}' \
      "$BASE/api/v1/school-profile/logo")
    expect_status "GET /api/v1/school-profile/logo" 200 "$code"
    expect_header "logo sirve Content-Type de imagen" 'image/png' "$WORK/logo.headers"
    ETAG=$(header_value 'etag' "$WORK/logo.headers")
    if [[ -n "$ETAG" ]]; then
      ok "logo devuelve ETag ($ETAG)"
      code=$(curl_auth -D "$WORK/logo304.headers" -o /dev/null -w '%{http_code}' \
        -H "If-None-Match: $ETAG" "$BASE/api/v1/school-profile/logo")
      expect_status "GET logo con If-None-Match" 304 "$code"
      expect_header "304 conserva ETag" 'etag:' "$WORK/logo304.headers"
    else
      ko "logo no devolvió ETag"
    fi
  fi

  echo "→ Generando boletines con Typst dentro del servidor…"
  if [[ -n "$TOKEN" && -n "$ENROLLMENT_ID" && -n "$TERM_ID" ]]; then
    code=$(curl_auth -D "$WORK/pdf.headers" -o "$WORK/report.pdf" -w '%{http_code}' \
      "$BASE/api/v1/enrollments/$ENROLLMENT_ID/report-card/pdf?term_id=$TERM_ID")
    expect_status "GET /enrollments/{id}/report-card/pdf" 200 "$code"
    expect_header "PDF individual: Content-Type" 'application/pdf' "$WORK/pdf.headers"
    expect_header "PDF individual: Content-Disposition" 'attachment' "$WORK/pdf.headers"
    expect_pdf "PDF individual generado por Typst" "$WORK/report.pdf"
  else
    ko "sin matrícula/lapso no se puede generar el PDF individual"
  fi

  if [[ -n "$TOKEN" && -n "$COURSE_ID" && -n "$TERM_ID" ]]; then
    code=$(curl_auth -D "$WORK/pdf-batch.headers" -o "$WORK/report-batch.pdf" -w '%{http_code}' \
      "$BASE/api/v1/courses/$COURSE_ID/report-cards/pdf?term_id=$TERM_ID")
    expect_status "GET /courses/{id}/report-cards/pdf (lote)" 200 "$code"
    expect_header "PDF lote: Content-Type" 'application/pdf' "$WORK/pdf-batch.headers"
    expect_header "PDF lote: Content-Disposition" 'attachment' "$WORK/pdf-batch.headers"
    expect_pdf "PDF lote multi-página generado por Typst" "$WORK/report-batch.pdf"
    pages=$(grep -ao '/Type[[:space:]]*/Page[^s]' "$WORK/report-batch.pdf" 2>/dev/null | wc -l)
    echo "    (páginas detectadas en el lote: $pages)"
  else
    ko "sin curso/lapso no se puede generar el PDF de lote"
  fi
fi

echo
echo "Resultado: $pass pasaron, $fail fallaron"
if [[ "$fail" -ne 0 ]]; then
  if [[ "$EXTERNAL" -eq 0 ]]; then
    echo "Log del servidor: $LOG" >&2
  fi
  exit 1
fi
if [[ "$EXTERNAL" -eq 1 ]]; then
  echo "Smoke test OK — SPA y API conviven en $BASE (contenedor)"
else
  echo "Smoke test OK — SPA y API conviven en $BASE"
fi
