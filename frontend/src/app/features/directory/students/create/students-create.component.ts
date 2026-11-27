import { Location } from '@angular/common';
import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import {
  Subscription,
  catchError,
  combineLatest,
  debounceTime,
  distinctUntilChanged,
  map,
  of,
  startWith,
  switchMap,
} from 'rxjs';
import { Router, RouterLink } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { ageRangeValidator, maxFutureDateValidator } from '@core/validators/date.validators';
import { fieldError, phoneValidator, trimmedRequired } from '@core/validators/form.validators';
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
  GuardianResponse,
  PersonSearchHit,
} from '@features/directory/directory.types';
import {
  documentNumberValidator,
  optionalDocumentPayload,
} from '@features/directory/utils/optional-document';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { IconComponent } from '@shared/icon/icon.component';
import { DocumentNumberMaskDirective } from '@shared/masks/document-number.mask.directive';
import { PhoneMaskDirective } from '@shared/masks/phone.mask.directive';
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
  phone: FormControl<string>;
  email: FormControl<string>;
  is_primary: FormControl<boolean>;
  can_pick_up: FormControl<boolean>;
  receives_notifications: FormControl<boolean>;
}

type GuardianForm = FormGroup<GuardianFormControls>;

interface GuardianDraft {
  readonly key: string;
  readonly form: GuardianForm;
  /** «existing» muestra solo parentesco/switches; «new» exige cédula. */
  kind: 'existing' | 'new';
  guardian_id?: string;
  person_id?: string;
}

