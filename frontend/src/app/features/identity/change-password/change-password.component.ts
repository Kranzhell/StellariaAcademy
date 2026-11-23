import { Component, inject, signal } from '@angular/core';
import { AbstractControl, FormBuilder, ReactiveFormsModule, ValidationErrors, Validators } from '@angular/forms';
import { Router } from '@angular/router';

import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { AlertComponent } from '@shared/alert/alert.component';
import { IconComponent } from '@shared/icon/icon.component';
import { ThemeToggleComponent } from '@shared/theme-toggle/theme-toggle.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';
import { IdentityService } from '../identity.service';

// =============================================================================
// ChangePasswordComponent — cambio obligatorio (Etapa 14)
// =============================================================================
// Pantalla autenticada FUERA del shell: solo marca, selector de tema, cierre de
// sesión y el formulario. El JWT sigue vivo; al guardar se limpia el flag en la
// sesión y se entra directo al panel, sin forzar re-login. Sigue el patrón
// visual de 02 · Identity & Auth (Mi cuenta): Inter, --stl-*, ojo SVG nativo.
// =============================================================================

type Revealed = 'current' | 'new' | 'confirm';

@Component({
  selector: 'stl-change-password',
  imports: [ReactiveFormsModule, AlertComponent, IconComponent, ThemeToggleComponent, WordmarkComponent],
  templateUrl: './change-password.component.html',
  styleUrl: './change-password.component.scss',
})
export class ChangePasswordComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);

  readonly submitting = signal(false);
  readonly inlineError = signal<string | null>(null);
  readonly offline = signal(false);
  private readonly revealed = signal<ReadonlySet<Revealed>>(new Set());

  readonly form = this.fb.nonNullable.group(
    {
      currentPassword: ['', [Validators.required]],
      newPassword: ['', [Validators.required, Validators.minLength(8)]],
      confirmPassword: ['', [Validators.required]],
    },
    { validators: [differentFromCurrent, passwordMismatch] },
  );

  isRevealed(field: Revealed): boolean {
    return this.revealed().has(field);
  }

  toggleRevealed(field: Revealed): void {
    const next = new Set(this.revealed());
    if (next.has(field)) {
      next.delete(field);
    } else {
      next.add(field);
    }
    this.revealed.set(next);
  }

  onSubmit(): void {
    if (this.submitting()) return;
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      this.inlineError.set(
        this.form.hasError('passwordMismatch')
          ? 'Las contraseñas nuevas no coinciden.'
          : this.form.hasError('sameAsCurrent')
            ? 'La nueva contraseña debe ser distinta de la temporal.'
            : 'Escribe la clave temporal y una nueva contraseña de al menos 8 caracteres.',
      );
      return;
    }

    const { currentPassword, newPassword } = this.form.getRawValue();
    this.submitting.set(true);
    this.inlineError.set(null);
    this.offline.set(false);

    this.identity
      .changePassword({ current_password: currentPassword, new_password: newPassword })
      .subscribe({
        next: () => {
          this.submitting.set(false);
          this.session.clearMustChangePassword();
          void this.router.navigateByUrl('/dashboard', { replaceUrl: true });
        },
        error: (err: unknown) => {
          this.submitting.set(false);
          const status = typeof err === 'object' && err !== null && 'status' in err ? err.status : null;
          if (status === 0) {
            this.offline.set(true);
            this.inlineError.set(null);
            return;
          }
          switch (getApiErrorCode(err)) {
            case 'invalid_current_password':
              this.inlineError.set('La contraseña temporal no coincide. Verifícala e inténtalo de nuevo.');
              break;
            case 'password_not_changed':
              this.inlineError.set('La nueva contraseña debe ser distinta de la temporal.');
              break;
            default:
              this.inlineError.set(getApiErrorMessage(err, 'No se pudo actualizar la contraseña.'));
          }
        },
      });
  }

  logout(): void {
    this.session.clear();
    void this.router.navigateByUrl('/identity/login', { replaceUrl: true });
  }
}

function differentFromCurrent(control: AbstractControl): ValidationErrors | null {
  const current = control.get('currentPassword')?.value as string | undefined;
  const next = control.get('newPassword')?.value as string | undefined;
  return current && next && current === next ? { sameAsCurrent: true } : null;
}

function passwordMismatch(control: AbstractControl): ValidationErrors | null {
  const next = control.get('newPassword')?.value as string | undefined;
  const confirm = control.get('confirmPassword')?.value as string | undefined;
  return next && confirm && next !== confirm ? { passwordMismatch: true } : null;
}
