import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SchoolYearsListComponent } from './school-years-list.component';
import { environment } from '@env/environment';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';

const schoolYearFixture: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  code: 'SY2025',
  name: '2025-2026',
  start_date: '2025-09-01',
  end_date: '2026-07-31',
  is_current: true,
  is_archived: false,
};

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

    fixture = TestBed.createComponent(SchoolYearsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/school-years`);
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

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('cursor')).toBe(false);
    initialRequest.flush({ items: [], next_cursor: null });
  });

  it('shows an empty state when no school years are returned', async () => {
    await createComponent();
    initialRequest.flush({ items: [], next_cursor: null });
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('renders one card per school year with link to the detail', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: null });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/academic-calendar/school-years/"]'),
    );
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('2025-2026');
    expect(cards[0].nativeElement.textContent).toContain('SY2025');
  });

  it('shows the current badge when is_current is true', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: null });
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Actual');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: 'opaque-token' });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).not.toBeNull();
  });

  it('hides the Load more button when next_cursor is null', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: null });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).toBeNull();
  });

  it('submits POST /school-years with year_start derived from the selected chip', async () => {
    await createComponent();
    initialRequest.flush({ items: [], next_cursor: null });
    fixture.detectChanges();
    stubDialog();

    // Abrir modal
    const openBtn = fixture.debugElement.query(
      By.css('[data-testid="open-create"]'),
    );
    expect(openBtn).not.toBeNull();
    (openBtn.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const dialog = fixture.debugElement.query(By.css('dialog'));
    expect(dialog).not.toBeNull();

    // Seleccionar el chip "año actual + 1"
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

    // El nombre y código generados aparecen en los inputs readonly
    const nameInput = dialog.query(By.css('#sy-name')).nativeElement as HTMLInputElement;
    const codeInput = dialog.query(By.css('#sy-code')).nativeElement as HTMLInputElement;
    expect(nameInput.value).toBe(`${targetYear}-${targetYear + 1}`);
    expect(codeInput.value).toBe(`SY${targetYear}`);

    // Enviar el formulario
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
      override_is_current: null,
    });
    createReq.flush({
      ...schoolYearFixture,
      name: `${targetYear}-${targetYear + 1}`,
      code: `SY${targetYear}`,
    });
  });
});
