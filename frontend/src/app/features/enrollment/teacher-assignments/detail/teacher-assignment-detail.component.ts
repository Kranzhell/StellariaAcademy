import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { TeacherAssignmentResponse } from '@features/enrollment/enrollment.types';
import {
  formatDate,
  formatDateTime,
} from '@features/enrollment/utils/enrollment-presentation';

@Component({
  selector: 'stl-teacher-assignment-detail',
  imports: [RouterLink],
  templateUrl: './teacher-assignment-detail.component.html',
  styleUrl: './teacher-assignment-detail.component.scss',
})
export class TeacherAssignmentDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly assignment = signal<TeacherAssignmentResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.assignment()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected roleLabel(): string {
    const a = this.assignment();
    if (!a) return '';
    return ({
      primary: 'Principal',
      co_teacher: 'Co-docente',
      assistant: 'Asistente',
      substitute: 'Suplente',
    } as Record<string, string>)[a.role] ?? a.role;
  }

  protected statusLabel(): string {
    const a = this.assignment();
    if (!a) return '';
    return a.status === 'active' ? 'Activa' : 'Inactiva';
  }

  protected validFromLabel(): string {
    return formatDate(this.assignment()?.valid_from ?? null);
  }

  protected validUntilLabel(): string {
    return formatDate(this.assignment()?.valid_until ?? null);
  }

  protected createdAtLabel(): string {
    const a = this.assignment();
    return a ? formatDateTime(a.created_at) : '—';
  }

  protected updatedAtLabel(): string {
    const a = this.assignment();
    return a ? formatDateTime(a.updated_at) : '—';
  }

  protected employeeCode(): string {
    return this.assignment()?.employee?.employee_code ?? '—';
  }

  protected employeeTypeLabel(): string {
    const t = this.assignment()?.employee?.employee_type;
    if (!t) return '—';
    return ({
      teacher: 'Docente',
      administrative: 'Administrativo',
      director: 'Director',
      coordinator: 'Coordinador',
    } as Record<string, string>)[t] ?? t;
  }

  protected workloadLabel(): string {
    const w = this.assignment()?.workload_percentage;
    return w ? `${w}%` : '—';
  }

  private load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.enrollment
      .getTeacherAssignment(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (a) => {
          this.assignment.set(a);
          this.loading.set(false);
        },
        error: (err) => {
          if (err?.status === 404) {
            this.notFound.set(true);
          }
          this.loading.set(false);
        },
      });
  }
}