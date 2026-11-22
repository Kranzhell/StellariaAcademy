import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { RouterLink } from '@angular/router';
import { forkJoin, map, of, switchMap } from 'rxjs';

import { Permission, Role } from '@core/auth/permissions';
import { getApiErrorMessage } from '@core/errors/api-error';
import { ProfileService } from '@core/session/profile.service';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicTermResponse,
  SCHOOL_YEAR_STATUS_LABEL,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';
import { DirectoryService } from '@features/directory/directory.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { IdentityService } from '@features/identity/identity.service';
import { TeacherPanelComponent } from '@features/dashboard/teacher-panel/teacher-panel.component';
import { IconComponent } from '@shared/icon/icon.component';
import type { IconName } from '@shared/icon/icon.registry';

// =============================================================================
// DashboardHomeComponent
// =============================================================================
// Landing post-login. Sustituye al antiguo '/identity' (que era un
// placeholder). El perfil global muestra el contexto del año escolar activo,
// KPIs reales (page_size: 1, cero N+1) y accesos a los destinos operativos.
// El saludo usa el `first_names` real del perfil (`/auth/current`, vía
// ProfileService) y degrada al alias del JWT si el perfil aún no llegó.
// La rama `isTeacher()` queda intacta: la resuelve `TeacherPanelComponent`.
// =============================================================================

interface Shortcut {
  readonly path: string;
  readonly title: string;
  readonly description: string;
  readonly icon: IconName;
  /** Vacío = solo exige autenticación (p. ej. «Mi cuenta»). */
  readonly required: readonly Permission[];
}

const SHORTCUTS: readonly Shortcut[] = [
  {
    path: '/academic-calendar/school-years',
    title: 'Calendario académico',
    description: 'Años escolares, lapsos y niveles.',
    icon: 'calendar_month',
    required: [Permission.AcademicCalendarRead],
  },
  {
    path: '/directory/students',
    title: 'Estudiantes',
    description: 'Fichas y representantes del directorio.',
    icon: 'groups',
    required: [Permission.PersonRead],
  },
  {
    path: '/enrollment/enrollments',
    title: 'Matrícula',
    description: 'Inscripciones y seguimiento por periodo.',
    icon: 'how_to_reg',
    required: [Permission.EnrollmentRead],
  },
  {
    path: '/scheduling/schedule-slots',
    title: 'Horario',
    description: 'Aulas y bloques horarios.',
    icon: 'schedule',
    required: [Permission.ScheduleRead],
  },
  {
    path: '/grading/gradebook',
    title: 'Calificaciones',
    description: 'Planilla de notas y evaluaciones.',
    icon: 'grade',
    required: [Permission.GradeRead],
  },
  {
    path: '/identity/account',
    title: 'Mi cuenta',
    description: 'Información de tu sesión y tu rol.',
    icon: 'manage_accounts',
    required: [],
  },
];

interface DashboardKpis {
  readonly enrollments: number | null;
  readonly courses: number | null;
  readonly teachers: number | null;
  readonly users: number | null;
}

const EMPTY_KPIS: DashboardKpis = {
  enrollments: null,
  courses: null,
  teachers: null,
  users: null,
};

@Component({
  selector: 'stl-dashboard-home',
  imports: [RouterLink, TeacherPanelComponent, IconComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  private readonly session = inject(SessionService);
  private readonly profileService = inject(ProfileService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly directory = inject(DirectoryService);
  private readonly identity = inject(IdentityService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly user = this.session.user;
  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);

  /** Los KPIs de personas solo se consultan si el rol tiene el permiso de lectura. */
  protected readonly canReadEmployees = computed(() =>
    this.session.can(Permission.EmployeeRead),
  );
  protected readonly canReadUsers = computed(() => this.session.can(Permission.UserRead));

  protected readonly activeYear = signal<SchoolYearResponse | null>(null);
  protected readonly terms = signal<readonly AcademicTermResponse[]>([]);
  protected readonly kpis = signal<DashboardKpis>(EMPTY_KPIS);
  protected readonly loading = signal(true);
  protected readonly loadError = signal<string | null>(null);
  protected readonly statusLabel = SCHOOL_YEAR_STATUS_LABEL;

  constructor() {
    this.reload();
  }

  /** Saludo con el nombre real de la persona; degrada al alias del JWT. */
  protected readonly greeting = computed(() => {
    const profileFirst = this.profileService.profile()?.first_names?.trim().split(/\s+/)[0] ?? '';
    const alias =
      this.user()?.username?.split(/[._-]/)[0] ?? this.user()?.email?.split('@')[0] ?? '';
    const first = profileFirst || alias;
    if (first.length === 0) {
      return 'Hola';
    }
    return `Hola, ${first.charAt(0).toUpperCase()}${first.slice(1)}`;
  });

  protected readonly shortcuts = computed(() =>
    SHORTCUTS.filter(
      (s) => s.required.length === 0 || s.required.some((p) => this.session.can(p)),
    ),
  );

  // ===========================================================================
  // Carga del contexto ejecutivo
  // ===========================================================================

  /**
   * Una sola petición de año activo (page_size: 1) alimenta el `switchMap`:
   * de ahí salen, en paralelo y con `forkJoin`, los 3 lapsos y los KPIs
   * permitidos. Sin año activo NO se dispara ninguna llamada con `undefined`
   * en `school_year_id`; los KPIs globales (Docentes/Cuentas) sí se cargan.
   */
  protected reload(): void {
    this.loading.set(true);
    this.loadError.set(null);

    const teachers$ = this.canReadEmployees()
      ? this.directory
          .listEmployees({ employee_type: 'teacher', page: 1, page_size: 1 })
          .pipe(map((page) => page.total_items))
      : of(null);
    const users$ = this.canReadUsers()
      ? this.identity.listUsers({ page: 1, page_size: 1 }).pipe(map((page) => page.total_items))
      : of(null);

    this.academicCalendar
      .listSchoolYears({ status: 'active', page: 1, page_size: 1 })
      .pipe(
        takeUntilDestroyed(this.destroyRef),
        switchMap((result) => {
          const year = result.items[0] ?? null;
          this.activeYear.set(year);
          this.terms.set([]);

          if (!year) {
            return forkJoin({
              terms: of<readonly AcademicTermResponse[]>([]),
              enrollments: of<number | null>(null),
              courses: of<number | null>(null),
              teachers: teachers$,
              users: users$,
            });
          }

          return forkJoin({
            terms: this.academicCalendar.listTerms(year.id),
            enrollments: this.enrollment
              .listEnrollments({
                school_year_id: year.id,
                status: 'active',
                page: 1,
                page_size: 1,
              })
              .pipe(map((page) => page.total_items)),
            courses: this.enrollment
              .listCourses({ school_year_id: year.id, page: 1, page_size: 1 })
              .pipe(map((page) => page.total_items)),
            teachers: teachers$,
            users: users$,
          });
        }),
      )
      .subscribe({
        next: (data) => {
          this.terms.set(data.terms);
          this.kpis.set({
            enrollments: data.enrollments,
            courses: data.courses,
            teachers: data.teachers,
            users: data.users,
          });
          this.loading.set(false);
        },
        error: (err) => {
          // status 0 => mensaje canónico LAN con acción de reintento.
          this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el panel.'));
          this.loading.set(false);
        },
      });
  }
}
