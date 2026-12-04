import { EnrollmentStatus } from '@core/models/enrollment.types';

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
  repeating: ['active', 'withdrawn', 'transferred', 'graduated', 'cancelled'],
};

export const TERMINAL_STATUSES: readonly EnrollmentStatus[] = [
  'withdrawn',
  'transferred',
  'graduated',
  'cancelled',
];

export const QUICK_ACTIONS: readonly {
  readonly status: EnrollmentStatus;
  readonly label: string;
  readonly testId: string;
}[] = [
  { status: 'withdrawn', label: 'Retirar', testId: 'quick-withdraw' },
  { status: 'transferred', label: 'Trasladar', testId: 'quick-transfer' },
  { status: 'cancelled', label: 'Cancelar error', testId: 'quick-cancel' },
];
