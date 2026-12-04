import { Component, Input, computed, signal } from '@angular/core';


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
      'bg-(--stl-info-bg) text-(--stl-info)',
      'bg-(--stl-accent-solid) text-(--stl-accent-on)',
      'bg-(--stl-accent-hover) text-(--stl-accent-on)',
      'bg-(--stl-info) text-(--stl-accent-on)',
    ] as const;
    return tones[hash % tones.length];
  });

  protected readonly expiryLabel = computed(() => formatRelative(this._expiresAt()));

  protected readonly tooltipTitle = computed(() => {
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


export function formatRelative(target: Date | null): string | null {
  if (target === null) {
    return null;
  }
  const now = Date.now();
  const t = target.getTime();
  const diffMs = t - now;

  if (diffMs <= 0) {
    return 'Expirada';
  }

  const minutes = Math.floor(diffMs / 60_000);
  if (minutes < 60) {
    return `en ${minutes} min`;
  }

  const hours = Math.floor(minutes / 60);
  const remMinutes = minutes % 60;
  if (hours < 24) {
    return `en ${hours} h ${remMinutes} min`;
  }

  if (hours < 48) {
    return `mañana ${target.getHours().toString().padStart(2, '0')}:${target
      .getMinutes()
      .toString()
      .padStart(2, '0')}`;
  }

  return new Intl.DateTimeFormat('es-VE', {
    day: '2-digit',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  }).format(target);
}