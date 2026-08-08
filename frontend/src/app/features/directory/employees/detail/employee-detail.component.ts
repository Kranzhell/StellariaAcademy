import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { EmployeeResponse } from '@features/directory/directory.types';

const EMPLOYEE_TYPE_LABEL: Record<string, string> = {
  teacher: 'Docente',
  administrative: 'Administrativo',
  director: 'Director',
  coordinator: 'Coordinador',
};

// =============================================================================
// EmployeeDetailComponent
// =============================================================================
// Vista de lectura de un empleado. Renderiza la persona anidada como
// sub-card. Los empleados con `employee_type = director` no son eliminables
// desde el frontend (seria un delete de la persona vinculada); esto queda
// fuera de Iteracion 4 (solo read-only).
// =============================================================================

@Component({
  selector: 'stl-employee-detail',
  imports: [RouterLink],
  templateUrl: './employee-detail.component.html',
  styleUrl: './employee-detail.component.scss',
})
export class EmployeeDetailComponent {
  @Input() id = '';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly employee = signal<EmployeeResponse | null>(null);
  protected readonly loading = signal(false);

  protected readonly fullName = computed(() => {
    const e = this.employee();
    if (!e) return '';
    return `${e.person.first_names} ${e.person.last_names}`;
  });

  protected readonly employeeTypeLabel = computed(() => {
    const t = this.employee()?.employee_type;
    return t ? EMPLOYEE_TYPE_LABEL[t] ?? t : '';
  });

  protected readonly hiredOnLabel = computed(() => {
    const d = this.employee()?.hired_on;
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
    if (this.id && this.employee()?.id !== this.id) {
      this.load(this.id);
    }
  }

  private load(id: string): void {
    this.loading.set(true);
    this.directory
      .getEmployee(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (e) => {
          this.employee.set(e);
          this.loading.set(false);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }
}