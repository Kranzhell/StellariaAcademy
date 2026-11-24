import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { AcademicLevelDetailComponent } from './academic-level-detail.component';
import { environment } from '@env/environment';
import { AcademicLevelResponse } from '@features/academic-calendar/academic-calendar.types';

const levelFixture: AcademicLevelResponse = {
  id: '00000000-0000-0000-0000-000000000020',
  level_number: 1,
  name: '1.er Grado',
  stage: 'primary',
  grading_regime: 'qualitative_primary',
  stage_order: 2,
  is_active: true,
};

const inactivePrimaryFixture: AcademicLevelResponse = {
  id: '00000000-0000-0000-0000-000000000021',
  level_number: 5,
  name: '5.to Grado',
  stage: 'primary',
  grading_regime: 'qualitative_primary',
  stage_order: 2,
  is_active: false,
};

describe('AcademicLevelDetailComponent', () => {
  let fixture: ComponentFixture<AcademicLevelDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [AcademicLevelDetailComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  function renderWithId(id: string): void {
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(AcademicLevelDetailComponent);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches and renders the academic level', () => {
    renderWithId(levelFixture.id);

    const req = http.expectOne(`${environment.apiBaseUrl}/academic-levels/${levelFixture.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(levelFixture);
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('1.er Grado');
    expect(fixture.nativeElement.textContent).toContain('Nivel 1');
    expect(fixture.nativeElement.textContent).toContain('Primaria');
    expect(fixture.nativeElement.textContent).toContain('Cualitativo E/B/R/A');
    expect(fixture.nativeElement.textContent).toContain('Habilitado');
  });

  it('toggles is_active through PATCH /academic-levels/{id}', () => {
    renderWithId(levelFixture.id);
    http
      .expectOne(`${environment.apiBaseUrl}/academic-levels/${levelFixture.id}`)
      .flush(levelFixture);
    fixture.detectChanges();

    const toggle = fixture.debugElement.query(By.css('[data-testid="toggle-level"]'));
    expect(toggle).not.toBeNull();
    (toggle.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/academic-levels/${levelFixture.id}`,
    );
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({ is_active: false });
    patch.flush({ ...levelFixture, is_active: false });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Deshabilitado');
  });

  it('shows the disabled badge and keeps the toggle for inactive levels', () => {
    renderWithId(inactivePrimaryFixture.id);
    http
      .expectOne(`${environment.apiBaseUrl}/academic-levels/${inactivePrimaryFixture.id}`)
      .flush(inactivePrimaryFixture);
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Deshabilitado');
    expect(fixture.debugElement.query(By.css('[data-testid="toggle-level"]'))).not.toBeNull();
  });
});
