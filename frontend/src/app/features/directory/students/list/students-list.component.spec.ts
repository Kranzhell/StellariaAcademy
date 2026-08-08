import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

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

const emptyPage: Page<StudentResponse> = { items: [], next_cursor: null };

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
    fixture = TestBed.createComponent(StudentsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/students`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush(emptyPage);
  });

  it('renders one card per student', async () => {
    await createComponent();
    initialRequest.flush({
      items: [student('00000000-0000-0000-0000-000000000001', 'Lovelace')],
      next_cursor: null,
    });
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
});