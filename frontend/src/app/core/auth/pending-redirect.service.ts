import { Service, signal } from '@angular/core';


export const DEFAULT_REDIRECT = '/dashboard';

@Service()
export class PendingRedirectService {
  private readonly _url = signal<string | null>(null);

  remember(url: string): void {
    this._url.set(url);
  }

  consume(fallback: string = DEFAULT_REDIRECT): string {
    const url = this._url();
    this._url.set(null);
    return url ?? fallback;
  }

  clear(): void {
    this._url.set(null);
  }
}
