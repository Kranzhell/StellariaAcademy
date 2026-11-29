import { DestroyRef, Service, computed, effect, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import {
  Observable,
  Subject,
  catchError,
  map,
  of,
  shareReplay,
  startWith,
  switchMap,
  take,
} from 'rxjs';

import { Role } from '@core/auth/permissions';

import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseSelectInput,
  courseSelectInput,
  courseSelectOptions,
} from '@features/enrollment/utils/course-select-options';
import { SelectOption } from '@shared/select/select.component';

import { GradingService } from './grading.service';
import { MyScopeResponse, TermEvalSummary } from './grading.types';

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
  /** Opcionales: la vista de auditoría los completa con el resumen de notas. */
  readonly is_specialty?: boolean;
  readonly teacher_name?: string | null;
}

export interface ScopeCourse {
  readonly id: string;
  readonly label: string;
  readonly school_year_id: string | null;
  /** Estado del año del curso, cuando el contrato lo expone. */
  readonly school_year_status?: string | null;
  /** Metadatos del mismo helper que agrupa boletines, planilla y horarios. */
  readonly level_name?: string | null;
  readonly level_number?: number | null;
  readonly stage?: string | null;
  readonly section: string;
  readonly school_year_name?: string | null;
  readonly group?: string;
}

export interface ScopeSelection {
  readonly course_id: string;
  readonly course_subject_id: string;
  readonly term_id: string | null;
}

const REPLAY = { bufferSize: 1, refCount: false } as const;

@Service()
export class GradingScopeService {
  constructor() {
    // Un servicio root sobrevive a logout/login: detectar el cambio de usuario
    // evita devolver el alcance cacheado del usuario anterior.
    effect(() => {
      const id = this.session.user()?.id ?? null;
      if (id !== this.lastUserId) {
        this.lastUserId = id;
        this.sessionChanges.next();
      }
    });
    this.myScope$
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((scope) => this.scopeSnapshot.set(scope));
  }

