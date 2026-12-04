import { HttpErrorResponse } from '@angular/common/http';
import { Component, computed, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { AlertComponent } from '@shared/alert/alert.component';
import { IconComponent } from '@shared/icon/icon.component';
import { IdentityBrandComponent } from '../identity-brand/identity-brand.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';
import { ThemeToggleComponent } from '@shared/theme-toggle/theme-toggle.component';
import { IdentityService } from '@core/api/identity.service';


@Component({
  selector: 'stl-identity-forgot',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    AlertComponent,
    IconComponent,
    IdentityBrandComponent,
    SpinnerComponent,
    ThemeToggleComponent,
  ],
  templateUrl: './forgot.component.html',
  styleUrl: './forgot.component.scss',
})
export class ForgotComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);

  readonly loading = signal(false);
  readonly sent = signal(false);
  readonly errorMessage = signal<string | null>(null);
  readonly context = signal<{
    school_name: string | null;
    logo_url: string | null;
    logo_etag: string | null;
    smtp_configured: boolean;
  } | null>(null);

  readonly smtpConfigured = computed(() => this.context()?.smtp_configured ?? null);
  readonly schoolName = computed(() => this.context()?.school_name ?? null);
  readonly logoUrl = computed(() => this.context()?.logo_url ?? null);
  readonly logoEtag = computed(() => this.context()?.logo_etag ?? null);

  readonly form = this.fb.nonNullable.group({
    email: ['', [Validators.required, Validators.email]],
  });

  constructor() {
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
    if (this.form.invalid || this.loading()) {
      this.form.markAllAsTouched();
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);

    this.identity.forgot({ email: this.form.getRawValue().email.trim() }).subscribe({
      next: () => {
        this.loading.set(false);
        this.sent.set(true);
      },
      error: (err: HttpErrorResponse & AppError) => {
        this.loading.set(false);
        const status = (err as AppError & { status?: number }).status ?? 0;
        this.errorMessage.set(
          status === 0 || status >= 500
            ? 'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.'
            : (err.message ?? 'No se pudo enviar el correo.'),
        );
      },
    });
  }
}
