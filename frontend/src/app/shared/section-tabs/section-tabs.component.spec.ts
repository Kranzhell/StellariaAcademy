import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { Router, provideRouter } from '@angular/router';

import { SectionTabsComponent, SectionTabItem } from './section-tabs.component';

@Component({ template: '' })
class BlankComponent {}

@Component({
  imports: [SectionTabsComponent],
  template: `
    <stl-section-tabs [items]="items" [ariaLabel]="ariaLabel" />
  `,
})
class TestHostComponent {
  items: readonly SectionTabItem[] = [
    { label: 'Empleados', route: '/directory/employees' },
    { label: 'Estudiantes', route: '/directory/students' },
    { label: 'Representantes', route: '/directory/guardians' },
  ];
  ariaLabel = 'Secciones del directorio';
}

describe('SectionTabsComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let router: Router;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [TestHostComponent],
      providers: [
        provideRouter([
          { path: 'directory/employees', component: BlankComponent },
          {
            path: 'directory/students',
            component: BlankComponent,
            children: [{ path: 'new', component: BlankComponent }],
          },
          { path: 'directory/guardians', component: BlankComponent },
        ]),
      ],
    }).compileComponents();
    router = TestBed.inject(Router);
    fixture = TestBed.createComponent(TestHostComponent);
    fixture.detectChanges();
  });

  function links(): HTMLAnchorElement[] {
    return fixture.debugElement
      .queryAll(By.css('nav a'))
      .map((el) => el.nativeElement as HTMLAnchorElement);
  }

  it('renderiza un enlace por ítem, en orden, con su href', () => {
    const anchors = links();
    expect(anchors.length).toBe(3);
    expect(anchors.map((a) => a.textContent?.trim())).toEqual([
      'Empleados',
      'Estudiantes',
      'Representantes',
    ]);
    expect(anchors.map((a) => a.getAttribute('href'))).toEqual([
      '/directory/employees',
      '/directory/students',
      '/directory/guardians',
    ]);
  });

  it('expone el aria-label del nav', () => {
    const nav = fixture.debugElement.query(By.css('nav'));
    expect(nav.nativeElement.getAttribute('aria-label')).toBe('Secciones del directorio');
  });

  it('marca solo la pestaña activa con aria-current y clases de acento', async () => {
    await router.navigateByUrl('/directory/students');
    fixture.detectChanges();

    const anchors = links();
    expect(anchors[0]?.getAttribute('aria-current')).toBeNull();
    expect(anchors[1]?.getAttribute('aria-current')).toBe('page');
    expect(anchors[2]?.getAttribute('aria-current')).toBeNull();

    expect(anchors[1]?.className).toContain('bg-(--stl-info-bg)');
    expect(anchors[1]?.className).toContain('text-(--stl-info)');
    expect(anchors[1]?.className).toContain('font-medium');

    expect(anchors[0]?.className).toContain('text-(--stl-ink-muted)');
    expect(anchors[0]?.className).toContain('hover:bg-(--stl-sunken)');
    expect(anchors[0]?.className).not.toContain('bg-(--stl-info-bg)');
  });

  it('mantiene activa la pestaña en rutas hijas (coincidencia por prefijo)', async () => {
    await router.navigateByUrl('/directory/students/new');
    fixture.detectChanges();
    expect(links()[1]?.getAttribute('aria-current')).toBe('page');
  });

  it('navega a la ruta del ítem al hacer clic', async () => {
    await router.navigateByUrl('/directory/students');
    fixture.detectChanges();

    links()[0]?.click();
    await fixture.whenStable();

    expect(router.url).toBe('/directory/employees');
  });
});
