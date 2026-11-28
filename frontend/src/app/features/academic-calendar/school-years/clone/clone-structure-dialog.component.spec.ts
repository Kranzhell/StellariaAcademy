import { ComponentFixture, TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { environment } from '@env/environment';
import {
  CloneStructurePreviewResponse,
  CloneStructureResponse,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';
import { CloneStructureDialogComponent } from './clone-structure-dialog.component';

const targetYear: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  code: '2027-2028',
  name: 'Año Escolar 2027-2028',
  start_date: '2027-09-01',
  end_date: '2028-07-31',
  status: 'planned',
  term_count: 3,
  open_terms: 0,
};

const sourceYear: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000002',
  code: '2026-2027',
  name: 'Año Escolar 2026-2027',
  start_date: '2026-09-01',
  end_date: '2027-07-31',
  status: 'closed',
  term_count: 3,
  open_terms: 0,
};

const previewFixture: CloneStructurePreviewResponse = {
  source_school_year_id: sourceYear.id,
  source_school_year_name: sourceYear.name,
  target_school_year_id: targetYear.id,
  target_school_year_name: targetYear.name,
  planned_courses: [
    {
      source_course_id: '00000000-0000-0000-0000-000000000010',
      level_id: '00000000-0000-0000-0000-000000000020',
      level_name: '1.er Grado',
      section: 'A',
      subjects: 4,
    },
  ],
  planned_team_members: 2,
  planned_specialists: 1,
  skipped_existing_courses: [],
  skipped_inactive_levels: [],
  skipped_inactive_teachers: [],
  skipped_conflicting_teachers: [],
  skipped_existing_specialists: 0,
};

const resultFixture: CloneStructureResponse = {
  created_courses: 1,
  created_course_subjects: 4,
  created_team_members: 2,
  created_specialists: 1,
  renamed_existing_courses: 0,
  created_course_ids: ['00000000-0000-0000-0000-000000000099'],
  skipped_existing_courses: [],
  skipped_inactive_levels: [],
  skipped_inactive_teachers: [
    {
      source_course_id: '00000000-0000-0000-0000-000000000010',
      employee_id: '00000000-0000-0000-0000-000000000030',
      role: 'assistant',
      name: 'Docente Inactivo',
      reason: 'inactive',
    },
  ],
  skipped_conflicting_teachers: [],
  skipped_existing_specialists: 0,
};

