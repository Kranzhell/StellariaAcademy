import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { PersonResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { PersonDetailComponent } from './person-detail.component';

const person: PersonResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  first_names: 'Ada',
  last_names: 'Lovelace',
  document_type: 'V',
  document_number: '12345678',
  birth_date: '1815-12-10',
  gender: 'female',
  address: 'Calle 1',
  phone: '+58 412 0000000',
  email: null,
};

describe('PersonDetailComponent', () => {
  let fixture: ComponentFixture<PersonDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [PersonDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function renderWithId(id: string): void {
    fixture = TestBed.createComponent(PersonDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the person by id on init', () => {
    renderWithId(person.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(person);
  });

  it('renders the person fields', () => {
    renderWithId(person.id);
    http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`).flush(person);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ada Lovelace');
    expect(text).toContain('V-12345678');
    expect(text).toContain('Calle 1');
  });

  it('marks the email field as unavailable when the backend returns null', () => {
    renderWithId(person.id);
    http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`).flush(person);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('no disponible');
  });
});