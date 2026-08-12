import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GradeResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { GradeDetailComponent } from './grade-detail.component';

const gradeBase: Omit<GradeResponse, 'via_homeroom_view'> = {
  id: '00000000-0000-0000-0000-000000000001',
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  evaluation_id: '00000000-0000-0000-0000-000000000030',
  graded_by_employee_id: null,
  quantitative_grade: '15.50',
  qualitative_grade: 'B',
  observation: 'Buen desempeño',
  graded_at: '2026-08-12T00:00:00Z',
  voided_at: null,
  voided_by_employee_id: null,
  void_reason: null,
  supersedes_grade_id: null,
  evaluation: { id: '00000000-0000-0000-0000-000000000030', title: 'Examen 1', evaluation_number: 1 },
};

describe('GradeDetailComponent', () => {
  let fixture: ComponentFixture<GradeDetailComponent>;
  let http: HttpTestingController;

  beforeEach(() => {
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
      imports: [GradeDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(GradeDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('loads the grade by id and shows the evaluation title', async () => {
    await createComponent(gradeBase.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/grades/${gradeBase.id}`);
    expect(req.request.method).toBe('GET');
    req.flush({ ...gradeBase, via_homeroom_view: false });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('h1')).nativeElement.textContent).toContain('Examen 1');
  });

  it('shows the homeroom-view badge when grade.via_homeroom_view is true', async () => {
    await createComponent(gradeBase.id);
    http.expectOne(`${environment.apiBaseUrl}/grades/${gradeBase.id}`).flush({
      ...gradeBase,
      via_homeroom_view: true,
    });
    fixture.detectChanges();

    const badges = fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]'));
    expect(badges.length).toBeGreaterThanOrEqual(1);
    expect(badges[0].nativeElement.textContent).toContain('Vista como docente-guía');
  });

  it('hides the homeroom-view badge when grade.via_homeroom_view is false', async () => {
    await createComponent(gradeBase.id);
    http.expectOne(`${environment.apiBaseUrl}/grades/${gradeBase.id}`).flush({
      ...gradeBase,
      via_homeroom_view: false,
    });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]'))).toBeNull();
  });

  it('shows a not-found state when the grade does not exist', async () => {
    await createComponent('00000000-0000-0000-0000-000000000999');
    http.expectOne(`${environment.apiBaseUrl}/grades/00000000-0000-0000-0000-000000000999`).flush(
      { error: 'not_found', message: 'grade not found' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();

    const notFound = fixture.debugElement.query(By.css('[data-testid="not-found"]'));
    expect(notFound).not.toBeNull();
  });
});
