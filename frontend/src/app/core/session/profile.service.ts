import { DestroyRef, Service, computed, effect, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Observable, Subject, catchError, of, shareReplay, startWith, switchMap } from 'rxjs';

import { Role } from '@core/auth/permissions';
import { CurrentUserProfile } from '@features/identity/identity.types';
import { IdentityService } from '@features/identity/identity.service';

import { SessionService } from './session.service';

// =============================================================================
// ProfileService
// =============================================================================
// Perfil completo del usuario autenticado (`GET /auth/current`), con caché
// compartida para el Shell, el Panel del Docente y Mi Cuenta.
//
// Patrón idéntico al de `GradingScopeService` (Bloque 2): el servicio es root
// y sobrevive a logout/login, por lo que un `shareReplay` construido una sola
// vez devolvería el perfil del usuario anterior. Un `Subject` de refresco más
// un `effect` sobre `session.user()` re-suscribe la petición cuando cambia el
// usuario. `refresh()` expone la invalidación explícita de la caché.
//
// `startWith` dispara la primera petición de forma síncrona al construir el
// servicio (contrato de los specs); los errores degradan a `null` para no
// bloquear la navegación ni el saludo con un 403 fantasma.
// =============================================================================

const REPLAY = { bufferSize: 1, refCount: false } as const;

@Service()
export class ProfileService {
  constructor() {
    // Detecta logout/login: un root service sobrevive a ambos y debe olvidar
    // el perfil cacheado del usuario anterior.
    effect(() => {
      const id = this.session.user()?.id ?? null;
      if (id !== this.lastUserId) {
        this.lastUserId = id;
        this.refreshes.next();
      }
    });

    // Snapshot sincrónico para signals/computed de los componentes.
    this.profile$
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((profile) => this.snapshot.set(profile));
  }

  private readonly session = inject(SessionService);
  private readonly identity = inject(IdentityService);
  private readonly destroyRef = inject(DestroyRef);

  private readonly refreshes = new Subject<void>();
  private lastUserId: string | null = this.session.user()?.id ?? null;

  private readonly snapshot = signal<CurrentUserProfile | null>(null);

  /** Observable en caché; se re-suscribe al refrescar o cambiar de usuario. */
  readonly profile$: Observable<CurrentUserProfile | null> = this.refreshes.pipe(
    startWith(undefined),
    switchMap(() =>
      // Sin sesión no hay token que enviar: emitir null sin pedir /auth/current
      // evita un segundo 401 cuando el interceptor acaba de cerrar la sesión.
      this.session.isLoggedIn()
        ? this.identity.current().pipe(
            // Sin perfil disponible los componentes caen al usuario de la sesión.
            catchError(() => of<CurrentUserProfile | null>(null)),
          )
        : of<CurrentUserProfile | null>(null),
    ),
    shareReplay(REPLAY),
  );

  /** Snapshot del último perfil recibido (`null` mientras carga o si falla). */
  readonly profile = this.snapshot.asReadonly();

  /** Nombre real, con degradación al alias de la sesión. */
  readonly firstName = computed(() => {
    const names = this.snapshot()?.first_names?.trim();
    if (names) {
      return names.split(/\s+/)[0] ?? names;
    }
    const user = this.session.user();
    const alias = user?.username?.split(/[._-]/)[0] ?? user?.email?.split('@')[0] ?? '';
    return alias;
  });

  /** Fuerza una nueva petición para invalidar la caché compartida. */
  refresh(): void {
    this.refreshes.next();
  }

  /** Rol del perfil, con degradación al claim del JWT. */
  readonly role = computed<Role | null>(() => this.snapshot()?.role ?? this.session.role());
}
