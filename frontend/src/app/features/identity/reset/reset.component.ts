import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';

import { AppError } from '@core/errors/app-error';
import { ConstellationBackdropComponent } from '@shared/constellation-backdrop/constellation-backdrop.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';
import { IdentityService } from '../identity.service';

// =============================================================================
// ResetComponent
// =============================================================================
// Formulario de nueva contraseña. El token viaja en `?token=` desde el enlace
// del correo. El backend responde 200 incluso con token inválido/expirado para
// no revelar información; la UI muestra la confirmación genérica.
// =============================================================================

@Component({
  selector: 'stl-identity-reset',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    WordmarkComponent,
    PasswordInputComponent,
    ConstellationBackdropComponent,
  ],
  templateUrl: './reset.component.html',
  styleUrl: './reset.component.scss',
})
export class ResetComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);

  readonly loading = signal(false);
  readonly errorMessage = signal<string | null>(null);
  readonly token = this.route.snapshot.queryParamMap.get('token') ?? '';

  readonly form = this.fb.nonNullable.group({
    password: ['', [Validators.required, Validators.minLength(8), Validators.maxLength(128)]],
    confirm: ['', [Validators.required]],
  });

  onSubmit(): void {
    if (this.loading()) {
      return;
    }

    if (this.token.length === 0) {
      this.errorMessage.set('El enlace no es válido o está incompleto.');
      return;
    }

    if (this.form.invalid) {
      this.form.markAllAsTouched();
      return;
    }

    const { password, confirm } = this.form.getRawValue();
    if (password !== confirm) {
      this.errorMessage.set('Las contraseñas no coinciden.');
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);

    this.identity.reset({ token: this.token, password }).subscribe({
      next: () => {
        this.loading.set(false);
        void this.router.navigate(['/identity/login'], {
          queryParams: { reset: '1' },
        });
      },
      error: (err: HttpErrorResponse & AppError) => {
        this.loading.set(false);
        this.errorMessage.set(err.message ?? 'No se pudo actualizar la contraseña.');
      },
    });
  }
}
