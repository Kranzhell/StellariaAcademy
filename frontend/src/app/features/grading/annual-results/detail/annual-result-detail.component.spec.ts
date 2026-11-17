import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { AnnualResultResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { AnnualResultDetailComponent } from './annual-result-detail.component';

const annual = (overrides: Partial<AnnualResultResponse> = {}): AnnualResultResponse => ({
  id: 'annual-1',
  enrollment_id: 'enr-1',
  course_subject_id: 'cs-1',
  status: 'passed',
  regular_grade: null,
  final_grade: null,
  final_letter: 'B',
  remediation_grade: null,
  remediation_date: null,
  remediation_notes: null,
  calculated_at: '2026-11-15T00:00:00Z',
  closed_at: '2026-11-15T00:00:00Z',
  closed_by_employee_id: null,
  student: {
    id: 'student-1',
    student_code: 'EST-1',
    first_names: 'Ana',
    last_names: 'Pérez',
  },
  subject_name: 'Matemática',
  grading_regime: 'qualitative_primary',
  course: {
    id: 'course-1',
    section: 'A',
    school_year_id: 'year-1',
    academic_level_id: 'level-1',
    academic_level_name: '3.er Grado',
    school_year_name: 'Año Escolar 2026-2027',
  },
  via_homeroom_view: false,
  ...overrides,
});

describe('AnnualResultDetailComponent', () => {
  let fixture: ComponentFixture<AnnualResultDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(id: string): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [AnnualResultDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(AnnualResultDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('muestra la definitiva como literal de Primaria sin reparación ni promedios 1–20', async () => {
    await createComponent(annual().id);
    const request = http.expectOne(`${environment.apiBaseUrl}/annual-results/annual-1`);
    expect(request.request.method).toBe('GET');
    request.flush(annual());
    fixture.detectChanges();

    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('Pérez, Ana');
    expect(text).toContain('EST-1');
    expect(text).toContain('Matemática');
    expect(text).toContain('3.er Grado · Sección A');
    expect(text).toContain('Literal final (Primaria)');
    expect(text).not.toContain('Reparación');
    expect(text).not.toContain('Promedio anual');
    expect(text).not.toContain('CEIL');
  });

  it('shows a not-found state on 404', async () => {
    await createComponent('annual-999');
    http
      .expectOne(`${environment.apiBaseUrl}/annual-results/annual-999`)
      .flush({ error: 'not_found' }, { status: 404, statusText: 'Not Found' });
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="not-found"]')),
    ).not.toBeNull();
  });
});
