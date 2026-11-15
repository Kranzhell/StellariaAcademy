import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { HomeComponent } from './home.component';

describe('HomeComponent', () => {
  let fixture: ComponentFixture<HomeComponent>;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [HomeComponent],
      providers: [provideRouter([])],
    }).compileComponents();
  });

  function render(): void {
    fixture = TestBed.createComponent(HomeComponent);
    fixture.detectChanges();
  }

  it('renders an h1 in display typography', () => {
    render();
    const h1 = fixture.debugElement.query(By.css('h1'));
    expect(h1).not.toBeNull();
    expect(h1.nativeElement.textContent.trim().length).toBeGreaterThan(0);
  });

  it('renders three operational surface tiles (students, guardians, staff)', () => {
    render();
    const tiles = fixture.debugElement.queryAll(By.css('[data-testid="surface"]'));
    expect(tiles.length).toBe(3);
    const labels = tiles.map((t) => t.nativeElement.textContent);
    expect(labels.some((l) => l.includes('Personal del Plantel'))).toBe(true);
    expect(labels.some((l) => l.includes('Estudiantes'))).toBe(true);
    expect(labels.some((l) => l.includes('Representantes'))).toBe(true);
    expect(labels.some((l) => l.includes('Personas'))).toBe(false);
  });

  it('links each tile to the corresponding list route', () => {
    render();
    const tiles = fixture.debugElement.queryAll(By.css('a[data-testid="surface"]'));
    const hrefs = tiles.map((t) => t.nativeElement.getAttribute('href'));
    expect(hrefs).toContain('/directory/employees');
    expect(hrefs).toContain('/directory/students');
    expect(hrefs).toContain('/directory/guardians');
    expect(hrefs).not.toContain('/directory/people');
  });
});