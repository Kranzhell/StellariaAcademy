import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { ActivatedRoute, Router, convertToParamMap, provideRouter } from '@angular/router';
import { of, throwError } from 'rxjs';
import { describe, expect, it, beforeAll, beforeEach, vi } from 'vitest';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { environment } from '@env/environment';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import {
  GradebookResponse,
  GradeResponse,
  EvaluationResponse,
  QualitativeEbra,
} from '@features/grading/grading.types';
import { GradebookComponent } from './gradebook.component';

const payload = (overrides: Partial<GradebookResponse> = {}): GradebookResponse => ({
  course_subject: {
    id: 'cs-1',
    course_id: 'c-1',
    subject_id: 's-1',
    course_section: 'A',
    subject_name: 'Matemática',
    course_stage: 'primary',
    grading_regime: 'qualitative_primary',
  },
  term: { id: 't-1', term_number: 1, name: 'Primer lapso' },
  evaluations: [
    {
      id: 'eval-1',
      course_subject_id: 'cs-1',
      term_id: 't-1',
      teacher_assignment_id: null,
      evaluation_number: 1,
      title: 'Examen 1',
      description: null,
      status: 'published',
      due_on: null,
      published_at: '2026-08-12T00:00:00Z',
      closed_at: null,
      created_at: '2026-08-12T00:00:00Z',
      updated_at: '2026-08-12T00:00:00Z',
      course_subject: null,
      term: null,
    },
  ],
  enrollments: [
    {
      id: 'enr-1',
      student_id: 'student-1',
      student_code: 'EST-1',
      first_names: 'Ana',
      last_names: 'Pérez',
      status: 'active',
    },
  ],
  draft_evaluations: [],
  grades: [],
  term_results: [],
  via_homeroom_view: false,
  can_write: true,
  ...overrides,
});

const grade = (qualitative_ebra: QualitativeEbra | null): GradeResponse => ({
  id: 'grade-1',
  enrollment_id: 'enr-1',
  course_subject_id: 'cs-1',
  evaluation_id: 'eval-1',
  graded_by_employee_id: null,
  qualitative_ebra,
  descriptive_progress: null,
  observation: null,
  graded_at: '2026-08-12T00:00:00Z',
  voided_at: null,
  voided_by_employee_id: null,
  void_reason: null,
  supersedes_grade_id: null,
  evaluation: null,
  via_homeroom_view: false,
});

const scopeSubject = (id: string, label: string, isSpecialty = false) => ({
  id,
  subject_id: `s-${id}`,
  label,
  regime: 'qualitative_primary',
  can_write: true,
  via_homeroom_view: false,
  terms: [{ id: 't-1', term_number: 1, name: 'Lapso 1' }],
  is_specialty: isSpecialty,
});

