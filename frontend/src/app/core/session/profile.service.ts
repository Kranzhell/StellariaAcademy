import { DestroyRef, Service, computed, effect, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Observable, Subject, catchError, of, shareReplay, startWith, switchMap } from 'rxjs';

import { Role } from '@core/auth/permissions';
import { CurrentUserProfile } from '@features/identity/identity.types';
import { IdentityService } from '@features/identity/identity.service';

import { SessionService } from './session.service';


const REPLAY = { bufferSize: 1, refCount: false } as const;

@Service()
export class ProfileService {
  constructor() {
    effect(() => {
      const id = this.session.user()?.id ?? null;
      if (id !== this.lastUserId) {
        this.lastUserId = id;
        this.refreshes.next();
      }
    });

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

  readonly profile$: Observable<CurrentUserProfile | null> = this.refreshes.pipe(
    startWith(undefined),
    switchMap(() =>
      this.session.isLoggedIn()
        ? this.identity.current().pipe(
            catchError(() => of<CurrentUserProfile | null>(null)),
          )
        : of<CurrentUserProfile | null>(null),
    ),
    shareReplay(REPLAY),
  );

  readonly profile = this.snapshot.asReadonly();

  readonly firstName = computed(() => {
    const names = this.snapshot()?.first_names?.trim();
    if (names) {
      return names.split(/\s+/)[0] ?? names;
    }
    const user = this.session.user();
    const alias = user?.username?.split(/[._-]/)[0] ?? user?.email?.split('@')[0] ?? '';
    return alias;
  });

  refresh(): void {
    this.refreshes.next();
  }

  readonly role = computed<Role | null>(() => this.snapshot()?.role ?? this.session.role());
}
