import { DOCUMENT } from '@angular/common';
import { Injectable, computed, effect, inject, signal } from '@angular/core';

// =============================================================================
// ThemeService
// =============================================================================
// Tema Claro / Oscuro / Sistema con Signals. Persiste la preferencia en
// localStorage (`stl-theme`), observa `prefers-color-scheme` cuando la
// preferencia es «Sistema» y aplica `data-theme` + `<meta name="theme-color">`
// en el documento. El script inline de index.html hace lo mismo antes del
// primer paint (anti-FOUC); este servicio toma el relevo al arrancar Angular.
// =============================================================================

export type ThemePreference = 'light' | 'dark' | 'system';
export type ResolvedTheme = 'light' | 'dark';

export const THEME_STORAGE_KEY = 'stl-theme';

const CANVAS_COLOR: Record<ResolvedTheme, string> = {
  light: '#F6F7FB',
  dark: '#0E1320',
};

@Injectable({ providedIn: 'root' })
export class ThemeService {
  private readonly document = inject(DOCUMENT);
  private readonly mediaQuery =
    typeof window !== 'undefined' && typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-color-scheme: dark)')
      : null;

  private readonly systemDark = signal(this.mediaQuery?.matches ?? false);

  /** Preferencia del usuario (lo que eligió en el selector). */
  readonly preference = signal<ThemePreference>(this.readPreference());

  /** Tema efectivo: resuelve «Sistema» según el SO. */
  readonly resolved = computed<ResolvedTheme>(() => {
    const preference = this.preference();
    if (preference === 'system') {
      return this.systemDark() ? 'dark' : 'light';
    }
    return preference;
  });

  constructor() {
    this.mediaQuery?.addEventListener('change', this.handleSystemChange);
    effect(() => this.apply(this.resolved()));
    this.apply(this.resolved());
  }

  /** Cambia la preferencia y la persiste. Invocado por el selector de tema. */
  setPreference(preference: ThemePreference): void {
    this.preference.set(preference);
    try {
      this.document.defaultView?.localStorage.setItem(THEME_STORAGE_KEY, preference);
    } catch {
      // localStorage bloqueado: el tema sigue funcionando en esta sesión.
    }
    this.apply(this.resolved());
  }

  /** Alterna claro → oscuro → sistema para el botón compacto móvil. */
  cycle(): void {
    const order: readonly ThemePreference[] = ['light', 'dark', 'system'];
    const next = order[(order.indexOf(this.preference()) + 1) % order.length] ?? 'light';
    this.setPreference(next);
  }

  private readonly handleSystemChange = (event: MediaQueryListEvent): void => {
    this.systemDark.set(event.matches);
    this.apply(this.resolved());
  };

  private readPreference(): ThemePreference {
    try {
      const stored = this.document.defaultView?.localStorage.getItem(THEME_STORAGE_KEY);
      if (stored === 'light' || stored === 'dark' || stored === 'system') {
        return stored;
      }
    } catch {
      // Sin almacenamiento: se respeta el tema del sistema.
    }
    return 'system';
  }

  private apply(theme: ResolvedTheme): void {
    const root = this.document.documentElement;
    root.setAttribute('data-theme', theme);
    root.style.colorScheme = theme;
    this.document.querySelector('meta[name="theme-color"]')
      ?.setAttribute('content', CANVAS_COLOR[theme]);
  }
}
