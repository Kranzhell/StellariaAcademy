import { DOCUMENT } from '@angular/common';
import { Component, DestroyRef, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';

import { getApiErrorMessage } from '@core/errors/api-error';
import { ToastService } from '@shared/toast/toast.service';
import { CodeMaskDirective } from '@shared/masks/code.mask.directive';
import { TextInputComponent } from '@shared/text-input/text-input.component';

import { SchoolProfileService } from './school-profile.service';
import { SchoolProfile, SchoolProfileUpdate } from './school-profile.types';

const MAX_LOGO_BYTES = 1_000_000;
const ALLOWED_LOGO_TYPES = ['image/png', 'image/jpeg'];

@Component({
  selector: 'stl-school-profile',
  imports: [ReactiveFormsModule, TextInputComponent, CodeMaskDirective],
  templateUrl: './school-profile.component.html',
  styleUrl: './school-profile.component.scss',
})
export class SchoolProfileComponent {
  private readonly service = inject(SchoolProfileService);
  private readonly toast = inject(ToastService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly document = inject(DOCUMENT);

  protected readonly form = new FormGroup({
    country_header: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.maxLength(160)],
    }),
    school_name: new FormControl('', {
      nonNullable: true,
      validators: [Validators.maxLength(200)],
    }),
    ministry_header: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.maxLength(200)],
    }),
    tax_id: new FormControl('', {
      nonNullable: true,
      validators: [Validators.maxLength(40)],
    }),
    dea_code: new FormControl('', {
      nonNullable: true,
      validators: [Validators.maxLength(40)],
    }),
    location: new FormControl('', {
      nonNullable: true,
      validators: [Validators.maxLength(120)],
    }),
  });

  protected readonly loading = signal(true);
  protected readonly saving = signal(false);
  protected readonly uploading = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly profile = signal<SchoolProfile | null>(null);
  protected readonly serverLogoUrl = signal<string | null>(null);
  protected readonly localLogoUrl = signal<string | null>(null);
  protected readonly pendingFile = signal<File | null>(null);
  /** Vista previa viva: los valores actuales del formulario. */
  protected readonly preview = signal<SchoolProfileUpdate>({});

  constructor() {
    this.form.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(() => this.preview.set(this.values()));
    this.destroyRef.onDestroy(() => {
      this.revokeServerLogo();
      this.revokeLocalLogo();
    });
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.service
      .get()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (profile) => {
          this.profile.set(profile);
          this.form.patchValue({
            country_header: profile.country_header,
            school_name: profile.school_name ?? '',
            ministry_header: profile.ministry_header,
            tax_id: profile.tax_id ?? '',
            dea_code: profile.dea_code ?? '',
            location: profile.location ?? '',
          });
          this.preview.set(this.values());
          this.loading.set(false);
          this.loadLogo(profile);
        },
        error: (err: unknown) => {
          this.loading.set(false);
          this.error.set(getApiErrorMessage(err, 'No se pudo cargar la identidad del plantel.'));
        },
      });
  }

  protected save(): void {
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      this.focusFirstInvalid();
      return;
    }
    this.saving.set(true);
    this.error.set(null);
    this.service
      .update(this.values())
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (profile) => {
          this.saving.set(false);
          this.profile.set(profile);
          this.toast.success('El membrete del plantel se actualizó.');
          // La versión cambió: se vuelve a pedir el logo con cache-busting.
          if (profile.has_logo) this.loadLogo(profile);
        },
        error: (err: unknown) => {
          this.saving.set(false);
          this.error.set(getApiErrorMessage(err, 'No se pudo guardar el membrete.'));
        },
      });
  }

  protected onFileSelected(event: Event): void {
    const file = (event.target as HTMLInputElement).files?.[0];
    if (!file) return;
    if (!ALLOWED_LOGO_TYPES.includes(file.type)) {
      this.error.set('El logo debe ser una imagen PNG o JPEG.');
      return;
    }
    if (file.size > MAX_LOGO_BYTES) {
      this.error.set('El logo no puede superar 1 MB.');
      return;
    }
    this.error.set(null);
    this.revokeLocalLogo();
    this.pendingFile.set(file);
    this.localLogoUrl.set(URL.createObjectURL(file));
  }

  protected uploadLogo(): void {
    const file = this.pendingFile();
    if (!file) return;
    this.uploading.set(true);
    this.error.set(null);
    this.service
      .uploadLogo(file)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (profile) => {
          this.uploading.set(false);
          this.profile.set(profile);
          this.revokeLocalLogo();
          this.pendingFile.set(null);
          this.loadLogo(profile);
          this.toast.success('El logo del plantel se actualizó.');
        },
        error: (err: unknown) => {
          this.uploading.set(false);
          this.error.set(getApiErrorMessage(err, 'No se pudo subir el logo.'));
        },
      });
  }

  protected removeLogo(): void {
    this.uploading.set(true);
    this.error.set(null);
    this.service
      .removeLogo()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (profile) => {
          this.uploading.set(false);
          this.profile.set(profile);
          this.revokeServerLogo();
          this.revokeLocalLogo();
          this.pendingFile.set(null);
          this.toast.success('El logo del plantel se quitó.');
        },
        error: (err: unknown) => {
          this.uploading.set(false);
          this.error.set(getApiErrorMessage(err, 'No se pudo quitar el logo.'));
        },
      });
  }

  protected previewImage(): string | null {
    return this.localLogoUrl() ?? this.serverLogoUrl();
  }

  protected optional(value: string | null | undefined): string {
    return value?.trim() ? value.trim() : '';
  }

  /**
   * Mensaje inline de los campos obligatorios. Se pasa como `helperText` del
   * `stl-text-input`, que ya lo enlaza con `aria-describedby` y lo pinta en
   * color de error cuando `invalid && touched`.
   */
  protected fieldError(field: 'country_header' | 'ministry_header'): string {
    const control = this.form.controls[field];
    if (!control.touched || control.valid) return '';
    if (control.hasError('required')) return 'Este campo es obligatorio.';
    if (control.hasError('maxlength')) {
      const max = field === 'country_header' ? 160 : 200;
      return `Máximo ${max} caracteres.`;
    }
    return 'Revisa este campo.';
  }

  /** Lleva el foco al primer control inválido tras `markAllAsTouched()`. */
  private focusFirstInvalid(): void {
    setTimeout(() => {
      this.document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
    }, 0);
  }

  private values(): SchoolProfileUpdate {
    const raw = this.form.getRawValue();
    const clean = (value: string): string | null => (value.trim() ? value.trim() : null);
    return {
      country_header: raw.country_header.trim(),
      school_name: clean(raw.school_name),
      ministry_header: raw.ministry_header.trim(),
      tax_id: clean(raw.tax_id),
      dea_code: clean(raw.dea_code),
      location: clean(raw.location),
    };
  }

  private loadLogo(profile: SchoolProfile): void {
    this.revokeServerLogo();
    if (!profile.has_logo) return;
    // `v` via HttpParams (ver SchoolProfileService.getLogo) fuerza el cache-busting.
    this.service
      .getLogo(profile.updated_at)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (blob) => this.serverLogoUrl.set(URL.createObjectURL(blob)),
        error: () => this.error.set('No se pudo cargar la imagen del plantel.'),
      });
  }

  private revokeServerLogo(): void {
    const url = this.serverLogoUrl();
    if (url) URL.revokeObjectURL(url);
    this.serverLogoUrl.set(null);
  }

  private revokeLocalLogo(): void {
    const url = this.localLogoUrl();
    if (url) URL.revokeObjectURL(url);
    this.localLogoUrl.set(null);
  }
}
