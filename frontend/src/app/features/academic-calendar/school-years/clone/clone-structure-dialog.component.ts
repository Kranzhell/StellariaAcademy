import {
  Component,
  DestroyRef,
  OnChanges,
  SimpleChanges,
  computed,
  inject,
  input,
  output,
  signal,
} from '@angular/core';
import { FormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  CloneStructureOptions,
  CloneStructurePreviewResponse,
  CloneStructureResponse,
  SchoolYearResponse,
  schoolYearOptionLabel,
} from '@features/academic-calendar/academic-calendar.types';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { cloneReasonLabel, cloneRoleLabel } from './clone-labels';

// =============================================================================
// CloneStructureDialogComponent (ADR-0026)
// =============================================================================
// Elige el año origen y las opciones de dotación, muestra la proyección real
// del backend ANTES de escribir y, al terminar, sustituye el cuerpo por un
// resumen con creados, omitidos y docentes no asignados.
// =============================================================================

@Component({
  selector: 'stl-clone-structure-dialog',
  imports: [FormsModule, FormDialogComponent, SelectComponent, IconComponent],
  templateUrl: './clone-structure-dialog.component.html',
  styleUrl: './clone-structure-dialog.component.scss',
})
export class CloneStructureDialogComponent implements OnChanges {
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  readonly open = input(false);
  readonly targetYear = input<SchoolYearResponse | null>(null);
  readonly years = input<readonly SchoolYearResponse[]>([]);
  readonly yearsLoading = input(false);
  readonly yearsError = input<string | null>(null);

  readonly openChange = output<boolean>();
  readonly cloned = output<CloneStructureResponse>();

  protected readonly formId = 'clone-structure-form';
  protected readonly sourceId = signal('');
  protected readonly copyTeam = signal(false);
  protected readonly copySpecialists = signal(false);
  protected readonly copyCapacity = signal(true);

  protected readonly previewLoading = signal(false);
  protected readonly previewError = signal<string | null>(null);
  protected readonly preview = signal<CloneStructurePreviewResponse | null>(null);
  protected readonly reasonLabel = cloneReasonLabel;
  protected readonly roleLabel = cloneRoleLabel;
  protected readonly submitting = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly result = signal<CloneStructureResponse | null>(null);

  protected readonly sourceOptions = computed<SelectOption[]>(() =>
    this.years()
      .filter((year) => year.id !== this.targetYear()?.id)
      .map((year) => ({ value: year.id, label: schoolYearOptionLabel(year) })),
  );

  protected readonly plannedSubjects = computed(
    () =>
      this.preview()?.planned_courses.reduce((total, course) => total + course.subjects, 0) ?? 0,
  );

  /** Hay algo nuevo por crear en la proyección actual. */
  protected readonly hasPendingChanges = computed(() => {
    const plan = this.preview();
    return (
      plan !== null &&
      (plan.planned_courses.length > 0 ||
        plan.planned_team_members > 0 ||
        plan.planned_specialists > 0)
    );
  });

  protected readonly canSubmit = computed(
    () =>
      this.sourceId() !== '' &&
      this.preview() !== null &&
      this.hasPendingChanges() &&
      !this.previewLoading() &&
      !this.submitting() &&
      this.result() === null,
  );

  ngOnChanges(changes: SimpleChanges): void {
    if (changes['open']?.currentValue === true) {
      this.sourceId.set('');
      this.copyTeam.set(false);
      this.copySpecialists.set(false);
      this.copyCapacity.set(true);
      this.preview.set(null);
      this.previewError.set(null);
      this.result.set(null);
      this.error.set(null);
    }
  }

  protected onSourceChange(value: string): void {
    this.sourceId.set(value);
    this.requestPreview();
  }

  protected onTeamChange(event: Event): void {
    this.copyTeam.set((event.target as HTMLInputElement).checked);
    this.requestPreview();
  }

  protected onSpecialistsChange(event: Event): void {
    this.copySpecialists.set((event.target as HTMLInputElement).checked);
    this.requestPreview();
  }

  protected onCapacityChange(event: Event): void {
    this.copyCapacity.set((event.target as HTMLInputElement).checked);
    this.requestPreview();
  }

  private options(): CloneStructureOptions {
    return {
      source_school_year_id: this.sourceId(),
      copy_homeroom_team: this.copyTeam(),
      copy_specialists: this.copySpecialists(),
      copy_capacity: this.copyCapacity(),
    };
  }

  private requestPreview(): void {
    const target = this.targetYear();
    const source = this.sourceId();
    if (!target || !source || source === target.id) {
      this.preview.set(null);
      return;
    }
    this.previewLoading.set(true);
    this.previewError.set(null);
    this.academicCalendar
      .getCloneStructurePreview(target.id, this.options())
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (preview) => {
          this.previewLoading.set(false);
          this.preview.set(preview);
        },
        error: (err: unknown) => {
          this.previewLoading.set(false);
          this.preview.set(null);
          this.previewError.set(
            getApiErrorMessage(err, 'No se pudo calcular la vista previa de la clonación.'),
          );
        },
      });
  }

  protected submit(): void {
    if (this.result()) {
      this.close();
      return;
    }
    const target = this.targetYear();
    if (!target || !this.canSubmit()) return;

    this.submitting.set(true);
    this.error.set(null);
    this.academicCalendar
      .cloneStructure(target.id, this.options())
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result) => {
          this.submitting.set(false);
          this.result.set(result);
          this.cloned.emit(result);
        },
        error: (err: unknown) => {
          this.submitting.set(false);
          this.error.set(getApiErrorMessage(err, 'No se pudo clonar la estructura del año.'));
        },
      });
  }

  protected close(): void {
    if (this.submitting()) return;
    this.sourceId.set('');
    this.preview.set(null);
    this.previewError.set(null);
    this.result.set(null);
    this.error.set(null);
    this.openChange.emit(false);
  }

  protected onOpenChange(open: boolean): void {
    if (!open) this.close();
  }
}
