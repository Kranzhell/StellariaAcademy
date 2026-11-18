import { Service, computed, inject } from '@angular/core';
import { Observable, map, of, shareReplay, switchMap } from 'rxjs';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { courseSectionBadge } from '@features/enrollment/utils/enrollment-presentation';
import { SelectOption } from '@shared/select/select.component';

import { GradingService } from './grading.service';
import { TermEvalSummary } from './grading.types';

// =============================================================================
// GradingScopeService
// =============================================================================
// Fuentes de los selectores de calificaciones:
// - Docente (`teacher`): `GET /my-scope` (asignaciones activas + secciones
//   guiadas). `can_write` distingue escritura de `via_homeroom_view` (solo
//   lectura).
// - Roles globales: catálogos completos (`/courses`, `/courses/{id}/subjects`,
//   `/academic-years/{id}/terms`), sin recorte.
// =============================================================================

export interface ScopeSubject {
  readonly id: string;
  readonly subject_id: string;
  readonly label: string;
  readonly regime: string;
  readonly can_write: boolean;
  readonly via_homeroom_view: boolean;
  readonly terms: readonly TermEvalSummary[];
}

export interface ScopeCourse {
  readonly id: string;
  readonly label: string;
  readonly school_year_id: string | null;
}

export interface ScopeSelection {
  readonly course_id: string;
  readonly course_subject_id: string;
  readonly term_id: string | null;
}

const REPLAY = { bufferSize: 1, refCount: false } as const;

@Service()
export class GradingScopeService {
  private readonly session = inject(SessionService);
  private readonly grading = inject(GradingService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly calendar = inject(AcademicCalendarService);

  readonly isTeacher = computed(() => this.session.role() === Role.Teacher);

  private readonly myScope$ = this.grading
    .getMyScope()
    .pipe(shareReplay(REPLAY));

  private readonly catalogCourses$ = this.enrollment
    .listCourses({ page: 1, page_size: 100 })
    .pipe(shareReplay(REPLAY));

  /** Cursos disponibles para el rol actual. */
  courseOptions(): Observable<ScopeCourse[]> {
    if (this.isTeacher()) {
      return this.myScope$.pipe(
        map((scope) => {
          const seen = new Set<string>();
          const courses: ScopeCourse[] = [];
          for (const cs of scope.course_subjects) {
            if (seen.has(cs.course_id)) {
              continue;
            }
            seen.add(cs.course_id);
            courses.push({
              id: cs.course_id,
              label: courseSectionBadge(cs.level_name, cs.course_section),
              school_year_id: null,
            });
          }
          return courses;
        }),
      );
    }
    return this.catalogCourses$.pipe(
      map((page) =>
        page.items.map((course) => ({
          id: course.id,
          label: `${course.academic_level?.name ?? 'Curso'} — Sección ${course.section}`,
          school_year_id: course.school_year_id,
        })),
      ),
    );
  }

  /**
   * Cursos con boletín disponible. `my-scope` no expone el cargo de guía, así
   * que para el docente se usa `/courses` (ya recortado en servidor) y se
   * filtra por `homeroom_teacher_id`: el boletín integral es solo de su sección.
   */
  reportCardCourseOptions(): Observable<ScopeCourse[]> {
    const employeeId = this.session.user()?.employee_id;
    return this.catalogCourses$.pipe(
      map((page) =>
        page.items
          .filter((course) => !this.isTeacher() || course.homeroom_teacher_id === employeeId)
          .map((course) => ({
            id: course.id,
            label: `${course.academic_level?.name ?? 'Curso'} — Sección ${course.section}`,
            school_year_id: course.school_year_id,
          })),
      ),
    );
  }

  /** Materias de un curso. Para docente, solo las de su alcance. */
  courseSubjects(courseId: string): Observable<ScopeSubject[]> {
    if (this.isTeacher()) {
      return this.myScope$.pipe(
        map((scope) =>
          scope.course_subjects
            .filter((cs) => cs.course_id === courseId)
            .map((cs) => ({
              id: cs.id,
              subject_id: cs.subject_id,
              label: cs.can_write
                ? cs.subject_name
                : `${cs.subject_name} (solo lectura)`,
              regime: cs.grading_regime,
              can_write: cs.can_write,
              via_homeroom_view: !cs.can_write,
              terms: cs.available_terms,
            })),
        ),
      );
    }
    return this.enrollment
      .listCourseSubjects(courseId, { page: 1, page_size: 100 })
      .pipe(
        map((page) =>
          page.items.map((cs) => ({
            id: cs.id,
            subject_id: cs.subject_id,
            label: cs.subject?.name ?? 'Materia',
            regime: cs.grading_regime,
            can_write: true,
            via_homeroom_view: false,
            terms: [] as readonly TermEvalSummary[],
          })),
        ),
      );
  }

  /** Lapsos de un curso, desde `my-scope` o desde el calendario académico. */
  terms(courseId: string): Observable<Array<SelectOption & { is_open?: boolean }>> {
    if (this.isTeacher()) {
      return this.myScope$.pipe(
        map((scope) => {
          const first = scope.course_subjects.find((cs) => cs.course_id === courseId);
          return (first?.available_terms ?? []).map((term) => ({
            value: term.id,
            label: term.name ?? `Lapso ${term.term_number}`,
            is_open: term.is_open,
          }));
        }),
      );
    }
    return this.catalogCourses$.pipe(
      map((page) => page.items.find((course) => course.id === courseId)?.school_year_id ?? null),
      switchMap((yearId) => (yearId ? this.calendar.listTerms(yearId) : of([]))),
      map((terms) =>
        terms.map((term) => ({
          value: term.id,
          label: term.name ?? `Lapso ${term.term_number}`,
          is_open: term.is_open,
        })),
      ),
    );
  }

  /** Primera materia escribible con lapso del Docente Guía/Especialista. */
  firstWritable(): Observable<ScopeSelection | null> {
    if (!this.isTeacher()) {
      return of(null);
    }
    return this.myScope$.pipe(
      map((scope) => {
        const subject = scope.course_subjects.find((cs) => cs.can_write);
        if (!subject) {
          return null;
        }
        return {
          course_id: subject.course_id,
          course_subject_id: subject.id,
          term_id: subject.available_terms[0]?.id ?? null,
        };
      }),
    );
  }
}
