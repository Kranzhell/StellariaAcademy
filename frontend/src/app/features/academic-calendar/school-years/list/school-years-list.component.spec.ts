import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SchoolYearsListComponent } from './school-years-list.component';
import { environment } from '@env/environment';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { OverlayHostService } from '@shared/overlay-host/overlay-host.service';

const schoolYearFixture: SchoolYearResponse & { term_count: number; open_terms: number } = {
  id: '00000000-0000-0000-0000-000000000001',
  code: '2025-2026',
  name: 'Año Escolar 2025-2026',
  start_date: '2025-09-01',
  end_date: '2026-07-31',
  status: 'planned',
  term_count: 3,
  open_terms: 2,
};

function pageOf(
  items: readonly unknown[],
  page = 1,
  totalPages = 1,
): Record<string, unknown> {
  return {
    items,
    page,
    page_size: 12,
    total_pages: totalPages,
    total_items: items.length,
  };
}

describe('SchoolYearsListComponent', () => {
  let fixture: ComponentFixture<SchoolYearsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [SchoolYearsListComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(SchoolYearsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/school-years`,
    );
  }

  /** jsdom no implementa <dialog>.showModal(); lo stubbeamos para los tests. */
  function stubDialog(): void {
    const dialog = fixture.nativeElement.querySelector('dialog') as HTMLDialogElement | null;
    if (dialog && !dialog.showModal) {
      dialog.showModal = () => {
        dialog.setAttribute('open', '');
      };
      dialog.close = () => {
        dialog.removeAttribute('open');
      };
    }
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.get('page')).toBe('1');
    expect(initialRequest.request.params.get('page_size')).toBe('12');
    initialRequest.flush(pageOf([]));
  });

  it('shows an empty state when no school years are returned', async () => {
    await createComponent();
    initialRequest.flush(pageOf([]));
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('renders a dense table row with code, name and link to the detail', async () => {
    await createComponent();
    initialRequest.flush(pageOf([schoolYearFixture]));
    fixture.detectChanges();
    const table = fixture.debugElement.query(By.css('[data-testid="school-years-table"]'));
    expect(table).not.toBeNull();
    const links = table.queryAll(By.css('a[href*="/academic-calendar/school-years/"]'));
    expect(links.length).toBe(1);
    expect(links[0].nativeElement.textContent).toContain('Abrir detalle');
    expect(table.nativeElement.textContent).toContain('2025-2026');
    expect(table.nativeElement.textContent).toContain('sept. 2025');
    // La píldora de secciones ya no se renderiza en este listado.
    expect(fixture.debugElement.query(By.css('stl-section-tabs'))).toBeNull();
  });

  it('shows the status label of the school year', async () => {
    await createComponent();
    initialRequest.flush(pageOf([{ ...schoolYearFixture, status: 'active' }]));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Vigente');
  });

  it('shows open_terms/term_count in the Lapsos column', async () => {
    await createComponent();
    initialRequest.flush(pageOf([schoolYearFixture]));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('2 de 3 abiertos');
  });

  it('shows 0 de 0 for a school year without terms', async () => {
    await createComponent();
    initialRequest.flush(pageOf([{ ...schoolYearFixture, term_count: 0, open_terms: 0 }]));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('0 de 0');
  });

  it('navigates between pages with controls instead of a load-more button', async () => {
    await createComponent();
    initialRequest.flush(pageOf([schoolYearFixture], 1, 2));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).toBeNull();
    const next = fixture.debugElement.query(By.css('[data-testid="next-page"]'));
    expect(next).not.toBeNull();
    expect((next.nativeElement as HTMLButtonElement).disabled).toBe(false);
    (next.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const second = http.expectOne(
      (r) =>
        r.url === `${environment.apiBaseUrl}/school-years` &&
        r.params.get('page') === '2' &&
        r.params.get('page_size') === '12',
    );
    second.flush(pageOf([schoolYearFixture], 2, 2));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Página 2 de 2');
    expect((fixture.nativeElement.querySelector('[data-testid="prev-page"]') as HTMLButtonElement).disabled).toBe(false);
    expect((fixture.nativeElement.querySelector('[data-testid="next-page"]') as HTMLButtonElement).disabled).toBe(true);
  });

  it('disables both page controls on a single page', async () => {
    await createComponent();
    initialRequest.flush(pageOf([schoolYearFixture], 1, 1));
    fixture.detectChanges();
    expect((fixture.nativeElement.querySelector('[data-testid="prev-page"]') as HTMLButtonElement).disabled).toBe(true);
    expect((fixture.nativeElement.querySelector('[data-testid="next-page"]') as HTMLButtonElement).disabled).toBe(true);
  });

  it('adjunta el overlay del calendario al diálogo nativo y lo restaura al cerrar', async () => {
    await createComponent();
    initialRequest.flush(pageOf([]));
    fixture.detectChanges();
    stubDialog();
    const overlayHost = TestBed.inject(OverlayHostService);
    const attach = vi.spyOn(overlayHost, 'attachTo');
    const restore = vi.spyOn(overlayHost, 'restore');

    (fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    const dialog = fixture.debugElement.query(By.css('dialog')).nativeElement as HTMLDialogElement;
    expect(attach).toHaveBeenCalledWith(dialog);
    expect(fixture.debugElement.queryAll(By.css('stl-date-input')).length).toBe(2);

    dialog.close();
    dialog.dispatchEvent(new Event('close'));
    fixture.detectChanges();
    expect(restore).toHaveBeenCalled();
  });

  it('exposes the create button with the new label and submits POST /school-years', async () => {
    await createComponent();
    initialRequest.flush(pageOf([]));
    fixture.detectChanges();
    stubDialog();

    const openBtn = fixture.debugElement.query(
      By.css('[data-testid="open-create"]'),
    );
    expect(openBtn).not.toBeNull();
    expect((openBtn.nativeElement as HTMLButtonElement).textContent).toContain('Nuevo año escolar');
    (openBtn.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const dialog = fixture.debugElement.query(By.css('dialog'));
    expect(dialog).not.toBeNull();

    const currentYear = new Date().getFullYear();
    const targetYear = currentYear + 1;
    const yearChips = dialog.queryAll(By.css('button[role="radio"]'));
    const targetChip = yearChips.find(
      (chip) =>
        (chip.nativeElement as HTMLButtonElement).textContent?.trim() ===
        String(targetYear),
    );
    expect(targetChip).toBeDefined();
    (targetChip!.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const nameInput = dialog.query(By.css('#sy-name')).nativeElement as HTMLInputElement;
    const codeInput = dialog.query(By.css('#sy-code')).nativeElement as HTMLInputElement;
    expect(nameInput.value).toBe(`Año Escolar ${targetYear}-${targetYear + 1}`);
    expect(codeInput.value).toBe(`${targetYear}-${targetYear + 1}`);

    const submitBtn = dialog.query(
      By.css('button[type="submit"][form="create-school-year-form"]'),
    );
    expect(submitBtn).not.toBeNull();
    (submitBtn!.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const createReq = http.expectOne(`${environment.apiBaseUrl}/school-years`);
    expect(createReq.request.method).toBe('POST');
    expect(createReq.request.body).toEqual({
      year_start: targetYear,
      start_date: `${targetYear}-09-01`,
      end_date: `${targetYear + 1}-07-31`,
    });
    createReq.flush({
      ...schoolYearFixture,
      name: `Año Escolar ${targetYear}-${targetYear + 1}`,
      code: `${targetYear}-${targetYear + 1}`,
      term_count: 3,
      open_terms: 0,
    });
    fixture.detectChanges();
    // El backend devuelve los conteos del año recién creado: se muestran tal cual.
    expect(fixture.nativeElement.textContent).toContain('0 de 3 abiertos');
  });

  it('offers a retry when loading fails', async () => {
    await createComponent();
    initialRequest.error(new ProgressEvent('error'), { status: 0, statusText: 'Unknown Error' });
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('No se pudo conectar con el servidor');
    (fixture.nativeElement.querySelector('[data-testid="load-error"] button') as HTMLButtonElement).click();
    fixture.detectChanges();
    http.expectOne((r) => r.url === `${environment.apiBaseUrl}/school-years`).flush(pageOf([]));
  });
});
