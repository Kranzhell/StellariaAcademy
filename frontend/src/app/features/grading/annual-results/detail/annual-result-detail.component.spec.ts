import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { AnnualResultResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { AnnualResultDetailComponent } from './annual-result-detail.component';

const annual = (overrides: Partial<AnnualResultResponse> = {}): AnnualResultResponse => ({
  id: 'annual-1',
  enrollment_id: 'enr-1',
  course_subject_id: 'cs-1',
  status: 'in_remediation',
  regular_grade: '8.75',
  final_grade: 9,
  final_letter: null,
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
  grading_regime: 'quantitative_1_20',
  course: {
    id: 'course-1',
    section: 'A',
    school_year_id: 'year-1',
    academic_level_id: 'level-1',
    academic_level_name: '3.er Año',
    school_year_name: 'Año Escolar 2026-2027',
  },
  via_homeroom_view: false,
  ...overrides,
});

describe('AnnualResultDetailComponent', () => {
  let fixture: ComponentFixture<AnnualResultDetailComponent>;
  let http: HttpTestingController;

  beforeAll(() => {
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
  });

  async function createComponent(id: string): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [AnnualResultDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
        {
          provide: SessionService,
          useValue: { hasPermission: () => true, role: () => 'director' },
        },
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(AnnualResultDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('loads the annual result and shows the CEIL grade', async () => {
    await createComponent(annual().id);
    const request = http.expectOne(`${environment.apiBaseUrl}/annual-results/annual-1`);
    expect(request.request.method).toBe('GET');
    request.flush(annual());
    fixture.detectChanges();

    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('En reparación');
    expect(text).toContain('8.75');
    expect(text).toContain('Pérez, Ana');
    expect(text).toContain('EST-1');
    expect(text).toContain('Matemática');
    expect(text).toContain('3.er Año · Sección A');
    expect(text).toContain('Registrar reparación');
  });

  it('opens the remediation dialog and posts the grade', async () => {
    await createComponent(annual().id);
    http.expectOne(`${environment.apiBaseUrl}/annual-results/annual-1`).flush(annual());
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('[data-testid="open-remediation"]'))
      .nativeElement.click();
    fixture.detectChanges();

    const component = fixture.componentInstance as AnnualResultDetailComponent;
    component['remediationForm'].controls.remediation_grade.setValue('12.5');
    component['submitRemediation']();
    const request = http.expectOne(
      `${environment.apiBaseUrl}/annual-results/annual-1/remediation`,
    );
    expect(request.request.method).toBe('POST');
    expect(request.request.body.remediation_grade).toBe(12.5);
    request.flush(
      annual({
        status: 'passed_remediation',
        remediation_grade: '12.50',
        final_grade: 13,
      }),
    );
    fixture.detectChanges();

    expect((fixture.nativeElement as HTMLElement).textContent).toContain(
      'Aprobado por reparación',
    );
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
