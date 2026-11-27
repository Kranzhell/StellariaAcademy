import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  effect,
  inject,
  input,
  output,
  signal,
} from '@angular/core';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { DirectoryService } from '@features/directory/directory.service';
import {
  DocumentType,
  GenderType,
  PersonResponse,
  UpdatePersonRequest,
} from '@features/directory/directory.types';
import {
  documentNumberValidator,
  optionalDocumentPayload,
} from '@features/directory/utils/optional-document';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { DocumentNumberMaskDirective } from '@shared/masks/document-number.mask.directive';
import { PhoneMaskDirective } from '@shared/masks/phone.mask.directive';
import { phoneValidator, trimmedRequired } from '@core/validators/form.validators';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

// =============================================================================
// PersonEditDialogComponent
// =============================================================================
// Edición de los datos personales (persona vinculada) reutilizable desde las
// fichas de estudiante, empleado y representante. El documento es opcional
// salvo que el padre active `documentRequired` (ficha de empleado): las personas
// sin cédula pueden guardar el resto de campos. Un conflicto
// `409 person_document_taken` se muestra como alerta inline bajo el documento
// SIN cerrar el diálogo, para que el usuario pueda corregirlo.
// =============================================================================

const GENDER_OPTIONS: readonly SelectOption[] = [
  { value: 'female', label: 'Femenino' },
  { value: 'male', label: 'Masculino' },
  { value: 'other', label: 'Otro' },
  { value: 'unspecified', label: 'Sin especificar' },
];

const DOCUMENT_TYPE_OPTIONS: readonly SelectOption[] = [
  { value: 'V', label: 'V' },
  { value: 'E', label: 'E' },
  { value: 'P', label: 'P' },
];

@Component({
  selector: 'stl-person-edit-dialog',
  imports: [
    ReactiveFormsModule,
    DateInputComponent,
    FormDialogComponent,
    IconComponent,
    DocumentNumberMaskDirective,
    PhoneMaskDirective,
    SelectComponent,
    TextInputComponent,
  ],
  templateUrl: './person-edit-dialog.component.html',
  styleUrl: './person-edit-dialog.component.scss',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class PersonEditDialogComponent {
  readonly person = input.required<PersonResponse>();
  readonly open = input(false);
  /** Exige el par tipo+número (empleados); los estudiantes lo dejan opcional. */
  readonly documentRequired = input(false);

  readonly saved = output<PersonResponse>();
  readonly openChange = output<boolean>();

  protected readonly formId = 'person-edit-form';
  protected readonly genderOptions = GENDER_OPTIONS;
  protected readonly documentTypeOptions = DOCUMENT_TYPE_OPTIONS;

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly submitting = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  /** Alfa específica del documento; mantiene el diálogo abierto. */
  protected readonly documentError = signal<string | null>(null);

  protected readonly form = new FormGroup({
    first_names: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, trimmedRequired],
    }),
    last_names: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, trimmedRequired],
    }),
    document_type: new FormControl<DocumentType>('V', { nonNullable: true }),
    document_number: new FormControl('', {
      nonNullable: true,
      validators: [documentNumberValidator()],
    }),
    birth_date: new FormControl('', { nonNullable: true }),
    gender: new FormControl<GenderType>('unspecified', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    phone: new FormControl('', { nonNullable: true, validators: [phoneValidator()] }),
    address: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    // Cada apertura recarga los valores de la persona vigente (p. ej. tras un
    // guardado anterior o un cambio de ruta con el mismo componente).
    effect(() => {
      const person = this.person();
      const required = this.documentRequired();
      if (this.open()) {
        this.applyDocumentRequirement(required);
        this.resetFrom(person);
      }
    });
  }

  private applyDocumentRequirement(required: boolean): void {
    const control = this.form.controls.document_number;
    control.setValidators(
      required
        ? [Validators.required, documentNumberValidator()]
        : [documentNumberValidator()],
    );
    control.updateValueAndValidity({ emitEvent: false });
  }

  private resetFrom(person: PersonResponse): void {
    this.errorMessage.set(null);
    this.documentError.set(null);
    this.submitting.set(false);
    this.form.reset({
      first_names: person.first_names,
      last_names: person.last_names,
      document_type: person.document_type ?? 'V',
      document_number: person.document_number ?? '',
      birth_date: person.birth_date ?? '',
      gender: person.gender,
      email: person.email ?? '',
      phone: person.phone ?? '',
      address: person.address ?? '',
    });
  }

  protected onOpenChange(open: boolean): void {
    if (!open) {
      this.documentError.set(null);
      this.errorMessage.set(null);
    }
    this.openChange.emit(open);
  }

  protected submit(): void {
    if (this.submitting()) return;
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      return;
    }

    const person = this.person();
    const raw = this.form.getRawValue();
    const document = optionalDocumentPayload(raw);
    const body: UpdatePersonRequest = {
      first_names: raw.first_names.trim(),
      last_names: raw.last_names.trim(),
      gender: raw.gender,
      birth_date: raw.birth_date || null,
      email: raw.email.trim(),
      phone: raw.phone.trim(),
      address: raw.address.trim(),
      // Sin cédula: se omiten ambos campos para no bloquear el resto de cambios.
      ...(document.document_number
        ? {
            document_type: document.document_type,
            document_number: document.document_number,
          }
        : {}),
    };

    this.submitting.set(true);
    this.errorMessage.set(null);
    this.documentError.set(null);
    this.directory
      .updatePerson(person.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.submitting.set(false);
          this.saved.emit(updated);
          this.openChange.emit(false);
        },
        error: (err) => {
          this.submitting.set(false);
          if (getApiErrorCode(err) === 'person_document_taken') {
            this.documentError.set(
              getApiErrorMessage(err, 'Este documento ya pertenece a otra persona.'),
            );
            this.form.controls.document_number.markAsTouched();
          } else {
            this.errorMessage.set(getApiErrorMessage(err, 'No se pudieron guardar los cambios.'));
          }
        },
      });
  }
}
