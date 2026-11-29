import { Component, inject } from '@angular/core';

import { ThemePreference, ThemeService } from '@core/theme/theme.service';

// =============================================================================
// ThemeToggleComponent
// =============================================================================
// Segmentado «Claro / Oscuro / Sistema» en escritorio y botón compacto de
// 40×40 en móvil. Refleja 02 · Identity & Auth de Penpot.
// =============================================================================

interface ThemeOption {
  readonly value: ThemePreference;
  readonly label: string;
}

@Component({
  selector: 'stl-theme-toggle',
  styleUrl: './theme-toggle.component.scss',
  template: `
    <div
      class="hidden h-8 items-center gap-0.5 rounded-[9px] border border-(--stl-border-subtle) bg-(--stl-sunken) p-[3px] lg:flex"
      role="group"
      aria-label="Tema">
      @for (option of options; track option.value) {
        <button
          type="button"
          class="stl-theme-option rounded-[7px] px-2.5 py-1 text-[0.75rem] font-semibold transition-colors"
          [attr.aria-pressed]="theme.preference() === option.value"
          (click)="theme.setPreference(option.value)">
          {{ option.label }}
        </button>
      }
    </div>

    <button
      type="button"
      class="grid size-9 place-items-center rounded-[9px] border border-(--stl-border-subtle) bg-(--stl-card) text-(--stl-ink) lg:hidden"
      [attr.aria-label]="'Tema: ' + currentLabel()"
      (click)="theme.cycle()">
      <svg
        width="20"
        height="20"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true">
        @switch (theme.preference()) {
          @case ('light') {
            <circle cx="12" cy="12" r="4" />
            <path d="M12 2v2 M12 20v2 M4.9 4.9l1.4 1.4 M17.7 17.7l1.4 1.4 M2 12h2 M20 12h2 M4.9 19.1l1.4-1.4 M17.7 6.3l1.4-1.4" />
          }
          @case ('dark') {
            <path d="M20 14.5A8 8 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5Z" />
          }
          @default {
            <rect x="3" y="4" width="18" height="13" rx="2" />
            <path d="M8 21h8 M12 17v4" />
          }
        }
      </svg>
    </button>
  `,
})
export class ThemeToggleComponent {
  protected readonly theme = inject(ThemeService);

  protected readonly options: readonly ThemeOption[] = [
    { value: 'light', label: 'Claro' },
    { value: 'dark', label: 'Oscuro' },
    { value: 'system', label: 'Sistema' },
  ];

  protected currentLabel(): string {
    return this.options.find((option) => option.value === this.theme.preference())?.label ?? 'Sistema';
  }
}
