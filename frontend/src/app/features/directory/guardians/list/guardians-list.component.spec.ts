import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GuardianResponse, Page } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { GuardiansListComponent } from './guardians-list.component';

const guardian = (id: string, occupation: string | null): GuardianResponse => ({
  id,
  person_id: '00000000-0000-0000-0000-000000000010',
  occupation,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ana',
    last_names: 'Lovelace',
    document_type: null,
    document_number: null,
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
});

const emptyPage: Page<GuardianResponse> = { items: [], next_cursor: null };

describe('GuardiansListComponent', () => {
  let fixture: ComponentFixture<GuardiansListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [GuardiansListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(GuardiansListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/guardians`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush(emptyPage);
  });

  it('renders one card per guardian', async () => {
    await createComponent();
    initialRequest.flush({
      items: [guardian('00000000-0000-0000-0000-000000000001', 'Madre')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/guardians/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Ana Lovelace');
  });

  it('shows the empty state when no guardians are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });
});