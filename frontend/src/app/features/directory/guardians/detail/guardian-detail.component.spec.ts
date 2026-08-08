import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GuardianResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { GuardianDetailComponent } from './guardian-detail.component';

const guardian: GuardianResponse = {
  id: '00000000-0000-0000-0000-000000000040',
  person_id: '00000000-0000-0000-0000-000000000010',
  occupation: 'Ingeniera',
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
};

describe('GuardianDetailComponent', () => {
  let fixture: ComponentFixture<GuardianDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [GuardianDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function render(id: string): void {
    fixture = TestBed.createComponent(GuardianDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the guardian by id on init', () => {
    render(guardian.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(guardian);
  });

  it('renders the guardian fields including the occupation', () => {
    render(guardian.id);
    http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`).flush(guardian);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ana Lovelace');
    expect(text).toContain('Ingeniera');
  });
});