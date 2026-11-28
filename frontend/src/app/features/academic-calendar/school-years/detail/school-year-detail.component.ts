import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { parseLocalDate } from '@core/utils/local-date';
import { Permission } from '@core/auth/permissions';
import { isStrictDateOrder } from '@core/validators/date.validators';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { CloneStructureDialogComponent } from '@features/academic-calendar/school-years/clone/clone-structure-dialog.component';
import { PromoteYearDialogComponent } from '@features/enrollment/promotion/promote-year-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import {
  AnnualConsolidationResponse,
  AcademicTermResponse,
  CloneStructureResponse,
  PromoteYearResponse,
  SCHOOL_YEAR_STATUS_LABEL,
  SchoolYearResponse,
  TermCloseImpactResponse,
  UpdateAcademicTermRequest,
  UpdateSchoolYearRequest,
  YearCloseImpactResponse,
} from '@features/academic-calendar/academic-calendar.types';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// SchoolYearDetailComponent
// =============================================================================
// Detalle de un año escolar. Las fechas solo se editan mientras el año está
// `planned`; el estado avanza unidireccionalmente con acciones explícitas
// (activar / cerrar). Cerrar el año cierra sus lapsos abiertos en el backend.
// Los lapsos vienen auto-creados y solo se editan fechas y apertura.
// =============================================================================

interface LapsoDraft {
  start_date: string;
  end_date: string;
  dirty: boolean;
}

