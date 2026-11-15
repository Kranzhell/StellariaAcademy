import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, StudentResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { StudentsListComponent } from './students-list.component';

const student = (id: string, last: string): StudentResponse => ({
  id,
  person_id: '00000000-0000-0000-0000-000000000010',
  student_code: `EST-${id.slice(0, 4)}`,
  admission_date: '2026-01-15',
  exit_date: null,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ada',
    last_names: last,
    document_type: null,
    document_number: null,
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
});

function pageOf(
  items: StudentResponse[],
  page = 1,
  totalPages = 1,
): Page<StudentResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

describe('StudentsListComponent', () => {
  let fixture: ComponentFixture<StudentsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [StudentsListComponent],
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
    fixture = TestBed.createComponent(StudentsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(
      `${environment.apiBaseUrl}/students?page=1&page_size=25`,
    );
  }

  afterEach(() => http.verify());

  it('fetches the first page on init', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush(emptyPage);
  });

  it('renders one card per student', async () => {
    await createComponent();
    initialRequest.flush(pageOf([student('00000000-0000-0000-0000-000000000001', 'Lovelace')]));
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/students/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Lovelace');
  });

  it('shows the empty state when no students are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  describe('create student modal', () => {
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

    it('opens the dialog when the create button is clicked', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).not.toBeNull();
    });

    it('POSTs the combined person + student payload and prepends the result', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ada',
        last_names: 'Lovelace',
        student_code: 'EST-002',
        admission_date: '2026-09-01',
      });

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/students`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        person: {
          first_names: 'Ada',
          last_names: 'Lovelace',
          document_type: 'V',
          gender: 'female',
        },
        student_code: 'EST-002',
        admission_date: '2026-09-01',
      });
      req.flush(student('00000000-0000-0000-0000-000000000999', 'Lovelace'));
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).toBeNull();
      const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/students/"]'));
      expect(cards[0].nativeElement.textContent).toContain('Lovelace');
    });

    it('surfaces the server error message inside the dialog when the POST fails', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ada',
        last_names: 'Lovelace',
        student_code: 'EST-002',
      });

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/students`);
      req.flush(
        { error: 'student_code_taken', message: 'EST-002 is already taken' },
        { status: 409, statusText: 'Conflict' },
      );
      fixture.detectChanges();

      const alert = fixture.debugElement.query(By.css('dialog [role="alert"]'));
      expect(alert?.nativeElement.textContent).toContain('EST-002 is already taken');
      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).not.toBeNull();
    });

    it('blocks advancement at step 0 when required fields are empty', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      expect(component['currentStep']()).toBe(0);
      expect(component['createForm'].controls.first_names.touched).toBe(true);
    });

    it('Atrás is disabled on step 0', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const prev = fixture.debugElement.query(By.css('[data-testid="wizard-prev"]')).nativeElement as HTMLButtonElement;
      expect(prev.disabled).toBe(true);
    });
  });
});