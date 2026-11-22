import { Location } from '@angular/common';
import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { Router, RouterLink } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { SessionService } from '@core/session/session.service';
import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { DirectoryService } from '@features/directory/directory.service';
import {
  CreateStudentFullRequest,
  DocumentType,
  FullGuardianInput,
  GenderType,
  GuardianRelationship,
  PersonSearchHit,
} from '@features/directory/directory.types';
import { optionalDocumentPayload } from '@features/directory/utils/optional-document';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { IconComponent } from '@shared/icon/icon.component';
import { AlertComponent } from '@shared/alert/alert.component';
import { PersonLookupComponent } from '@shared/person-lookup/person-lookup.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { ToastService } from '@shared/toast/toast.service';
import { WizardStep, WizardStepsComponent } from '@shared/wizard-steps/wizard-steps.component';

// =============================================================================
// StudentsCreateComponent — Alta atómica de estudiante (Bloque 3)
// =============================================================================
// Vista dedicada (/directory/students/new) con stepper de 3 pasos. Todo el
// estado vive en signals hasta el único envío a POST /students/full; un 409
// devuelve al paso afectado SIN perder lo ya escrito.
// =============================================================================

interface GuardianFormControls {
  first_names: FormControl<string>;
  last_names: FormControl<string>;
  document_type: FormControl<DocumentType>;
  document_number: FormControl<string>;
  relationship: FormControl<GuardianRelationship>;
  occupation: FormControl<string>;
  is_primary: FormControl<boolean>;
  can_pick_up: FormControl<boolean>;
  receives_notifications: FormControl<boolean>;
}

type GuardianForm = FormGroup<GuardianFormControls>;

interface GuardianDraft {
  readonly key: string;
  readonly form: GuardianForm;
  guardian_id?: string;
  person_id?: string;
}

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'student', label: '1. Estudiante' },
  { id: 'guardians', label: '2. Representantes' },
  { id: 'enrollment', label: '3. Matrícula y Resumen' },
];

const GENDER_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'female', label: 'Femenino' },
  { value: 'male', label: 'Masculino' },
  { value: 'other', label: 'Otro' },
  { value: 'unspecified', label: 'Sin especificar' },
];

const RELATIONSHIP_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'mother', label: 'Madre' },
  { value: 'father', label: 'Padre' },
  { value: 'grandparent', label: 'Abuelo/a' },
  { value: 'sibling', label: 'Hermano/a' },
  { value: 'tutor', label: 'Tutor/a' },
  { value: 'other', label: 'Otro' },
];

const DOCUMENT_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'V', label: 'V' },
  { value: 'E', label: 'E' },
  { value: 'P', label: 'P' },
];

const STEP_BY_CODE: Readonly<Record<string, number>> = {
  person_document_taken: 0,
  person_already_student: 0,
  student_code_taken: 0,
  guardian_document_taken: 1,
  student_guardian_exists: 1,
  duplicate_primary_guardian: 1,
  course_capacity_exceeded: 2,
  student_already_enrolled_in_year: 2,
  student_already_enrolled_in_course: 2,
  school_year_closed: 2,
};

function guardianForm(isPrimary: boolean): GuardianForm {
  return new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    document_type: new FormControl<DocumentType>('V', { nonNullable: true }),
    document_number: new FormControl('', { nonNullable: true }),
    relationship: new FormControl<GuardianRelationship>('tutor', { nonNullable: true }),
    occupation: new FormControl('', { nonNullable: true }),
    is_primary: new FormControl(isPrimary, { nonNullable: true }),
    can_pick_up: new FormControl(false, { nonNullable: true }),
    receives_notifications: new FormControl(true, { nonNullable: true }),
  });
}

