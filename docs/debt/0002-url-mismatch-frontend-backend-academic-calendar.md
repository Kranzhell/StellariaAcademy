# Deuda: desconexión entre rutas del backend y URLs del frontend (academic-calendar)

| Campo | Valor |
|---|---|
| Estado | Cerrado |
| Prioridad | Alta |
| Severidad | Media |
| Área | Frontend (academic-calendar) |
| Fecha de detección | 2026-08-08 |
| Origen | Iteración 6 — fix de URLs en `academic-calendar` |

## Hallazgo

El módulo `academic-calendar` del frontend usaba prefijos `/academic-calendar/` en todas las URLs de la service:

```
/academic-calendar/school-years        → debería ser → /school-years
/academic-calendar/academic-levels     → debería ser → /academic-levels
/academic-calendar/school-years/{id}   → debería ser → /school-years/{id}
/academic-calendar/school-years/{id}/terms → debería ser → /school-years/{id}/terms
/academic-calendar/terms/{id}          → debería ser → /terms/{id}
```

El backend **nunca** tuvo ese prefijo. Las rutas en `mod.rs` siempre fueron rutas relativas limpias (`/school-years`, `/academic-levels`, etc.), y `main.rs` solo anida el módulo bajo `/api/v1`. El prefijo `/academic-calendar` nunca existió en ninguna ruta del backend.

La fuente de verdad en [`docs/reference/API.md`](../../reference/API.md) ya tenía las URLs correctas documentadas.

## Raíz causal

**Asunción sin verificación.** Al implementar el frontend de `academic-calendar` (Iteración 5), se assumiuió que el módulo Axum replicaría el nombre del feature en la URL, patrón común en APIs REST. No se consultó:

1. El `router()` real en `backend/src/modules/academic_calendar/mod.rs`
2. La documentación en `docs/reference/API.md`

El nombre del módulo en el árbol de rutas **no implica** un prefijo en la URL. `main.rs` monta cada dominio con `Router::nest` sin prefijo propio:

```rust
// main.rs (composición real)
Router::nest("/api/v1", api)  // api = merge de todos los domain routers
```

Cada `pub fn router() -> Router<AppState>` define rutas **relativas**. Para `academic_calendar` son simplemente `/school-years`, `/terms`, `/academic-levels`.

## Impacto

- 16 tests de integración del frontend fallaban con errores `Expected: ... found none`
- Los componentes no podían recibir datos del backend en runtime
- El fallo stayed latente durante toda la Iteración 5 porque los tests de componente usan `HttpTestingController` (mock) y nunca golpean el servidor real

## Remediación aplicada (commit `ff36b67`)

- `academic-calendar.service.ts` — 8 endpoints con URL corregida
- `school-years-list.component.ts` — 2 URLs en `routerLink` del template
- 4 archivos `.spec.ts` — URLs en `http.expectOne()` actualizadas

## Mitigación para evitar recurrencia

### 1. Regla de implementación frontend

> **Antes de escribir cualquier URL en un servicio Angular, verificar contra `docs/reference/API.md` Y contra el `router()` real del backend.**

El MAP.md tiene una tabla de rutas que debe mantenerse sincronizada. Para cada nuevo endpoint:

```bash
# Verificar la ruta real en el backend antes de escribir el servicio
grep -n 'route(' backend/src/modules/<domain>/mod.rs
cat docs/reference/API.md | grep -A2 "<domain>"
```

### 2. Contratos de API docs-driven

`API.md` es la fuente de verdad para las URLs HTTP. Cualquier nueva ruta backend debe documentarse allí **en el mismo commit** que la implementación. El frontend debe derivar sus URLs de `API.md`, no de suposiciones.

### 3. Tests de contrato (recomendación futura)

Un test de integración que combine `HttpTestingController` con validación de URLs contra `API.md` detectaría este tipo de desconexión automáticamente. Hasta entonces, la regla manual de verificación cruzada es el mínimo aceptable.

### 4. Nomenclatura de rutas — convención establecida

| Módulo | Ruta base real | Origen de la convención |
|---|---|---|
| `identity` | `/auth/...` | `identity/mod.rs` define `/auth/bootstrap`, `/auth/login` |
| `academic_calendar` | `/school-years`, `/academic-levels`, `/terms` | `academic_calendar/mod.rs` define rutas relativas |
| `directory` | `/people`, `/employees`, `/students`, `/guardians` | `directory/mod.rs` |
| `enrollments` | `/courses`, `/enrollments`, etc. | Verificar `enrollments/mod.rs` |
| `scheduling` | `/classrooms`, `/schedules` | Verificar `scheduling/mod.rs` |
| `grading` | `/evaluations`, `/grades` | Verificar `grading/mod.rs` |

**No hay norma que diga "el prefijo de la URL debe coincidir con el nombre del módulo".** La única autoridad es el `router()` del backend y `API.md`.
