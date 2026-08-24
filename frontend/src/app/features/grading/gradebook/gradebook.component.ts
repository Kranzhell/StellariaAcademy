import { JsonPipe } from '@angular/common';
import { Component, DestroyRef, computed, inject, input, OnInit, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { ActivatedRoute, RouterLink } from '@angular/router';

import { GradingService } from '@features/grading/grading.service';
import { GradebookResponse } from '@features/grading/grading.types';
import { STAGE_LABEL } from '@features/enrollment/enrollment.types';
import { gradingScaleLabel } from '@features/grading/utils/grading-presentation';

/**
 * Iter 22 placeholder del gradebook. Consume `GET /gradebook` con los
 * parámetros `course_subject_id` y `term_id` provistos como inputs de
 * ruta y renderiza el payload en un bloque `<pre>` para validar el
 * contrato backend. Iter 23 sustituye el placeholder por la matriz
 * editable (autosave por celda, sticky header, ARIA grid pattern).
 */
@Component({
  selector: 'stl-gradebook',
  imports: [JsonPipe, RouterLink],
  templateUrl: './gradebook.component.html',
  styleUrl: './gradebook.component.scss',
})
export class GradebookComponent implements OnInit {
  private readonly grading = inject(GradingService);
  private readonly route = inject(ActivatedRoute);
  private readonly destroyRef = inject(DestroyRef);

  /// Input alternativo cuando la ruta no se carga con `courseSubjectId` en
  /// la URL. El picker del home usa este input.
  readonly courseSubjectId = input<string | null>(null);
  readonly termId = input<string | null>(null);

  protected readonly payload = signal<GradebookResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly stageLabel = computed(() => {
    const stage = this.payload()?.course_subject.course_stage;
    if (!stage) return '';
    return STAGE_LABEL[stage as keyof typeof STAGE_LABEL] ?? stage;
  });

  protected readonly scaleLabel = computed(() => {
    const scale = this.payload()?.course_subject.grading_scale;
    return gradingScaleLabel(scale);
  });

  constructor() {
    // La suscripción se ata al ciclo de vida del componente via
    // `takeUntilDestroyed` con el `DestroyRef` inyectado, lo cual
    // funciona en cualquier contexto de inyección (no sólo el
    // constructor). Permite a los specs instanciar el componente vía
    // `TestBed.createComponent`.
  }

  ngOnInit(): void {
    // Inputs tienen prioridad; si no, leemos de query params.
    const routeParams = this.route.snapshot.queryParamMap;
    const csId = this.courseSubjectId() ?? routeParams.get('course_subject_id');
    const tId = this.termId() ?? routeParams.get('term_id');
    if (!csId || !tId) {
      this.errorMessage.set(
        'Faltan los parámetros course_subject_id y term_id en la URL.',
      );
      return;
    }
    this.loading.set(true);
    this.grading
      .getGradebook(csId, tId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (data) => {
          this.payload.set(data);
          this.loading.set(false);
        },
        error: (err: { error?: { message?: string }; status?: number }) => {
          if (err.status === 404) {
            this.errorMessage.set(
              'La materia no está en tu alcance. Si esperabas verla, verifica que tengas asignación docente o seas guía del curso.',
            );
          } else {
            this.errorMessage.set(
              err.error?.message ?? 'No se pudo cargar el gradebook.',
            );
          }
          this.loading.set(false);
        },
      });
  }
}
