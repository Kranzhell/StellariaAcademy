import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { ClassroomResponse, Page } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { ClassroomsListComponent } from './classrooms-list.component';

const classroom = (id: string): ClassroomResponse => ({
  id,
  code: `AULA-${id.slice(-3)}`,
  name: 'Aula 101',
  capacity: 30,
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
});

const emptyPage: Page<ClassroomResponse> = { items: [], next_cursor: null };

describe('ClassroomsListComponent', () => {
  let fixture: ComponentFixture<ClassroomsListComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [ClassroomsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(ClassroomsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/classrooms`);
    expect(req.request.method).toBe('GET');
    req.flush(emptyPage);
  });

  it('shows an empty state when no classrooms are returned', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/classrooms`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per classroom with link to the detail', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/classrooms`).flush({
      items: [classroom('00000000-0000-0000-0000-000000000001')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/scheduling/classrooms/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Aula 101');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/classrooms`).flush({
      items: [classroom('00000000-0000-0000-0000-000000000001')],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });
});