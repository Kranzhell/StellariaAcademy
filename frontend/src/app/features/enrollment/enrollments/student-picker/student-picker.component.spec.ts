import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { StudentResponse } from '@features/directory/directory.types';
import { Page } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { StudentPickerComponent } from './student-picker.component';

@Component({
  imports: [ReactiveFormsModule, StudentPickerComponent],
  template: `<stl-student-picker [formControl]="control" [required]="true" />`,
})
class HostComponent {
  readonly control = new FormControl('', { nonNullable: true });
}

const API = environment.apiBaseUrl;
const STUDENT_ID = '00000000-0000-0000-0000-0000000000d1';
const OTHER_ID = '00000000-0000-0000-0000-0000000000d2';

const student = (id = STUDENT_ID, overrides: Partial<StudentResponse> = {}): StudentResponse => ({
  id,
  person_id: '00000000-0000-0000-0000-000000000010',
  student_code: 'EST-0001',
  admission_date: '2026-01-15',
  exit_date: null,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ada',
    last_names: 'Lovelace',
    document_type: 'V',
    document_number: '14820310',
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
  current_course: null,
  primary_guardian: null,
  ...overrides,
});

function pageOf<T>(items: T[]): Page<T> {
  return { items, page: 1, page_size: 10, total_pages: 1, total_items: items.length };
}

const delay = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

describe('StudentPickerComponent', () => {
  let fixture: ComponentFixture<HostComponent>;
  let host: HostComponent;
  let http: HttpTestingController;
  let input: HTMLInputElement;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [HostComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(HostComponent);
    host = fixture.componentInstance;
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    input = fixture.debugElement.query(By.css('input[role="combobox"]')).nativeElement;
  }

  async function type(query: string): Promise<void> {
    input.value = query;
    input.dispatchEvent(new Event('input'));
    await delay(400);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('debounces GET /students?q= and never queries /people/search', async () => {
    await createComponent();

    input.value = 'love';
    input.dispatchEvent(new Event('input'));
    await delay(100);
    expect(http.match((request) => request.url === `${API}/students`)).toHaveLength(0);

    await delay(320);
    fixture.detectChanges();
    const request = http.expectOne(
      (candidate) =>
        candidate.url === `${API}/students` && candidate.params.get('q') === 'love',
    );
    expect(request.request.method).toBe('GET');
    expect(request.request.params.get('page')).toBe('1');
    expect(request.request.params.get('page_size')).toBe('10');
    request.flush(pageOf([student()]));
    fixture.detectChanges();

    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('EST-0001');
    expect(text).toContain('Lovelace, Ada');
    expect(text).toContain('14820310');
    expect(http.match((candidate) => candidate.url.includes('/people/search'))).toHaveLength(0);
  });

  it('renders an accessible combobox with a keyboard-navigable listbox', async () => {
    await createComponent();
    await type('love');
    http
      .expectOne((request) => request.url === `${API}/students`)
      .flush(pageOf([student(), student(OTHER_ID, { student_code: 'EST-0002' })]));
    fixture.detectChanges();

    expect(input.getAttribute('aria-label')).toBe('Estudiante');
    expect(input.getAttribute('aria-expanded')).toBe('true');
    expect(input.getAttribute('aria-controls')).toBe('student-picker-listbox');
    const listbox = fixture.debugElement.query(By.css('[role="listbox"]'));
    expect(listbox).not.toBeNull();
    const options = fixture.debugElement.queryAll(By.css('[role="option"]'));
    expect(options).toHaveLength(2);
    expect(options[0].nativeElement.getAttribute('aria-selected')).toBe('true');
    expect(input.getAttribute('aria-activedescendant')).toBe('student-picker-option-0');

    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    fixture.detectChanges();
    expect(input.getAttribute('aria-activedescendant')).toBe('student-picker-option-1');

    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    fixture.detectChanges();
    expect(host.control.value).toBe(OTHER_ID);
    expect(input.value).toContain('EST-0002');
    expect(fixture.debugElement.query(By.css('[role="listbox"]'))).toBeNull();
  });

  it('shows students without code or document and closes on Escape', async () => {
    await createComponent();
    await type('nina');
    http.expectOne((request) => request.url === `${API}/students`).flush(
      pageOf([
        student(OTHER_ID, {
          student_code: null,
          person: {
            ...student().person,
            first_names: 'Niña',
            last_names: 'Pérez',
            document_type: null,
            document_number: null,
          },
        }),
      ]),
    );
    fixture.detectChanges();

    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('sin código');
    expect(text).toContain('Pérez, Niña');
    expect(text).toContain('sin documento');

    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[role="listbox"]'))).toBeNull();
  });

  it('shows an actionable LAN error with a retry button', async () => {
    await createComponent();
    await type('love');
    http.expectOne((request) => request.url === `${API}/students`).flush(
      { error: 'lan_error', description: 'No hay conexión con la red local.' },
      { status: 500, statusText: 'Server Error' },
    );
    fixture.detectChanges();

    const error = fixture.debugElement.query(By.css('[data-testid="picker-error"]'));
    expect(error).not.toBeNull();
    expect(error.nativeElement.textContent).toContain('No hay conexión con la red local.');
    expect(error.nativeElement.textContent).toContain('Reintentar');

    error.nativeElement.querySelector('button').click();
    http.expectOne((request) => request.url === `${API}/students`).flush(pageOf([student()]));
    fixture.detectChanges();
    expect(fixture.debugElement.queryAll(By.css('[role="option"]'))).toHaveLength(1);
  });

  it('shows a guidance message when there are no matches', async () => {
    await createComponent();
    await type('zzz');
    http.expectOne((request) => request.url === `${API}/students`).flush(pageOf([]));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Escribe más para afinar la búsqueda');
  });
});
