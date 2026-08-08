import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { Router, RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { SessionService } from '@core/session/session.service';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';
import { IdentityService } from '../identity.service';
import { BootstrapRequest } from '../identity.types';

// =============================================================================
// SetupComponent
// =============================================================================
// Configuracion inicial del sistema. Solo se permite crear una cuenta
// cuando no existen usuarios; esa cuenta sera el primer Director.
// Iteracion 3 (Hallmark rediseño): el form se divide en 3 secciones
// visuales (Identidad / Contacto / Cuenta) para reducir la ansiedad
// visual del muro de 11 inputs. El hero usa el mismo wordmark que
// login para consistencia.
// =============================================================================

@Component({
  selector: 'stl-identity-setup',
  imports: [ReactiveFormsModule, RouterLink, WordmarkComponent, PasswordInputComponent],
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

  readonly documentTypes = [
    { value: 'V', label: 'Venezolano (V)' },
    { value: 'E', label: 'Extranjero (E)' },
    { value: 'P', label: 'Pasaporte (P)' },
  ];

  readonly genders = [
    { value: 'unspecified', label: 'Prefiero no decirlo' },
    { value: 'male', label: 'Masculino' },
    { value: 'female', label: 'Femenino' },
    { value: 'other', label: 'Otro' },
  ];

  readonly form = this.fb.nonNullable.group({
    first_names: ['', [Validators.required, Validators.maxLength(100)]],
    last_names: ['', [Validators.required, Validators.maxLength(100)]],
    document_type: [''],
    document_number: [''],
    gender: ['unspecified'],
    phone: [''],
    address: [''],
    email: ['', [Validators.required, Validators.email]],
    password: ['', [Validators.required, Validators.minLength(8), Validators.maxLength(128)]],
    position: [''],
    bootstrap_token: [''],
  });

  constructor() {
    if (this.session.isLoggedIn()) {
      void this.router.navigate(['/dashboard']);
    }

    // Backend exige document_type y document_number juntos: el validator
    // se aplica sobre el grupo para reflejar esa regla antes de enviar.
    const docType = this.form.controls.document_type;
    const docNumber = this.form.controls.document_number;
    docType.valueChanges.subscribe(() => docNumber.updateValueAndValidity({ emitEvent: false }));
    docNumber.addValidators((control) => {
      const type = docType.value;
      if (type && !control.value) {
        return { requiredWithType: true };
      }
      if (!type && control.value) {
        return { requiresType: true };
      }
      return null;
    });
  }

  onSubmit(): void {
    if (this.form.invalid || this.loading()) {
      this.form.markAllAsTouched();
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);

    const raw = this.form.getRawValue();
    const request: BootstrapRequest = {
      first_names: raw.first_names.trim(),
      last_names: raw.last_names.trim(),
      document_type: raw.document_type || undefined,
      document_number: raw.document_number || undefined,
      gender: raw.gender || undefined,
      phone: raw.phone || undefined,
      address: raw.address || undefined,
      email: raw.email,
      password: raw.password,
      position: raw.position || undefined,
    };
    const token = raw.bootstrap_token.trim() || undefined;

    this.identity.bootstrap(request, token).subscribe({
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
    if (err.error === 'bootstrap_done') {
      return 'El sistema ya fue inicializado. Inicia sesión con una cuenta existente.';
    }
    if (err.error === 'validation') {
      return err.message ?? 'Datos inválidos.';
    }
    return err.message ?? 'No se pudo crear la cuenta.';
  }
}