import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SubjectResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { SubjectDetailComponent } from './subject-detail.component';

const SUBJECT_ID = '00000000-0000-0000-0000-0000000000a1';
const subject: SubjectResponse = {
  id: SUBJECT_ID,
  code: 'MAT-1',
  name: 'Matemáticas',
  is_specialty: false,
  report_card_order: 1,
  scope: {
    kind: 'global',
    preschool: false,
    primary: false,
    high_school_years: null,
    label: 'Global',
  },
};

const scopedSubject: SubjectResponse = {
  ...subject,
  code: 'FIS.BAC3',
  name: 'Física',
  scope: {
    kind: 'scoped',
    preschool: false,
    primary: false,
    high_school_years: { from: 3, to: 5 },
    label: 'Bachillerato 3.º–5.º',
  },
};

describe('SubjectDetailComponent', () => {
  let fixture: ComponentFixture<SubjectDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [SubjectDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(SubjectDetailComponent);
    fixture.componentRef.setInput('id', SUBJECT_ID);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the subject by id', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/subjects/${SUBJECT_ID}`);
    expect(req.request.method).toBe('GET');
    req.flush(subject);
  });

  it('renders the subject name and code when loaded', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects/${SUBJECT_ID}`).flush(subject);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Matemáticas');
    expect(fixture.nativeElement.textContent).toContain('MAT-1');
  });

  it('shows a not-found state when GET returns 404', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects/${SUBJECT_ID}`).flush(
      { error: 'not_found', message: 'no existe' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });

  it('sends report_card_order when editing the subject', async () => {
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
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects/${SUBJECT_ID}`).flush(subject);
    fixture.detectChanges();

    fixture.debugElement.query(By.css('[data-testid="open-edit"]')).nativeElement.click();
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['editForm'].patchValue({ report_card_order: 3 });

    const form = fixture.debugElement.query(By.css('form#edit-subject-form'))
      .nativeElement as HTMLFormElement;
    form.requestSubmit();
    fixture.detectChanges();

    const req = http.expectOne(`${environment.apiBaseUrl}/subjects/${SUBJECT_ID}`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual({
      name: 'Matemáticas',
      code: 'MAT-1',
      is_specialty: false,
      report_card_order: 3,
    });
    req.flush({ ...subject, report_card_order: 3 });
  });

  it('preloads the scope from the subject and recomposes the code on save', async () => {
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
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects/${SUBJECT_ID}`).flush(scopedSubject);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Bachillerato 3.º–5.º');

    fixture.debugElement.query(By.css('[data-testid="open-edit"]')).nativeElement.click();
    fixture.detectChanges();

    const component = fixture.componentInstance;
    const scope = component['editForm'].controls.scope;
    expect(scope.controls.mnemonic.value).toBe('FIS');
    expect(scope.controls.highSchool.value).toBe(true);
    expect(scope.controls.highSchoolFrom.value).toBe(3);

    // Ampliar el alcance a todo Bachillerato.
    scope.controls.highSchoolFrom.setValue(1);
    const form = fixture.debugElement.query(By.css('form#edit-subject-form'))
      .nativeElement as HTMLFormElement;
    form.requestSubmit();
    fixture.detectChanges();

    const req = http.expectOne(`${environment.apiBaseUrl}/subjects/${SUBJECT_ID}`);
    expect(req.request.body).toEqual({
      name: 'Física',
      code: 'FIS.BAC',
      is_specialty: false,
      report_card_order: 1,
    });
    req.flush({ ...scopedSubject, code: 'FIS.BAC' });
  });
});