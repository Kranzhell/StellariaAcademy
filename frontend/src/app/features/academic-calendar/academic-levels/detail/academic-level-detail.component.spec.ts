import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { AcademicLevelDetailComponent } from './academic-level-detail.component';
import { environment } from '@env/environment';
import { AcademicLevelResponse } from '@features/academic-calendar/academic-calendar.types';

const levelFixture: AcademicLevelResponse = {
  id: '00000000-0000-0000-0000-000000000020',
  level_number: 1,
  name: '1° grado',
  stage: 'primary',
  default_grading_scale: 'qualitative_letters_a_e',
  stage_order: 2,
  is_active: true,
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

    expect(fixture.nativeElement.textContent).toContain('1° grado');
    expect(fixture.nativeElement.textContent).toContain('Nivel 1');
    expect(fixture.nativeElement.textContent).toContain('Primaria');
    expect(fixture.nativeElement.textContent).toContain('Letras A–E');
  });
});
