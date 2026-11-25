import { Component, input } from '@angular/core';

import { GradebookResponse } from '@features/grading/grading.types';

/** Planilla de una materia en modo auditoría (solo lectura). */
export interface AuditSection {
  readonly courseSubjectId: string;
  readonly label: string;
  readonly isSpecialty: boolean;
  readonly teacherName: string | null;
  readonly loaded: number;
  readonly expected: number;
  readonly drafts: number;
  readonly data: GradebookResponse | null;
  readonly error: string | null;
}

@Component({
  selector: 'stl-gradebook-audit-section',
  imports: [],
  templateUrl: './gradebook-audit-section.component.html',
  styleUrl: './gradebook-audit-section.component.scss',
})
export class GradebookAuditSectionComponent {
  readonly section = input.required<AuditSection>();
  readonly highlighted = input(false);

  protected trackEnrollment(_: number, row: GradebookResponse['enrollments'][number]): string {
    return row.id;
  }

  protected studentName(data: GradebookResponse, enrollmentId: string): string {
    const enrollment = data.enrollments.find((row) => row.id === enrollmentId);
    if (!enrollment) return '—';
    return [enrollment.last_names?.trim(), enrollment.first_names?.trim()]
      .filter(Boolean)
      .join(', ');
  }

  protected gradeValue(data: GradebookResponse, enrollmentId: string, evaluationId: string): string {
    const grade = data.grades.find(
      (row) => row.enrollment_id === enrollmentId && row.evaluation_id === evaluationId,
    );
    if (!grade) return '';
    return grade.qualitative_ebra ?? grade.descriptive_progress ?? '';
  }

  protected observation(data: GradebookResponse, enrollmentId: string): string {
    return (
      data.term_results.find((row) => row.enrollment_id === enrollmentId)?.descriptive_summary ?? ''
    );
  }
}
