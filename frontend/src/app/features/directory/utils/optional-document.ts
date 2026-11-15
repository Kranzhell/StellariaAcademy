// =============================================================================
// Documento de identidad opcional
// =============================================================================
// El backend exige que `document_type` y `document_number` viajen juntos: un
// tipo sin número responde 400 `validation_error`. En la UI el documento es
// opcional (caso normal de menores sin cédula), así que cuando el número está
// vacío ambos campos se omiten del payload.
//
// El backend normaliza V/E a solo dígitos y P a mayúsculas; aquí solo se hace
// una validación ligera de forma para dar feedback inmediato.
// =============================================================================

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

/**
 * Traduce el par documento del formulario al payload HTTP.
 *
 * Si el número está vacío devuelve ambos campos como `undefined` para que
 * viajen juntos (o no viajen) y el alta no falle con 400.
 */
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

/**
 * Validación ligera del número según el tipo elegido:
 * V/E admiten dígitos con separadores (el backend los elimina); P es
 * alfanumérico. Vacío siempre es válido porque el documento es opcional.
 */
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

/** `ValidatorFn` que lee el `document_type` hermano del mismo `FormGroup`. */
export function documentNumberValidator(typeControlName = 'document_type'): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    const value = String(control.value ?? '');
    const type = String(control.parent?.get(typeControlName)?.value ?? 'V');
    return isValidDocumentNumber(type, value) ? null : { documentFormat: true };
  };
}
