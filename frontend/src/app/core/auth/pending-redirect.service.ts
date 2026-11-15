import { Service, signal } from '@angular/core';

// =============================================================================
// PendingRedirectService
// =============================================================================
// Guarda en memoria la ruta que el usuario queria visitar cuando el
// `authGuard` lo manda al login (o cuando un 401 cierra la sesion). Se
// mantiene fuera de la URL a proposito: `/identity/login?returnUrl=%2F...`
// queda sucio y ademas el dato se perderia al recargar de todos modos,
// porque la sesion tambien vive en memoria. El destino se consume al
// iniciar sesion; si no habia ninguno, cae al panel.
// =============================================================================

export const DEFAULT_REDIRECT = '/dashboard';

@Service()
export class PendingRedirectService {
  private readonly _url = signal<string | null>(null);

  /** Registra el destino al que volver despues del login. */
  remember(url: string): void {
    this._url.set(url);
  }

  /** Devuelve el destino pendiente (y lo limpia) o el fallback. */
  consume(fallback: string = DEFAULT_REDIRECT): string {
    const url = this._url();
    this._url.set(null);
    return url ?? fallback;
  }

  /** Descarta el destino pendiente sin usarlo. */
  clear(): void {
    this._url.set(null);
  }
}
