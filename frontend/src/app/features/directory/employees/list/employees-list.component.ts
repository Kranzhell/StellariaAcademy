import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Subject, debounceTime, takeUntil } from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import {
  EmployeeResponse,
  EmployeeType,
  Page,
} from '@features/directory/directory.types';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SectionTabItem, SectionTabsComponent } from '@shared/section-tabs/section-tabs.component';

const PAGE_SIZE = 25;

// =============================================================================
// EmployeesListComponent
// =============================================================================
// Listado paginado de empleados con filtro por tipo y búsqueda en servidor.
// La creación vive en su propia ruta (/directory/employees/new). El badge de
// acceso distingue quién tiene una cuenta de usuario activa.
// =============================================================================

const EMPLOYEE_TYPES: ReadonlyArray<{ value: EmployeeType; label: string }> = [
  { value: 'teacher', label: 'Docente' },
  { value: 'administrative', label: 'Administrativo' },
  { value: 'director', label: 'Director' },
  { value: 'coordinator', label: 'Coordinador' },
];

const EMPLOYEE_TYPE_LABELS = new Map(EMPLOYEE_TYPES.map((t) => [t.value, t.label]));

@Component({
  selector: 'stl-employees-list',
  imports: [ReactiveFormsModule, RouterLink, TextInputComponent, IconComponent, SectionTabsComponent],
  templateUrl: './employees-list.component.html',
  styleUrl: './employees-list.component.scss',
})
export class EmployeesListComponent {
  protected readonly employeeTypes = EMPLOYEE_TYPES;
  protected readonly sectionTabs: readonly SectionTabItem[] = [
    { label: 'Empleados', route: '/directory/employees' },
    { label: 'Estudiantes', route: '/directory/students' },
    { label: 'Representantes', route: '/directory/guardians' },
  ];

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.EmployeeManage));

  protected readonly items = signal<EmployeeResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly employeeType = signal<EmployeeType | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  /** Cancela la petición en vuelo cuando cambia el filtro o la búsqueda. */
  private readonly filterChanged = new Subject<void>();

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      this.searchTerm().trim().length === 0,
  );
  protected readonly hasNoMatches = computed(
    () =>
      this.searchTerm().trim().length > 0 && this.items().length === 0 && !this.loading(),
  );

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.loadPage(1);
  }

  protected selectType(value: string | null): void {
    const next = (value || null) as EmployeeType | null;
    if (next === this.employeeType()) return;
    this.employeeType.set(next);
    this.reload();
  }

  /** Reinicia la paginación y descarta la primera página en vuelo. */
  private reload(): void {
    this.filterChanged.next();
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(1);
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    const q = this.searchTerm().trim();
    const employeeType = this.employeeType();
    this.directory
      .listEmployees({
        page,
        page_size: PAGE_SIZE,
        ...(q ? { q } : {}),
        ...(employeeType ? { employee_type: employeeType } : {}),
      })
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<EmployeeResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los empleados.'));
          this.loading.set(false);
        },
      });
  }

  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }

  protected loadMore(): void {
    if (this.hasMore() && !this.loading()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.reload();
  }

  protected initialsOf(e: EmployeeResponse): string {
    return personInitials(e.person.first_names, e.person.last_names);
  }

  protected toneFor(e: EmployeeResponse): string {
    return personAvatarTone(e.person.first_names, e.person.last_names);
  }

  protected employeeTypeLabel(value: EmployeeType): string {
    return EMPLOYEE_TYPE_LABELS.get(value) ?? value;
  }

  protected hasAccess(e: EmployeeResponse): boolean {
    return e.has_user === true && e.user_active === true;
  }

  protected documentOf(e: EmployeeResponse): string {
    const { document_type, document_number } = e.person;
    return document_type && document_number ? `${document_type} · ${document_number}` : '—';
  }
}
