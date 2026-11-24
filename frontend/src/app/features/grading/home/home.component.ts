import { Component, computed, effect, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Router, RouterLink } from '@angular/router';

import { getApiErrorMessage } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { Role } from '@core/auth/permissions';
import { GradingService } from '@features/grading/grading.service';
import { AuditComponent } from '@features/grading/audit/audit.component';
import {
  AcademicStage,
  STAGE_LABEL,
  STAGE_TONE,
} from '@features/enrollment/enrollment.types';
import { gradingRegimeLabel } from '@features/grading/utils/grading-presentation';
import { IconComponent } from '@shared/icon/icon.component';

/**
 * Landing del feature `grading`. Sobre la base existente (Iter 17),
 * Iter 22 añade:
 * - Banner stage-aware: itera `my-scope.stages` y muestra el nombre
 *   legible de la(s) etapa(s) que cubre el alcance del docente.
 * - CTA primario "Abrir libro de calificaciones" con picker inline
 *   (`course_subject` + `term`) que navega a `/grading/gradebook`.
 */
@Component({
  selector: 'stl-grading-home',
  imports: [FormsModule, RouterLink, IconComponent, AuditComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  private readonly session = inject(SessionService);
  private readonly grading = inject(GradingService);
  private readonly router = inject(Router);

  protected readonly showScopeBanner = computed(() => this.session.role() === Role.Teacher);
  /** Los roles de oficina entran directamente a la auditoría de notas. */
  protected readonly isOffice = computed(
    () => this.session.role() !== null && this.session.role() !== Role.Teacher,
  );

  /// `MyScopeResponse` del backend. `null` mientras carga o si falla.
  protected readonly myScope = this.grading.getMyScope();
  /// Stages como `AcademicStage` normalizados para el template.
  protected readonly stages = signal<AcademicStage[]>([]);
  /// Si la respuesta llega vacía (no es docente o no tiene scope),
  /// `course_subjects` queda `[]` y el picker queda deshabilitado.
  protected readonly courseSubjects = signal<
    Array<{
      id: string;
      course_section: string;
      subject_name: string;
      grading_regime: string;
      course_stage: string;
      can_write: boolean;
      available_terms: Array<{ id: string; term_number: number; name: string | null }>;
    }>
  >([]);
  protected readonly loadingMyScope = signal(true);
  protected readonly loadError = signal<string | null>(null);

  /// Estado del picker.
  protected readonly selectedCourseSubjectId = signal<string>('');
  protected readonly selectedTermId = signal<string>('');

  protected readonly stageLabel = (stage: string): string =>
    STAGE_LABEL[stage as AcademicStage] ?? stage;
  protected readonly stageTone = (stage: string): string =>
    STAGE_TONE[stage as AcademicStage] ?? 'bg-(--stl-sunken) text-(--stl-ink-muted)';

  /// Lapsos disponibles para el `course_subject` seleccionado.
  protected readonly availableTerms = computed(() => {
    const id = this.selectedCourseSubjectId();
    if (!id) return [];
    return this.courseSubjects().find((cs) => cs.id === id)?.available_terms ?? [];
  });

  /// Escala legible del `course_subject` seleccionado.
  protected readonly selectedScaleLabel = computed(() => {
    const id = this.selectedCourseSubjectId();
    if (!id) return '';
    const cs = this.courseSubjects().find((c) => c.id === id);
    return cs ? gradingRegimeLabel(cs.grading_regime) : '';
  });

  constructor() {
    // Suscripción al `my-scope` (signal computed). El servicio devuelve
    // un `Observable`; lo consumimos una vez en el constructor vía
    // `effect` con cleanup implícito vía `inject(DestroyRef)`.
    this.myScope.subscribe({
      next: (response) => {
        this.stages.set(response.stages as AcademicStage[]);
        this.courseSubjects.set(response.course_subjects);
        // Pre-selecciona el primer course_subject + su primer term si
        // están disponibles; el picker queda utilizable inmediatamente.
        const first = response.course_subjects.find((cs) => cs.can_write) ??
          response.course_subjects[0];
        if (first) {
          this.selectedCourseSubjectId.set(first.id);
          const firstTerm = first.available_terms[0];
          if (firstTerm) {
            this.selectedTermId.set(firstTerm.id);
          }
          // El docente entra directamente a la Planilla; los listados sueltos
          // son vistas administrativas (bloqueadas por roleGuard).
          if (this.showScopeBanner() && firstTerm) {
            void this.router.navigate(['/grading/gradebook'], {
              queryParams: {
                course_subject_id: first.id,
                term_id: firstTerm.id,
              },
              replaceUrl: true,
            });
          }
        }
        this.loadingMyScope.set(false);
      },
      error: (err) => {
        this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar tu alcance.'));
        this.loadingMyScope.set(false);
      },
    });

    // Si el course_subject seleccionado cambia, resetea el term
    // seleccionado si ya no está en la lista de lapsos disponibles.
    effect(() => {
      const terms = this.availableTerms();
      const current = this.selectedTermId();
      if (current && !terms.some((t) => t.id === current)) {
        this.selectedTermId.set(terms[0]?.id ?? '');
      } else if (!current && terms.length > 0) {
        this.selectedTermId.set(terms[0].id);
      }
    });
  }

  /// Navega al gradebook con los parámetros del picker.
  protected openGradebook(): void {
    const csId = this.selectedCourseSubjectId();
    const tId = this.selectedTermId();
    if (!csId || !tId) return;
    this.router.navigate(['/grading/gradebook'], {
      queryParams: {
        course_subject_id: csId,
        term_id: tId,
      },
    });
  }

  /// TrackBy para que Angular no re-rendere los badges de etapa.
  protected trackByStage = (_: number, s: string): string => s;
  /// TrackBy para los `course_subjects` del picker.
  protected trackById = (_: number, item: { id: string }): string => item.id;
}
