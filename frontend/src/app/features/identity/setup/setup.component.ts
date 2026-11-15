import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import {
  AbstractControl,
  FormBuilder,
  ReactiveFormsModule,
  ValidationErrors,
  Validators,
} from '@angular/forms';
import { Router, RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { SessionService } from '@core/session/session.service';
import { ConstellationBackdropComponent } from '@shared/constellation-backdrop/constellation-backdrop.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { StarfieldComponent } from '@shared/starfield/starfield.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';
import { IdentityService } from '../identity.service';

// =============================================================================
// SetupComponent
// =============================================================================
// Configuración inicial del sistema. Solo se permite crear una cuenta cuando
// no existen usuarios; esa cuenta será el primer Director.
//
// Contrato (Loco): `POST /api/v1/auth/bootstrap` recibe `username`, `email`,
// `password`, el nombre legal (`first_names`/`last_names`) y opcionalmente el
// par de documento. El backend crea en una sola transacción la persona, el
// empleado director y el usuario ya vinculado: no hay wizard posterior.
// =============================================================================

/** Regla canónica de `users.username`, espejo de `validate_username` en Rust. */
function usernameValidator(control: AbstractControl): ValidationErrors | null {
  const value = String(control.value ?? '').trim().toLowerCase();

  if (value.length < 3 || value.length > 32) {
    return { usernameLength: true };
  }
  if (!/^[a-z][a-z0-9._]*$/.test(value)) {
    return { usernameCharset: true };
  }
  if (value.includes('..') || value.endsWith('.')) {
    return { usernameDots: true };
  }
  return null;
}

@Component({
  selector: 'stl-identity-setup',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    WordmarkComponent,
    PasswordInputComponent,
    StarfieldComponent,
    ConstellationBackdropComponent,
  ],
  templateUrl: './setup.component.html',
  styleUrl: './setup.component.scss',
})
export class SetupComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);

  readonly loading = signal(false);
  readonly errorMessage = signal<string | null>(null);

  readonly form = this.fb.nonNullable.group({
    first_names: ['', [Validators.required, Validators.maxLength(100)]],
    last_names: ['', [Validators.required, Validators.maxLength(100)]],
    username: ['', [Validators.required, usernameValidator]],
    email: ['', [Validators.required, Validators.email]],
    document_type: ['V'],
    document_number: [''],
    password: ['', [Validators.required, Validators.minLength(8), Validators.maxLength(128)]],
  });

  constructor() {
    if (this.session.isLoggedIn()) {
      void this.router.navigate(['/dashboard']);
    }
  }

  onSubmit(): void {
    if (this.form.invalid || this.loading()) {
      this.form.markAllAsTouched();
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);

    const raw = this.form.getRawValue();
    const documentNumber = raw.document_number.trim();
    this.identity
      .bootstrap({
        first_names: raw.first_names.trim(),
        last_names: raw.last_names.trim(),
        username: raw.username.trim().toLowerCase(),
        email: raw.email.trim(),
        password: raw.password,
        document_type: documentNumber
          ? (raw.document_type as 'V' | 'E' | 'P')
          : undefined,
        document_number: documentNumber || undefined,
      })
      .subscribe({
        next: () => {
          this.loading.set(false);
          void this.router.navigate(['/identity/login'], {
            queryParams: { bootstrapped: '1' },
          });
        },
        error: (err: HttpErrorResponse & AppError) => {
          this.loading.set(false);
          this.errorMessage.set(this.translateError(err));
        },
      });
  }

  private translateError(err: AppError): string {
    switch (err.error) {
      case 'bootstrap_done':
        return 'El sistema ya fue inicializado. Inicia sesión con una cuenta existente.';
      case 'validation_error':
        return err.message ?? 'Datos inválidos.';
      case 'email_taken':
        return 'Ese correo ya está registrado.';
      default:
        return err.message ?? 'No se pudo crear la cuenta.';
    }
  }
}