interface GuardianDocument {
  readonly document_type: DocumentType;
  readonly document_number: string;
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

function guardianForm(isPrimary: boolean, document?: GuardianDocument): GuardianForm {
  return new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required, trimmedRequired] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required, trimmedRequired] }),
    document_type: new FormControl<DocumentType>(document?.document_type ?? 'V', {
      nonNullable: true,
    }),
    document_number: new FormControl(document?.document_number ?? '', {
      nonNullable: true,
      validators: [Validators.required, documentNumberValidator()],
    }),
    relationship: new FormControl<GuardianRelationship>('tutor', { nonNullable: true }),
    occupation: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true, validators: [phoneValidator()] }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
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
    DocumentNumberMaskDirective,
    PhoneMaskDirective,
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
  protected readonly fieldError = fieldError;

  protected readonly studentForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required, trimmedRequired] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required, trimmedRequired] }),
    document_type: new FormControl<DocumentType>('V', { nonNullable: true }),
    document_number: new FormControl('', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true, validators: [ageRangeValidator(2, 18)] }),
    gender: new FormControl<GenderType>('unspecified', { nonNullable: true }),
    address: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true, validators: [phoneValidator()] }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    admission_date: new FormControl('', { nonNullable: true, validators: [maxFutureDateValidator()] }),
  });

  protected readonly guardians = signal<GuardianDraft[]>([]);
  /** Buscador único de representantes existentes (nombre, apellido o cédula). */
  protected readonly guardianQuery = new FormControl('', { nonNullable: true });
  protected readonly guardianHits = signal<GuardianResponse[]>([]);
  protected readonly guardianSearching = signal(false);
  protected readonly guardianSearchError = signal<string | null>(null);
  /** Coincidencia pasiva por cédula, indexada por tarjeta. */
  protected readonly documentMatches = signal<Record<string, PersonSearchHit | null>>({});
  private readonly passiveSubscriptions = new Map<string, Subscription>();
  protected readonly enrollEnabled = signal(false);
  protected readonly activeYear = signal<SchoolYearResponse | null>(null);
  protected readonly courses = signal<CourseResponse[]>([]);
  protected readonly selectedCourseId = signal<string | null>(null);
  protected readonly loadingCourses = signal(false);

  constructor() {
    if (this.canReadEnrollment()) {
      this.loadActiveYear();
    }

    this.guardianQuery.valueChanges
      .pipe(
        debounceTime(300),
        map((query) => query.trim()),
        distinctUntilChanged(),
        switchMap((query) => {
          if (query.length < 2) {
            this.guardianSearching.set(false);
            return of<GuardianResponse[]>([]);
          }
          this.guardianSearching.set(true);
          this.guardianSearchError.set(null);
          return this.directory
            .listGuardians({ q: query, page: 1, page_size: 5 })
            .pipe(
              map((page) => page.items),
              catchError(() => {
                this.guardianSearchError.set('No se pudo buscar en la red local.');
                return of<GuardianResponse[]>([]);
              }),
            );
        }),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((items) => {
        this.guardianHits.set(items);
        this.guardianSearching.set(false);
      });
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

  /** Si lo escrito en el buscador parece una cédula, la precarga en el alta. */
  private documentFromQuery(): GuardianDocument {
    const raw = (this.guardianQuery.value ?? '').trim();
    const compact = raw.replace(/[\s.\-_]/g, '');
    const upper = compact.toUpperCase();
    const type: DocumentType = upper.startsWith('E') ? 'E' : upper.startsWith('P') ? 'P' : 'V';
    const number = compact.replace(/^[VEP]/i, '');
    if (number.length < 6 || !/\d/.test(number)) {
      return { document_type: 'V', document_number: '' };
    }
    return { document_type: type, document_number: raw };
  }

  /** Abre directamente el formulario nuevo, con la cédula del buscador. */
  protected addGuardian(document?: GuardianDocument): void {
    const source = document ?? this.documentFromQuery();
    const draft: GuardianDraft = {
      key: this.nextGuardianKey(),
      kind: 'new',
      form: guardianForm(this.guardians().length === 0, source),
    };
    this.guardians.update((current) => [...current, draft]);
    this.watchDraftDocument(draft);
  }

  /** Chequeo pasivo de la cédula de una tarjeta nueva, sin bloquear el alta. */
  private watchDraftDocument(draft: GuardianDraft): void {
    const typeControl = draft.form.controls.document_type;
    const numberControl = draft.form.controls.document_number;
    const subscription = combineLatest([
      typeControl.valueChanges.pipe(startWith(typeControl.value)),
      numberControl.valueChanges.pipe(startWith(numberControl.value)),
    ])
      .pipe(
        debounceTime(350),
        map(([type, number]) => ({
          document_type: type,
          document_number: number.replace(/[\s.\-_]/g, '').trim(),
        })),
        distinctUntilChanged(
          (a, b) =>
            a.document_type === b.document_type && a.document_number === b.document_number,
        ),
        switchMap((document) => {
          if (draft.kind !== 'new' || document.document_number.length < 4) {
            return of<{ items: PersonSearchHit[] }>({ items: [] });
          }
          return this.directory
            .searchPeople(document)
            .pipe(catchError(() => of({ items: [] })));
        }),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((response) =>
        this.documentMatches.update((current) => ({
          ...current,
          [draft.key]: response.items[0] ?? null,
        })),
      );
    this.passiveSubscriptions.set(draft.key, subscription);
  }

  /** «+ Nuevo representante» abre la tarjeta con la cédula precargada. */
  protected openNewGuardian(): void {
    this.addGuardian();
  }

  /** Vincula en un clic un representante encontrado por nombre/cédula. */
  protected linkGuardian(guardian: GuardianResponse): void {
    if (this.guardians().some((draft) => draft.guardian_id === guardian.id)) {
      this.errorMessage.set('Este representante ya está en la lista.');
      this.errorStep.set(1);
      this.goTo(1);
      return;
    }
    const person = guardian.person;
    this.guardians.update((current) => {
      const form = guardianForm(current.length === 0, {
        document_type: person.document_type ?? 'V',
        document_number: person.document_number ?? '',
      });
      form.patchValue({
        first_names: person.first_names,
        last_names: person.last_names,
        phone: person.phone ?? '',
        email: person.email ?? '',
        relationship: 'tutor',
      });
      return [
        ...current,
        {
          key: this.nextGuardianKey(),
          kind: 'existing',
          form,
          guardian_id: guardian.id,
        },
      ];
    });
    this.guardianQuery.setValue('');
  }

  /** La cédula ya es un representante: convierte la tarjeta en vinculada. */
  protected linkGuardianFromMatch(key: string): void {
    const match = this.documentMatches()[key];
    const guardian = match?.profiles.guardian;
    if (!guardian) return;
    if (this.guardians().some((draft) => draft.key !== key && draft.guardian_id === guardian.id)) {
      this.errorMessage.set('Este representante ya está vinculado en otra tarjeta.');
      this.errorStep.set(1);
      this.goTo(1);
      return;
    }
    this.guardians.update((current) =>
      current.map((draft) =>
        draft.key !== key
          ? draft
          : {
              ...draft,
              kind: 'existing' as const,
              guardian_id: guardian.id,
              person_id: undefined,
              form: this.prefillDraftForm(draft, match!),
            },
      ),
    );
    this.clearDocumentMatch(key);
  }

  /** La cédula es persona sin perfil: reutiliza su id y oculta la identidad. */
  protected usePersonForDraft(key: string): void {
    const match = this.documentMatches()[key];
    if (!match || match.profiles.guardian) return;
    this.guardians.update((current) =>
      current.map((draft) =>
        draft.key !== key
          ? draft
          : {
              ...draft,
              kind: 'existing' as const,
              person_id: match.id,
              guardian_id: undefined,
              form: this.prefillDraftForm(draft, match),
            },
      ),
    );
    this.clearDocumentMatch(key);
  }

  protected undoUsePersonForDraft(key: string): void {
    this.guardians.update((current) =>
      current.map((draft) =>
        draft.key !== key
          ? draft
          : { ...draft, kind: 'new' as const, person_id: undefined, guardian_id: undefined },
      ),
    );
  }

  private prefillDraftForm(draft: GuardianDraft, person: PersonSearchHit): GuardianForm {
    draft.form.patchValue({
      first_names: person.first_names,
      last_names: person.last_names,
      phone: person.phone ?? '',
      email: person.email ?? '',
    });
    return draft.form;
  }

  private clearDocumentMatch(key: string): void {
    this.documentMatches.update((current) => {
      const next = { ...current };
      delete next[key];
      return next;
    });
  }

  protected removeGuardian(key: string): void {
    // Cancela la búsqueda pasiva y suelta el resultado antes de borrar la tarjeta.
    this.passiveSubscriptions.get(key)?.unsubscribe();
    this.passiveSubscriptions.delete(key);
    this.clearDocumentMatch(key);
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

  /** Curso elegido en el Paso 3, para mostrarlo en el resumen. */
  protected readonly selectedCourse = computed(
    () => this.courses().find((course) => course.id === this.selectedCourseId()) ?? null,
  );

  /** Parentesco legible para el resumen (la tarjeta usa el valor técnico). */
  protected relationshipLabel(relationship: GuardianRelationship): string {
    return (
      RELATIONSHIP_OPTIONS.find((option) => option.value === relationship)?.label ?? relationship
    );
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
              phone: raw.phone.trim() || undefined,
              email: raw.email.trim() || undefined,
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
      // Los representantes vinculados ya tienen identidad en el servidor: solo
      // se valida el formulario de los nuevos. Si falta algo se marcan los
      // controles como touched para que el error inline aparezca en la tarjeta.
      const incomplete = this.guardians().filter((draft) => {
        if (draft.kind !== 'new') return false;
        const controls = draft.form.controls;
        return (
          controls.first_names.invalid ||
          controls.last_names.invalid ||
          controls.document_type.invalid ||
          controls.document_number.invalid ||
          controls.email.invalid ||
          !controls.first_names.value.trim() ||
          !controls.document_number.value.trim()
        );
      });
      const duplicated = this.guardians().filter(
        (draft) => draft.kind === 'new' && this.documentMatches()[draft.key]?.profiles.guardian,
      );
      if (incomplete.length > 0 || duplicated.length > 0) {
        for (const draft of incomplete) draft.form.markAllAsTouched();
        this.currentStep.set(1);
        this.errorStep.set(1);
        this.errorMessage.set(
          duplicated.length > 0
            ? 'Una cédula ya pertenece a un representante: vincúlalo desde su tarjeta.'
            : 'Completa nombres, apellidos y cédula de los representantes nuevos marcados.',
        );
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
