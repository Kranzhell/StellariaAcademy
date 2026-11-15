import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { PendingRedirectService } from '@core/auth/pending-redirect.service';
import { SessionService } from '@core/session/session.service';
import { ConstellationBackdropComponent } from '@shared/constellation-backdrop/constellation-backdrop.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';
import { IdentityService } from '../identity.service';

// =============================================================================
// LoginComponent
// =============================================================================
// Pantalla publica de inicio de sesion. Iteracion 20 (Hallmark
// rediseño): adopta la macroestructura Split Panel (N3 side-rail)
// — brand panel izquierdo con wordmark SVG + tagline + atmosfera
// + constellation backdrop, form panel derecho con el card compacto
// del formulario. En < 1024px colapsa a columna unica. Tras login
// exitoso navega al destino pendiente recordado en memoria (o al
// panel). Link 'olvide mi contrasena' permanece como placeholder
// deshabilitado.
// =============================================================================

@Component({
  selector: 'stl-identity-login',
  imports: [ReactiveFormsModule, RouterLink, WordmarkComponent, PasswordInputComponent, ConstellationBackdropComponent],
  templateUrl: './login.component.html',
  styleUrl: './login.component.scss',
})
export class LoginComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly pendingRedirect = inject(PendingRedirectService);

  readonly loading = signal(false);
  readonly errorMessage = signal<string | null>(null);
  readonly successMessage = signal<string | null>(this.querySuccess());

  readonly form = this.fb.nonNullable.group({
    identifier: ['', [Validators.required]],
    password: ['', [Validators.required]],
  });

  constructor() {
    if (this.session.isLoggedIn()) {
      void this.router.navigateByUrl(this.pendingRedirect.consume());
    }
  }

  onSubmit(): void {
    if (this.form.invalid || this.loading()) {
      this.form.markAllAsTouched();
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);

    this.identity.login(this.form.getRawValue()).subscribe({
      next: (response) => {
        this.session.start(response);
        void this.router.navigateByUrl(this.pendingRedirect.consume());
      },
      error: (err: HttpErrorResponse & AppError) => {
        this.loading.set(false);
        this.errorMessage.set(this.translateError(err));
      },
    });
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

  private translateError(err: AppError): string {
    switch (err.error) {
      case 'invalid_credentials':
        return 'Correo, usuario o contraseña incorrectos.';
      case 'inactive_user':
        return 'Tu cuenta no está activa. Contacta al director del colegio.';
      default:
        return err.message ?? 'No se pudo iniciar sesión.';
    }
  }
}