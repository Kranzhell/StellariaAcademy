import { ComponentFixture, TestBed } from '@angular/core/testing';
import { ActivatedRoute, convertToParamMap, provideRouter } from '@angular/router';
import { of, throwError } from 'rxjs';
import { describe, expect, it, beforeAll, beforeEach, vi } from 'vitest';

import { SessionService } from '@core/session/session.service';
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
    expect(html).toContain('data-testid="draft-column"');
    expect(html).toContain('Borrador · sin publicar');
    expect(html).toContain('Boletines de esta sección');
    expect(html).toContain('data-testid="audit-breadcrumb"');
    expect(html).toContain('Auditoría de notas › Planilla');
    expect(html).toContain('data-testid="back-to-audit"');
    expect(html).toContain('← Volver a Auditoría');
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
});
