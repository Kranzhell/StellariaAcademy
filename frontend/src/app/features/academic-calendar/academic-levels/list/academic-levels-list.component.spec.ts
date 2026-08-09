import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { AcademicLevelsListComponent } from './academic-levels-list.component';
import { environment } from '@env/environment';
import { AcademicLevelResponse } from '@features/academic-calendar/academic-calendar.types';

const preschoolLevel: AcademicLevelResponse = {
  id: '11111111-0000-0000-0000-000000000001',
  level_number: 1,
  name: 'Preescolar I',
  stage: 'preschool',
  default_grading_scale: 'qualitative_letters_a_e',
  stage_order: 1,
  is_active: true,
};

const primaryLevel: AcademicLevelResponse = {
  id: '11111111-0000-0000-0000-000000000002',
  level_number: 1,
  name: '1° grado',
  stage: 'primary',
  default_grading_scale: 'qualitative_letters_a_e',
  stage_order: 2,
  is_active: true,
};

const highSchoolLevel: AcademicLevelResponse = {
  id: '11111111-0000-0000-0000-000000000003',
  level_number: 1,
  name: '1° año',
  stage: 'high_school',
  default_grading_scale: 'quantitative_1_20',
  stage_order: 3,
  is_active: true,
};

describe('AcademicLevelsListComponent', () => {
  let fixture: ComponentFixture<AcademicLevelsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [AcademicLevelsListComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(AcademicLevelsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/academic-levels`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('cursor')).toBe(false);
    initialRequest.flush({ items: [], next_cursor: null });
  });

  it('shows an empty state when no academic levels are returned', async () => {
    await createComponent();
    initialRequest.flush({ items: [], next_cursor: null });
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('groups levels by stage in pedagogical order (Preschool → Primaria → Bachillerato)', async () => {
    await createComponent();
    initialRequest.flush({
      items: [highSchoolLevel, preschoolLevel, primaryLevel],
      next_cursor: null,
    });
    fixture.detectChanges();

    const headers = fixture.debugElement.queryAll(By.css('section h2'));
    expect(headers.length).toBe(3);
    expect(headers[0].nativeElement.textContent).toContain('Preescolar');
    expect(headers[1].nativeElement.textContent).toContain('Primaria');
    expect(headers[2].nativeElement.textContent).toContain('Bachillerato');
  });

  it('shows a friendly grading-scale label instead of the raw enum', async () => {
    await createComponent();
    initialRequest.flush({
      items: [highSchoolLevel, preschoolLevel],
      next_cursor: null,
    });
    fixture.detectChanges();

    const html = fixture.nativeElement.textContent as string;
    expect(html).toContain('Numérica 1–20');
    expect(html).toContain('Letras A–E');
    expect(html).not.toContain('quantitative_1_20');
    expect(html).not.toContain('qualitative_letters_a_e');
  });

  it('does not render a creation form', async () => {
    await createComponent();
    initialRequest.flush({ items: [preschoolLevel], next_cursor: null });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('form'))).toBeNull();
    expect(fixture.debugElement.query(By.css('details'))).toBeNull();
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({ items: [primaryLevel], next_cursor: 'opaque-token' });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).not.toBeNull();
  });
});
