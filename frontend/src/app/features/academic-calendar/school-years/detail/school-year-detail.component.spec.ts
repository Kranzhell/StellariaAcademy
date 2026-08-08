import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SchoolYearDetailComponent } from './school-year-detail.component';
import { environment } from '@env/environment';
import { AcademicTermResponse, SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';

const schoolYearFixture: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  code: '2025-2026',
  name: 'Año Escolar 2025–2026',
  start_date: '2025-09-01',
  end_date: '2026-06-30',
  is_current: true,
  is_archived: false,
};

const termFixture: AcademicTermResponse = {
  id: '00000000-0000-0000-0000-000000000010',
  school_year_id: schoolYearFixture.id,
  term_number: 1,
  name: 'Primer Lapse',
  start_date: '2025-09-01',
  end_date: '2025-12-15',
  is_open: true,
  force_open: false,
};

describe('SchoolYearDetailComponent', () => {
  let fixture: ComponentFixture<SchoolYearDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [SchoolYearDetailComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  function renderWithId(id: string): void {
    fixture = TestBed.createComponent(SchoolYearDetailComponent);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the school year and its terms on init', () => {
    renderWithId(schoolYearFixture.id);

    const schoolYearReq = http.expectOne(
      `${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}`,
    );
    expect(schoolYearReq.request.method).toBe('GET');
    schoolYearReq.flush(schoolYearFixture);

    const termsReq = http.expectOne(
      `${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`,
    );
    expect(termsReq.request.method).toBe('GET');
    termsReq.flush({ items: [termFixture], next_cursor: null });

    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Año Escolar 2025–2026');
    expect(fixture.nativeElement.textContent).toContain('Primer Lapse');
  });

  it('shows the current badge', () => {
    renderWithId(schoolYearFixture.id);
    http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}`).flush(schoolYearFixture);
    http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`).flush({ items: [], next_cursor: null });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Actual');
  });

  it('shows empty state when no terms', () => {
    renderWithId(schoolYearFixture.id);
    http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}`).flush(schoolYearFixture);
    http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`).flush({ items: [], next_cursor: null });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('No hay lapsos registrados');
  });
});
