import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { ConstellationBackdropComponent } from '@shared/constellation-backdrop/constellation-backdrop.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';
import { IdentityService } from '../identity.service';

// =============================================================================
// ForgotComponent
// =============================================================================
// Solicitud de recuperación de contraseña. El backend (Loco) siempre responde
// 200 para no revelar si el correo existe; la UI muestra una confirmación
// genérica tras el envío.
// =============================================================================

@Component({
  selector: 'stl-identity-forgot',
  imports: [ReactiveFormsModule, RouterLink, WordmarkComponent, ConstellationBackdropComponent],
  templateUrl: './forgot.component.html',
  styleUrl: './forgot.component.scss',
})
export class ForgotComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);

  readonly loading = signal(false);
  readonly sent = signal(false);
  readonly errorMessage = signal<string | null>(null);

  readonly form = this.fb.nonNullable.group({
    email: ['', [Validators.required, Validators.email]],
  });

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
        this.errorMessage.set(err.message ?? 'No se pudo enviar el correo.');
      },
    });
  }
}
