import { Component, Input, computed, signal } from '@angular/core';

// =============================================================================
// AvatarPillComponent
// =============================================================================
// Pill de identidad en el shell del header. Muestra un circulo con las
// iniciales del email y un tooltip al hover con la fecha de expiracion
// de la sesion.
//
// Inputs:
//   - email: string
//   - expiresAt: Date | null (si null, oculta la fecha)
//
// Determinismo de color: el color de fondo del avatar se deriva de un
// hash simple del email, para que el mismo usuario vea siempre el mismo
// color. Paleta cerrada de 6 tonos brand para mantener identidad.
// =============================================================================

@Component({
  selector: 'stl-avatar-pill',
  imports: [],
  templateUrl: './avatar-pill.component.html',
  styleUrl: './avatar-pill.component.scss',
})
export class AvatarPillComponent {
  private readonly _email = signal<string>('');
  private readonly _expiresAt = signal<Date | null>(null);

  @Input({ required: true })
  set email(value: string) {
    this._email.set(value);
  }
  get email(): string {
    return this._email();
  }

  @Input()
  set expiresAt(value: Date | null) {
    this._expiresAt.set(value);
  }
  get expiresAt(): Date | null {
    return this._expiresAt();
  }

  protected readonly initials = computed(() => this.computeInitials(this._email()));

  protected readonly tone = computed(() => {
    const hash = this.hashString(this._email());
    const tones = [
      'bg-brand-100 text-brand-700',
      'bg-brand-300 text-brand-700',
      'bg-brand-50 text-brand-600',
      'bg-brand-100 text-brand-600',
      'bg-brand-50 text-brand-700',
      'bg-brand-300 text-brand-600',
    ] as const;
    return tones[hash % tones.length];
  });

  protected readonly expiryLabel = computed(() => {
    const d = this._expiresAt();
    if (d === null) {
      return null;
    }
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
    }).format(d);
  });

  private computeInitials(email: string): string {
    const local = email.split('@')[0] ?? '';
    const cleaned = local.replace(/[^a-zA-Z0-9._-]/g, '');
    if (cleaned.length === 0) {
      return '?';
    }
    const parts = cleaned.split(/[._-]/).filter((p) => p.length > 0);
    if (parts.length >= 2 && parts[0] && parts[1]) {
      return (parts[0][0]! + parts[1][0]!).toUpperCase();
    }
    return cleaned.slice(0, 2).toUpperCase();
  }

  private hashString(value: string): number {
    let h = 0;
    for (let i = 0; i < value.length; i++) {
      h = (h * 31 + value.charCodeAt(i)) >>> 0;
    }
    return h;
  }
}