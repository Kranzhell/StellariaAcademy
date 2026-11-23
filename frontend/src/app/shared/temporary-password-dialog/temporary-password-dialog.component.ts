import {
  Component,
  ElementRef,
  HostListener,
  effect,
  input,
  output,
  signal,
  viewChild,
} from '@angular/core';

import { copyToClipboard } from '@core/utils/clipboard.util';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// TemporaryPasswordDialogComponent
// =============================================================================
// Estado de éxito compartido por las tres altas/resets: muestra la clave
// temporal una sola vez en `tabular-nums`, botón Copiar (con fallback HTTP LAN)
// y el aviso de que el sistema exigirá cambiarla al entrar. El cierre limpio
// notifica al padre para que refresque la vista.
// =============================================================================

@Component({
  selector: 'stl-temporary-password-dialog',
  imports: [IconComponent],
  template: `
    <dialog
      #dialog
      class="stl-temp-dialog w-[min(560px,calc(100vw-32px))] rounded-2xl border border-(--stl-border-subtle) bg-(--stl-card) p-0 text-(--stl-ink) shadow-xl"
      (close)="onNativeClose()"
      (click)="onBackdrop($event)">
      <div class="flex flex-col gap-4 p-6">
        <div class="flex items-start gap-3">
          <span class="grid size-10 shrink-0 place-items-center rounded-full bg-(--stl-success-bg, var(--stl-info-bg)) text-(--stl-info)">
            <stl-icon name="key" class="text-xl" />
          </span>
          <div class="flex flex-col gap-1">
            <h2 class="font-sans text-lg font-semibold">{{ title() }}</h2>
            <p class="text-sm leading-relaxed text-(--stl-ink-muted)">
              Entrégale esta clave temporal al usuario. El sistema le pedirá cambiarla al iniciar
              sesión; no vuelve a mostrarse.
            </p>
          </div>
        </div>

        <div class="flex flex-col gap-2 rounded-xl border border-(--stl-border-strong) bg-(--stl-sunken) p-4">
          <span class="text-[11px] font-semibold uppercase tracking-wider text-(--stl-ink-muted)">
            Clave temporal
          </span>
          <div class="flex flex-wrap items-center justify-between gap-3">
            <code
              data-testid="temporary-password"
              class="select-all font-mono text-xl font-semibold tabular-nums tracking-wide text-(--stl-ink)">
              {{ password() }}
            </code>
            <button
              type="button"
              data-testid="copy-password"
              (click)="copy()"
              class="inline-flex items-center gap-1.5 rounded-lg border border-(--stl-border-strong) bg-(--stl-card) px-3 py-2 text-[13px] font-medium text-(--stl-ink) transition-colors hover:bg-(--stl-sunken)">
              @if (copied()) {
                <stl-icon name="check_circle" class="text-base" />
              } @else {
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <rect x="9" y="9" width="11" height="11" rx="2" />
                  <path d="M5 15V5a2 2 0 0 1 2-2h8" />
                </svg>
              }
              {{ copied() ? 'Copiada' : 'Copiar' }}
            </button>
          </div>
          @if (copyFailed()) {
            <p role="alert" class="text-xs text-(--stl-danger)">
              No se pudo copiar automáticamente. Selecciona la clave y cópiala manualmente.
            </p>
          }
        </div>

        <div class="flex justify-end gap-2 border-t border-(--stl-border-subtle) pt-4">
          <button
            type="button"
            data-testid="temporary-password-done"
            (click)="close()"
            class="rounded-lg bg-(--stl-accent-solid) px-4 py-2 text-sm font-semibold text-(--stl-accent-on) transition-colors hover:bg-(--stl-accent-hover)">
            Entendido
          </button>
        </div>
      </div>
    </dialog>
  `,
})
export class TemporaryPasswordDialogComponent {
  readonly open = input(false);
  readonly password = input('');
  readonly title = input('Clave temporal generada');

  readonly openChange = output<boolean>();
  readonly done = output<void>();

  protected readonly copied = signal(false);
  protected readonly copyFailed = signal(false);
  private readonly dialogRef = viewChild<ElementRef<HTMLDialogElement>>('dialog');

  constructor() {
    effect(() => {
      const dialog = this.dialogRef()?.nativeElement;
      if (!dialog) return;
      if (this.open() && !dialog.open) {
        dialog.showModal();
        this.copied.set(false);
        this.copyFailed.set(false);
      } else if (!this.open() && dialog.open) {
        dialog.close();
      }
    });
  }

  protected async copy(): Promise<void> {
    const ok = await copyToClipboard(this.password());
    this.copied.set(ok);
    this.copyFailed.set(!ok);
  }

  protected close(): void {
    this.openChange.emit(false);
    this.done.emit();
  }

  @HostListener('close')
  protected onNativeClose(): void {
    if (this.open()) {
      this.openChange.emit(false);
      this.done.emit();
    }
  }

  protected onBackdrop(event: MouseEvent): void {
    if (event.target === this.dialogRef()?.nativeElement) {
      this.close();
    }
  }
}
