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
import { ActivatedRoute, Router, RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { AlertComponent } from '@shared/alert/alert.component';
import { IconComponent } from '@shared/icon/icon.component';
import { IdentityBrandComponent } from '../identity-brand/identity-brand.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';
import { ThemeToggleComponent } from '@shared/theme-toggle/theme-toggle.component';
import { IdentityService } from '../identity.service';

function matchPassword(control: AbstractControl): ValidationErrors | null {
  const password = control.parent?.get('password')?.value;
  if (!control.value || !password) {
    return null;
  }
  return password === control.value ? null : { passwordMismatch: true };
}

@Component({
  selector: 'stl-identity-reset',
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
  templateUrl: './reset.component.html',
  styleUrl: './reset.component.scss',
})
export class ResetComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly document = inject(DOCUMENT);

  readonly loading = signal(false);
  readonly errorMessage = signal<string | null>(null);
  readonly errorTitle = signal<string | null>(null);
  readonly context = signal<{
    school_name: string | null;
    logo_url: string | null;
    logo_etag: string | null;
    smtp_configured: boolean;
  } | null>(null);

  readonly token = this.route.snapshot.queryParamMap.get('token') ?? '';
  readonly smtpConfigured = computed(() => this.context()?.smtp_configured ?? null);
  readonly schoolName = computed(() => this.context()?.school_name ?? null);
  readonly logoUrl = computed(() => this.context()?.logo_url ?? null);
  readonly logoEtag = computed(() => this.context()?.logo_etag ?? null);

  readonly form = this.fb.nonNullable.group({
    password: ['', [Validators.required, Validators.minLength(8), Validators.maxLength(128)]],
    confirm: ['', [Validators.required, matchPassword]],
  });

  constructor() {
    this.form.controls.password.valueChanges.subscribe(() => {
      this.form.controls.confirm.updateValueAndValidity({ emitEvent: false });
    });
    this.identity.publicContext().subscribe({
      next: (context) => this.context.set(context),
      error: () => {
        this.context.set({
          school_name: null,
          logo_url: null,
          logo_etag: null,
          smtp_configured: false,
        });
      },
    });
  }

  onSubmit(): void {
    if (this.loading()) {
      return;
    }
    if (this.token.length === 0) {
      this.errorTitle.set('Enlace incompleto');
      this.errorMessage.set('El enlace de recuperación no es válido o está incompleto.');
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

    this.identity.reset({ token: this.token, password: this.form.getRawValue().password }).subscribe({
      next: () => {
        this.loading.set(false);
        void this.router.navigate(['/identity/login'], { queryParams: { reset: '1' } });
      },
      error: (err: HttpErrorResponse & AppError) => {
        this.loading.set(false);
        const status = (err as AppError & { status?: number }).status ?? 0;
        this.errorTitle.set(status === 0 || status >= 500 ? 'Servidor LAN no disponible' : null);
        this.errorMessage.set(
          status === 0 || status >= 500
            ? 'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.'
            : (err.message ?? 'No se pudo actualizar la contraseña.'),
        );
      },
    });
  }
}
