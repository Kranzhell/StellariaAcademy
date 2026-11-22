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
  Page,
  StudentResponse,
} from '@features/directory/directory.types';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SectionTabItem, SectionTabsComponent } from '@shared/section-tabs/section-tabs.component';

const PAGE_SIZE = 25;

type EnrollmentFilter = '' | 'enrolled' | 'unenrolled';

// =============================================================================
// StudentsListComponent
// =============================================================================
// Listado paginado de estudiantes. La búsqueda y el filtro de matrícula se
// resuelven en el servidor: cada cambio reinicia la paginación y recarga.
// La creación vive en su propia ruta (/directory/students/new).
// =============================================================================

@Component({
  selector: 'stl-students-list',
  imports: [ReactiveFormsModule, RouterLink, TextInputComponent, IconComponent, SectionTabsComponent],
  templateUrl: './students-list.component.html',
  styleUrl: './students-list.component.scss',
})
export class StudentsListComponent {
  protected readonly sectionTabs: readonly SectionTabItem[] = [
    { label: 'Empleados', route: '/directory/employees' },
    { label: 'Estudiantes', route: '/directory/students' },
    { label: 'Representantes', route: '/directory/guardians' },
  ];

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.StudentManage));

  protected readonly items = signal<StudentResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly enrollmentStatus = signal<EnrollmentFilter>('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  /** Cancela la petición en vuelo cuando cambia la búsqueda o el filtro. */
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

  protected selectEnrollment(value: string): void {
    const next = (value || '') as EnrollmentFilter;
    if (next === this.enrollmentStatus()) return;
    this.enrollmentStatus.set(next);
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
    const enrollmentStatus = this.enrollmentStatus();
    this.directory
      .listStudents({
        page,
        page_size: PAGE_SIZE,
        ...(q ? { q } : {}),
        ...(enrollmentStatus ? { enrollment_status: enrollmentStatus } : {}),
      })
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<StudentResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los estudiantes.'));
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

  protected initialsOf(s: StudentResponse): string {
    return personInitials(s.person.first_names, s.person.last_names);
  }

  protected toneFor(s: StudentResponse): string {
    return personAvatarTone(s.person.first_names, s.person.last_names);
  }

  protected documentOf(s: StudentResponse): string {
    const { document_type, document_number } = s.person;
    return document_type && document_number ? `${document_type} · ${document_number}` : '—';
  }

  protected guardianOf(s: StudentResponse): string {
    const guardian = s.primary_guardian;
    return guardian ? `${guardian.first_names} ${guardian.last_names}` : '—';
  }

  protected courseOf(s: StudentResponse): string | null {
    const course = s.current_course;
    return course ? `${course.level_name} «${course.section}»` : null;
  }
}
