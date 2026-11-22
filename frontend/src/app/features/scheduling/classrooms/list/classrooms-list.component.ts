import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { debounceTime, distinctUntilChanged } from 'rxjs';

import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { SchedulingService } from '@features/scheduling/scheduling.service';
import {
  ClassroomResponse,
  CreateClassroomInput,
  Page,
  scheduleOverlapCopy,
} from '@features/scheduling/scheduling.types';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SectionTabItem, SectionTabsComponent } from '@shared/section-tabs/section-tabs.component';

@Component({
  selector: 'stl-classrooms-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    FormDialogComponent,
    IconComponent,
    SectionTabsComponent,
  ],
  templateUrl: './classrooms-list.component.html',
  styleUrl: './classrooms-list.component.scss',
})
export class ClassroomsListComponent {
  protected readonly sectionTabs: readonly SectionTabItem[] = [
    { label: 'Aulas', route: '/scheduling/classrooms' },
    { label: 'Bloques horarios', route: '/scheduling/schedule-slots' },
  ];

  private readonly scheduling = inject(SchedulingService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.ClassroomManage));

  protected readonly items = signal<ClassroomResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(0);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      this.searchTerm().trim().length === 0,
  );
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.items().length === 0 && !this.loading(),
  );

  // ── Estado del modal crear ──────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-classroom-form';

  protected readonly createForm = new FormGroup({
    code: new FormControl('', { nonNullable: true, validators: [Validators.required, Validators.maxLength(30)] }),
    name: new FormControl('', { nonNullable: true }),
    capacity: new FormControl<number | null>(null),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.loadPage(1);
  }

  /** Reinicia la paginación ante un cambio de búsqueda. */
  private reload(): void {
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(0);
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    const q = this.searchTerm().trim();
    this.scheduling
      .listClassrooms({ page, page_size: 25, ...(q ? { q } : {}) })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<ClassroomResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las aulas.'));
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }


  protected loadMore(): void {
    if (this.hasMore()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.reload();
  }

  protected capacityLabel(c: ClassroomResponse): string {
    return `${c.capacity} puestos`;
  }

  // ── Crear ────────────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({ code: '', name: '', capacity: null });
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const input: CreateClassroomInput = {
      code: raw.code.trim(),
      name: raw.name.trim() || undefined,
      capacity: raw.capacity ?? undefined,
    };
    this.scheduling
      .createClassroom(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          const code = getApiErrorCode(err);
          this.createError.set(
            code ? scheduleOverlapCopy(code) : 'No se pudo crear el aula.',
          );
        },
      });
  }
}
