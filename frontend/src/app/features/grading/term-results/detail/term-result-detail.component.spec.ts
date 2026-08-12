import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { TermResultResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { TermResultDetailComponent } from './term-result-detail.component';

const resultBase: Omit<TermResultResponse, 'via_homeroom_view'> = {
  id: '00000000-0000-0000-0000-000000000001',
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  term_id: '00000000-0000-0000-0000-000000000040',
  quantitative_final: '17.00',
  qualitative_final: null,
  calculated_at: '2026-08-12T00:00:00Z',
  closed_at: null,
  closed_by_employee_id: null,
  enrollment: null,
  course_subject: null,
  term: { id: '00000000-0000-0000-0000-000000000040', term_number: 1, name: 'Primer lapso' },
};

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

  it('loads the term result by id and shows the term label', async () => {
    await createComponent(resultBase.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/term-results/${resultBase.id}`);
    expect(req.request.method).toBe('GET');
    req.flush({ ...resultBase, via_homeroom_view: false });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('h1')).nativeElement.textContent).toContain('Primer lapso');
  });

  it('shows the homeroom-view badge when result.via_homeroom_view is true', async () => {
    await createComponent(resultBase.id);
    http.expectOne(`${environment.apiBaseUrl}/term-results/${resultBase.id}`).flush({
      ...resultBase,
      via_homeroom_view: true,
    });
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]')).nativeElement.textContent,
    ).toContain('Vista como docente-guía');
  });

  it('hides the homeroom-view badge when result.via_homeroom_view is false', async () => {
    await createComponent(resultBase.id);
    http.expectOne(`${environment.apiBaseUrl}/term-results/${resultBase.id}`).flush({
      ...resultBase,
      via_homeroom_view: false,
    });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]'))).toBeNull();
  });

  it('shows a not-found state when the term result does not exist', async () => {
    await createComponent('00000000-0000-0000-0000-000000000999');
    http.expectOne(`${environment.apiBaseUrl}/term-results/00000000-0000-0000-0000-000000000999`).flush(
      { error: 'not_found', message: 'term result not found' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });
});
