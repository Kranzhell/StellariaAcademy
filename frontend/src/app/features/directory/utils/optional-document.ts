
import { AbstractControl, ValidationErrors, ValidatorFn } from '@angular/forms';

import { DocumentType } from '@features/directory/directory.types';

export interface DocumentFormValue {
  document_type: string;
  document_number: string;
}

export interface OptionalDocumentPayload {
  document_type: DocumentType | undefined;
  document_number: string | undefined;
}

export function optionalDocumentPayload(raw: DocumentFormValue): OptionalDocumentPayload {
  const documentNumber = raw.document_number.trim();
  if (!documentNumber) {
    return { document_type: undefined, document_number: undefined };
  }
  return {
    document_type: raw.document_type as DocumentType,
    document_number: documentNumber,
  };
}

export function isValidDocumentNumber(documentType: string, documentNumber: string): boolean {
  const trimmed = documentNumber.trim();
  if (!trimmed) {
    return true;
  }
  if (documentType === 'P') {
    return /^[A-Za-z0-9-]{1,30}$/.test(trimmed);
  }
  return trimmed.length <= 40 && /\d/.test(trimmed) && /^[0-9.\-\s]+$/.test(trimmed);
}

export function documentNumberValidator(typeControlName = 'document_type'): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    const value = String(control.value ?? '');
    const type = String(control.parent?.get(typeControlName)?.value ?? 'V');
    return isValidDocumentNumber(type, value) ? null : { documentFormat: true };
  };
}