@Component({
  selector: 'stl-school-year-detail',
  imports: [
    RouterLink,
    FormsModule,
    DateInputComponent,
    ConfirmDialogComponent,
    IconComponent,
    CloneStructureDialogComponent,
    PromoteYearDialogComponent,
  ],
  templateUrl: './school-year-detail.component.html',
  styleUrl: './school-year-detail.component.scss',
})
export class SchoolYearDetailComponent {
  @Input() id = '';

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.AcademicCalendarManage));
  /** Solo Dirección y Coordinación firman las definitivas anuales. */
  protected readonly canConsolidate = computed(() =>
    this.session.can(Permission.AnnualResultManage),
  );

  protected readonly schoolYear = signal<SchoolYearResponse | null>(null);
  protected readonly terms = signal<AcademicTermResponse[]>([]);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly saving = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly successMessage = signal<string | null>(null);
  protected readonly termsError = signal<string | null>(null);

  // ── Confirmación de transiciones irreversibles ───────────────────────────

  protected readonly transitionTarget = signal<'active' | 'closed' | null>(null);
  protected readonly transitionSubmitting = signal(false);
  protected readonly transitionError = signal<string | null>(null);
  /** Impacto real del cierre de año (ADR-0025), consultado antes del PATCH. */
  protected readonly yearImpactLoading = signal(false);
  protected readonly yearImpact = signal<YearCloseImpactResponse | null>(null);
  protected readonly yearImpactError = signal<string | null>(null);

  // ── Apertura/cierre de lapsos con impacto real (Bloque 5 / D2) ──────────

  /** Lapso sobre el que se está confirmando una acción. */
  protected readonly termCloseTarget = signal<AcademicTermResponse | null>(null);
  /** `close` exige consultar el impacto; `reopen` es confirmación directa. */
  protected readonly termAction = signal<'close' | 'reopen' | null>(null);
  protected readonly impactLoading = signal(false);
  protected readonly termImpact = signal<TermCloseImpactResponse | null>(null);
  protected readonly impactError = signal<string | null>(null);
  protected readonly termSubmitting = signal(false);
  protected readonly termDialogError = signal<string | null>(null);

  // ── Consolidación anual de oficina (ADR-0021) ────────────────────────────

  protected readonly annualDialogOpen = signal(false);
  protected readonly annualSubmitting = signal(false);
  protected readonly annualError = signal<string | null>(null);
  protected readonly annualResult = signal<AnnualConsolidationResponse | null>(null);

  // ── Clonación de estructura (ADR-0026) ─────────────────────────────────────

  protected readonly cloneOpen = signal(false);
  protected readonly cloneYears = signal<readonly SchoolYearResponse[]>([]);
  protected readonly cloneYearsLoading = signal(false);
  protected readonly cloneYearsError = signal<string | null>(null);
  protected readonly cloneResult = signal<CloneStructureResponse | null>(null);

  protected readonly canClone = computed(
    () => this.canManage() && this.schoolYear()?.status === 'planned',
  );

  // ── Promoción de año completo (ADR-0027) ─────────────────────────────────

  protected readonly promoteYearOpen = signal(false);
  protected readonly canPromoteYear = computed(
    () =>
      this.session.can(Permission.EnrollmentManage) &&
      ['planned', 'active'].includes(this.schoolYear()?.status ?? ''),
  );

  protected readonly statusLabel = SCHOOL_YEAR_STATUS_LABEL;

  /** Las fechas del año solo se editan en estado `planned`. */
  protected readonly canEditDates = computed(
    () => this.schoolYear()?.status === 'planned',
  );

  /** Un año `closed` ya no admite edición de lapsos. */
  protected readonly canEditTerms = computed(
    () => this.schoolYear()?.status !== 'closed',
  );

  // ── Borradores de edición inline ─────────────────────────────────────────

  protected readonly schoolYearDraft = signal<{
    start_date: string;
    end_date: string;
    dirty: boolean;
  } | null>(null);

  protected readonly termDrafts = signal<Map<string, LapsoDraft>>(new Map());

  protected readonly dateRange = computed(() => {
    const y = this.schoolYear();
    if (!y) return null;
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    };
    const s = new Intl.DateTimeFormat('es-VE', opts).format(parseLocalDate(y.start_date));
    const e = new Intl.DateTimeFormat('es-VE', opts).format(parseLocalDate(y.end_date));
    return `${s} – ${e}`;
  });

  protected readonly termsSorted = computed(() =>
    [...this.terms()].sort((a, b) => a.term_number - b.term_number),
  );

  protected readonly canSaveSchoolYear = computed(() => {
    const draft = this.schoolYearDraft();
    if (!draft || !draft.dirty || !this.canEditDates()) return false;
    return draft.start_date < draft.end_date;
  });

  protected readonly canSaveTerm = (termId: string) =>
    computed(() => {
      const draft = this.termDrafts().get(termId);
      if (!draft || !draft.dirty || !this.canEditTerms()) return false;
      return draft.start_date < draft.end_date;
    });

  constructor() {
    if (this.id) {
      this.load(this.id);
    }
  }

  ngOnChanges(): void {
    if (this.id && this.schoolYear()?.id !== this.id) {
      this.load(this.id);
    }
  }

  // ── Edición del año escolar ──────────────────────────────────────────────

  protected initSchoolYearDraft(): void {
    const y = this.schoolYear();
    if (!y) return;
    this.schoolYearDraft.set({
      start_date: y.start_date,
      end_date: y.end_date,
      dirty: false,
    });
  }

  protected onSchoolYearStartChange(value: string): void {
    this.schoolYearDraft.update((d) =>
      d ? { ...d, start_date: value, dirty: true } : d,
    );
  }

  protected onSchoolYearEndChange(value: string): void {
    this.schoolYearDraft.update((d) =>
      d ? { ...d, end_date: value, dirty: true } : d,
    );
  }

  protected saveSchoolYear(): void {
    const draft = this.schoolYearDraft();
    const current = this.schoolYear();
    if (!draft || !current || !draft.dirty || !this.canEditDates()) return;
    if (!isStrictDateOrder(draft.start_date, draft.end_date)) {
      this.errorMessage.set('La fecha de inicio debe ser anterior a la fecha de fin.');
      return;
    }
    this.saving.set(true);
    this.errorMessage.set(null);
    this.successMessage.set(null);
    const body: UpdateSchoolYearRequest = {
      start_date: draft.start_date,
      end_date: draft.end_date,
    };
    this.academicCalendar
      .updateSchoolYear(current.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.schoolYear.set(updated);
          this.schoolYearDraft.set({
            start_date: updated.start_date,
            end_date: updated.end_date,
            dirty: false,
          });
          this.saving.set(false);
          this.successMessage.set('Fechas actualizadas.');
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(getApiErrorMessage(err, 'No se pudieron guardar los cambios.'));
        },
      });
  }

  /** Abre la confirmación; cerrar exige antes el impacto real del año. */
  protected openTransition(status: 'active' | 'closed'): void {
    this.errorMessage.set(null);
    this.successMessage.set(null);
    this.transitionError.set(null);
    this.yearImpact.set(null);
    this.yearImpactError.set(null);
    this.yearImpactLoading.set(false);
    this.transitionTarget.set(status);
    if (status === 'closed') {
      this.requestYearCloseImpact();
    }
  }

  /** Pide el impacto al backend; sin datos válidos no se habilita el cierre. */
  private requestYearCloseImpact(): void {
    const year = this.schoolYear();
    if (!year) return;
    this.yearImpact.set(null);
    this.yearImpactError.set(null);
    this.yearImpactLoading.set(true);
    this.academicCalendar
      .getYearCloseImpact(year.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (impact) => {
          this.yearImpactLoading.set(false);
          this.yearImpact.set(impact);
        },
        error: (err) => {
          this.yearImpactLoading.set(false);
          this.yearImpact.set(null);
          this.yearImpactError.set(
            this.operationErrorMessage(err, 'No se pudo calcular el impacto del cierre.'),
          );
        },
      });
  }

  /** Reintenta la consulta tras un fallo de red/backend. */
  protected retryYearCloseImpact(): void {
    this.requestYearCloseImpact();
  }

  protected closeTransition(): void {
    if (this.transitionSubmitting()) return;
    this.transitionTarget.set(null);
    this.transitionError.set(null);
    this.yearImpact.set(null);
    this.yearImpactError.set(null);
    this.yearImpactLoading.set(false);
  }

  protected onTransitionOpenChange(open: boolean): void {
    if (!open) {
      this.closeTransition();
    }
  }

  protected transitionTitle(): string {
    return this.transitionTarget() === 'closed' ? 'Cerrar año escolar' : 'Activar año escolar';
  }

  protected transitionMessage(): string {
    if (this.transitionTarget() !== 'closed') {
      return 'El año pasará a Vigente. Solo puede haber un año vigente a la vez y la transición no se puede deshacer.';
    }
    const impact = this.yearImpact();
    if (!impact) {
      return 'Al cerrar el año se cerrarán los lapsos abiertos, se consolidarán las definitivas y se resolverán las matrículas activas: Preescolar promueve, Primaria promueve o repite según el literal integral y 6.º Grado aprobado egresa. Esta acción es irreversible.';
    }
    return (
      'Al cerrar el año se resolverán las matrículas activas según el resumen: ' +
      `${impact.projected.promoted} promovidas · ${impact.projected.repeating} repitentes · ` +
      `${impact.projected.graduated} egresadas. Los lapsos abiertos se cerrarán y no se podrán registrar más cambios.`
    );
  }

  /** El cierre solo se habilita cuando el impacto real ya fue calculado. */
  protected transitionConfirmDisabled(): boolean {
    return (
      this.transitionTarget() === 'closed' &&
      (this.yearImpactLoading() ||
        this.yearImpactError() !== null ||
        this.yearImpact() === null)
    );
  }

  protected transitionConfirmLabel(): string {
    return this.transitionTarget() === 'closed' ? 'Cerrar año' : 'Activar año';
  }

  protected unresolvedReasonLabel(reason: string): string {
    return reason === 'missing_term_results'
      ? 'Faltan resultados de lapso'
      : reason === 'no_valid_grades'
        ? 'Sin notas válidas'
        : 'Sin literal integral';
  }

  /** Ejecuta la transición confirmada y cierra el diálogo solo al éxito. */
  protected confirmTransition(): void {
    const status = this.transitionTarget();
    const current = this.schoolYear();
    if (!status || !current || this.transitionConfirmDisabled()) return;
    this.transitionSubmitting.set(true);
    this.transitionError.set(null);
    const body: UpdateSchoolYearRequest = { status };
    this.academicCalendar
      .updateSchoolYear(current.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.schoolYear.set(updated);
          this.transitionSubmitting.set(false);
          this.transitionTarget.set(null);
          this.yearImpact.set(null);
          this.yearImpactError.set(null);
          this.successMessage.set(
            status === 'active'
              ? 'El año escolar quedó vigente.'
              : 'El año escolar quedó cerrado y sus lapsos se cerraron.',
          );
          if (status === 'closed') {
            this.loadTerms(updated.id);
          }
        },
        error: (err) => {
          this.transitionSubmitting.set(false);
          this.transitionError.set(
            getApiErrorMessage(err, 'No se pudo cambiar el estado del año.'),
          );
        },
      });
  }

  // ── Consolidación anual ──────────────────────────────────────────────────

  protected openAnnualConsolidation(): void {
    this.annualError.set(null);
    this.annualResult.set(null);
    this.successMessage.set(null);
    this.annualDialogOpen.set(true);
  }

  protected closeAnnualConsolidation(): void {
    if (this.annualSubmitting()) return;
    this.annualDialogOpen.set(false);
    this.annualError.set(null);
  }

  protected onAnnualDialogOpenChange(open: boolean): void {
    if (!open) this.closeAnnualConsolidation();
  }

  protected confirmAnnualConsolidation(): void {
    const year = this.schoolYear();
    if (!year || this.annualSubmitting()) return;
    this.annualSubmitting.set(true);
    this.annualError.set(null);
    this.academicCalendar
      .consolidateAnnualResults(year.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (summary) => {
          this.annualSubmitting.set(false);
          this.annualDialogOpen.set(false);
          this.annualResult.set(summary);
          this.successMessage.set(
            `Consolidadas ${summary.calculated} definitivas anuales · ${summary.skipped} omitidos.`,
          );
        },
        error: (err) => {
          this.annualSubmitting.set(false);
          this.annualError.set(
            getApiErrorStatus(err) === 0
              ? 'Sin conexión con la red local del plantel. Revisa el cableado o el Wi-Fi y vuelve a intentar.'
              : getApiErrorMessage(err, 'No se pudieron consolidar las definitivas anuales.'),
          );
        },
      });
  }

  // ── Clonación de estructura (ADR-0026) ─────────────────────────────────────

  protected openCloneDialog(): void {
    if (!this.canClone()) return;
    this.cloneResult.set(null);
    this.cloneYearsError.set(null);
    this.cloneYears.set([]);
    this.cloneOpen.set(true);
    this.cloneYearsLoading.set(true);
    fetchAllPages((page) => this.academicCalendar.listSchoolYears({ page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years) => {
          this.cloneYears.set(years);
          this.cloneYearsLoading.set(false);
        },
        error: (err: unknown) => {
          this.cloneYearsLoading.set(false);
          this.cloneYearsError.set(
            getApiErrorMessage(err, 'No se pudieron cargar los años escolares.'),
          );
        },
      });
  }

  protected onCloneOpenChange(open: boolean): void {
    if (!open) this.cloneOpen.set(false);
  }

  protected onCloned(result: CloneStructureResponse): void {
    this.cloneResult.set(result);
    this.successMessage.set(
      `Clonación completada: ${result.created_courses} cursos creados · ` +
        `${result.skipped_existing_courses.length} omitidos por ya existir.`,
    );
    const year = this.schoolYear();
    if (year) {
      this.academicCalendar
        .getSchoolYear(year.id)
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: (updated) => this.schoolYear.set(updated),
          error: () => undefined,
        });
    }
  }

  // ── Promoción de año completo (ADR-0027) ─────────────────────────────────

  protected openPromoteYearDialog(): void {
    if (!this.canPromoteYear()) return;
    this.promoteYearOpen.set(true);
  }

  protected onPromoteYearOpenChange(open: boolean): void {
    if (!open) this.promoteYearOpen.set(false);
  }

  protected onYearPromoted(result: PromoteYearResponse): void {
    this.successMessage.set(
      `Promoción completada: ${result.created} matrículas creadas · ` +
        `${result.expanded_courses.length} cupos ampliados.`,
    );
  }

  // ── Edición de lapsos ────────────────────────────────────────────────────

  protected initTermDraft(term: AcademicTermResponse): void {
    this.termDrafts.update((m) => {
      if (m.has(term.id)) return m;
      const next = new Map(m);
      next.set(term.id, {
        start_date: term.start_date,
        end_date: term.end_date,
        dirty: false,
      });
      return next;
    });
  }

  protected onTermStartChange(termId: string, value: string): void {
    this.termDrafts.update((m) => {
      const draft = m.get(termId);
      if (!draft) return m;
      const next = new Map(m);
      next.set(termId, { ...draft, start_date: value, dirty: true });
      return next;
    });
  }

  protected onTermEndChange(termId: string, value: string): void {
    this.termDrafts.update((m) => {
      const draft = m.get(termId);
      if (!draft) return m;
      const next = new Map(m);
      next.set(termId, { ...draft, end_date: value, dirty: true });
      return next;
    });
  }

  protected saveTerm(term: AcademicTermResponse): void {
    const draft = this.termDrafts().get(term.id);
    if (!draft || !draft.dirty || !this.canEditTerms()) return;
    if (!isStrictDateOrder(draft.start_date, draft.end_date)) {
      this.errorMessage.set('La fecha de inicio debe ser anterior a la fecha de fin.');
      return;
    }
    this.saving.set(true);
    this.errorMessage.set(null);
    this.successMessage.set(null);
    const body: UpdateAcademicTermRequest = {
      start_date: draft.start_date,
      end_date: draft.end_date,
    };
    this.academicCalendar
      .updateTerm(this.id, term.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.replaceTerm(updated);
          this.successMessage.set(`${updated.name ?? 'Lapso'} actualizado.`);
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(getApiErrorMessage(err, 'No se pudieron guardar los cambios.'));
        },
      });
  }

  // ── Apertura/cierre de lapsos ───────────────────────────────────────────

  /**
   * Punto de entrada del botón «Cerrar/Abrir lapso».
   * Cerrar exige conocer el impacto real primero; reabrir solo confirma.
   */
  protected toggleTermOpen(term: AcademicTermResponse): void {
    if (!this.canEditTerms() || this.impactLoading() || this.termSubmitting()) return;
    this.errorMessage.set(null);
    this.successMessage.set(null);
    this.impactError.set(null);
    this.termDialogError.set(null);
    this.termImpact.set(null);
    this.termCloseTarget.set(term);

    if (term.is_open) {
      this.requestCloseImpact(term);
    } else {
      this.termAction.set('reopen');
    }
  }

  /** Pide el impacto real al backend. Nunca se abre el confirm con datos falsos. */
  private requestCloseImpact(term: AcademicTermResponse): void {
    this.impactError.set(null);
    this.termImpact.set(null);
    this.termAction.set(null);
    this.impactLoading.set(true);
    this.academicCalendar
      .getTermCloseImpact(this.id, term.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (impact) => {
          this.impactLoading.set(false);
          this.termImpact.set(impact);
          this.termAction.set('close');
        },
        error: (err) => {
          this.impactLoading.set(false);
          this.termImpact.set(null);
          this.termAction.set(null);
          this.impactError.set(
            this.operationErrorMessage(err, 'No se pudo calcular el impacto del cierre.'),
          );
        },
      });
  }

  /** Reintenta la consulta de impacto tras un fallo de red/backend. */
  protected retryCloseImpact(): void {
    const term = this.termCloseTarget();
    if (!term || !term.is_open) return;
    this.requestCloseImpact(term);
  }

  protected termDialogTitle(): string {
    const numero = this.termCloseTarget()?.term_number ?? '';
    return this.termAction() === 'close'
      ? `Cerrar Lapso ${numero}`
      : `Reabrir Lapso ${numero}`;
  }

  protected termDialogMessage(): string {
    if (this.termAction() === 'reopen') {
      return 'Se habilitará de nuevo la escritura de notas y resultados del lapso.';
    }
    const impact = this.termImpact();
    if (!impact) return '';
    return (
      'Al cerrar este lapso se bloqueará la edición de notas. ' +
      `Evaluaciones en borrador: ${impact.draft_evaluations} · ` +
      `Materias de Primaria a consolidar automáticamente: ${impact.primary_subjects_to_consolidate} · ` +
      `Matrículas sin resultado registrado: ${impact.enrollments_without_result}.`
    );
  }

  protected termDialogConfirmLabel(): string {
    return this.termAction() === 'close' ? 'Cerrar lapso' : 'Reabrir lapso';
  }

  /** Ejecuta el PATCH solo después de una confirmación válida. */
  protected confirmTermOpen(): void {
    const term = this.termCloseTarget();
    if (!term || this.termSubmitting()) return;
    if (this.termAction() === 'close' && !this.termImpact()) return;

    const isOpen = !term.is_open;
    this.termSubmitting.set(true);
    this.termDialogError.set(null);
    this.academicCalendar
      .updateTerm(this.id, term.id, { is_open: isOpen })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.replaceTerm(updated);
          this.termSubmitting.set(false);
          this.termCloseTarget.set(null);
          this.termImpact.set(null);
          this.termAction.set(null);
          this.successMessage.set(
            updated.is_open
              ? `${updated.name ?? 'Lapso'} abierto.`
              : `${updated.name ?? 'Lapso'} cerrado.`,
          );
        },
        error: (err) => {
          this.termSubmitting.set(false);
          this.termDialogError.set(
            this.operationErrorMessage(err, 'No se pudo cambiar la apertura del lapso.'),
          );
        },
      });
  }

  protected closeTermDialog(): void {
    if (this.termSubmitting()) return;
    this.termCloseTarget.set(null);
    this.termImpact.set(null);
    this.termAction.set(null);
    this.termDialogError.set(null);
    this.impactError.set(null);
  }

  protected onTermDialogOpenChange(open: boolean): void {
    if (!open) {
      this.closeTermDialog();
    }
  }

  /** Un `status === 0` significa LAN caída: el mensaje debe decir qué hacer. */
  private operationErrorMessage(err: unknown, fallback: string): string {
    if (getApiErrorStatus(err) === 0) {
      return 'No se pudo conectar con el servidor. Compruebe la conexión a la red de la escuela e intente de nuevo.';
    }
    return getApiErrorMessage(err, fallback);
  }

  /** Habilita o retira la carga extraordinaria de un lapso. */
  protected toggleTermForceOpen(term: AcademicTermResponse): void {
    if (!this.canEditTerms()) return;
    this.saving.set(true);
    this.errorMessage.set(null);
    this.successMessage.set(null);
    this.academicCalendar
      .updateTerm(this.id, term.id, { force_open: !term.force_open })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.replaceTerm(updated);
          this.successMessage.set(
            updated.force_open
              ? `${updated.name ?? 'Lapso'} habilitado para carga extraordinaria.`
              : `${updated.name ?? 'Lapso'} vuelve al calendario normal.`,
          );
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(
            getApiErrorMessage(err, 'No se pudo cambiar la carga extraordinaria del lapso.'),
          );
        },
      });
  }

  protected resetTermDraft(term: AcademicTermResponse): void {
    this.termDrafts.update((m) => {
      const next = new Map(m);
      next.set(term.id, {
        start_date: term.start_date,
        end_date: term.end_date,
        dirty: false,
      });
      return next;
    });
  }

  protected formatTermRange(start: string, end: string): string {
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
    };
    return `${new Intl.DateTimeFormat('es-VE', opts).format(parseLocalDate(start))} – ${new Intl.DateTimeFormat('es-VE', opts).format(parseLocalDate(end))}`;
  }

  protected termName(term: AcademicTermResponse): string {
    if (term.name) return term.name;
    return `${term.term_number}° Lapso`;
  }

  // ── Carga ────────────────────────────────────────────────────────────────

  private replaceTerm(updated: AcademicTermResponse): void {
    this.terms.update((current) =>
      current.map((t) => (t.id === updated.id ? updated : t)),
    );
    this.termDrafts.update((m) => {
      const next = new Map(m);
      next.set(updated.id, {
        start_date: updated.start_date,
        end_date: updated.end_date,
        dirty: false,
      });
      return next;
    });
    this.saving.set(false);
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.schoolYear.set(null);
    this.terms.set([]);
    this.termDrafts.set(new Map());

    this.academicCalendar
      .getSchoolYear(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (y) => {
          this.schoolYear.set(y);
          this.schoolYearDraft.set({
            start_date: y.start_date,
            end_date: y.end_date,
            dirty: false,
          });
          this.loading.set(false);
          this.loadTerms(id);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el año escolar.'));
          }
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.notFound.set(false);
    this.load(this.id);
  }


  private loadTerms(schoolYearId: string): void {
    this.termsError.set(null);
    this.academicCalendar
      .listTerms(schoolYearId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.terms.set(terms);
          for (const t of terms) {
            this.initTermDraft(t);
          }
        },
        error: (err) => {
          this.termsError.set(
            getApiErrorMessage(err, 'No se pudieron cargar los lapsos.'),
          );
        },
      });
  }

  protected retryTerms(): void {
    this.termsError.set(null);
    this.loadTerms(this.id);
  }
}
