import { HttpErrorResponse } from '@angular/common/http';
import { DOCUMENT } from '@angular/common';
import { Component, computed, inject, signal } from '@angular/core';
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
import { AlertComponent } from '@shared/alert/alert.component';
import { IconComponent } from '@shared/icon/icon.component';
import { DocumentNumberMaskDirective } from '@shared/masks/document-number.mask.directive';
import { IdentityBrandComponent } from '../identity-brand/identity-brand.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';
import { ThemeToggleComponent } from '@shared/theme-toggle/theme-toggle.component';
import { IdentityService } from '../identity.service';

// =============================================================================
// SetupComponent
// =============================================================================
// Alta única del primer Director (02 · Identity & Auth, frame 04). Dos
// secciones — Datos del Director y Credenciales de acceso — con confirmación
// de contraseña. El endpoint queda cerrado por `setup_available` cuando el
// sistema ya está inicializado o cuando BOOTSTRAP_ENABLED=false.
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

function matchPassword(control: AbstractControl): ValidationErrors | null {
  const password = control.parent?.get('password')?.value;
  if (!control.value || !password) {
    return null;
  }
  return password === control.value ? null : { passwordMismatch: true };
}

@Component({
  selector: 'stl-identity-setup',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    AlertComponent,
    IconComponent,
    DocumentNumberMaskDirective,
    IdentityBrandComponent,
    PasswordInputComponent,
    SpinnerComponent,
    ThemeToggleComponent,
  ],
  templateUrl: './setup.component.html',
  styleUrl: './setup.component.scss',
})
export class SetupComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly document = inject(DOCUMENT);

  readonly loading = signal(false);
  readonly errorMessage = signal<string | null>(null);
  readonly errorTitle = signal<string | null>(null);
  readonly setupAvailable = signal<boolean | null>(null);
  readonly schoolName = signal<string | null>(null);
  readonly logoUrl = signal<string | null>(null);
  readonly logoEtag = signal<string | null>(null);

  readonly form = this.fb.nonNullable.group({
    first_names: ['', [Validators.required, Validators.maxLength(100)]],
    last_names: ['', [Validators.required, Validators.maxLength(100)]],
    username: ['', [Validators.required, usernameValidator]],
    email: ['', [Validators.required, Validators.email]],
    document_type: ['V'],
    document_number: [''],
    password: ['', [Validators.required, Validators.minLength(8), Validators.maxLength(128)]],
    confirm: ['', [Validators.required, matchPassword]],
  });

  constructor() {
    if (this.session.isLoggedIn()) {
      void this.router.navigate(['/dashboard']);
    }
    this.form.controls.password.valueChanges.subscribe(() => {
      this.form.controls.confirm.updateValueAndValidity({ emitEvent: false });
    });
    this.identity.publicContext().subscribe({
      next: (context) => {
        this.setupAvailable.set(context.setup_available);
        this.schoolName.set(context.school_name);
        this.logoUrl.set(context.logo_url);
        this.logoEtag.set(context.logo_etag);
      },
      error: () => {
        // Sin contexto no sabemos si el alta sigue abierta: mostramos el form
        // y el backend aplicará la regla autoritativa al enviar.
        this.setupAvailable.set(true);
      },
    });
  }

  onSubmit(): void {
    if (this.loading()) {
      return;
    }
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      setTimeout(() => {
        this.document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
      }, 0);
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);
    this.errorTitle.set(null);

    const raw = this.form.getRawValue();
    const documentNumber = raw.document_number.trim();
    this.identity
      .bootstrap({
        first_names: raw.first_names.trim(),
        last_names: raw.last_names.trim(),
        username: raw.username.trim().toLowerCase(),
        email: raw.email.trim(),
        password: raw.password,
        document_type: documentNumber ? (raw.document_type as 'V' | 'E' | 'P') : undefined,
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
          const status = (err as AppError & { status?: number }).status ?? 0;
          if (status === 0 || status >= 500) {
            this.errorTitle.set('Servidor LAN no disponible');
            this.errorMessage.set(
              'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.',
            );
            return;
          }
          this.errorTitle.set(null);
          this.errorMessage.set(this.translateError(err));
        },
      });
  }

  private translateError(err: AppError): string {
    switch (err.error) {
      case 'bootstrap_done':
        return 'El sistema ya fue inicializado. Inicia sesión con una cuenta existente.';
      case 'bootstrap_disabled':
        return 'El alta inicial fue desactivada por la administración del plantel.';
      case 'validation_error':
        return err.message ?? 'Datos inválidos.';
      case 'email_taken':
        return 'Ese correo ya está registrado.';
      default:
        return err.message ?? 'No se pudo crear la cuenta.';
    }
  }
}
