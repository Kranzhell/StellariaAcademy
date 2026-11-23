import { HttpErrorResponse } from '@angular/common/http';
import { DOCUMENT } from '@angular/common';
import { Component, computed, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { PendingRedirectService } from '@core/auth/pending-redirect.service';
import { SessionService } from '@core/session/session.service';
import { AlertComponent } from '@shared/alert/alert.component';
import { IconComponent } from '@shared/icon/icon.component';
import { IdentityBrandComponent } from '../identity-brand/identity-brand.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';
import { ThemeToggleComponent } from '@shared/theme-toggle/theme-toggle.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { IdentityService } from '../identity.service';

// =============================================================================
// LoginComponent
// =============================================================================
// Pantalla pública de acceso rediseñada según 02 · Identity & Auth:
// split 44/56 en escritorio, borde a borde en móvil, selector de tema en la
// esquina superior derecha del panel del formulario y escudo/nombre reales
// del plantel desde /auth/public-context (sin jerga interna ni atmósfera).
// =============================================================================

type ApiFailure = AppError & { status?: number };

@Component({
  selector: 'stl-identity-login',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    AlertComponent,
    IconComponent,
    IdentityBrandComponent,
    PasswordInputComponent,
    SpinnerComponent,
    ThemeToggleComponent,
  ],
  templateUrl: './login.component.html',
  styleUrl: './login.component.scss',
})
export class LoginComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly document = inject(DOCUMENT);
  private readonly pendingRedirect = inject(PendingRedirectService);

  readonly loading = signal(false);
  readonly errorMessage = signal<string | null>(null);
  readonly errorTitle = signal<string | null>(null);
  readonly canRetry = signal(false);
  readonly context = signal<{
    initialized: boolean;
    school_name: string | null;
    logo_url: string | null;
    logo_etag: string | null;
    setup_available: boolean;
  } | null>(null);
  readonly contextError = signal(false);
  readonly successMessage = signal<string | null>(this.querySuccess());

  /** Solo se muestra el alta inicial si el backend dice explícitamente que está disponible. */
  readonly setupAvailable = computed(() => this.context()?.setup_available === true);
  readonly schoolName = computed(() => this.context()?.school_name ?? null);
  readonly logoUrl = computed(() => this.context()?.logo_url ?? null);
  readonly logoEtag = computed(() => this.context()?.logo_etag ?? null);

  readonly form = this.fb.nonNullable.group({
    identifier: ['', [Validators.required]],
    password: ['', [Validators.required]],
  });

  constructor() {
    if (this.session.isLoggedIn()) {
      void this.router.navigateByUrl(
        this.session.mustChangePassword()
          ? '/identity/change-password'
          : this.pendingRedirect.consume(),
      );
    }
    this.loadContext();
  }

  onSubmit(): void {
    if (this.loading()) {
      return;
    }
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      this.focusFirstInvalid();
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);
    this.errorTitle.set(null);
    this.canRetry.set(false);

    this.identity.login(this.form.getRawValue()).subscribe({
      next: (response) => {
        this.session.start(response);
        void this.router.navigateByUrl(
          response.must_change_password
            ? '/identity/change-password'
            : this.pendingRedirect.consume(),
        );
      },
      error: (err: HttpErrorResponse & AppError) => {
        this.loading.set(false);
        this.translateError(err as ApiFailure);
      },
    });
  }

  /** Reintenta la última acción (error LAN / 5xx). */
  retry(): void {
    this.loadContext();
    this.onSubmit();
  }

  private loadContext(): void {
    this.contextError.set(false);
    this.identity.publicContext().subscribe({
      next: (context) => this.context.set(context),
      error: () => {
        this.contextError.set(true);
        this.errorTitle.set('Servidor LAN no disponible');
        this.errorMessage.set(
          'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.',
        );
        this.canRetry.set(true);
      },
    });
  }

  private focusFirstInvalid(): void {
    setTimeout(() => {
      this.document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
    }, 0);
  }

  private translateError(err: ApiFailure): void {
    if (err.status === 0 || (err.status ?? 0) >= 500) {
      this.errorTitle.set('Servidor LAN no disponible');
      this.errorMessage.set(
        'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.',
      );
      this.canRetry.set(true);
      return;
    }
    switch (err.error) {
      case 'invalid_credentials':
        this.errorTitle.set('Credenciales incorrectas');
        this.errorMessage.set(
          'Usuario o contraseña incorrectos. Verifica tus datos o solicita ayuda en Dirección.',
        );
        break;
      case 'inactive_user':
        this.errorTitle.set('Cuenta inactiva');
        this.errorMessage.set('Tu cuenta no está activa. Contacta al director del colegio.');
        break;
      default:
        this.errorTitle.set(null);
        this.errorMessage.set(err.message ?? 'No se pudo iniciar sesión.');
    }
  }

  private querySuccess(): string | null {
    const params = this.route.snapshot.queryParamMap;
    if (params.get('bootstrapped') === '1') {
      return 'Tu cuenta fue creada. Inicia sesión.';
    }
    if (params.get('reset') === '1') {
      return 'Tu contraseña fue actualizada. Inicia sesión.';
    }
    return null;
  }
}
