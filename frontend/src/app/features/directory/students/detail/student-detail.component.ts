import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { StudentGuardianResponse, StudentResponse } from '@features/directory/directory.types';

// =============================================================================
// StudentDetailComponent
// =============================================================================
// Vista de lectura de un estudiante. Ademas del perfil y datos academicos
// basicos (codigo, fecha de ingreso), carga la lista paginada de
// representantes vinculados (sub-card read-only en Iteracion 4).
// =============================================================================

@Component({
  selector: 'stl-student-detail',
  imports: [RouterLink],
  templateUrl: './student-detail.component.html',
  styleUrl: './student-detail.component.scss',
})
export class StudentDetailComponent {
  @Input() id = '';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly student = signal<StudentResponse | null>(null);
  protected readonly links = signal<StudentGuardianResponse[]>([]);
  protected readonly loading = signal(false);

  protected readonly fullName = computed(() => {
    const s = this.student();
    return s ? `${s.person.first_names} ${s.person.last_names}` : '';
  });

  protected readonly admissionLabel = computed(() => {
    const d = this.student()?.admission_date;
    if (!d) return null;
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    }).format(new Date(d));
  });

  constructor() {
    if (this.id) {
      this.load(this.id);
    }
  }

  ngOnChanges(): void {
    if (this.id && this.student()?.id !== this.id) {
      this.load(this.id);
    }
  }

  private load(id: string): void {
    this.loading.set(true);
    this.directory
      .getStudent(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (s) => {
          this.student.set(s);
          this.loading.set(false);
          this.loadLinks(id);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }

  private loadLinks(id: string): void {
    this.directory
      .listStudentGuardians(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => this.links.set(page.items),
      });
  }
}