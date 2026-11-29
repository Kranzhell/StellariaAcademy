---
name: angular-vitest
description: Frontend Angular 22.2 + TypeScript 6 + Vitest 4 (ng test) de Stellaria Academy. Usar al crear o revisar componentes standalone, señales, formularios reactivos, servicios HTTP, guards, utilidades compartidas, componentes stl-* y specs. No aplica a backend ni a estilos (ver stl-design).
---

# Angular 22 + Vitest 4 (Stellaria Academy)

## Versiones reales

| Paquete | Declarado | Resuelto |
|---|---|---|
| `@angular/core`, `common`, `forms`, `router`, `cdk` | `~22.2.7` | **22.2.7** |
| `@angular/cli`, `@angular/build` | `~22.2.7` | **22.2.8** |
| `typescript` | `~6.0.2` | **6.0.3** |
| `vitest` + `jsdom` | `^4.0.8` / `^28` | **4.1.9** / **28.1.0** |
| `rxjs` | `~7.8.0` | **7.8.2** |
| `tailwindcss` | `^4.3.3` | **4.3.3** |

Node 26 LTS, **pnpm 12.18.0** (`packageManager`). Comandos: `pnpm start`,
`pnpm build` (producción, sin source maps), `pnpm test` (= `ng test`, Vitest).

Arquitectura: app Angular standalone, features con lazy loading en
`src/app/features/`, piezas compartidas en `src/app/shared/`. **Sin Angular
Material**.

## Reactividad y templates

- Componentes `standalone: true`, `imports` explícitos y rutas cargadas con
  `loadChildren`/`loadComponent`.
- Estado local con `signal()`, derivados con `computed()`; entrada/salida con
  `input()` y `output()`. DI con `inject()` (sin constructores para servicios).
- Control flow nativo `@if` / `@for (…; track …)` / `@switch`. No usar
  `*ngIf`/`*ngFor` (el repo tiene 0).
- Nombres y utilidades del dominio en `core/utils/` y `features/*/utils/`;
  tipos de respuesta en `*.types.ts` de cada feature.

```ts
@Component({ selector: 'stl-ejemplo', standalone: true, imports: [CommonModule] })
export class EjemploComponent {
  private readonly session = inject(SessionService);
  protected readonly visible = computed(() => this.session.role() === 'director');
  readonly changed = output<string>();
}
```

## Formularios reactivos

- `FormGroup` / `FormControl` tipados, `[formGroup]` + `formControlName`.
  Validadores compartidos en `src/app/core/validators/` (`form.validators.ts`,
  `date.validators.ts`).
- Los componentes `stl-*` son `ControlValueAccessor`: se enchufan con
  `formControlName` o `[formControl]`. Reciben `invalid` y `touched` **explícitos**
  (no inyectan `NgControl`).
- `stl-text-input` solo acepta tipos texto (`text|email|search|tel|url`): para
  números usa un control con `type="number"` propio o la máscara correspondiente
  (`shared/masks/`).
- `stl-form-dialog` **exige `[formId]="createFormId"`**: sin él el footer
  renderiza `form=""` y `(ngSubmit)` nunca dispara. Usa `[customFooter]` con un
  `TemplateRef` cuando el footer debe cambiar (reintentos, acciones extra).
- `stl-confirm-dialog` no tiene slot de error ni estado `submitting`: muestra el
  fallo fuera del diálogo. `stl-wizard-form-dialog` emite `cancel` **sin**
  `openChange`: el consumidor debe cerrarlo.

## HTTP, sesión y permisos

- `inject(HttpClient)` en servicios de feature; `environment.apiBaseUrl` con
  prefijo `/api/v1`. DTOs en `*.types.ts`, nunca `any`.
- Interceptors en `core/http/`: `base-url`, `auth`, `error` (decodifican el
  cuerpo `{ error, description }` y exponen reintento). Errores tipados en
  `core/errors/` (`AppError`, `ApiError`).
- `SessionService` / `ProfileService` mantienen rol, expiración y el flag
  `must_change_password`; el interceptor redirige a `/identity/change-password`
  ante `403 password_change_required`.
- Guards en `core/auth/`: `authGuard`, `roleGuard`, `permissionGuard`,
  `homeroomGuard`, `passwordChangeGuard`, `wildcardRedirectGuard` y
  `PendingRedirectService`. La matriz `permissions.ts` es espejo del backend.
- Nunca filtrar en cliente lo que el servidor ya recorta con `TeacherScope`
  (`GET /courses`, `GET /enrollments`, `GET /grading/my-scope`).

