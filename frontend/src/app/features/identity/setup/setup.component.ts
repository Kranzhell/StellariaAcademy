import { HttpErrorResponse } from '@angular/common/http';
import { Component, computed, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { toSignal } from '@angular/core/rxjs-interop';
import { map, startWith } from 'rxjs';
import { Router, RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { SessionService } from '@core/session/session.service';
import { ConstellationBackdropComponent } from '@shared/constellation-backdrop/constellation-backdrop.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { StarfieldComponent } from '@shared/starfield/starfield.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';
import { IdentityService } from '../identity.service';
import { BootstrapRequest } from '../identity.types';

// =============================================================================
// SetupComponent
// =============================================================================
// Configuracion inicial del sistema. Solo se permite crear una cuenta
// cuando no existen usuarios; esa cuenta sera el primer Director.
//
// Wizard de 3 pasos:
//   1. Identidad: nombres, apellidos, tipo doc, numero doc, genero.
//   2. Contacto: cargo, telefono, direccion.
//   3. Cuenta: email, contrasena, token.
//
// El usuario solo avanza al siguiente step si los campos required
// del step actual son validos. El form completo vive en memoria
// entre steps; los valores no se pierden al navegar.
//
// El step 3 es el unico que muestra errorMessage() (porque es donde
// se envia el POST). Los steps 1-2 no tienen boton de submit.
// =============================================================================

interface WizardStep {
  readonly number: 1 | 2 | 3;
  readonly label: string;
}

const WIZARD_STEPS: readonly WizardStep[] = [
  { number: 1, label: 'Identidad' },
  { number: 2, label: 'Contacto' },
  { number: 3, label: 'Cuenta' },
];

@Component({
  selector: 'stl-identity-setup',
  imports: [ReactiveFormsModule, RouterLink, WordmarkComponent, PasswordInputComponent, StarfieldComponent, ConstellationBackdropComponent],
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
  readonly currentStep = signal<1 | 2 | 3>(1);

  readonly steps = WIZARD_STEPS;

  readonly documentTypes = [
    { value: 'V', label: 'Venezolano (V)' },
    { value: 'E', label: 'Extranjero (E)' },
    { value: 'P', label: 'Pasaporte (P)' },
  ];

  readonly genders = [
    { value: '', label: '— Selecciona —' },
    { value: 'unspecified', label: 'Prefiero no decirlo' },
    { value: 'male', label: 'Masculino' },
    { value: 'female', label: 'Femenino' },
    { value: 'other', label: 'Otro' },
  ];

  readonly form = this.fb.nonNullable.group({
    first_names: ['', [Validators.required, Validators.maxLength(100)]],
    last_names: ['', [Validators.required, Validators.maxLength(100)]],
    document_type: ['', [Validators.required]],
    document_number: ['', [Validators.required]],
    gender: ['', [Validators.required]],
    phone: [''],
    address: [''],
    email: ['', [Validators.required, Validators.email]],
    password: ['', [Validators.required, Validators.minLength(8), Validators.maxLength(128)]],
    position: [''],
    bootstrap_token: [''],
  });

  private readonly formStatus = toSignal(this.form.statusChanges, { initialValue: this.form.status });

  private readonly step1FormValue = toSignal(
    this.form.valueChanges.pipe(startWith(this.form.getRawValue()), map(() => ({
      first_names: this.form.controls.first_names.value,
      last_names: this.form.controls.last_names.value,
      document_type: this.form.controls.document_type.value,
      document_number: this.form.controls.document_number.value,
      gender: this.form.controls.gender.value,
    }))),
    { initialValue: { first_names: '', last_names: '', document_type: '', document_number: '', gender: '' } }
  );

  readonly step1Valid = computed(() => {
    const v = this.step1FormValue();
    return (
      v.first_names.trim().length > 0 &&
      v.last_names.trim().length > 0 &&
      v.document_type.trim().length > 0 &&
      v.document_number.trim().length > 0 &&
      v.gender.trim().length > 0
    );
  });

  readonly step2Valid = computed(() => {
    this.formStatus();
    return this.form.controls.position.valid;
  });

  readonly step3Valid = computed(() => {
    this.formStatus();
    const c = this.form.controls;
    return c.email.valid && c.password.valid;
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

  next(): void {
    if (this.loading()) {
      return;
    }
    const step = this.currentStep();
    if (step === 1 && this.step1Valid()) {
      this.currentStep.set(2);
      return;
    }
    if (step === 2 && this.step2Valid()) {
      this.currentStep.set(3);
      return;
    }
    // Marca como touched los campos visibles del step actual para
    // mostrar mensajes de validacion cuando el usuario intenta avanzar
    // sin completar.
    if (step === 1) {
      this.form.controls.first_names.markAsTouched();
      this.form.controls.last_names.markAsTouched();
    }
  }

  prev(): void {
    const step = this.currentStep();
    if (step === 2 || step === 3) {
      this.currentStep.set((step - 1) as 1 | 2);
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