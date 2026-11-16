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
  name: '1.er Nivel',
  stage: 'preschool',
  grading_regime: 'descriptive',
  stage_order: 1,
  is_active: true,
};

const primaryLevel: AcademicLevelResponse = {
  id: '11111111-0000-0000-0000-000000000002',
  level_number: 1,
  name: '1.er Grado',
  stage: 'primary',
  grading_regime: 'qualitative_primary',
  stage_order: 2,
  is_active: true,
};

const highSchoolLevel: AcademicLevelResponse = {
  id: '11111111-0000-0000-0000-000000000003',
  level_number: 1,
  name: '1.er Año',
  stage: 'high_school',
  grading_regime: 'quantitative_1_20',
  stage_order: 3,
  is_active: false,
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

  it('fetches the level catalog on init', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush([]);
  });

  it('shows an empty state when no academic levels are returned', async () => {
    await createComponent();
    initialRequest.flush([]);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('groups levels by stage in pedagogical order (Preschool → Primaria → Bachillerato)', async () => {
    await createComponent();
    initialRequest.flush([highSchoolLevel, preschoolLevel, primaryLevel]);
    fixture.detectChanges();

    const headers = fixture.debugElement.queryAll(By.css('section h2'));
    expect(headers.length).toBe(3);
    expect(headers[0].nativeElement.textContent).toContain('Preescolar');
    expect(headers[1].nativeElement.textContent).toContain('Primaria');
    expect(headers[2].nativeElement.textContent).toContain('Bachillerato');
  });

  it('shows a friendly grading-regime label instead of the raw enum', async () => {
    await createComponent();
    initialRequest.flush([highSchoolLevel, preschoolLevel]);
    fixture.detectChanges();

    const html = fixture.nativeElement.textContent as string;
    expect(html).toContain('Numérico 1–20');
    expect(html).toContain('Descriptivo');
    expect(html).not.toContain('quantitative_1_20');
    expect(html).not.toContain('descriptive (');
  });

  it('does not render a creation form', async () => {
    await createComponent();
    initialRequest.flush([preschoolLevel]);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('form'))).toBeNull();
    expect(fixture.debugElement.query(By.css('details'))).toBeNull();
  });

  it('toggles is_active through PATCH /academic-levels/{id}', async () => {
    await createComponent();
    initialRequest.flush([preschoolLevel]);
    fixture.detectChanges();

    const toggle = fixture.debugElement.query(By.css('[data-testid="toggle-level"]'));
    expect(toggle).not.toBeNull();
    (toggle.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/academic-levels/${preschoolLevel.id}`,
    );
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({ is_active: false });
    patch.flush({ ...preschoolLevel, is_active: false });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Inactivo');
  });

  it('marks high school as upcoming and hides its toggle', async () => {
    await createComponent();
    initialRequest.flush([highSchoolLevel, preschoolLevel]);
    fixture.detectChanges();

    const html = fixture.nativeElement.textContent as string;
    expect(html).toContain('Próximamente (No habilitado)');
    // Solo el nivel de Preescolar conserva su botón de activación.
    const toggles = fixture.debugElement.queryAll(By.css('[data-testid="toggle-level"]'));
    expect(toggles.length).toBe(1);
  });
});
