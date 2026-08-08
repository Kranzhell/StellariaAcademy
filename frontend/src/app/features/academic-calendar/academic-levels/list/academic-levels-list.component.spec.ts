import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { AcademicLevelsListComponent } from './academic-levels-list.component';
import { environment } from '@env/environment';
import { AcademicLevelResponse } from '@features/academic-calendar/academic-calendar.types';

const levelFixture: AcademicLevelResponse = {
  id: '00000000-0000-0000-0000-000000000020',
  level_number: 1,
  name: 'Primero',
  stage: 'primary',
  default_grading_scale: 'numeric_1_5',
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
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/academic-levels`);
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

  it('renders one card per academic level sorted by level_number', async () => {
    const second: AcademicLevelResponse = { ...levelFixture, id: 'b', level_number: 2, name: 'Segundo' };
    const third: AcademicLevelResponse = { ...levelFixture, id: 'c', level_number: 3, name: 'Tercero' };

    await createComponent();
    initialRequest.flush({ items: [third, levelFixture, second], next_cursor: null });
    fixture.detectChanges();

    const cards = fixture.debugElement.queryAll(By.css('a[href*="/academic-calendar/academic-levels/"]'));
    expect(cards.length).toBe(3);
    expect(cards[0].nativeElement.textContent).toContain('Primero');
    expect(cards[1].nativeElement.textContent).toContain('Segundo');
    expect(cards[2].nativeElement.textContent).toContain('Tercero');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({ items: [levelFixture], next_cursor: 'opaque-token' });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).not.toBeNull();
  });

  it('hides the Load more button when next_cursor is null', async () => {
    await createComponent();
    initialRequest.flush({ items: [levelFixture], next_cursor: null });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).toBeNull();
  });
});
