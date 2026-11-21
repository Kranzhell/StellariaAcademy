import { DOCUMENT } from '@angular/common';
import { Component, computed, inject, signal } from '@angular/core';
import {
  AbstractControl,
  FormBuilder,
  ReactiveFormsModule,
  ValidationErrors,
  Validators,
} from '@angular/forms';

import { Role, roleLabel } from '@core/auth/permissions';
import { getApiErrorCode, getApiErrorMessage, getApiErrorStatus } from '@core/errors/api-error';
import { ProfileService } from '@core/session/profile.service';
import { SessionService } from '@core/session/session.service';
import { AlertComponent } from '@shared/alert/alert.component';
import { IconComponent } from '@shared/icon/icon.component';

import { IdentityService } from '../identity.service';

// =============================================================================
// AccountComponent
// =============================================================================
// «Mi cuenta»: tarjeta de perfil de solo lectura (datos reales de la persona,
// no el alias del JWT) y formulario de cambio de contraseña. Tras el éxito se
// limpia el formulario y se muestra una confirmación sin cerrar la sesión.
// El JWT sigue vigente porque el backend NO invalida tokens en este endpoint.
// =============================================================================

type PasswordField = 'current' | 'next' | 'confirm';

/** Confirmación debe coincidir con la nueva contraseña (validación cruzada). */
function matchPassword(control: AbstractControl): ValidationErrors | null {
  const next = control.parent?.get('nextPassword')?.value;
  if (!control.value || !next) {
    return null;
  }
  return next === control.value ? null : { passwordMismatch: true };
}

/** `15432890` → `15.432.890`; respeta documentos ya formateados o alfanuméricos. */
function formatDocument(value: string | null | undefined): string | null {
  const raw = value?.trim();
  if (!raw) {
    return null;
  }
  if (!/^\d+$/.test(raw)) {
    return raw;
  }
  return raw.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

@Component({
  selector: 'stl-identity-account',
  imports: [ReactiveFormsModule, AlertComponent, IconComponent],
  templateUrl: './account.component.html',
  styleUrl: './account.component.scss',
})
export class AccountComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly profileService = inject(ProfileService);
  protected readonly session = inject(SessionService);
  private readonly document = inject(DOCUMENT);

  protected readonly profile = this.profileService.profile;
  protected readonly expiresAt = this.session.expiresAt;
  protected readonly roleLabel = roleLabel;
  protected readonly Role = Role;

  protected readonly role = computed<Role | null>(
    () => this.profile()?.role ?? this.session.role(),
  );

  /** `Prof. María Elena López` para docentes; nombre real de la persona. */
  protected readonly displayName = computed(() => {
    const profile = this.profile();
    const firstNames = profile?.first_names?.trim() ?? '';
    const lastNames = profile?.last_names?.trim() ?? '';
    const fullName = [firstNames, lastNames].filter(Boolean).join(' ');
    const fallback =
      this.session.user()?.username ?? this.session.user()?.email?.split('@')[0] ?? 'Usuario';
    const name = fullName || fallback;
    return this.role() === Role.Teacher ? `Prof. ${name}` : name;
  });

  /** Iniciales del nombre real para el avatar (sin imágenes remotas). */
  protected readonly initials = computed(() => {
    const profile = this.profile();
    const first = profile?.first_names?.trim().charAt(0) ?? '';
    const last = profile?.last_names?.trim().charAt(0) ?? '';
    const letters = `${first}${last}`.toUpperCase();
    if (letters) {
      return letters;
    }
    const alias = this.session.user()?.username ?? this.session.user()?.email ?? '?';
    return alias.trim().slice(0, 2).toUpperCase();
  });

  protected readonly documentLabel = computed(() => {
    const profile = this.profile();
    const type = profile?.document_type?.trim();
    const number = formatDocument(profile?.document_number);
    if (type && number) {
      return `${type}-${number}`;
    }
    return number ?? type ?? '—';
  });

  /** Un solo campo para «Cargo o Especialidad», con degradación legible. */
  protected readonly positionLabel = computed(() => {
    const profile = this.profile();
    return profile?.position?.trim() || profile?.specialty?.trim() || '—';
  });

  protected readonly expiryLabel = computed(() => {
    const date = this.expiresAt();
    if (date === null) {
      return '—';
    }
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    }).format(date);
  });

  readonly form = this.fb.nonNullable.group({
    currentPassword: ['', [Validators.required]],
    nextPassword: ['', [Validators.required, Validators.minLength(8), Validators.maxLength(128)]],
    confirmPassword: ['', [Validators.required, matchPassword]],
  });

  readonly submitting = signal(false);
  readonly successMessage = signal<string | null>(null);
  /** Error de campo: contraseña actual incorrecta (400 `invalid_current_password`). */
  readonly inlineCurrentError = signal<string | null>(null);
  /** Error general del envío (LAN / nueva igual / validación). */
  readonly serverError = signal<string | null>(null);

  /** Visibilidad independiente por campo: ojo togglea solo su input. */
  private readonly revealed = signal<Record<PasswordField, boolean>>({
    current: false,
    next: false,
    confirm: false,
  });

  constructor() {
    // Si cambia la nueva contraseña, la confirmación debe revalidarse.
    this.form.controls.nextPassword.valueChanges.subscribe(() => {
      this.form.controls.confirmPassword.updateValueAndValidity({ emitEvent: false });
    });
  }

  protected isRevealed(field: PasswordField): boolean {
    return this.revealed()[field];
  }

  protected toggleRevealed(field: PasswordField): void {
    this.revealed.update((current) => ({ ...current, [field]: !current[field] }));
  }

  onSubmit(): void {
    if (this.submitting()) {
      return;
    }
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      this.focusFirstInvalid();
      return;
    }

    this.submitting.set(true);
    this.successMessage.set(null);
    this.inlineCurrentError.set(null);
    this.serverError.set(null);

    const { currentPassword, nextPassword } = this.form.getRawValue();
    this.identity.changePassword({
      current_password: currentPassword,
      new_password: nextPassword,
    }).subscribe({
      next: () => {
        this.submitting.set(false);
        // Estado limpio: sin valores, sin touched y sin errores residuales.
        this.form.reset({ currentPassword: '', nextPassword: '', confirmPassword: '' });
        this.form.markAsPristine();
        this.form.markAsUntouched();
        this.revealed.set({ current: false, next: false, confirm: false });
        // No se cierra la sesión: el JWT sigue siendo válido.
        this.successMessage.set('Contraseña actualizada correctamente');
      },
      error: (err: unknown) => this.translateError(err),
    });
  }

  private focusFirstInvalid(): void {
    setTimeout(() => {
      this.document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
    }, 0);
  }

  private translateError(err: unknown): void {
    this.submitting.set(false);
    const status = getApiErrorStatus(err);
    const code = getApiErrorCode(err);

    if (status === 0 || (status !== null && status >= 500)) {
      this.serverError.set(
        'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.',
      );
      return;
    }
    switch (code) {
      case 'invalid_current_password':
        this.inlineCurrentError.set(
          'La contraseña actual no coincide. Verifícala e inténtalo de nuevo.',
        );
        break;
      case 'password_not_changed':
        this.serverError.set('La nueva contraseña debe ser distinta a la actual.');
        break;
      case 'validation_error':
        this.serverError.set('La nueva contraseña debe tener al menos 8 caracteres.');
        break;
      default:
        this.serverError.set(getApiErrorMessage(err, 'No se pudo actualizar la contraseña.'));
    }
  }
}
