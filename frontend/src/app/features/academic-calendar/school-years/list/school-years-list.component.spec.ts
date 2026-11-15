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

const schoolYearFixture: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  code: '2025-2026',
  name: 'Año Escolar 2025-2026',
  start_date: '2025-09-01',
  end_date: '2026-07-31',
  status: 'planned',
};

function pageOf(
  items: SchoolYearResponse[],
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

  it('renders one card per school year with link to the detail', async () => {
    await createComponent();
    initialRequest.flush(pageOf([schoolYearFixture]));
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/academic-calendar/school-years/"]'),
    );
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Año Escolar 2025-2026');
    expect(cards[0].nativeElement.textContent).toContain('2025-2026');
  });

  it('shows the status label of the school year', async () => {
    await createComponent();
    initialRequest.flush(pageOf([{ ...schoolYearFixture, status: 'active' }]));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Vigente');
  });

  it('shows a Load more button when there are more pages', async () => {
    await createComponent();
    initialRequest.flush(pageOf([schoolYearFixture], 1, 2));
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).not.toBeNull();
  });

  it('hides the Load more button on the last page', async () => {
    await createComponent();
    initialRequest.flush(pageOf([schoolYearFixture], 1, 1));
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).toBeNull();
  });

  it('submits POST /school-years with year_start derived from the selected chip', async () => {
    await createComponent();
    initialRequest.flush(pageOf([]));
    fixture.detectChanges();
    stubDialog();

    const openBtn = fixture.debugElement.query(
      By.css('[data-testid="open-create"]'),
    );
    expect(openBtn).not.toBeNull();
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
    });
  });
});
