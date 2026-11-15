import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { GradeResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { GradeDetailComponent } from './grade-detail.component';

const grade: GradeResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  evaluation_id: '00000000-0000-0000-0000-000000000030',
  graded_by_employee_id: null,
  quantitative_grade: '15.50',
  qualitative_ebra: 'B',
  descriptive_progress: null,
  observation: 'Buen desempeño',
  graded_at: '2026-08-12T00:00:00Z',
  voided_at: null,
  voided_by_employee_id: null,
  void_reason: null,
  supersedes_grade_id: null,
  evaluation: {
    id: '00000000-0000-0000-0000-000000000030',
    title: 'Examen 1',
    evaluation_number: 1,
    term_id: '00000000-0000-0000-0000-000000000040',
    status: 'published',
  },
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

const gradeUrl = `${environment.apiBaseUrl}/grades/${grade.id}`;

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
        {
          provide: SessionService,
          useValue: { hasPermission: () => true, can: () => true },
        },
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(GradeDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('loads the grade by id and shows evaluation, student and subject names', async () => {
    await createComponent(grade.id);
    const req = http.expectOne(gradeUrl);
    expect(req.request.method).toBe('GET');
    req.flush(grade);
    fixture.detectChanges();

    const content = fixture.nativeElement.textContent as string;
    expect(fixture.debugElement.query(By.css('h1')).nativeElement.textContent).toContain(
      'Examen 1',
    );
    expect(content).toContain('Pérez, Ana');
    expect(content).toContain('EST-1');
    expect(content).toContain('Matemática');
    expect(content).toContain('4.to Grado · Sección A');
    expect(content).toContain('Lapso 1 · Primer lapso');
  });

  it('shows the homeroom-view badge when the grade is homeroom-only', async () => {
    await createComponent(grade.id);
    http.expectOne(gradeUrl).flush({ ...grade, via_homeroom_view: true });
    fixture.detectChanges();

    const badges = fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]'));
    expect(badges.length).toBeGreaterThanOrEqual(1);
    expect(badges[0].nativeElement.textContent).toContain('Vista como docente-guía');
  });

  it('hides the homeroom-view badge when the grade is not homeroom-only', async () => {
    await createComponent(grade.id);
    http.expectOne(gradeUrl).flush(grade);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]'))).toBeNull();
  });

  it('shows a not-found state when the backend responds 404', async () => {
    await createComponent('00000000-0000-0000-0000-000000000999');
    http
      .expectOne(`${environment.apiBaseUrl}/grades/00000000-0000-0000-0000-000000000999`)
      .flush({ error: 'not_found' }, { status: 404, statusText: 'Not Found' });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });

  it('shows an error state when the backend responds 500', async () => {
    await createComponent(grade.id);
    http
      .expectOne(gradeUrl)
      .flush({ error: 'internal' }, { status: 500, statusText: 'Server Error' });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="load-error"]'))).not.toBeNull();
  });

  it('limits the correction to the numeric control and sends the reason', async () => {
    await createComponent(grade.id);
    http.expectOne(gradeUrl).flush(grade);
    fixture.detectChanges();
    fixture.debugElement
      .query(By.css('[data-testid="open-supersede"]'))
      .nativeElement.click();
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('#supersede-quantitative'))).not.toBeNull();
    expect(fixture.debugElement.query(By.css('#supersede-ebra'))).toBeNull();
    expect(fixture.debugElement.query(By.css('#supersede-descriptive'))).toBeNull();

    const component = fixture.componentInstance as GradeDetailComponent;
    component['supersedeForm'].controls.quantitative_grade.setValue('16.00');
    component['supersedeForm'].controls.reason.setValue('Corrección acordada');
    component['submitSupersede']();

    const request = http.expectOne(
      `${environment.apiBaseUrl}/evaluations/${grade.evaluation_id}/grades/${grade.enrollment_id}`,
    );
    expect(request.request.method).toBe('PUT');
    expect(request.request.body).toEqual({
      quantitative_grade: 16,
      observation: 'Buen desempeño',
      reason: 'Corrección acordada',
    });
    request.flush({ ...grade, quantitative_grade: '16.00' });
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('16.00');
  });

  it('limits the correction to the descriptive control for a preschool subject', async () => {
    const descriptive: GradeResponse = {
      ...grade,
      quantitative_grade: null,
      qualitative_ebra: null,
      descriptive_progress: 'in_progress',
      grading_regime: 'descriptive',
      subject_name: 'Expresión Plástica',
    };
    await createComponent(grade.id);
    http.expectOne(gradeUrl).flush(descriptive);
    fixture.detectChanges();
    fixture.debugElement
      .query(By.css('[data-testid="open-supersede"]'))
      .nativeElement.click();
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('#supersede-descriptive'))).not.toBeNull();
    expect(fixture.debugElement.query(By.css('#supersede-quantitative'))).toBeNull();
    expect(fixture.debugElement.query(By.css('#supersede-ebra'))).toBeNull();

    const component = fixture.componentInstance as GradeDetailComponent;
    expect(component['supersedeMode']()).toBe('descriptive');
    component['supersedeForm'].controls.descriptive_progress.setValue('consolidated');
    component['supersedeForm'].controls.reason.setValue('Actualización del progreso');
    component['submitSupersede']();

    const request = http.expectOne(
      `${environment.apiBaseUrl}/evaluations/${grade.evaluation_id}/grades/${grade.enrollment_id}`,
    );
    expect(request.request.body).toEqual({
      descriptive_progress: 'consolidated',
      observation: 'Buen desempeño',
      reason: 'Actualización del progreso',
    });
    request.flush({ ...descriptive, descriptive_progress: 'consolidated' });
  });
});