describe('GradebookComponent', () => {
  let grading: {
    getGradebook: ReturnType<typeof vi.fn>;
    upsertGrade: ReturnType<typeof vi.fn>;
    voidGrade: ReturnType<typeof vi.fn>;
    createEvaluation: ReturnType<typeof vi.fn>;
    updateEvaluation: ReturnType<typeof vi.fn>;
    deleteEvaluation: ReturnType<typeof vi.fn>;
    calculateTermResults: ReturnType<typeof vi.fn>;
    listTermResults: ReturnType<typeof vi.fn>;
    getAuditSummary: ReturnType<typeof vi.fn>;
  };
  /** Bandera del permiso GradeManage para probar la visibilidad de «Anular nota». */
  let sessionCan = true;
  let sessionRole: string = 'teacher';
  let scope: {
    isTeacher: () => boolean;
    isHomeroom: () => boolean;
    courseOptions: ReturnType<typeof vi.fn>;
    courseSubjects: ReturnType<typeof vi.fn>;
    terms: ReturnType<typeof vi.fn>;
    firstWritable: ReturnType<typeof vi.fn>;
    openTermId: ReturnType<typeof vi.fn>;
  };

  beforeAll(() => {
    // JSDOM/happy-dom no implementa el modal nativo usado por stl-form-dialog.
    if (!HTMLDialogElement.prototype.showModal) {
      HTMLDialogElement.prototype.showModal = function (): void {
        this.setAttribute('open', '');
      };
      HTMLDialogElement.prototype.close = function (): void {
        this.removeAttribute('open');
      };
    }
  });

  beforeEach(() => {
    sessionCan = true;
    sessionRole = 'teacher';
    grading = {
      getGradebook: vi.fn(),
      upsertGrade: vi.fn(),
      voidGrade: vi.fn(),
      createEvaluation: vi.fn(),
      updateEvaluation: vi.fn(),
      deleteEvaluation: vi.fn(),
      calculateTermResults: vi.fn(),
      listTermResults: vi.fn(),
      getAuditSummary: vi.fn().mockReturnValue(of(null)),
    };
    scope = {
      isTeacher: () => false,
      isHomeroom: () => false,
      courseOptions: vi.fn().mockReturnValue(
        of([{ id: 'c-1', label: '3.er Grado — Sección A', school_year_id: 'y-1' }]),
      ),
      courseSubjects: vi.fn().mockReturnValue(
        of([
          {
            id: 'cs-1',
            subject_id: 's-1',
            label: 'Matemática',
            regime: 'qualitative_primary',
            can_write: true,
            via_homeroom_view: false,
            terms: [{ id: 't-1', term_number: 1, name: 'Lapso 1' }],
          },
        ]),
      ),
      terms: vi.fn().mockReturnValue(of([{ value: 't-1', label: 'Lapso 1' }])),
      firstWritable: vi
        .fn()
        .mockReturnValue(of({ course_id: 'c-1', course_subject_id: 'cs-1', term_id: 't-1' })),
      openTermId: vi.fn().mockReturnValue(null),
    };
    TestBed.configureTestingModule({
      imports: [GradebookComponent],
      providers: [
        provideRouter([]),
        { provide: GradingService, useValue: grading },
        { provide: GradingScopeService, useValue: scope },
        { provide: SessionService, useValue: { can: () => sessionCan, role: () => sessionRole } },
      ],
    });
  });

  it('renders the matrix from grading.getGradebook on init', () => {
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-1', 't-1');
    const html = (fixture.nativeElement as HTMLElement).innerHTML;
    expect(html).toContain('data-testid="gradebook-matrix"');
    expect(html).toContain('Matemática');
    expect(html).toContain('Cualitativa E/B/R/A (Primaria)');
    expect(html).toContain('Pérez, Ana');
    expect(html).toContain('Examen 1');
    expect(html).toContain('N.º');
  });

  it('deshabilita toda escritura cuando el año escolar está cerrado', () => {
    grading.getGradebook.mockReturnValue(of(payload({ school_year_status: 'closed' })));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(fixture.nativeElement.querySelector('[data-testid="year-closed-readonly"]')).not.toBeNull();
    expect(fixture.nativeElement.querySelector('[data-testid="new-indicator"]')).toBeNull();

    const api = fixture.componentInstance as unknown as {
      submitCreate(): void;
      requestClose(evaluation: EvaluationResponse): void;
      submitDescriptive(): void;
      saveCell(enrollmentId: string, evaluation: EvaluationResponse, rawValue: string): void;
    };
    const evaluation = payload().evaluations[0];
    api.submitCreate();
    api.requestClose(evaluation);
    api.submitDescriptive();
    api.saveCell('enr-1', evaluation, 'A');

    expect(grading.createEvaluation).not.toHaveBeenCalled();
    expect(grading.updateEvaluation).not.toHaveBeenCalled();
    expect(grading.calculateTermResults).not.toHaveBeenCalled();
    expect(grading.upsertGrade).not.toHaveBeenCalled();
  });

  it('numera las filas con N.º de lista y no muestra el código de estudiante', () => {
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          enrollments: [
            {
              id: 'enr-1',
              student_id: 'student-1',
              student_code: 'EST-1',
              first_names: 'Ana',
              last_names: 'Pérez',
              status: 'active',
            },
            {
              id: 'enr-2',
              student_id: 'student-2',
              student_code: 'EST-2',
              first_names: 'Beto',
              last_names: 'Alvarez',
              status: 'active',
            },
            {
              id: 'enr-3',
              student_id: 'student-3',
              student_code: 'EST-3',
              first_names: 'Zoe',
              last_names: 'Zamora',
              status: 'active',
            },
          ],
        }),
      ),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const rows: NodeListOf<HTMLTableRowElement> = fixture.nativeElement.querySelectorAll(
      '[data-testid="gradebook-matrix"] tbody tr',
    );
    expect(rows.length).toBe(3);
    expect(rows[0].querySelector('td')?.textContent?.trim()).toBe('1');
    expect(rows[1].querySelector('td')?.textContent?.trim()).toBe('2');
    expect(rows[2].querySelector('td')?.textContent?.trim()).toBe('3');
    expect(rows[0].textContent).toContain('Pérez, Ana');
    expect(rows[0].textContent).not.toContain('EST-1');
  });

  it('muestra la planilla en modo auditoría con columnas en borrador', () => {
    sessionRole = 'director';
    sessionCan = false;
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          can_write: true,
          draft_evaluations: [
            {
              ...payload().evaluations[0],
              id: 'eval-draft',
              evaluation_number: 2,
              title: 'Indicador pendiente',
              status: 'draft',
            },
          ],
        }),
      ),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    const html = fixture.nativeElement.outerHTML as string;

    expect(html).toContain('data-testid="audit-mode-bar"');
    expect(html).toContain('Modo auditoría (solo lectura)');
    expect(html).toContain('Boletines de esta sección');
    expect(html).toContain('data-testid="audit-breadcrumb"');
    expect(html).toContain('Auditoría de notas › Planilla');
    expect(html).toContain('data-testid="back-to-audit"');
    expect(html).toContain('← Volver a Auditoría');
    expect(html).toContain('data-testid="audit-section-cs-1"');
    expect(html).toContain('data-testid="draft-column"');
    expect(html).toContain('Borrador · sin publicar');
    expect(fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]')).toBeNull();
    expect(fixture.nativeElement.querySelector('[aria-label^="Editar"]')).toBeNull();
  });

  it('shows the read-only banner when can_write is false', () => {
    grading.getGradebook.mockReturnValue(of(payload({ can_write: false })));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    const html = fixture.nativeElement.outerHTML as string;

    // El encabezado de auditoría es exclusivo de oficina, nunca del docente.
    expect(html).not.toContain('data-testid="audit-breadcrumb"');
    expect(html).not.toContain('data-testid="back-to-audit"');
    expect(
      fixture.nativeElement.querySelector('[data-testid="homeroom-banner"]').textContent,
    ).toContain('solo lectura');
    expect(
      fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]'),
    ).toBeNull();
  });

  it('shows the homeroom-view banner for a guide', () => {
    grading.getGradebook.mockReturnValue(
      of(payload({ can_write: false, via_homeroom_view: true })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(
      fixture.nativeElement.querySelector('[data-testid="homeroom-banner"]'),
    ).not.toBeNull();
  });

  it('shows 404-specific copy when grading returns 404', () => {
    grading.getGradebook.mockReturnValue(
      throwError(() => ({ status: 404, error: { description: 'not found' } })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const html = (fixture.nativeElement as HTMLElement).innerHTML;
    expect(html).toContain('no está en tu alcance');
  });

  it('reports an empty scope when there are no params and no writable subjects', () => {
    scope.isTeacher = () => true;
    scope.firstWritable.mockReturnValue(of(null));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', null);
    fixture.componentRef.setInput('termId', null);
    fixture.detectChanges();

    const html = (fixture.nativeElement as HTMLElement).innerHTML;
    expect(html).toContain('No tienes materias asignadas');
    expect(grading.getGradebook).not.toHaveBeenCalled();
  });

  it('reverts the cell to the server value when the PUT fails', () => {
    grading.getGradebook.mockReturnValue(of(payload({ grades: [grade('E')] })));
    grading.upsertGrade.mockReturnValue(
      throwError(() => ({ status: 500, error: { description: 'boom' } })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const cell = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLButtonElement;
    expect(cell.textContent).toContain('E');

    cell.click();
    fixture.detectChanges();
    (document.querySelectorAll('[role="option"]')[1] as HTMLElement).click();
    fixture.detectChanges();

    expect(grading.upsertGrade).toHaveBeenCalled();
    expect(cell.textContent).toContain('E');
    expect(fixture.nativeElement.querySelector('.stl-cell-error')).not.toBeNull();
  });

  it('marks closed evaluation columns as read-only', () => {
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          evaluations: [{ ...payload().evaluations[0], status: 'closed' }],
          grades: [grade('E')],
        }),
      ),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(
      fixture.nativeElement.querySelector('[data-testid="closed-badge"]').textContent,
    ).toContain('Cerrada · solo lectura');
    expect(
      fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]'),
    ).toBeNull();
  });

  it('labels each editable cell with the student and the evaluation', () => {
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const cell = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLInputElement;
    expect(cell.getAttribute('aria-label')).toBe('Nota de Pérez, Ana en Examen 1');
  });

  it('creates an already-published indicator from the gradebook and reloads the matrix', () => {
    grading.getGradebook.mockReturnValue(of(payload()));
    grading.createEvaluation.mockReturnValue(of(payload().evaluations[0] as EvaluationResponse));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    (fixture.nativeElement.querySelector('[data-testid="new-indicator"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    const title = fixture.nativeElement.querySelector('[data-testid="indicator-title"]') as HTMLInputElement;
    title.value = 'Nuevo indicador';
    title.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    (fixture.nativeElement.querySelector('[data-testid="submit-indicator"]') as HTMLButtonElement).click();
    fixture.detectChanges();

    expect(grading.createEvaluation).toHaveBeenCalledWith(
      'cs-1',
      expect.objectContaining({ title: 'Nuevo indicador', auto_publish: true }),
    );
    expect(grading.getGradebook).toHaveBeenCalledTimes(2);
  });

  it('no ofrece consolidación manual en Primaria', () => {
    for (const regime of ['qualitative_primary']) {
      grading.getGradebook.mockReturnValue(
        of(
          payload({
            course_subject: { ...payload().course_subject, grading_regime: regime },
          }),
        ),
      );
      const fixture = TestBed.createComponent(GradebookComponent);
      fixture.componentRef.setInput('courseSubjectId', 'cs-1');
      fixture.componentRef.setInput('termId', 't-1');
      fixture.detectChanges();

      expect(
        fixture.nativeElement.querySelector('[data-testid="term-observations"]'),
      ).toBeNull();
      expect(grading.calculateTermResults).not.toHaveBeenCalled();
      fixture.destroy();
    }
  });

  it('muestra Observaciones del Lapso solo en Preescolar', () => {
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          course_subject: { ...payload().course_subject, grading_regime: 'descriptive' },
        }),
      ),
    );
    grading.listTermResults.mockReturnValue(
      of({ items: [], page: 1, page_size: 100, total_pages: 1, total_items: 0 }),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const button = fixture.nativeElement.querySelector(
      '[data-testid="term-observations"]',
    ) as HTMLButtonElement;
    expect(button.textContent).toContain('Observaciones del Lapso');
    button.click();
    fixture.detectChanges();
    expect(
      fixture.nativeElement.querySelector('[data-testid="submit-descriptive"]'),
    ).not.toBeNull();
  });

  it('bloquea celdas y botones de escritura cuando el lapso está cerrado', () => {
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          term: { ...payload().term, is_open: false, force_open: false },
        }),
      ),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const html = fixture.nativeElement.innerHTML;
    expect(html).toContain('Cerrado');
    expect(html).toContain('El lapso está consolidado o cerrado');
    expect(fixture.nativeElement.querySelector('[data-testid="new-indicator"]')).toBeNull();
    expect(fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]')).toBeNull();
    expect(fixture.nativeElement.querySelector('[aria-label="Editar Examen 1"]')).toBeNull();
    expect(fixture.nativeElement.querySelector('[aria-label="Eliminar Examen 1"]')).toBeNull();
  });

  it('fija el curso cuando el docente guía tiene un solo curso en su alcance', () => {
    scope.isTeacher = () => true;
    scope.courseOptions.mockReturnValue(
      of([{ id: 'c-1', label: '4.to Grado «A»', school_year_id: 'y-1' }]),
    );
    scope.courseSubjects.mockReturnValue(
      of([
        {
          id: 'cs-1',
          subject_id: 's-1',
          label: 'Matemática',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [{ id: 't-1', term_number: 1, name: 'Lapso 1' }],
        },
        {
          id: 'cs-2',
          subject_id: 's-2',
          label: 'Lengua',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [{ id: 't-1', term_number: 1, name: 'Lapso 1' }],
        },
      ]),
    );
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(
      fixture.nativeElement.querySelector('[data-testid="fixed-course"]').textContent,
    ).toContain('4.to Grado «A»');
    expect(fixture.nativeElement.querySelector('[data-testid="course-select"]')).toBeNull();
    expect(
      fixture.nativeElement.querySelector('[data-testid="subject-select"]'),
    ).not.toBeNull();
  });

  it('fija la materia cuando el especialista imparte una sola', () => {
    scope.isTeacher = () => true;
    scope.courseOptions.mockReturnValue(
      of([
        { id: 'c-1', label: '1.er Grado «U»', school_year_id: 'y-1' },
        { id: 'c-2', label: '4.to Grado «A»', school_year_id: 'y-1' },
      ]),
    );
    scope.courseSubjects.mockReturnValue(
      of([
        {
          id: 'cs-1',
          subject_id: 's-1',
          label: 'Inglés',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [{ id: 't-1', term_number: 1, name: 'Lapso 1' }],
        },
      ]),
    );
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(
      fixture.nativeElement.querySelector('[data-testid="fixed-subject"]').textContent,
    ).toContain('Matemática');
    expect(fixture.nativeElement.querySelector('[data-testid="subject-select"]')).toBeNull();
    expect(
      fixture.nativeElement.querySelector('[data-testid="course-select"]'),
    ).not.toBeNull();
  });

  it('muestra Lapso Abierto y permite editar cuando el lapso está abierto', () => {
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(fixture.nativeElement.innerHTML).toContain('Abierto');
    expect(
      fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]'),
    ).not.toBeNull();
    expect(
      fixture.nativeElement.querySelector('[data-testid="new-indicator"]'),
    ).not.toBeNull();
  });

  it('conserva el lapso al cambiar de materia aunque ScopeSubject no traiga terms', () => {
    sessionRole = 'director';
    sessionCan = false;
    scope.terms.mockReturnValue(
      of([
        { value: 't-1', label: 'Lapso 1' },
        { value: 't-2', label: 'Lapso 2', is_open: true },
      ]),
    );
    scope.courseSubjects.mockReturnValue(
      of([
        {
          id: 'cs-1',
          subject_id: 's-1',
          label: 'Matemática',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [],
        },
        {
          id: 'cs-2',
          subject_id: 's-2',
          label: 'Lengua',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [],
        },
      ]),
    );
    grading.getGradebook.mockImplementation((csId: string) =>
      of(
        payload({
          course_subject: {
            ...payload().course_subject,
            id: csId,
            subject_name: csId === 'cs-1' ? 'Matemática' : 'Lengua',
          },
        }),
      ),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const termSelect = fixture.nativeElement.querySelector(
      '[data-testid="term-select"]',
    ) as HTMLSelectElement;
    termSelect.value = 't-2';
    termSelect.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    (fixture.componentInstance as unknown as { onSubjectChange(id: string): void }).onSubjectChange(
      'cs-2',
    );
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-2', 't-2');
    expect(grading.getGradebook).not.toHaveBeenCalledWith('cs-2', '');
    expect(
      (fixture.nativeElement.querySelector('[data-testid="term-select"]') as HTMLSelectElement)
        .value,
    ).toBe('t-2');
  });

  it('conserva el lapso al cambiar de curso del mismo año', () => {
    scope.courseOptions.mockReturnValue(
      of([
        { id: 'c-1', label: '3.er Grado «A»', school_year_id: 'y-1' },
        { id: 'c-2', label: '3.er Grado «B»', school_year_id: 'y-1' },
      ]),
    );
    scope.courseSubjects.mockImplementation((courseId: string) =>
      of(
        courseId === 'c-1'
          ? [
              {
                id: 'cs-1',
                subject_id: 's-1',
                label: 'Matemática',
                regime: 'qualitative_primary',
                can_write: true,
                via_homeroom_view: false,
                terms: [],
              },
            ]
          : [
              {
                id: 'cs-3',
                subject_id: 's-3',
                label: 'Ciencias',
                regime: 'qualitative_primary',
                can_write: true,
                via_homeroom_view: false,
                terms: [],
              },
            ],
      ),
    );
    scope.terms.mockReturnValue(
      of([
        { value: 't-1', label: 'Lapso 1' },
        { value: 't-2', label: 'Lapso 2' },
      ]),
    );
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const termSelect = fixture.nativeElement.querySelector(
      '[data-testid="term-select"]',
    ) as HTMLSelectElement;
    termSelect.value = 't-2';
    termSelect.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    const courseSelect = fixture.nativeElement.querySelector(
      '[data-testid="course-select"]',
    ) as HTMLSelectElement;
    courseSelect.value = 'c-2';
    courseSelect.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-3', 't-2');
    expect(grading.getGradebook).not.toHaveBeenCalledWith('cs-3', 't-1');
  });

  it('cae al lapso abierto del curso nuevo cuando el seleccionado no existe', () => {
    scope.courseOptions.mockReturnValue(
      of([
        { id: 'c-1', label: '3.er Grado «A»', school_year_id: 'y-1' },
        { id: 'c-2', label: '4.to Grado «A»', school_year_id: 'y-1' },
      ]),
    );
    scope.courseSubjects.mockImplementation((courseId: string) =>
      of([
        {
          id: courseId === 'c-1' ? 'cs-1' : 'cs-3',
          subject_id: 's-1',
          label: 'Matemática',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [],
        },
      ]),
    );
    scope.terms.mockImplementation((courseId: string) =>
      of(
        courseId === 'c-1'
          ? [
              { value: 't-1', label: 'Lapso 1' },
              { value: 't-2', label: 'Lapso 2' },
            ]
          : [{ value: 't-9', label: 'Lapso 9', is_open: true }],
      ),
    );
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-2');
    fixture.detectChanges();

    const courseSelect = fixture.nativeElement.querySelector(
      '[data-testid="course-select"]',
    ) as HTMLSelectElement;
    courseSelect.value = 'c-2';
    courseSelect.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-3', 't-9');
    expect(
      (fixture.nativeElement.querySelector('[data-testid="term-select"]') as HTMLSelectElement)
        .value,
    ).toBe('t-9');
  });

  it('el docente conserva el lapso al cambiar de materia con terms distintos', () => {
    scope.isTeacher = () => true;
    scope.courseSubjects.mockReturnValue(
      of([
        {
          id: 'cs-1',
          subject_id: 's-1',
          label: 'Matemática',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [{ id: 't-1', term_number: 1, name: 'Lapso 1' }],
        },
        {
          id: 'cs-2',
          subject_id: 's-2',
          label: 'Lengua',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [{ id: 't-2', term_number: 2, name: 'Lapso 2' }],
        },
      ]),
    );
    scope.terms.mockReturnValue(
      of([
        { value: 't-1', label: 'Lapso 1' },
        { value: 't-2', label: 'Lapso 2' },
      ]),
    );
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const subjectSelect = fixture.nativeElement.querySelector(
      '[data-testid="subject-select"]',
    ) as HTMLSelectElement;
    subjectSelect.value = 'cs-2';
    subjectSelect.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-2', 't-1');
    expect(grading.getGradebook).not.toHaveBeenCalledWith('cs-2', 't-2');
  });

  it('en auditoría deja solo Curso y Lapso, un banner y sin checkbox de docente', () => {
    sessionRole = 'director';
    sessionCan = false;
    scope.terms.mockReturnValue(of([{ value: 't-1', label: 'Lapso 1', is_open: true }]));
    grading.getGradebook.mockReturnValue(
      of(payload({ can_write: false, term: { ...payload().term, is_open: false } })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    const host = fixture.nativeElement as HTMLElement;
    const query = (testId: string) => host.querySelector(`[data-testid="${testId}"]`);

    expect(query('subject-select')).toBeNull();
    expect(query('course-select')).not.toBeNull();
    expect(query('term-select')).not.toBeNull();
    expect(query('readonly-toggle')).toBeNull();
    expect(host.querySelectorAll('[data-testid="audit-mode-bar"]').length).toBe(1);
    expect(query('homeroom-banner')).toBeNull();
    expect(query('audit-subtitle')?.textContent).toContain('3.er Grado — Sección A');
    expect(query('audit-subtitle')?.textContent).toContain('Cualitativa E/B/R/A (Primaria)');
    expect(query('audit-subtitle')?.textContent).not.toContain('Matemática');
    const reportCards = query('audit-report-cards') as HTMLAnchorElement;
    expect(reportCards.getAttribute('href')).toContain('course_id=c-1');
    expect(reportCards.getAttribute('href')).toContain('term_id=t-1');
  });

  it('muestra el checkbox de especialidades únicamente al Docente Guía', () => {
    scope.isTeacher = () => true;
    scope.isHomeroom = () => true;
    grading.getGradebook.mockReturnValue(of(payload()));
    const guide = TestBed.createComponent(GradebookComponent);
    guide.componentRef.setInput('courseSubjectId', 'cs-1');
    guide.componentRef.setInput('termId', 't-1');
    guide.detectChanges();
    expect(guide.nativeElement.querySelector('[data-testid="readonly-toggle"]')).not.toBeNull();
    guide.destroy();

    scope.isHomeroom = () => false;
    const specialist = TestBed.createComponent(GradebookComponent);
    specialist.componentRef.setInput('courseSubjectId', 'cs-1');
    specialist.componentRef.setInput('termId', 't-1');
    specialist.detectChanges();
    expect(specialist.nativeElement.querySelector('[data-testid="readonly-toggle"]')).toBeNull();
  });

  it('apila todas las materias con docente, especialidad y contadores de auditoría', () => {
    sessionRole = 'coordinator';
    sessionCan = false;
    scope.courseSubjects.mockReturnValue(
      of([
        scopeSubject('cs-1', 'Matemática'),
        scopeSubject('cs-2', 'Música', true),
        scopeSubject('cs-3', 'Ciencias'),
      ]),
    );
    scope.terms.mockReturnValue(of([{ value: 't-1', label: 'Lapso 1', is_open: true }]));
    grading.getGradebook.mockImplementation((csId: string) =>
      of(
        payload({
          course_subject: { ...payload().course_subject, id: csId, subject_name: csId },
          grades: csId === 'cs-1' ? [grade('E')] : [],
          evaluations: csId === 'cs-3' ? [] : payload().evaluations,
        }),
      ),
    );
    grading.getAuditSummary.mockReturnValue(
      of({
        school_year_id: 'y-1',
        school_year_name: '2026',
        term: { id: 't-1', term_number: 1, name: null, is_open: true, force_open: false },
        generated_at: '2026-11-25T00:00:00Z',
        kpis: {
          courses_total: 1,
          courses_ready: 0,
          courses_with_pending: 1,
          draft_evaluations: 2,
        },
        courses: [
          {
            course_id: 'c-1',
            level_name: '3.er Grado',
            section: 'A',
            stage: 'primary',
            grading_regime: 'qualitative_primary',
            homeroom_teacher_name: 'Ana Guía',
            active_enrollments_count: 1,
            subjects_total: 3,
            subjects_ready: 1,
            subjects_with_pending: 1,
            draft_evaluations: 2,
            missing_grades: 0,
            status: 'pending',
            subjects: [
              {
                course_subject_id: 'cs-1',
                subject_name: 'Matemáticas',
                teacher_name: 'Luis Rojas',
                is_specialty: false,
                draft_evaluations: 0,
                published_evaluations: 1,
                loaded_grades: 1,
                expected_grades: 1,
                missing_grades: 0,
                results_consolidated_count: 1,
                status: 'ready',
              },
              {
                course_subject_id: 'cs-2',
                subject_name: 'Música',
                teacher_name: 'María Ríos',
                is_specialty: true,
                draft_evaluations: 2,
                published_evaluations: 0,
                loaded_grades: 0,
                expected_grades: 1,
                missing_grades: 1,
                results_consolidated_count: 0,
                status: 'pending',
              },
            ],
          },
        ],
      }),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    const host = fixture.nativeElement as HTMLElement;

    expect(grading.getGradebook).toHaveBeenCalledTimes(3);
    expect(grading.getAuditSummary).toHaveBeenCalledWith('y-1', 't-1');
    expect(host.querySelectorAll('section[data-testid^="audit-section-"]').length).toBe(3);
    const math = host.querySelector('[data-testid="audit-section-cs-1"]') as HTMLElement;
    expect(math.querySelector('[data-testid="audit-section-title"]')?.textContent).toContain(
      'Matemáticas',
    );
    expect(math.querySelector('[data-testid="audit-section-badge"]')?.textContent).toContain(
      'Regular',
    );
    expect(math.querySelector('[data-testid="audit-section-teacher"]')?.textContent).toContain(
      'Luis Rojas',
    );
    expect(math.querySelector('[data-testid="audit-section-counts"]')?.textContent).toContain(
      '1/1 cargas · 0 borradores',
    );
    const music = host.querySelector('[data-testid="audit-section-cs-2"]') as HTMLElement;
    expect(music.querySelector('[data-testid="audit-section-badge"]')?.textContent).toContain(
      'Especialidad',
    );
    expect(music.querySelector('[data-testid="audit-section-teacher"]')?.textContent).toContain(
      'María Ríos',
    );
    expect(
      host.querySelector('[data-testid="audit-section-cs-3"] [data-testid="audit-section-empty"]'),
    ).not.toBeNull();
    expect(host.querySelector('[data-testid="audit-mode-copy"]')?.textContent).toContain(
      '1/2 cargas completas · 2 evaluaciones en borrador',
    );
  });

  it('el deep-link con course_id hace scroll a su materia sin perder las demás', async () => {
    sessionRole = 'director';
    sessionCan = false;
    TestBed.overrideProvider(ActivatedRoute, {
      useValue: {
        snapshot: {
          queryParamMap: convertToParamMap({
            course_id: 'c-1',
            course_subject_id: 'cs-2',
            term_id: 't-1',
          }),
        },
      },
    });
    scope.courseSubjects.mockReturnValue(
      of([scopeSubject('cs-1', 'Matemática'), scopeSubject('cs-2', 'Lengua')]),
    );
    scope.terms.mockReturnValue(of([{ value: 't-1', label: 'Lapso 1', is_open: true }]));
    grading.getGradebook.mockImplementation((csId: string) =>
      of(payload({ course_subject: { ...payload().course_subject, id: csId, subject_name: csId } })),
    );
    const originalScroll = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollIntoView');
    const scrollSpy = vi.fn();
    Object.defineProperty(Element.prototype, 'scrollIntoView', {
      value: scrollSpy,
      configurable: true,
    });

    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.detectChanges();
    await new Promise((resolve) => setTimeout(resolve, 0));
    const host = fixture.nativeElement as HTMLElement;

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-1', 't-1');
    expect(grading.getGradebook).toHaveBeenCalledWith('cs-2', 't-1');
    expect(host.querySelectorAll('section[data-testid^="audit-section-"]').length).toBe(2);
    expect(scrollSpy).toHaveBeenCalled();

    if (originalScroll) {
      Object.defineProperty(Element.prototype, 'scrollIntoView', originalScroll);
    } else {
      Reflect.deleteProperty(Element.prototype, 'scrollIntoView');
    }
  });

  it('sin course_id resuelve el curso desde la planilla y carga la vista apilada', () => {
    sessionRole = 'director';
    sessionCan = false;
    TestBed.overrideProvider(ActivatedRoute, {
      useValue: {
        snapshot: {
          queryParamMap: convertToParamMap({ course_subject_id: 'cs-2', term_id: 't-1' }),
        },
      },
    });
    scope.courseSubjects.mockReturnValue(
      of([scopeSubject('cs-1', 'Matemática'), scopeSubject('cs-2', 'Lengua')]),
    );
    scope.terms.mockReturnValue(of([{ value: 't-1', label: 'Lapso 1', is_open: true }]));
    grading.getGradebook.mockImplementation((csId: string) =>
      of(payload({ course_subject: { ...payload().course_subject, id: csId, subject_name: csId } })),
    );

    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.detectChanges();
    const host = fixture.nativeElement as HTMLElement;

    expect(host.querySelectorAll('section[data-testid^="audit-section-"]').length).toBe(2);
    expect(host.querySelector('[data-testid="audit-section-cs-2"]')).not.toBeNull();
  });

  it('al cambiar el lapso en auditoría limpia el course_subject_id', () => {
    sessionRole = 'director';
    sessionCan = false;
    TestBed.overrideProvider(ActivatedRoute, {
      useValue: {
        snapshot: {
          queryParamMap: convertToParamMap({ course_subject_id: 'cs-2', term_id: 't-1' }),
        },
      },
    });
    scope.courseSubjects.mockReturnValue(of([scopeSubject('cs-1', 'Matemática')]));
    scope.terms.mockReturnValue(
      of([
        { value: 't-1', label: 'Lapso 1' },
        { value: 't-2', label: 'Lapso 2' },
      ]),
    );
    grading.getGradebook.mockReturnValue(of(payload()));
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.detectChanges();

    const termSelect = fixture.nativeElement.querySelector(
      '[data-testid="term-select"]',
    ) as HTMLSelectElement;
    termSelect.value = 't-2';
    termSelect.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    expect(termSelect.value).toBe('t-2');
    expect(grading.getGradebook).toHaveBeenCalledWith('cs-1', 't-2');
    expect(navigate.mock.calls.at(-1)?.[1]?.queryParams?.['course_subject_id']).toBeNull();
  });

  it('muestra el resumen descriptivo en la sección de Preescolar', () => {
    sessionRole = 'director';
    sessionCan = false;
    scope.courseSubjects.mockReturnValue(of([scopeSubject('cs-1', 'Juego')]));
    scope.terms.mockReturnValue(of([{ value: 't-1', label: 'Lapso 1', is_open: true }]));
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          course_subject: {
            ...payload().course_subject,
            grading_regime: 'descriptive',
            course_stage: 'preschool',
          },
          evaluations: [{ ...payload().evaluations[0], status: 'closed' }],
          term_results: [
            {
              id: 'tr-1',
              enrollment_id: 'enr-1',
              course_subject_id: 'cs-1',
              term_id: 't-1',
              qualitative_ebra: null,
              descriptive_summary: 'Avanza con apoyo visual',
              calculated_at: '2026-11-25T00:00:00Z',
              closed_at: null,
              closed_by_employee_id: null,
              term: null,
              via_homeroom_view: false,
            },
          ],
        }),
      ),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    const html = fixture.nativeElement.innerHTML as string;

    expect(html).toContain('Resumen del lapso');
    expect(html).toContain('Avanza con apoyo visual');
    expect(html).not.toContain('E · Excelente');
  });

  it('un fallo en una materia no impide revisar las demás', () => {
    sessionRole = 'director';
    sessionCan = false;
    scope.courseSubjects.mockReturnValue(
      of([scopeSubject('cs-1', 'Matemática'), scopeSubject('cs-2', 'Lengua')]),
    );
    scope.terms.mockReturnValue(of([{ value: 't-1', label: 'Lapso 1', is_open: true }]));
    grading.getGradebook.mockImplementation((csId: string) =>
      csId === 'cs-2'
        ? throwError(() => ({ status: 500, error: { description: 'boom' } }))
        : of(payload({ course_subject: { ...payload().course_subject, id: csId } })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    const host = fixture.nativeElement as HTMLElement;

    expect(host.querySelector('[data-testid="audit-section-cs-2"] [data-testid="audit-section-error"]')).not.toBeNull();
    expect(
      host.querySelector('[data-testid="audit-section-cs-1"] [data-testid="audit-section-matrix"]'),
    ).not.toBeNull();
  });

  function primaryPayload(): GradebookResponse {
    return payload({
      course_subject: { ...payload().course_subject, grading_regime: 'qualitative_primary' },
    });
  }

  it('usa el selector inline EBRA con opciones E → B → R → A y guarda la nota', () => {
    grading.getGradebook.mockReturnValue(of(primaryPayload()));
    grading.upsertGrade.mockReturnValue(of({ ...grade(null), qualitative_ebra: 'B' }));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    (fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    const options = Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[];
    expect(options.map((option) => option.textContent?.trim())).toEqual([
      'E · Excelente',
      'B · Bien',
      'R · Regular',
      'A · Aceptable',
    ]);
    options[1]!.click();
    fixture.detectChanges();
    expect(grading.upsertGrade).toHaveBeenCalledWith('eval-1', 'enr-1', {
      qualitative_ebra: 'B',
    });
  });

  it('navega el menú EBRA con flechas y Escape devuelve el foco a la celda', async () => {
    grading.getGradebook.mockReturnValue(of(primaryPayload()));
    grading.upsertGrade.mockReturnValue(of({ ...grade(null), qualitative_ebra: 'E' }));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const trigger = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLButtonElement;
    trigger.click();
    fixture.detectChanges();
    // El componente enfoca la opción activa en un setTimeout; lo drenamos.
    await new Promise((resolve) => setTimeout(resolve, 0));
    const listbox = document.querySelector('[role="listbox"]') as HTMLElement;
    listbox.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    const options = Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[];
    expect(document.activeElement).toBe(options[1]);

    listbox.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    fixture.detectChanges();
    expect(document.activeElement).toBe(trigger);
    expect(document.querySelector('[role="listbox"]')).toBeFalsy();
  });

  it('muestra error y reintento inline por celda sin perder la nota', () => {
    grading.getGradebook.mockReturnValue(of(primaryPayload()));
    grading.upsertGrade
      .mockReturnValueOnce(throwError(() => ({ status: 500, error: { description: 'boom' } })))
      .mockReturnValueOnce(of({ ...grade(null), qualitative_ebra: 'A' }));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const trigger = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLButtonElement;
    trigger.click();
    fixture.detectChanges();
    (document.querySelectorAll('[role="option"]')[3] as HTMLElement).click();
    fixture.detectChanges();

    expect(fixture.nativeElement.querySelector('.stl-cell-error')?.textContent).toContain(
      'Reintentar',
    );
    (fixture.nativeElement.querySelector('.stl-cell-retry') as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(grading.upsertGrade).toHaveBeenCalledTimes(2);
  });

  it('nunca muestra Resultado lapso ni notas 1.00–20.00 en Primaria', () => {
    grading.getGradebook.mockReturnValue(of(primaryPayload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    const html = fixture.nativeElement.innerHTML;
    expect(html).not.toContain('Resultado lapso');
    expect(html).not.toContain('Resumen de lapso');
    expect(html).not.toContain('Final A–E');
  });

  it('el submit de observaciones no se bloquea por validez, solo por submitting', () => {
    grading.getGradebook.mockReturnValue(
      of(payload({ course_subject: { ...payload().course_subject, grading_regime: 'descriptive' } })),
    );
    grading.listTermResults.mockReturnValue(
      of({ items: [], page: 1, page_size: 100, total_pages: 1, total_items: 0 }),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    (fixture.nativeElement.querySelector('[data-testid="term-observations"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    const submit = fixture.nativeElement.querySelector(
      '[data-testid="submit-descriptive"]',
    ) as HTMLButtonElement;
    expect(submit).not.toBeNull();
    expect(submit.disabled).toBe(false);
  });

  it('la observación por celda envía una sola entrada al contrato existente', () => {
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          course_subject: { ...payload().course_subject, grading_regime: 'descriptive' },
          evaluations: [{ ...payload().evaluations[0], status: 'closed' }],
        }),
      ),
    );
    grading.calculateTermResults.mockReturnValue(of({ calculated: 1, skipped: 0 }));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    (fixture.nativeElement.querySelector('[data-testid="cell-observation-enr-1"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    const textarea = fixture.nativeElement.querySelector(
      '[data-testid="observation-text"]',
    ) as HTMLTextAreaElement;
    textarea.value = 'Avanza con apoyo visual';
    textarea.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    (fixture.nativeElement.querySelector('#observation-form') as HTMLFormElement).dispatchEvent(
      new Event('submit', { bubbles: true, cancelable: true }),
    );
    fixture.detectChanges();
    expect(grading.calculateTermResults).toHaveBeenCalledWith('cs-1', 't-1', {
      results: [{ enrollment_id: 'enr-1', descriptive_summary: 'Avanza con apoyo visual' }],
    });
  });

  it('ofrece Boletines en el banner de solo lectura solo al docente guía', () => {
    grading.getGradebook.mockReturnValue(of(payload({ can_write: false })));
    scope.isHomeroom = () => true;
    let fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelector('[data-testid="homeroom-banner"]').textContent).toContain(
      'Ir a Boletines de la sección',
    );
    fixture.destroy();

    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      imports: [GradebookComponent],
      providers: [
        provideRouter([]),
        { provide: GradingService, useValue: grading },
        { provide: GradingScopeService, useValue: { ...scope, isHomeroom: () => false, isTeacher: () => true } },
        { provide: SessionService, useValue: { can: () => sessionCan, role: () => sessionRole } },
      ],
    });
    fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelector('[data-testid="homeroom-banner"]').textContent).not.toContain(
      'Ir a Boletines de la sección',
    );
  });

  it('abre la planilla con ambos parámetros de la ruta', () => {
    TestBed.overrideProvider(ActivatedRoute, {
      useValue: {
        snapshot: {
          queryParamMap: convertToParamMap({
            course_subject_id: 'cs-1',
            term_id: 't-de-ruta',
          }),
        },
      },
    });
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', null);
    fixture.componentRef.setInput('termId', null);
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-1', 't-de-ruta');
  });

  it('con solo course_subject_id elige el lapso abierto del helper, no el primero', () => {
    TestBed.overrideProvider(ActivatedRoute, {
      useValue: {
        snapshot: { queryParamMap: convertToParamMap({ course_subject_id: 'cs-1' }) },
      },
    });
    // El primer lapso está cerrado: el helper resuelve el abierto.
    scope.openTermId.mockImplementation((id: string) => (id === 'cs-1' ? 't-abierto' : null));
    scope.courseSubjects.mockReturnValue(
      of([
        {
          id: 'cs-1',
          subject_id: 's-1',
          label: 'Matemática',
          regime: 'qualitative_primary',
          can_write: true,
          via_homeroom_view: false,
          terms: [
            { id: 't-1', term_number: 1, name: 'Cerrado' },
            { id: 't-abierto', term_number: 2, name: 'Abierto', is_open: true },
          ],
        },
      ]),
    );
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', null);
    fixture.componentRef.setInput('termId', null);
    fixture.detectChanges();

    expect(scope.openTermId).toHaveBeenCalledWith('cs-1');
    expect(grading.getGradebook).toHaveBeenCalledWith('cs-1', 't-abierto');
    expect(grading.getGradebook).not.toHaveBeenCalledWith('cs-1', 't-1');
  });

  it('con solo course_subject_id y sin lapsos muestra aviso sin pedir un term_id vacío', () => {
    TestBed.overrideProvider(ActivatedRoute, {
      useValue: {
        snapshot: { queryParamMap: convertToParamMap({ course_subject_id: 'cs-1' }) },
      },
    });
    scope.openTermId.mockReturnValue(null);
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', null);
    fixture.componentRef.setInput('termId', null);
    fixture.detectChanges();

    expect(grading.getGradebook).not.toHaveBeenCalled();
    expect(
      fixture.nativeElement.querySelector('[data-testid="no-terms-message"]').textContent,
    ).toContain('todavía no tiene lapsos configurados');
  });

  // ── Anulación de notas absorbida desde el antiguo detalle de Notas ─────────

  function openGradebook(data: GradebookResponse): ComponentFixture<GradebookComponent> {
    grading.getGradebook.mockReturnValue(of(data));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();
    return fixture;
  }

  function voidButton(fixture: ComponentFixture<GradebookComponent>): HTMLElement | null {
    const cell = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLButtonElement | null;
    if (!cell) return null;
    cell.click();
    fixture.detectChanges();
    return (
      (Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[]).find((option) =>
        option.textContent?.includes('Anular nota'),
      ) ?? null
    );
  }

  function openVoidDialog(fixture: ComponentFixture<GradebookComponent>): void {
    voidButton(fixture)?.click();
    fixture.detectChanges();
  }

  function fillReason(fixture: ComponentFixture<GradebookComponent>, reason: string): void {
    const textarea = fixture.nativeElement.querySelector(
      '[data-testid="void-reason"]',
    ) as HTMLTextAreaElement;
    textarea.value = reason;
    textarea.dispatchEvent(new Event('input'));
    fixture.detectChanges();
  }

  function submitVoid(fixture: ComponentFixture<GradebookComponent>): void {
    (fixture.nativeElement.querySelector('[data-testid="void-confirm"]') as HTMLButtonElement).click();
    fixture.detectChanges();
  }

  it('ofrece «Anular nota» solo con nota vigente, permiso, publicada y lapso abierto', () => {
    const fixture = openGradebook(payload({ grades: [grade('E')] }));
    const button = voidButton(fixture);
    expect(button).not.toBeNull();
    expect(button?.textContent).toContain('Anular nota');
  });

  it('oculta la anulación si la nota está anulada, vacía, borrador, sin permiso o en lectura', () => {
    const scenarios: ReadonlyArray<{
      label: string;
      data: GradebookResponse;
      can: boolean;
    }> = [
      {
        label: 'anulada',
        data: payload({ grades: [{ ...grade('E'), voided_at: '2026-08-13T00:00:00Z' }] }),
        can: true,
      },
      { label: 'vacía', data: payload(), can: true },
      {
        label: 'borrador',
        data: payload({
          evaluations: [{ ...payload().evaluations[0], status: 'draft' }],
          grades: [grade('E')],
        }),
        can: true,
      },
      { label: 'sin permiso', data: payload({ grades: [grade('E')] }), can: false },
      {
        label: 'solo lectura',
        data: payload({ grades: [grade('E')], can_write: false }),
        can: true,
      },
      {
        label: 'vista de guía',
        data: payload({ grades: [grade('E')], via_homeroom_view: true }),
        can: true,
      },
      {
        label: 'lapso cerrado',
        data: payload({
          grades: [grade('E')],
          term: { ...payload().term, is_open: false },
        }),
        can: true,
      },
    ];

    for (const scenario of scenarios) {
      sessionCan = scenario.can;
      const fixture = openGradebook(scenario.data);
      expect(voidButton(fixture)).toBeNull();
      fixture.destroy();
    }
  });

  it('anula la nota: quita la celda, cierra el diálogo y avisa de que se puede recargar', () => {
    grading.voidGrade.mockReturnValue(
      of({ ...grade('E'), voided_at: '2026-08-13T00:00:00Z' }),
    );
    const fixture = openGradebook(payload({ grades: [grade('E')] }));
    openVoidDialog(fixture);

    expect(fixture.nativeElement.querySelector('[data-testid="void-summary"]')?.textContent).toContain(
      'Pérez, Ana',
    );
    expect(fixture.nativeElement.querySelector('[data-testid="void-summary"]')?.textContent).toContain(
      'Examen 1',
    );
    fillReason(fixture, 'Error de transcripción');
    submitVoid(fixture);

    expect(grading.voidGrade).toHaveBeenCalledWith('eval-1', 'enr-1', {
      void_reason: 'Error de transcripción',
    });
    const cell = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLElement;
    expect(cell.textContent).not.toContain('E');
    expect(voidButton(fixture)).toBeNull();
    expect(fixture.nativeElement.querySelector('[data-testid="void-notice"]')?.textContent).toContain(
      'Puedes registrar una nueva nota',
    );
    const confirm = fixture.nativeElement.querySelector(
      '[data-testid="void-confirm"]',
    ) as HTMLButtonElement;
    expect(confirm.closest('dialog')?.hasAttribute('open')).toBe(false);
  });

  it('muestra un mensaje accionable de LAN cuando falla la conexión (status 0)', () => {
    grading.voidGrade.mockReturnValue(throwError(() => ({ status: 0 })));
    const fixture = openGradebook(payload({ grades: [grade('E')] }));
    openVoidDialog(fixture);
    fillReason(fixture, 'Nota duplicada');
    submitVoid(fixture);

    const alert = fixture.nativeElement.querySelector('[role="alert"]') as HTMLElement;
    expect(alert.textContent).toContain('red local');
    const confirm = fixture.nativeElement.querySelector(
      '[data-testid="void-confirm"]',
    ) as HTMLButtonElement;
    expect(confirm.closest('dialog')?.hasAttribute('open')).toBe(true);
    expect(
      fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]').textContent,
    ).toContain('E');
  });

  it('focaliza el motivo y no envía cuando el motivo está vacío', async () => {
    const fixture = openGradebook(payload({ grades: [grade('E')] }));
    openVoidDialog(fixture);
    submitVoid(fixture);
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(grading.voidGrade).not.toHaveBeenCalled();
    expect(fixture.nativeElement.querySelector('[data-testid="void-reason-error"]')).not.toBeNull();
    expect(document.activeElement).toBe(
      fixture.nativeElement.querySelector('[data-testid="void-reason"]'),
    );
  });

  it('ofrece «Anular nota» desde el menú de celdas EBRA de Primaria', () => {
    const data = payload({
      course_subject: { ...payload().course_subject, grading_regime: 'qualitative_primary' },
      grades: [{ ...grade(null), qualitative_ebra: 'E' }],
    });
    const fixture = openGradebook(data);
    (fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    const voidOption = (
      Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[]
    ).find((option) => option.textContent?.trim() === 'Anular nota');
    expect(voidOption).toBeTruthy();
    voidOption?.click();
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelector('[data-testid="void-reason"]')).not.toBeNull();
  });

  it('carga la planilla editable del docente con GradingScopeService real y HTTP', () => {
    // Sin los `take(1)` del servicio, `myScope$` (shareReplay sobre un Subject)
    // nunca completa y el forkJoin deja la planilla colgada.
    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      imports: [GradebookComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        {
          provide: SessionService,
          useValue: {
            can: () => true,
            role: () => Role.Teacher,
            user: () => ({ id: 'user-1', employee_id: 'emp-1' }),
          },
        },
      ],
    });
    const http = TestBed.inject(HttpTestingController);
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.detectChanges();

    http.expectOne(`${environment.apiBaseUrl}/my-scope`).flush({
      stages: ['primary'],
      course_subjects: [
        {
          id: 'cs-1',
          course_id: 'c-1',
          course_section: 'A',
          level_name: '4.to Grado',
          subject_id: 's-1',
          subject_name: 'Matemática',
          course_stage: 'primary',
          grading_regime: 'qualitative_primary',
          can_write: true,
          available_terms: [
            { id: 't-1', term_number: 1, name: 'Primer lapso', is_open: true },
          ],
        },
        {
          id: 'cs-2',
          course_id: 'c-1',
          course_section: 'A',
          level_name: '4.to Grado',
          subject_id: 's-2',
          subject_name: 'Lengua',
          course_stage: 'primary',
          grading_regime: 'qualitative_primary',
          can_write: true,
          available_terms: [
            { id: 't-1', term_number: 1, name: 'Primer lapso', is_open: true },
          ],
        },
      ],
      is_homeroom: false,
    });

    const gradebookRequest = http.expectOne(
      (request) => request.url === `${environment.apiBaseUrl}/gradebook`,
    );
    expect(gradebookRequest.request.params.get('course_subject_id')).toBe('cs-1');
    expect(gradebookRequest.request.params.get('term_id')).toBe('t-1');
    gradebookRequest.flush(payload());
    fixture.detectChanges();

    const host = fixture.nativeElement as HTMLElement;
    const subjectSelect = host.querySelector('[data-testid="subject-select"]') as HTMLSelectElement;
    const termSelect = host.querySelector('[data-testid="term-select"]') as HTMLSelectElement;
    expect(subjectSelect.value).toBe('cs-1');
    expect(termSelect.value).toBe('t-1');
    expect(host.querySelector('[data-testid="gradebook-matrix"]')).not.toBeNull();
    expect(host.querySelector('[data-testid="cell-enr-1-eval-1"]')).not.toBeNull();
    expect(host.innerHTML).toContain('Abierto');
    http.verify();
  });
});
