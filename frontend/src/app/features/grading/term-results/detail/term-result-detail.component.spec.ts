import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { TermResultResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { TermResultDetailComponent } from './term-result-detail.component';

const result: TermResultResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  term_id: '00000000-0000-0000-0000-000000000040',
  quantitative_final: '17.00',
  qualitative_ebra: null,
  descriptive_summary: null,
  calculated_at: '2026-08-12T00:00:00Z',
  closed_at: null,
  closed_by_employee_id: null,
  term: { id: '00000000-0000-0000-0000-000000000040', term_number: 1, name: 'Primer lapso' },
  student: {
    id: '00000000-0000-0000-0000-000000000050',
    student_code: 'EST-1',
    first_names: 'Ana',
    last_names: 'Pérez',
  },
  subject_name: 'Matemática',
  grading_regime: 'quantitative_1_20',
  course: {
    id: '00000000-0000-0000-0000-000000000060',
    section: 'A',
    school_year_id: '00000000-0000-0000-0000-000000000070',
    academic_level_id: '00000000-0000-0000-0000-000000000080',
    academic_level_name: '4.to Grado',
    school_year_name: 'Año Escolar 2026-2027',
  },
  via_homeroom_view: false,
};

const resultUrl = `${environment.apiBaseUrl}/term-results/${result.id}`;

describe('TermResultDetailComponent', () => {
  let fixture: ComponentFixture<TermResultDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(id: string): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [TermResultDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(TermResultDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('loads the term result by id and shows term, student and subject names', async () => {
    await createComponent(result.id);
    const req = http.expectOne(resultUrl);
    expect(req.request.method).toBe('GET');
    req.flush(result);
    fixture.detectChanges();

    const content = fixture.nativeElement.textContent as string;
    expect(fixture.debugElement.query(By.css('h1')).nativeElement.textContent).toContain(
      'Primer lapso',
    );
    expect(content).toContain('Pérez, Ana');
    expect(content).toContain('EST-1');
    expect(content).toContain('Matemática');
    expect(content).toContain('4.to Grado · Sección A');
  });

  it('shows the homeroom-view badge when the result is homeroom-only', async () => {
    await createComponent(result.id);
    http.expectOne(resultUrl).flush({ ...result, via_homeroom_view: true });
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]')).nativeElement
        .textContent,
    ).toContain('Vista como docente-guía');
  });

  it('hides the homeroom-view badge when the result is not homeroom-only', async () => {
    await createComponent(result.id);
    http.expectOne(resultUrl).flush(result);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]'))).toBeNull();
  });

  it('shows the descriptive badge when the term result is descriptive', async () => {
    await createComponent(result.id);
    http.expectOne(resultUrl).flush({
      ...result,
      quantitative_final: null,
      descriptive_summary: 'Consolidó los procesos del lapso.',
    });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Descriptivo');
  });

  it('shows a not-found state when the backend responds 404', async () => {
    await createComponent('00000000-0000-0000-0000-000000000999');
    http
      .expectOne(`${environment.apiBaseUrl}/term-results/00000000-0000-0000-0000-000000000999`)
      .flush({ error: 'not_found' }, { status: 404, statusText: 'Not Found' });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });
});