## Utilidades que ya existen (reutilizar)

| Utilidad | Ruta | Para qué |
|---|---|---|
| `fetchAllPages<T>` | `core/utils/fetch-all-pages.util.ts` | Evita `page_size:100`; tope 20 páginas con error `fetchAllPages: tope de … páginas alcanzado` |
| `courseSelectOptions` | `features/enrollment/utils/course-select-options.ts` | Opciones etiquetadas `Nivel «Sección»` con `group`/`disabled` |
| `personName`, `optionalDocument` | `core/utils/person-name.ts`, `features/directory/utils/` | `Apellidos, Nombres` y documento opcional |
| `parseLocalDate`/`toIsoDate` | `core/utils/local-date.ts` | Fechas sin desfase de zona |
| `downloadFile`, `copyToClipboard` | `core/utils/` | Blobs (PDF) y copia con fallback LAN HTTP |
| Máscaras | `shared/masks/` | documento, teléfono, código, entero |

## Catálogo práctico de componentes `stl-*`

Todos están en `frontend/src/app/shared/` y son standalone. Inventario completo
en `docs/flujos-ui-ux.md` §13.

| Selector | Inputs/outputs clave | Contrato que conviene recordar |
|---|---|---|
| `stl-form-dialog` | `open, title, submitLabel, submitting, errorMessage, formId, customFooter` / `openChange, cancel` | `<dialog>` nativo con focus trap + ESC; `formId` obligatorio |
| `stl-wizard-form-dialog` | `open, title, steps, currentStep, submitting, formId` / `openChange, cancel, next, previous, submit` | Footer propio; `cancel` no cierra solo |
| `stl-wizard-steps` | `steps, currentIndex` | Stepper presentacional |
| `stl-confirm-dialog` | `open, title, message, confirmTone` / `openChange, confirm, cancel` | Sin errores internos |
| `stl-select` | `inputId, label, helperText, placeholder, required, options, invalid, touched` | `options: {value,label,group?,disabled?}`; sin placeholder muestra la primera opción con el control en `''` |
| `stl-text-input` | `type, inputId, label, helperText, required, invalid, touched` | Solo tipos texto |
| `stl-date-input` | `inputId, label, min, max, required, invalid, touched` | ISO al control, `DD/MM/AAAA` al usuario; calendario se cierra con Esc/click fuera, no con blur |
| `stl-password-input` | `inputId, autocomplete, minlength, maxlength` | Toggle de visibilidad |
| `stl-avatar-pill` | `email, expiresAt` | Iniciales + email + expiración |
| `stl-bottom-sheet` | `open, title` / `closed` | Navegación móvil |
| `stl-icon` | Nombre del icono | SVG inline del registro `icon.registry.ts`; nunca librería de iconos remota |
| `stl-wordmark`, `stl-starfield`, `stl-constellation-backdrop` | `size`, `count`, `variant` | Decoración de identidad; sin imágenes externas |
| `overlay-host` (servicio) | `attachTo(el)`, `restore()` | Reubica `.cdk-overlay-container` dentro del `<dialog>` abierto |

## Pruebas con Vitest 4

```ts
await TestBed.configureTestingModule({
  imports: [MiComponent],
  providers: [provideHttpClient(), provideHttpClientTesting()],
}).compileComponents();
const fixture = TestBed.createComponent(MiComponent);
fixture.componentRef.setInput('courseSubjectId', 'cs-1');
fixture.detectChanges();
```

- `ng test` ejecuta Vitest sobre `*.spec.ts` con entorno `jsdom`.
- Usa `HttpTestingController.expectOne(...)` y `flush(...)` con datos mínimos
  deterministas; comprueba `params` de paginación y filtros.
- Interactúa por `[data-testid="…"]` y `fixture.detectChanges()`; para sesión,
  `resetTestSession(TestBed.inject(SessionService))` en `beforeEach`
  (helper documentado en `core/errors/api-error.ts`).
- Los specs son deterministas: sin `Date.now()`, sin timers reales y sin
  dependencia de la hora local; usa fechas fijas ISO.

## Antipatrones

`*ngIf`/`*ngFor`, `page_size:100`, filtrado client-side del alcance docente,
`innerHTML`, Angular Material, fuentes/CDN externos (ver `stl-design`), colores
hex sueltos en componentes, y dar por supuesto que el submit de un
`stl-form-dialog` funciona sin `formId`.
