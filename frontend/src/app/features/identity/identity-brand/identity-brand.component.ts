import { Component, computed, input, linkedSignal } from '@angular/core';

import { environment } from '@env/environment';

// =============================================================================
// IdentityBrandComponent
// =============================================================================
// Identidad del plantel en las pantallas públicas: escudo real (cuando el
// `public-context` trae logo), escudo SVG de respaldo y nombre real del
// colegio con fallback limpio a «Stellaria Academy».
// =============================================================================

/**
 * `logo_url` llega del backend como ruta absoluta `/api/v1/auth/public-logo`.
 * Con el servidor único (apiBaseUrl relativo) se usa tal cual; en desarrollo,
 * donde la SPA y la API están en puertos distintos, se añade SOLO el origin
 * de la API. Nunca se duplica el prefijo `/api/v1`.
 */
export function resolvePublicAssetUrl(url: string): string {
  if (/^https?:\/\//i.test(url)) {
    return url;
  }
  const origin = /^(https?:\/\/[^/]+)/i.exec(environment.apiBaseUrl)?.[1];
  return origin && url.startsWith('/') ? `${origin}${url}` : url;
}

@Component({
  selector: 'stl-identity-brand',
  styleUrl: './identity-brand.component.scss',
  template: `
    <div class="flex items-center gap-3">
      @if (imageSrc(); as src) {
        <img
          [src]="src"
          [alt]="displayName() + ' — escudo'"
          width="40"
          height="40"
          class="size-10 shrink-0 object-contain"
          (error)="logoFailed.set(true)" />
      } @else {
        <svg
          class="stl-identity-emblem size-10 shrink-0"
          viewBox="0 0 48 48"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true">
          <path d="M24 3 42 10v12c0 11-7.5 18-18 23C13.5 40 6 33 6 22V10Z" />
          <path d="m24 12 2.4 5 5.6.7-4 3.9 1 5.5-5-2.7-5 2.7 1-5.5-4-3.9 5.6-.7Z" />
        </svg>
      }

      <div class="flex min-w-0 flex-col gap-0.5">
        <span
          class="truncate font-semibold tracking-tight text-(--stl-ink)"
          [class.text-2xl]="!compact()"
          [class.text-lg]="compact()">
          {{ displayName() }}
        </span>
        @if (compact()) {
          <span class="text-sm text-(--stl-ink-muted)">Portal académico</span>
        } @else {
          <span class="text-[15px] text-(--stl-ink-muted)">
            Portal académico de Preescolar y Primaria
          </span>
        }
      </div>
    </div>
  `,
})
export class IdentityBrandComponent {
  readonly schoolName = input<string | null>(null);
  readonly logoUrl = input<string | null>(null);
  readonly logoEtag = input<string | null>(null);
  readonly compact = input(false);

  /** Se reinicia a `false` cada vez que cambia la URL del logo. */
  protected readonly logoFailed = linkedSignal<string | null, boolean>({
    source: () => this.logoUrl(),
    computation: () => false,
  });

  protected readonly displayName = computed(() => {
    const name = this.schoolName()?.trim();
    return name ? name : 'Stellaria Academy';
  });

  /** ETag como versión de caché; la ruta base ya incluye `/api/v1`. */
  protected readonly imageSrc = computed(() => {
    const url = this.logoUrl();
    if (!url || this.logoFailed()) return null;
    const version = (this.logoEtag() ?? '').replaceAll('"', '');
    const resolved = resolvePublicAssetUrl(url);
    return version ? `${resolved}?v=${encodeURIComponent(version)}` : resolved;
  });
}
