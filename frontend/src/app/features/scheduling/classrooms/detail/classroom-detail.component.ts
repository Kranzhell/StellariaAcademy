import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SchedulingService } from '@features/scheduling/scheduling.service';
import { ClassroomResponse } from '@features/scheduling/scheduling.types';
import { formatDateTime } from '@features/scheduling/utils/scheduling-presentation';

@Component({
  selector: 'stl-classroom-detail',
  imports: [RouterLink],
  templateUrl: './classroom-detail.component.html',
  styleUrl: './classroom-detail.component.scss',
})
export class ClassroomDetailComponent {
  protected readonly id = input('');

  private readonly scheduling = inject(SchedulingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly classroom = signal<ClassroomResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.classroom()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected capacityLabel(): string {
    const c = this.classroom();
    if (!c) return '—';
    return c.capacity !== null && c.capacity !== undefined ? `${c.capacity} puestos` : 'Sin definir';
  }

  protected createdAtLabel(): string {
    const c = this.classroom();
    return c ? formatDateTime(c.created_at) : '—';
  }

  protected updatedAtLabel(): string {
    const c = this.classroom();
    return c ? formatDateTime(c.updated_at) : '—';
  }

  private load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.scheduling
      .getClassroom(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (c) => {
          this.classroom.set(c);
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