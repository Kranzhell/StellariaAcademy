import { Component, computed, input, signal } from '@angular/core';

// =============================================================================
// IdentityBrandComponent
// =============================================================================
// Identidad del plantel en las pantallas públicas: escudo real (cuando el
// `public-context` trae logo), escudo SVG de respaldo y nombre real del
// colegio con fallback limpio a «Stellaria Academy».
// =============================================================================

@Component({
  selector: 'stl-identity-brand',
  template: `
    <div class="flex items-center gap-3">
      @if (imageSrc(); as src) {
        <img
          [src]="src"
          [alt]="displayName() + ' — escudo'"
          class="size-10 shrink-0 object-contain"
          (error)="logoFailed.set(true)" />
      } @else {
        <svg
          class="size-10 shrink-0 text-(--stl-accent)"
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

  protected readonly logoFailed = signal(false);

  protected readonly displayName = computed(() => {
    const name = this.schoolName()?.trim();
    return name ? name : 'Stellaria Academy';
  });

  /** El ETag se usa como versión de caché; la ruta base ya incluye /api/v1. */
  protected readonly imageSrc = computed(() => {
    if (!this.logoUrl() || this.logoFailed()) return null;
    const version = (this.logoEtag() ?? '').replaceAll('"', '');
    return version ? `${this.logoUrl()}?v=${encodeURIComponent(version)}` : this.logoUrl();
  });

  protected onError(): void {
    this.logoFailed.set(true);
  }
}
