import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SchoolYearDetailComponent } from './school-year-detail.component';
import { environment } from '@env/environment';
import {
  AcademicTermResponse,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';

const schoolYearFixture: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  code: 'SY2025',
  name: '2025-2026',
  start_date: '2025-09-01',
  end_date: '2026-07-31',
  is_current: true,
  is_archived: false,
};

const termFixture: AcademicTermResponse = {
  id: '00000000-0000-0000-0000-000000000010',
  school_year_id: schoolYearFixture.id,
  term_number: 1,
  name: 'Primer Lapso',
  start_date: '2025-09-01',
  end_date: '2025-12-15',
  is_open: true,
  force_open: false,
  is_default: true,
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

  function flushInitialLoad(): void {
    http.expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`).flush(schoolYearFixture);
    http.expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`).flush({ items: [termFixture], next_cursor: null });
    fixture.detectChanges();
  }

  it('fetches the school year and its terms on init', () => {
    renderWithId(schoolYearFixture.id);

    const schoolYearReq = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
    );
    expect(schoolYearReq.request.method).toBe('GET');
    schoolYearReq.flush(schoolYearFixture);

    const termsReq = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`,
    );
    expect(termsReq.request.method).toBe('GET');
    termsReq.flush({ items: [termFixture], next_cursor: null });

    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('2025-2026');
    expect(fixture.nativeElement.textContent).toContain('Primer Lapso');
  });

  it('shows the current badge', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();
    expect(fixture.nativeElement.textContent).toContain('Actual');
  });

  it('shows empty state when no terms', () => {
    renderWithId(schoolYearFixture.id);
    http.expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`).flush(schoolYearFixture);
    http.expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`).flush({ items: [], next_cursor: null });
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('No hay lapsos registrados');
  });

  it('PATCHes /school-years/{id} when saving dates', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    const startInput = fixture.debugElement.query(By.css('#sy-start')).nativeElement as HTMLInputElement;
    const endInput = fixture.debugElement.query(By.css('#sy-end')).nativeElement as HTMLInputElement;
    startInput.value = '2025-09-15';
    startInput.dispatchEvent(new Event('input', { bubbles: true }));
    endInput.value = '2026-06-30';
    endInput.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();

    const saveBtn = fixture.debugElement.query(By.css('[data-testid="save-school-year"]'));
    expect(saveBtn).not.toBeNull();
    (saveBtn.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`);
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({
      start_date: '2025-09-15',
      end_date: '2026-06-30',
    });
    patch.flush({ ...schoolYearFixture, start_date: '2025-09-15', end_date: '2026-06-30' });
  });

  it('PATCHes the term when saving dates for a lapse', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    const termDateInputs = fixture.debugElement.queryAll(
      By.css('li input[type="date"]'),
    );
    expect(termDateInputs.length).toBe(2);
    const termStart = termDateInputs[0].nativeElement as HTMLInputElement;
    const termEnd = termDateInputs[1].nativeElement as HTMLInputElement;

    termStart.value = '2025-09-15';
    termStart.dispatchEvent(new Event('input', { bubbles: true }));
    termEnd.value = '2025-12-20';
    termEnd.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();

    const saveBtn = fixture.debugElement.query(By.css('[data-testid="save-term-1"]'));
    expect(saveBtn).not.toBeNull();
    (saveBtn.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms/${termFixture.id}`,
    );
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({
      start_date: '2025-09-15',
      end_date: '2025-12-20',
    });
    patch.flush({ ...termFixture, start_date: '2025-09-15', end_date: '2025-12-20' });
  });

  it('PATCHes is_current when toggling the vigente button', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    const buttons = Array.from(
      fixture.nativeElement.querySelectorAll('button'),
    ) as HTMLButtonElement[];
    const toggleBtn = buttons.find((b) =>
      b.textContent?.includes('Quitar como vigente'),
    );
    expect(toggleBtn).toBeDefined();
    toggleBtn!.click();
    fixture.detectChanges();

    const patch = http.expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`);
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({ is_current: false });
    patch.flush({ ...schoolYearFixture, is_current: false });
  });
});