  private readonly session = inject(SessionService);
  private readonly grading = inject(GradingService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly enrollment = inject(EnrollmentService);
  private readonly calendar = inject(AcademicCalendarService);

  readonly isTeacher = computed(() => this.session.role() === Role.Teacher);

  /** Snapshot local para el Shell: se renueva al cambiar de usuario. */
  private readonly scopeSnapshot = signal<MyScopeResponse | null>(null);

  /**
   * `getMyScope` se re-suscribe cada vez que cambia la sesión. El servicio es
   * root y sobrevive a logout/login: un `shareReplay` construido una sola vez
   * devolvería el alcance del usuario anterior (race condition). Errores →
   * alcance vacío para no bloquear la navegación con un 403 fantasma.
   */
  private readonly sessionChanges = new Subject<void>();
  private lastUserId: string | null = this.session.user()?.id ?? null;

  /** `startWith` mantiene la primera petición síncrona (contrato de los specs). */
  private readonly myScope$ = this.sessionChanges.pipe(
    startWith(undefined),
    switchMap(() => {
      // Los roles globales usan catálogos: no deben generar una petición
      // /my-scope innecesaria (y el Shell no necesita isHomeroom para ellos).
      if (this.session.role() !== Role.Teacher) {
        return of<MyScopeResponse>({ stages: [], course_subjects: [], is_homeroom: false });
      }
      return this.grading.getMyScope().pipe(
        catchError(() =>
          of<MyScopeResponse>({ stages: [], course_subjects: [], is_homeroom: false }),
        ),
      );
    }),
    shareReplay(REPLAY),
  );

  /** true solo para el Docente Guía del año activo (derivado en backend). */
  readonly isHomeroom = computed(() => this.scopeSnapshot()?.is_homeroom === true);

  // page_size explícito: el tope por defecto de 20 páginas pasa a 2.000 cursos
  // y no se truncan los catálogos de veinte años de historia.
  private readonly catalogCourses$ = fetchAllPages((page) =>
    this.enrollment.listCourses({ page, page_size: 100 }),
  ).pipe(shareReplay(REPLAY));

  /** Cursos disponibles para el rol actual. */
  courseOptions(): Observable<ScopeCourse[]> {
    if (this.isTeacher()) {
      // `myScope$` se mantiene vivo para la sesión (shareReplay sobre un
      // Subject): estos consumidores puntuales deben completar con el primer
      // valor, o un forkJoin se queda esperando para siempre.
      return this.myScope$.pipe(
        take(1),
        map((scope) => {
          const seen = new Set<string>();
          const courses: CourseSelectInput[] = [];
          for (const cs of scope.course_subjects) {
            if (seen.has(cs.course_id)) {
              continue;
            }
            seen.add(cs.course_id);
            courses.push({
              id: cs.course_id,
              level_name: cs.level_name,
              stage: cs.course_stage,
              level_number: null,
              section: cs.course_section,
              school_year_id: null,
              school_year_status: cs.school_year_status,
            });
          }
          return this.toScopeCourses(courses);
        }),
      );
    }
    return this.catalogCourses$.pipe(
      map((courses) => this.toScopeCourses(courses.map(courseSelectInput))),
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
      map((courses) =>
        this.toScopeCourses(
          courses
            .filter((course) => !this.isTeacher() || course.homeroom_teacher_id === employeeId)
            .map(courseSelectInput),
        ),
      ),
    );
  }

  /** Etiquetas y grupos calculados una sola vez con el helper compartido. */
  private toScopeCourses(courses: CourseSelectInput[]): ScopeCourse[] {
    const byId = new Map(courses.map((course) => [course.id, course]));
    return courseSelectOptions(courses).flatMap((option) => {
      const course = byId.get(option.value);
      return course
        ? [
            {
              ...course,
              label: option.label,
              group: option.group,
              school_year_id: course.school_year_id ?? null,
            },
          ]
        : [];
    });
  }

  /** Materias de un curso. Para docente, solo las de su alcance. */
  courseSubjects(courseId: string): Observable<ScopeSubject[]> {
    if (this.isTeacher()) {
      return this.myScope$.pipe(
        take(1),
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
    return fetchAllPages((page) =>
      this.enrollment.listCourseSubjects(courseId, { page }),
    ).pipe(
      map((subjects) =>
        subjects.map((cs) => ({
          id: cs.id,
          subject_id: cs.subject_id,
          label: cs.subject?.name ?? 'Materia',
          regime: cs.grading_regime,
          can_write: true,
          via_homeroom_view: false,
          terms: [] as readonly TermEvalSummary[],
          is_specialty: cs.subject.is_specialty,
        })),
      ),
    );
  }

  /** Lapsos de un curso, desde `my-scope` o desde el calendario académico. */
  terms(courseId: string): Observable<Array<SelectOption & { is_open?: boolean }>> {
    if (this.isTeacher()) {
      return this.myScope$.pipe(
        take(1),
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
      map((courses) => courses.find((course) => course.id === courseId)?.school_year_id ?? null),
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

  /**
   * Lapso abierto de una materia (o el primero disponible) para deep-links.
   * Sin lapso conocido devuelve `null`: el llamador debe navegar solo con el
   * `course_subject_id` en vez de enviar un `term_id` vacío.
   */
  openTermId(courseSubjectId: string): string | null {
    const subject = this.scopeSnapshot()?.course_subjects.find(
      (cs) => cs.id === courseSubjectId,
    );
    if (!subject) {
      return null;
    }
    return (
      subject.available_terms.find((term) => term.is_open)?.id ??
      subject.available_terms[0]?.id ??
      null
    );
  }

  /** Primera materia escribible con lapso del Docente Guía/Especialista. */
  firstWritable(): Observable<ScopeSelection | null> {
    if (!this.isTeacher()) {
      return of(null);
    }
    return this.myScope$.pipe(
      take(1),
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
