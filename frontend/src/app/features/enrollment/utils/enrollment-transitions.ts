import { EnrollmentStatus } from '../enrollment.types';

// Espejo de `services/enrollments/enrollments.rs` (ADR-0025/0027).
export const ALLOWED_TRANSITIONS: Readonly<
  Record<string, readonly EnrollmentStatus[]>
> = {
  active: [
    'withdrawn',
    'transferred',
    'promoted',
    'repeating',
    'graduated',
    'cancelled',
  ],
  promoted: ['repeating'],
  // `repeating` no es terminal: puede reincorporarse o cerrar la matrícula.
  repeating: ['active', 'withdrawn', 'transferred', 'graduated', 'cancelled'],
};

export const TERMINAL_STATUSES: readonly EnrollmentStatus[] = [
  'withdrawn',
  'transferred',
  'graduated',
  'cancelled',
];

/** Acciones de oficina que se resuelven desde la tabla sin navegar. */
export const QUICK_ACTIONS: readonly {
  readonly status: EnrollmentStatus;
  readonly label: string;
  readonly testId: string;
}[] = [
  { status: 'withdrawn', label: 'Retirar', testId: 'quick-withdraw' },
  { status: 'transferred', label: 'Trasladar', testId: 'quick-transfer' },
  { status: 'cancelled', label: 'Cancelar error', testId: 'quick-cancel' },
];
