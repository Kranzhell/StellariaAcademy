import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SchoolYearDetailComponent } from './school-year-detail.component';
import { environment } from '@env/environment';
import {
  AcademicTermResponse,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';

const schoolYearFixture: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  code: '2025-2026',
  name: 'Año Escolar 2025-2026',
  start_date: '2025-09-01',
  end_date: '2026-07-31',
  status: 'planned',
  term_count: 3,
  open_terms: 1,
};

const termFixture: AcademicTermResponse = {
  id: '00000000-0000-0000-0000-000000000010',
  school_year_id: schoolYearFixture.id,
  term_number: 1,
  name: 'Primer Lapso',
  start_date: '2025-09-01',
  end_date: '2025-12-15',
  is_open: true,
  force_open: false,
};

describe('SchoolYearDetailComponent', () => {
  let fixture: ComponentFixture<SchoolYearDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    // JSDOM no implementa showModal/close en HTMLDialogElement.prototype.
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
    await TestBed.configureTestingModule({
      imports: [SchoolYearDetailComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  function renderWithId(id: string, role: 'director' | 'administrative' = 'director'): void {
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: role === 'director' ? 'director@example.com' : 'admin@example.com',
      role,
    });
    fixture = TestBed.createComponent(SchoolYearDetailComponent);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  function flushInitialLoad(
    year: SchoolYearResponse = schoolYearFixture,
    terms: AcademicTermResponse[] = [termFixture],
  ): void {
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`)
      .flush(year);
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`)
      .flush(terms);
    fixture.detectChanges();
  }

  it('fetches the school year and its terms on init', () => {
    renderWithId(schoolYearFixture.id);

    const schoolYearReq = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
    );
    expect(schoolYearReq.request.method).toBe('GET');
    schoolYearReq.flush(schoolYearFixture);

    const termsReq = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`,
    );
    expect(termsReq.request.method).toBe('GET');
    termsReq.flush([termFixture]);

    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Año Escolar 2025-2026');
    expect(fixture.nativeElement.textContent).toContain('Primer Lapso');
  });

  it('shows the status label of the school year', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();
    expect(fixture.nativeElement.textContent).toContain('Planificado');
  });

  it('shows empty state when no terms', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad(schoolYearFixture, []);
    expect(fixture.nativeElement.textContent).toContain('No hay lapsos registrados');
  });

  it('asks for confirmation before activating a planned year', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    const activate = fixture.debugElement.query(By.css('[data-testid="activate-year"]'));
    expect(activate).not.toBeNull();
    (activate.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    // Sin confirmar no se dispara ninguna petición.
    http.expectNone(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`);
    expect(fixture.nativeElement.textContent).toContain('Solo puede haber un año vigente');

    const confirm = fixture.debugElement.query(By.css('[data-testid="confirm-neutral"]'));
    expect(confirm).not.toBeNull();
    (confirm.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
    );
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({ status: 'active' });
    patch.flush({ ...schoolYearFixture, status: 'active' });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Vigente');
    expect(fixture.debugElement.query(By.css('stl-confirm-dialog dialog[open]'))).toBeNull();
  });

  it('consulta el impacto real y explica la resolución antes de cerrar', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad({ ...schoolYearFixture, status: 'active' });

    const close = fixture.debugElement.query(By.css('[data-testid="close-year"]'));
    expect(close).not.toBeNull();
    (close.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const impactRequest = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/close-impact`,
    );
    expect(impactRequest.request.method).toBe('GET');
    let confirm = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
    expect((confirm.nativeElement as HTMLButtonElement).disabled).toBe(true);

    impactRequest.flush({
      open_terms: 2,
      draft_evaluations: 1,
      primary_without_integral: 1,
      total_unresolved: 1,
      unresolved_enrollments: [
        {
          enrollment_id: '00000000-0000-0000-0000-000000000099',
          student_name: 'Sin Notas, Estudiante',
          reason: 'missing_term_results',
        },
      ],
      projected: { promoted: 3, repeating: 1, graduated: 0, unresolved: 1 },
    });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('se resolverán las matrículas activas');
    expect(
      fixture.debugElement.query(By.css('[data-testid="year-close-impact-summary"]')),
    ).not.toBeNull();
    expect(fixture.nativeElement.textContent).toContain('Sin Notas, Estudiante');
    confirm = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
    expect((confirm.nativeElement as HTMLButtonElement).disabled).toBe(false);
    (confirm.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
    );
    expect(patch.request.body).toEqual({ status: 'closed' });
    patch.flush({ ...schoolYearFixture, status: 'closed' });
    fixture.detectChanges();

    // Al cerrar, el backend cierra los lapsos abiertos: el componente recarga.
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`)
      .flush([{ ...termFixture, is_open: false, force_open: false }]);
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Cerrado');
  });

  it('bloquea el cierre y ofrece reintentar si falla el impacto', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad({ ...schoolYearFixture, status: 'active' });

    (fixture.debugElement.query(By.css('[data-testid="close-year"]')).nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/close-impact`)
      .flush('No se pudo calcular el impacto del cierre.', { status: 500, statusText: 'Error' });
    fixture.detectChanges();

    const confirm = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
    expect((confirm.nativeElement as HTMLButtonElement).disabled).toBe(true);
    expect(fixture.debugElement.query(By.css('[data-testid="retry-year-impact"]'))).not.toBeNull();

    const retry = fixture.debugElement.query(By.css('[data-testid="retry-year-impact"]'));
    (retry.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/close-impact`)
      .flush({
        open_terms: 0,
        draft_evaluations: 0,
        primary_without_integral: 0,
        total_unresolved: 0,
        unresolved_enrollments: [],
        projected: { promoted: 1, repeating: 0, graduated: 0, unresolved: 0 },
      });
    fixture.detectChanges();
    expect(
      (fixture.debugElement.query(By.css('[data-testid="confirm-danger"]')).nativeElement as HTMLButtonElement).disabled,
    ).toBe(false);
  });

  it('PATCHes /school-years/{id} when saving dates', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    const startInput = fixture.debugElement.query(By.css('#sy-start')).nativeElement as HTMLInputElement;
    const endInput = fixture.debugElement.query(By.css('#sy-end')).nativeElement as HTMLInputElement;
    startInput.value = '15/09/2025';
    startInput.dispatchEvent(new Event('input', { bubbles: true }));
    endInput.value = '30/06/2026';
    endInput.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();

    const saveBtn = fixture.debugElement.query(By.css('[data-testid="save-school-year"]'));
    expect(saveBtn).not.toBeNull();
    (saveBtn.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`);
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({
      start_date: '2025-09-15',
      end_date: '2026-06-30',
    });
    patch.flush({ ...schoolYearFixture, start_date: '2025-09-15', end_date: '2026-06-30' });
  });

  it('PATCHes the term when saving dates for a lapse', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    const termDateInputs = fixture.debugElement.queryAll(
      By.css('li stl-date-input input'),
    );
    expect(termDateInputs.length).toBe(2);
    const termStart = termDateInputs[0].nativeElement as HTMLInputElement;
    const termEnd = termDateInputs[1].nativeElement as HTMLInputElement;

    termStart.value = '15/09/2025';
    termStart.dispatchEvent(new Event('input', { bubbles: true }));
    termEnd.value = '20/12/2025';
    termEnd.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();

    const saveBtn = fixture.debugElement.query(By.css('[data-testid="save-term-1"]'));
    expect(saveBtn).not.toBeNull();
    (saveBtn.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms/${termFixture.id}`,
    );
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({
      start_date: '2025-09-15',
      end_date: '2025-12-20',
    });
    patch.flush({ ...termFixture, start_date: '2025-09-15', end_date: '2025-12-20' });
  });

  describe('apertura/cierre de lapsos con impacto real', () => {
    const patchUrl = `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms/${termFixture.id}`;
    const impactUrl = `${patchUrl}/close-impact`;
    const impact = {
      draft_evaluations: 2,
      primary_subjects_to_consolidate: 14,
      enrollments_without_result: 3,
    };

    function clickToggle(): void {
      const toggle = fixture.debugElement.query(By.css('[data-testid="toggle-term-1"]'));
      expect(toggle).not.toBeNull();
      (toggle.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();
    }

    function termDialog(): HTMLElement {
      const node = fixture.debugElement.query(
        By.css('.term-close-dialog-host dialog[open]'),
      );
      expect(node).not.toBeNull();
      return node.nativeElement as HTMLElement;
    }

    it('pide close-impact antes de cerrar, muestra las cifras reales y solo entonces hace PATCH', () => {
      renderWithId(schoolYearFixture.id);
      flushInitialLoad();

      clickToggle();

      const impactReq = http.expectOne(impactUrl);
      expect(impactReq.request.method).toBe('GET');
      // Sin respuesta de impacto: ni diálogo ni escritura.
      http.expectNone(patchUrl);
      expect(fixture.debugElement.query(By.css('.term-close-dialog-host dialog[open]'))).toBeNull();

      impactReq.flush(impact);
      fixture.detectChanges();

      const text = fixture.nativeElement.textContent as string;
      expect(termDialog()).not.toBeNull();
      expect(text).toContain('Cerrar Lapso 1');
      expect(text).toContain('se bloqueará la edición de notas');
      expect(text).toContain('Evaluaciones en borrador: 2');
      expect(text).toContain('Materias de Primaria a consolidar automáticamente: 14');
      expect(text).toContain('Matrículas sin resultado registrado: 3');
      expect(fixture.debugElement.query(By.css('[data-testid="close-impact-summary"]'))).not.toBeNull();

      http.expectNone(patchUrl);
      const confirm = fixture.debugElement.query(
        By.css('.term-close-dialog-host [data-testid="confirm-danger"]'),
      );
      expect(confirm).not.toBeNull();
      (confirm.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();

      const patch = http.expectOne(patchUrl);
      expect(patch.request.method).toBe('PATCH');
      expect(patch.request.body).toEqual({ is_open: false });
      patch.flush({ ...termFixture, is_open: false });
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('.term-close-dialog-host dialog[open]'))).toBeNull();
      expect(fixture.nativeElement.textContent).toContain('Primer Lapso cerrado.');
    });

    it('no cierra ante un fallo de red (status 0) y el Reintentar vuelve a pedir el impacto', () => {
      renderWithId(schoolYearFixture.id);
      flushInitialLoad();

      clickToggle();
      http.expectOne(impactUrl).flush(
        { error: 'network', description: 'Servidor no disponible' },
        { status: 0, statusText: 'Unknown Error' },
      );
      fixture.detectChanges();

      http.expectNone(patchUrl);
      expect(fixture.debugElement.query(By.css('.term-close-dialog-host dialog[open]'))).toBeNull();
      const error = fixture.debugElement.query(By.css('[data-testid="impact-error"]'));
      expect(error).not.toBeNull();
      expect((error.nativeElement as HTMLElement).getAttribute('role')).toBe('alert');
      const errorText = fixture.nativeElement.textContent as string;
      expect(errorText).toContain('El lapso sigue abierto');
      expect(errorText).toContain('conexión a la red');

      const retry = fixture.debugElement.query(By.css('[data-testid="retry-impact"]'));
      expect(retry).not.toBeNull();
      (retry.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();

      http.expectOne(impactUrl).flush({ ...impact, draft_evaluations: 1 });
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('[data-testid="impact-error"]'))).toBeNull();
      expect(termDialog()).not.toBeNull();
      expect(fixture.nativeElement.textContent).toContain('Evaluaciones en borrador: 1');

      const confirm = fixture.debugElement.query(
        By.css('.term-close-dialog-host [data-testid="confirm-danger"]'),
      );
      (confirm!.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();
      const patch = http.expectOne(patchUrl);
      expect(patch.request.body).toEqual({ is_open: false });
      patch.flush({ ...termFixture, is_open: false });
      fixture.detectChanges();
    });

    it('reabre con confirmación directa, sin pedir close-impact', () => {
      renderWithId(schoolYearFixture.id);
      flushInitialLoad(schoolYearFixture, [{ ...termFixture, is_open: false }]);

      clickToggle();

      http.expectNone(impactUrl);
      http.expectNone(patchUrl);
      expect(termDialog()).not.toBeNull();
      expect(fixture.nativeElement.textContent).toContain(
        'Se habilitará de nuevo la escritura de notas y resultados del lapso.',
      );
      expect(fixture.debugElement.query(By.css('[data-testid="close-impact-summary"]'))).toBeNull();

      const confirm = fixture.debugElement.query(
        By.css('.term-close-dialog-host [data-testid="confirm-neutral"]'),
      );
      expect(confirm).not.toBeNull();
      (confirm.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();

      const patch = http.expectOne(patchUrl);
      expect(patch.request.body).toEqual({ is_open: true });
      patch.flush({ ...termFixture, is_open: true });
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('.term-close-dialog-host dialog[open]'))).toBeNull();
      expect(fixture.nativeElement.textContent).toContain('Primer Lapso abierto.');
    });

    it('mantiene el diálogo abierto con mensaje accionable si el PATCH de cierre falla en LAN', () => {
      renderWithId(schoolYearFixture.id);
      flushInitialLoad();

      clickToggle();
      http.expectOne(impactUrl).flush(impact);
      fixture.detectChanges();

      const confirm = fixture.debugElement.query(
        By.css('.term-close-dialog-host [data-testid="confirm-danger"]'),
      );
      (confirm!.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();
      http.expectOne(patchUrl).flush(
        { error: 'network', description: 'Servidor no disponible' },
        { status: 0, statusText: 'Unknown Error' },
      );
      fixture.detectChanges();

      const error = fixture.debugElement.query(By.css('[data-testid="confirm-error"]'));
      expect(error).not.toBeNull();
      expect((error.nativeElement as HTMLElement).textContent).toContain('conexión a la red');
      expect(termDialog()).not.toBeNull();
    });
  });

  it('does not fire the transition when the confirmation is cancelled', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    (fixture.debugElement.query(By.css('[data-testid="activate-year"]'))
      .nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const cancel = fixture.debugElement
      .queryAll(By.css('stl-confirm-dialog button'))
      .find((button) => button.nativeElement.textContent.includes('Cancelar'));
    expect(cancel).toBeDefined();
    (cancel!.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    http.expectNone(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`);
    expect(fixture.debugElement.query(By.css('stl-confirm-dialog dialog[open]'))).toBeNull();
    expect(fixture.nativeElement.textContent).toContain('Planificado');
  });

  it('shows the backend error inside the confirmation dialog and keeps it open', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    (fixture.debugElement.query(By.css('[data-testid="activate-year"]'))
      .nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    (fixture.debugElement.query(By.css('[data-testid="confirm-neutral"]'))
      .nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
    );
    patch.flush(
      { error: 'school_year_active_exists', description: 'There is already an active year' },
      { status: 409, statusText: 'Conflict' },
    );
    fixture.detectChanges();

    const error = fixture.debugElement.query(By.css('[data-testid="confirm-error"]'));
    expect(error).not.toBeNull();
    expect(error.nativeElement.textContent).toContain('already an active year');
    expect(fixture.debugElement.query(By.css('stl-confirm-dialog dialog[open]'))).not.toBeNull();
  });

  it('toggles force_open on a term through PATCH', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    const toggle = fixture.debugElement.query(By.css('[data-testid="toggle-force-open-1"]'));
    expect(toggle).not.toBeNull();
    (toggle.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const patch = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms/${termFixture.id}`,
    );
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body).toEqual({ force_open: true });
    patch.flush({ ...termFixture, force_open: true });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Carga extraordinaria');
  });

  it('shows a retry action when the terms request fails', () => {
    renderWithId(schoolYearFixture.id);
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`)
      .flush(schoolYearFixture);
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`)
      .flush(
        { error: 'internal_error', description: 'boom' },
        { status: 500, statusText: 'Server Error' },
      );
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="terms-error"]'))).not.toBeNull();

    (fixture.debugElement.query(By.css('[data-testid="terms-error"] button'))
      .nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`)
      .flush([termFixture]);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="terms-error"]'))).toBeNull();
    expect(fixture.nativeElement.textContent).toContain('Primer Lapso');
  });

  it('locks date edition once the year left planned', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad({ ...schoolYearFixture, status: 'active' });

    const saveBtn = fixture.debugElement.query(
      By.css('[data-testid="save-school-year"]'),
    ).nativeElement as HTMLButtonElement;
    expect(saveBtn.disabled).toBe(true);
  });

  it('muestra «Consolidar cierre anual» solo a AnnualResultManage', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();
    expect(fixture.debugElement.query(By.css('[data-testid="consolidate-annual"]'))).not.toBeNull();

    fixture.destroy();
    renderWithId(schoolYearFixture.id, 'administrative');
    flushInitialLoad();
    expect(fixture.debugElement.query(By.css('[data-testid="consolidate-annual"]'))).toBeNull();
  });

  it('consolida el cierre anual y muestra calculated / skipped', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();
    (fixture.debugElement.query(By.css('[data-testid="consolidate-annual"]'))
      .nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const confirm = fixture.debugElement.query(
      By.css('[data-testid="annual-consolidation-dialog"] [data-testid="confirm-neutral"]'),
    );
    expect(confirm).not.toBeNull();
    (confirm.nativeElement as HTMLButtonElement).click();
    const req = http.expectOne(
      `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/annual-results/calculate`,
    );
    expect(req.request.method).toBe('POST');
    req.flush({ calculated: 3, skipped: 1 });
    fixture.detectChanges();

    const result = fixture.debugElement.query(
      By.css('[data-testid="annual-consolidation-result"]'),
    );
    expect(result).not.toBeNull();
    expect(result.nativeElement.textContent).toContain('3');
    expect(result.nativeElement.textContent).toContain('1');
  });

  it('informa de red local cuando la consolidación anual falla sin conexión', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();
    (fixture.debugElement.query(By.css('[data-testid="consolidate-annual"]'))
      .nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    const confirm = fixture.debugElement.query(
      By.css('[data-testid="annual-consolidation-dialog"] [data-testid="confirm-neutral"]'),
    );
    (confirm.nativeElement as HTMLButtonElement).click();
    http
      .expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/annual-results/calculate`,
      )
      .flush({}, { status: 0, statusText: 'Unknown Error' });
    fixture.detectChanges();

    const error = fixture.debugElement.query(
      By.css('[data-testid="annual-consolidation-dialog"] [data-testid="confirm-error"]'),
    );
    expect(error).not.toBeNull();
    expect(error.nativeElement.textContent).toContain('red local');
  });

  it('ofrece clonar la estructura solo en años planificados con AcademicCalendarManage', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    expect(fixture.debugElement.query(By.css('[data-testid="clone-structure"]'))).not.toBeNull();
  });

  it('oculta la clonación para un rol sin AcademicCalendarManage', () => {
    renderWithId(schoolYearFixture.id, 'administrative');
    flushInitialLoad();

    expect(fixture.debugElement.query(By.css('[data-testid="clone-structure"]'))).toBeNull();
  });

  it('abre el modal de clonación y carga los años escolares', () => {
    renderWithId(schoolYearFixture.id);
    flushInitialLoad();

    (fixture.debugElement.query(By.css('[data-testid="clone-structure"]'))
      .nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const list = http.expectOne(
      (request) =>
        request.method === 'GET' &&
        request.url === `${environment.apiBaseUrl}/school-years` &&
        request.params.get('page') === '1',
    );
    list.flush({
      items: [schoolYearFixture],
      page: 1,
      page_size: 25,
      total_pages: 1,
      total_items: 1,
    });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Elige un año origen para ver');
  });
});