@Component({
  selector: 'stl-students-create',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    AlertComponent,
    DateInputComponent,
    IconComponent,
    PersonLookupComponent,
    SelectComponent,
    SpinnerComponent,
    TextInputComponent,
    WizardStepsComponent,
  ],
  templateUrl: './students-create.component.html',
  styleUrl: './students-create.component.scss',
})
export class StudentsCreateComponent {
  private readonly directory = inject(DirectoryService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly academic = inject(AcademicCalendarService);
  private readonly session = inject(SessionService);
  private readonly toast = inject(ToastService);
  private readonly router = inject(Router);
  private readonly location = inject(Location);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly steps = STEPS;
  protected readonly genderOptions = GENDER_OPTIONS;
  protected readonly relationshipOptions = RELATIONSHIP_OPTIONS;
  protected readonly documentOptions = DOCUMENT_OPTIONS;

  /** Matriz del Shell: solo StudentManage se exige en la ruta. */
  protected readonly canManageGuardians = computed(() =>
    this.session.can(Permission.GuardianManage),
  );
  protected readonly canReadGuardians = computed(
    () => this.session.can(Permission.GuardianRead) || this.canManageGuardians(),
  );
  protected readonly canManageEnrollment = computed(() =>
    this.session.can(Permission.EnrollmentManage),
  );
  protected readonly canReadEnrollment = computed(
    () => this.session.can(Permission.EnrollmentRead) || this.canManageEnrollment(),
  );

  private guardianCounter = 0;
  private nextGuardianKey(): string {
    this.guardianCounter += 1;
    return `guardian-${this.guardianCounter}`;
  }

  protected readonly currentStep = signal(0);
  protected readonly submitting = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly errorStep = signal<number | null>(null);

  protected readonly personId = signal<string | null>(null);
  protected readonly studentForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    document_type: new FormControl<DocumentType>('V', { nonNullable: true }),
    document_number: new FormControl('', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true }),
    gender: new FormControl<GenderType>('unspecified', { nonNullable: true }),
    address: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    admission_date: new FormControl('', { nonNullable: true }),
  });

  protected readonly guardians = signal<GuardianDraft[]>([]);
  protected readonly enrollEnabled = signal(false);
  protected readonly activeYear = signal<SchoolYearResponse | null>(null);
  protected readonly courses = signal<CourseResponse[]>([]);
  protected readonly selectedCourseId = signal<string | null>(null);
  protected readonly loadingCourses = signal(false);

  constructor() {
    if (this.canReadEnrollment()) {
      this.loadActiveYear();
    }
  }

  protected goTo(step: number): void {
    this.currentStep.set(Math.max(0, Math.min(step, STEPS.length - 1)));
    this.errorMessage.set(null);
    this.errorStep.set(null);
  }

  protected next(): void {
    if (!this.validateStep(this.currentStep())) return;
    this.goTo(this.currentStep() + 1);
  }

  protected previous(): void {
    this.goTo(this.currentStep() - 1);
  }

  /** Reutiliza una persona existente; el lookup ya evita duplicar estudiantes. */
  protected reuseStudent(person: PersonSearchHit): void {
    this.personId.set(person.id);
    this.studentForm.patchValue({
      first_names: person.first_names,
      last_names: person.last_names,
      document_type: person.document_type ?? 'V',
      document_number: person.document_number ?? '',
      birth_date: person.birth_date ?? '',
      gender: person.gender,
      address: person.address ?? '',
      phone: person.phone ?? '',
      email: person.email ?? '',
    });
  }

  protected editStudent(): void {
    this.personId.set(null);
  }

  protected addGuardian(): void {
    this.guardians.update((current) => [
      ...current,
      { key: this.nextGuardianKey(), form: guardianForm(current.length === 0) },
    ]);
  }

  protected reuseGuardian(person: PersonSearchHit): void {
    const profile = person.profiles.guardian;
    this.guardians.update((current) => {
      const form = guardianForm(current.length === 0);
      form.patchValue({
        first_names: person.first_names,
        last_names: person.last_names,
        document_type: person.document_type ?? 'V',
        document_number: person.document_number ?? '',
        relationship: 'tutor',
      });
      return [
        ...current,
        {
          key: this.nextGuardianKey(),
          form,
          guardian_id: profile?.id,
          person_id: profile ? undefined : person.id,
        },
      ];
    });
  }

  protected removeGuardian(key: string): void {
    this.guardians.update((current) => current.filter((item) => item.key !== key));
  }

  protected setPrimary(key: string): void {
    this.guardians.update((current) =>
      current.map((item) => {
        item.form.get('is_primary')?.setValue(item.key === key);
        return item;
      }),
    );
  }

  protected setEnrollEnabled(value: boolean): void {
    this.enrollEnabled.set(value);
  }

  protected courseLabel(course: CourseResponse): string {
    const level = course.academic_level?.name ?? '';
    const filled = course.enrolled_count;
    const capacity = `${filled ?? 0}/${course.max_capacity}`;
    return `${level} «${course.section}» · ${capacity} cupos`;
  }

  protected submit(): void {
    if (this.submitting()) return;
    if (!this.validateStep(0) || !this.validateStep(1)) return;
    if (this.enrollEnabled() && !this.selectedCourseId()) {
      this.goTo(2);
      this.errorMessage.set('Selecciona un curso para matricular al estudiante.');
      return;
    }

    this.submitting.set(true);
    this.errorMessage.set(null);
    this.errorStep.set(null);

    const raw = this.studentForm.getRawValue();
    const document = optionalDocumentPayload(raw);
    const request: CreateStudentFullRequest = {
      student: {
        ...(this.personId()
          ? { person_id: this.personId()! }
          : {
              person: {
                first_names: raw.first_names.trim(),
                last_names: raw.last_names.trim(),
                document_type: document.document_type,
                document_number: document.document_number,
                birth_date: raw.birth_date || undefined,
                gender: raw.gender,
                address: raw.address.trim() || undefined,
                phone: raw.phone.trim() || undefined,
                email: raw.email.trim() || undefined,
              },
            }),
        admission_date: raw.admission_date || undefined,
      },
      guardians: this.guardians().map((draft) => this.guardianPayload(draft)),
      enrollment:
        this.enrollEnabled() && this.selectedCourseId()
          ? { course_id: this.selectedCourseId()! }
          : null,
    };

    this.directory
      .createStudentFull(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          this.submitting.set(false);
          this.toast.success('Estudiante guardado correctamente.');
          void this.router.navigate(['/directory/students', response.student.id]);
        },
        error: (err) => {
          this.submitting.set(false);
          const code = getApiErrorCode(err);
          const step = (code ? STEP_BY_CODE[code] : undefined) ?? 0;
          this.errorStep.set(step);
          this.currentStep.set(step);
          this.errorMessage.set(
            code === 'guardian_document_taken'
              ? 'La cédula de uno de los representantes ya está registrada. Revisa el Paso 2.'
              : code === 'person_document_taken'
                ? 'La cédula del estudiante ya está registrada. Revisa el Paso 1.'
                : getApiErrorMessage(err, 'No se pudo guardar el estudiante. Inténtalo de nuevo.'),
          );
        },
      });
  }

  private guardianPayload(draft: GuardianDraft): FullGuardianInput {
    const raw = draft.form.getRawValue();
    const document = optionalDocumentPayload(raw);
    const base = draft.guardian_id
      ? { guardian_id: draft.guardian_id }
      : draft.person_id
        ? { person_id: draft.person_id }
        : {
            person: {
              first_names: raw.first_names.trim(),
              last_names: raw.last_names.trim(),
              document_type: document.document_type,
              document_number: document.document_number,
            },
          };
    return {
      ...base,
      occupation: raw.occupation.trim() || undefined,
      relationship: raw.relationship,
      is_primary: raw.is_primary,
      can_pick_up: raw.can_pick_up,
      receives_notifications: raw.receives_notifications,
    };
  }

  private validateStep(step: number): boolean {
    if (step === 0) {
      const invalid = ['first_names', 'last_names', 'email'].some(
        (name) => this.studentForm.get(name)?.invalid,
      );
      if (invalid || (!this.personId() && !this.studentForm.controls.first_names.value.trim())) {
        this.studentForm.markAllAsTouched();
        this.currentStep.set(0);
        return false;
      }
      return true;
    }
    if (step === 1) {
      const invalid = this.guardians().some((draft) =>
        ['first_names', 'last_names'].some((name) => draft.form.get(name)?.invalid),
      );
      if (invalid) {
        for (const draft of this.guardians()) draft.form.markAllAsTouched();
        this.currentStep.set(1);
        return false;
      }
      return true;
    }
    return true;
  }

  private loadActiveYear(): void {
    this.academic
      .listSchoolYears({ status: 'active', page_size: 1 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          const year = page.items[0] ?? null;
          this.activeYear.set(year);
          if (year?.id) this.loadCourses(year.id);
        },
        error: () => this.activeYear.set(null),
      });
  }

  private loadCourses(schoolYearId: string): void {
    this.loadingCourses.set(true);
    fetchAllPages((page: number) =>
      this.enrollment.listCourses({ school_year_id: schoolYearId, page }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.courses.set(courses);
          this.loadingCourses.set(false);
        },
        error: () => {
          this.courses.set([]);
          this.loadingCourses.set(false);
        },
      });
  }

  protected back(): void {
    this.location.back();
  }
}