describe('CloneStructureDialogComponent (ADR-0026)', () => {
  let fixture: ComponentFixture<CloneStructureDialogComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    if (!HTMLDialogElement.prototype.showModal) {
      HTMLDialogElement.prototype.showModal = function (): void {
        this.setAttribute('open', '');
      };
    }
    if (!HTMLDialogElement.prototype.close) {
      HTMLDialogElement.prototype.close = function (): void {
        this.removeAttribute('open');
      };
    }
    await TestBed.configureTestingModule({
      imports: [CloneStructureDialogComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    http = TestBed.inject(HttpTestingController);
    fixture = TestBed.createComponent(CloneStructureDialogComponent);
    fixture.componentRef.setInput('open', true);
    fixture.componentRef.setInput('targetYear', targetYear);
    fixture.componentRef.setInput('years', [targetYear, sourceYear]);
    fixture.detectChanges();
  });

  afterEach(() => http.verify());

  function query(testId: string): HTMLElement | null {
    return fixture.debugElement.query(By.css(`[data-testid="${testId}"]`))?.nativeElement ?? null;
  }

  function chooseSource(id: string): void {
    const component = fixture.componentInstance as unknown as {
      onSourceChange: (value: string) => void;
    };
    component.onSourceChange(id);
    fixture.detectChanges();
  }

  it('no pide nada hasta que se elige un año origen', () => {
    expect(query('clone-source')).not.toBeNull();
    expect(query('clone-preview')).toBeNull();
    http.expectNone(
      (request) => request.url.endsWith('/clone-structure/preview'),
    );
  });

  it('muestra la vista previa del backend antes de escribir y envía las opciones elegidas', () => {
    chooseSource(sourceYear.id);

    const previewRequest = http.expectOne(
      (request) =>
        request.method === 'GET' && request.url.endsWith('/clone-structure/preview'),
    );
    expect(previewRequest.request.params.get('source_school_year_id')).toBe(sourceYear.id);
    expect(previewRequest.request.params.get('copy_specialists')).toBe('false');
    previewRequest.flush(previewFixture);
    fixture.detectChanges();

    const preview = query('clone-preview');
    expect(preview).not.toBeNull();
    expect(preview?.textContent).toContain('Cursos: 1');
    expect(preview?.textContent).toContain('Materias del pensum: 4');
    expect(query('clone-preview-created')).not.toBeNull();
    expect(query('clone-preview-existing')).not.toBeNull();
    expect(query('clone-preview-warnings')).not.toBeNull();

    const checkbox = query('clone-copy-specialists') as HTMLInputElement;
    checkbox.checked = true;
    checkbox.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    const secondPreview = http.expectOne(
      (request) => request.method === 'GET' && request.url.endsWith('/clone-structure/preview'),
    );
    expect(secondPreview.request.params.get('copy_specialists')).toBe('true');
    secondPreview.flush(previewFixture);
    fixture.detectChanges();

    const submit = query('clone-submit') as HTMLButtonElement;
    expect(submit.disabled).toBe(false);
    submit.click();
    fixture.detectChanges();

    const post = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${targetYear.id}/clone-structure`,
    );
    expect(post.request.method).toBe('POST');
    expect(post.request.body).toEqual({
      source_school_year_id: sourceYear.id,
      copy_homeroom_team: false,
      copy_specialists: true,
      copy_capacity: true,
    });
    post.flush(resultFixture);
    fixture.detectChanges();

    const summary = query('clone-summary');
    expect(summary).not.toBeNull();
    expect(summary?.textContent).toContain('Cursos: 1');
    expect(summary?.textContent).toContain('Docente Inactivo');
    expect(summary?.textContent).toContain('ya no está activo en el plantel');
    expect(query('clone-summary-created')).not.toBeNull();
    expect(query('clone-summary-existing')).not.toBeNull();
    expect(query('clone-summary-warnings')).not.toBeNull();
  });

  it('deshabilita la clonación y avisa cuando no hay cambios pendientes', () => {
    chooseSource(sourceYear.id);
    http
      .expectOne(
        (request) => request.method === 'GET' && request.url.endsWith('/clone-structure/preview'),
      )
      .flush({
        ...previewFixture,
        planned_courses: [],
        planned_team_members: 0,
        planned_specialists: 0,
      });
    fixture.detectChanges();

    expect(query('clone-no-changes')?.textContent).toContain('No hay cambios pendientes');
    expect((query('clone-submit') as HTMLButtonElement).disabled).toBe(true);
  });

  it('traduce los motivos técnicos a lenguaje de colegio', () => {
    chooseSource(sourceYear.id);
    http
      .expectOne(
        (request) => request.method === 'GET' && request.url.endsWith('/clone-structure/preview'),
      )
      .flush({
        ...previewFixture,
        skipped_existing_courses: [
          {
            source_course_id: 'c-1',
            level_id: 'l-1',
            level_name: '4.to Grado',
            section: 'A',
            reason: 'already_exists',
          },
        ],
        skipped_conflicting_teachers: [
          {
            source_course_id: 'c-1',
            employee_id: 'e-1',
            role: 'specialist',
            name: 'Emily Torres',
            reason: 'specialty_already_assigned_in_year',
          },
        ],
      });
    fixture.detectChanges();

    const warnings = query('clone-preview-warnings')?.textContent ?? '';
    expect(warnings).toContain('Emily Torres (Especialista)');
    expect(warnings).toContain('otro docente imparte esa especialidad');
    expect(warnings).not.toContain('specialty_already_assigned_in_year');
    expect(query('clone-preview-existing')?.textContent).toContain(
      'esa sección ya existe en el año destino',
    );
    expect(fixture.nativeElement.textContent).not.toContain('La operación es idempotente');
  });

  it('deshabilita la clonación si falla la vista previa', () => {
    chooseSource(sourceYear.id);

    http
      .expectOne(
        (request) =>
          request.method === 'GET' && request.url.endsWith('/clone-structure/preview'),
      )
      .flush({}, { status: 500, statusText: 'Internal Server Error' });
    fixture.detectChanges();

    expect(query('clone-preview-error')).not.toBeNull();
    expect((query('clone-submit') as HTMLButtonElement).disabled).toBe(true);
  });
});
