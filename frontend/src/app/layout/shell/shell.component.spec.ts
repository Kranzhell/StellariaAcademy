import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';
import { signal } from '@angular/core';
import { of } from 'rxjs';
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { Role } from '@core/auth/permissions';
import { SchoolBrandService } from '@core/nav/school-brand.service';
import { SessionService } from '@core/session/session.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';

import { ShellComponent } from './shell.component';

describe('ShellComponent — 01 · Layout & Components', () => {
  let fixture: ComponentFixture<ShellComponent>;
  let isHomeroom: ReturnType<typeof signal<boolean>>;

  beforeAll(() => {
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
      clear: () => store.clear(),
    });
  });

  function setup(role: Role, homeroom = false, collapsed = false): void {
    sessionStorage.clear();
    localStorage.clear();
    localStorage.setItem('stl-sidebar-collapsed', collapsed ? '1' : '0');
    TestBed.resetTestingModule();
    isHomeroom = signal(homeroom);
    TestBed.configureTestingModule({
      imports: [ShellComponent],
      providers: [
        provideRouter([
          { path: 'dashboard', children: [] },
          { path: 'grading/gradebook', children: [] },
          { path: 'enrollment/courses', children: [] },
          { path: 'enrollment/enrollments', children: [] },
          { path: 'academic-calendar/academic-levels', children: [] },
          { path: 'directory/students', children: [] },
          { path: 'directory/students/:id', children: [] },
        ]),
        provideHttpClient(),
        provideHttpClientTesting(),
        { provide: GradingScopeService, useValue: { isHomeroom } },
        {
          provide: SchoolBrandService,
          useValue: { brand$: of({ name: 'Escuela Demo', logoUrl: null }) },
        },
      ],
    });
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: '00000000-0000-0000-0000-0000000000b1',
      email: `${role}@example.com`,
      role,
    });
    fixture = TestBed.createComponent(ShellComponent);
    fixture.detectChanges();
  }

  function navLabels(scope: 'sidebar' | 'drawer' = 'sidebar'): string[] {
    const root = scope === 'drawer' ? 'aside.stl-drawer' : 'aside.stl-sidebar';
    return fixture.debugElement
      .queryAll(By.css(`${root} nav[aria-label] a, ${root} nav[aria-label] button.stl-nav-accordion`))
      .map(
        (node) =>
          (node.nativeElement as HTMLElement).querySelector('.stl-nav-text')?.textContent?.trim() ??
          '',
      );
  }

  function accordion(label: string, scope: 'sidebar' | 'drawer' = 'sidebar'): HTMLButtonElement {
    const root = scope === 'drawer' ? 'aside.stl-drawer' : 'aside.stl-sidebar';
    const node = fixture.debugElement
      .queryAll(By.css(`${root} button.stl-nav-accordion`))
      .find(
        (candidate) => (candidate.nativeElement as HTMLElement).getAttribute('aria-label') === label,
      );
    expect(node).toBeTruthy();
    return node!.nativeElement as HTMLButtonElement;
  }

  it('docente guía ve Mi Curso y Boletines, pero no Resumen ni Calendario', () => {
    setup(Role.Teacher, true);
    const labels = navLabels();
    expect(labels).toEqual(['Panel', 'Mi Curso', 'Mi Horario', 'Planilla de Notas', 'Boletines']);
    expect(labels).not.toContain('Resumen');
    expect(labels).not.toContain('Calendario');
    expect(labels).not.toContain('Directorio');
  });

  it('docente especialista ve Panel, Mi Horario y Planilla, sin Mi Curso ni Boletines', () => {
    setup(Role.Teacher, false);
    expect(navLabels()).toEqual(['Panel', 'Mi Horario', 'Planilla de Notas']);
  });

  it('el menú del docente reacciona a un cambio de isHomeroom sin recargar', () => {
    setup(Role.Teacher, false);
    expect(navLabels()).not.toContain('Boletines');
    isHomeroom.set(true);
    fixture.detectChanges();
    expect(navLabels()).toContain('Boletines');
  });

  it('Dirección ve solo Auditoría y Boletines en Calificaciones, sin Notas', () => {
    setup(Role.Director);
    const labels = navLabels();
    for (const expected of [
      'Calendario',
      'Matrícula',
      'Horario',
      'Directorio',
      'Auditoría de notas',
      'Boletines',
      'Perfil escolar',
      'Usuarios',
    ]) {
      expect(labels).toContain(expected);
    }
    expect(labels).not.toContain('Notas');
    expect(labels).not.toContain('Mi Horario');
    expect(labels).not.toContain('Planilla');
    expect(labels).not.toContain('Resultados por lapso');
    expect(labels).not.toContain('Resultados anuales');
    expect(labels).not.toContain('Planilla de Notas');
  });

  it('Perfil escolar es solo de Dirección; Usuarios es de Dirección y Coordinación', () => {
    setup(Role.Administrative);
    expect(navLabels()).toContain('Directorio');
    expect(navLabels()).toContain('Boletines');
    expect(navLabels()).not.toContain('Perfil escolar');
    expect(navLabels()).not.toContain('Usuarios');
    setup(Role.Coordinator);
    expect(navLabels()).toContain('Usuarios');
    expect(navLabels()).not.toContain('Perfil escolar');
  });

  it('Mi cuenta vive solo en el menú de perfil, nunca en los grupos de navegación', () => {
    setup(Role.Director);
    expect(navLabels()).not.toContain('Mi cuenta');
    (fixture.debugElement.query(By.css('.stl-profile-button')).nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(document.querySelector('.stl-user-menu')).toBeTruthy();
  });

  it('colapsa a rail de 64 px y persiste la preferencia en localStorage', () => {
    setup(Role.Director);
    const collapse = fixture.debugElement.query(By.css('.stl-collapse'));
    (collapse.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    const sidebar = fixture.debugElement.query(By.css('aside.stl-sidebar'));
    expect(sidebar.nativeElement.classList).toContain('stl-sidebar--rail');
    expect(localStorage.getItem('stl-sidebar-collapsed')).toBe('1');
    (collapse.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(sidebar.nativeElement.classList).not.toContain('stl-sidebar--rail');
    expect(localStorage.getItem('stl-sidebar-collapsed')).toBe('0');
  });

  it('el drawer móvil se cierra con Escape, con el scrim y al navegar', async () => {
    setup(Role.Director);
    const menu = fixture.debugElement.query(By.css('.stl-menu-button'));
    (menu.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('aside.stl-drawer'))).toBeTruthy();

    (fixture.debugElement.query(By.css('aside.stl-drawer')).nativeElement as HTMLElement).dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }),
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('aside.stl-drawer'))).toBeFalsy();

    (menu.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    (fixture.debugElement.query(By.css('.stl-drawer-scrim')).nativeElement as HTMLElement).click();
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('aside.stl-drawer'))).toBeFalsy();

    (menu.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    await TestBed.inject(Router).navigateByUrl('/grading/gradebook');
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('aside.stl-drawer'))).toBeFalsy();
  });

  it('el breadcrumb muestra la ruta activa y la Planilla usa ancho fluido', async () => {
    setup(Role.Director);
    await TestBed.inject(Router).navigateByUrl('/grading/gradebook');
    fixture.detectChanges();
    const breadcrumb = fixture.debugElement.query(By.css('.stl-breadcrumb'));
    expect(breadcrumb.nativeElement.textContent).toContain('Auditoría de notas');
    expect(breadcrumb.nativeElement.textContent).toContain('Planilla');
    expect(
      fixture.debugElement.query(By.css('main.stl-shell-content')).nativeElement.classList,
    ).toContain('stl-shell-content--full');
  });

  it('el acordeón de Matrícula despliega sus sub-ítems bajo demanda', () => {
    setup(Role.Director);
    const button = accordion('Matrícula');
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(navLabels()).not.toContain('Cursos');
    button.click();
    fixture.detectChanges();
    const labels = navLabels();
    for (const expected of ['Cursos', 'Materias', 'Asignaciones', 'Matrículas']) {
      expect(labels).toContain(expected);
    }
    expect(button.getAttribute('aria-expanded')).toBe('true');
  });

  it('Directorio, Calendario y Horario despliegan sus sub-ítems bajo demanda', () => {
    setup(Role.Director);
    const accordions: ReadonlyArray<readonly [string, readonly string[]]> = [
      ['Directorio', ['Estudiantes', 'Empleados', 'Representantes']],
      ['Calendario', ['Años escolares', 'Niveles académicos']],
      ['Horario', ['Bloques horarios', 'Aulas']],
    ];
    for (const [parent, children] of accordions) {
      expect(navLabels()).not.toContain(children[0]);
      const button = accordion(parent);
      button.click();
      fixture.detectChanges();
      for (const child of children) {
        expect(navLabels()).toContain(child);
      }
      expect(button.getAttribute('aria-expanded')).toBe('true');
    }
  });

  it('el docente ve el breadcrumb de Mi Curso y su tabla a ancho fluido', async () => {
    setup(Role.Teacher, true);
    await TestBed.inject(Router).navigateByUrl('/enrollment/enrollments');
    fixture.detectChanges();
    const breadcrumb = fixture.debugElement.query(By.css('.stl-breadcrumb'));
    expect(breadcrumb.nativeElement.textContent).toContain('Mi Curso');
    expect(breadcrumb.nativeElement.textContent).not.toContain('Matrículas');
    expect(
      fixture.debugElement.query(By.css('main.stl-shell-content')).nativeElement.classList,
    ).toContain('stl-shell-content--full');
  });

  it('el encabezado del acordeón abre y cierra sin navegar', async () => {
    setup(Role.Director);
    const router = TestBed.inject(Router);
    await router.navigateByUrl('/dashboard');
    fixture.detectChanges();
    const url = router.url;
    const button = accordion('Matrícula');
    expect(button.tagName).toBe('BUTTON');
    expect(button.getAttribute('type')).toBe('button');
    expect(button.hasAttribute('href')).toBe(false);
    expect(button.getAttribute('aria-controls')).toBeTruthy();

    button.click();
    fixture.detectChanges();
    expect(navLabels()).toContain('Cursos');
    expect(button.querySelector('.stl-nav-chevron')?.classList).toContain(
      'stl-nav-chevron--open',
    );
    expect(router.url).toBe(url);

    button.click();
    fixture.detectChanges();
    expect(navLabels()).not.toContain('Cursos');
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(router.url).toBe(url);
  });

  it('permite plegar el acordeón aunque un hijo suyo esté activo', async () => {
    setup(Role.Director);
    const router = TestBed.inject(Router);
    await router.navigateByUrl('/enrollment/courses');
    fixture.detectChanges();
    const button = accordion('Matrícula');
    expect(button.getAttribute('aria-expanded')).toBe('true');
    expect(navLabels()).toContain('Cursos');

    button.click();
    fixture.detectChanges();
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(navLabels()).not.toContain('Cursos');
    expect(router.url).toBe('/enrollment/courses');
  });

  it('NavigationEnd expande el acordeón que contiene la ruta activa', async () => {
    setup(Role.Director);
    await TestBed.inject(Router).navigateByUrl('/academic-calendar/academic-levels');
    fixture.detectChanges();
    expect(accordion('Calendario').getAttribute('aria-expanded')).toBe('true');
    expect(navLabels()).toContain('Niveles académicos');
  });

  it('móvil: alternar un acordeón no cierra el drawer, pulsar una hoja sí', async () => {
    setup(Role.Director);
    (fixture.debugElement.query(By.css('.stl-menu-button')).nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    const button = accordion('Directorio', 'drawer');
    button.click();
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('aside.stl-drawer'))).toBeTruthy();
    expect(navLabels('drawer')).toContain('Estudiantes');

    const child = fixture.debugElement
      .queryAll(By.css('aside.stl-drawer a.stl-nav-link'))
      .find(
        (node) =>
          (node.nativeElement as HTMLElement).querySelector('.stl-nav-text')?.textContent?.trim() ===
          'Estudiantes',
      );
    expect(child).toBeTruthy();
    (child!.nativeElement as HTMLAnchorElement).click();
    await fixture.whenStable();
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('aside.stl-drawer'))).toBeFalsy();
  });

  it('móvil con el rail persistido muestra los hijos del acordeón', () => {
    setup(Role.Director, false, true);
    expect(
      fixture.debugElement.query(By.css('aside.stl-sidebar')).nativeElement.classList,
    ).toContain('stl-sidebar--rail');
    (fixture.debugElement.query(By.css('.stl-menu-button')).nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('aside.stl-drawer button.stl-nav-group-label'))).toBeTruthy();
    const button = accordion('Directorio', 'drawer');
    button.click();
    fixture.detectChanges();
    expect(navLabels('drawer')).toContain('Estudiantes');
    expect(fixture.debugElement.query(By.css('aside.stl-drawer'))).toBeTruthy();
  });

  it('en modo rail, pulsar un acordeón despliega el sidebar y abre el grupo sin navegar', async () => {
    setup(Role.Director, false, true);
    const router = TestBed.inject(Router);
    await router.navigateByUrl('/dashboard');
    fixture.detectChanges();
    const url = router.url;
    const button = accordion('Horario');

    button.click();
    fixture.detectChanges();
    const sidebar = fixture.debugElement.query(By.css('aside.stl-sidebar'));
    expect(sidebar.nativeElement.classList).not.toContain('stl-sidebar--rail');
    expect(button.getAttribute('aria-expanded')).toBe('true');
    expect(navLabels()).toContain('Aulas');
    expect(router.url).toBe(url);
  });

  it('el chevron del grupo Calificaciones comparte la rotación suave', () => {
    setup(Role.Director);
    const label = fixture.debugElement.query(By.css('button.stl-nav-group-label'));
    const chevron = (label.nativeElement as HTMLElement).querySelector('.stl-nav-chevron');
    expect(chevron?.classList).toContain('stl-nav-chevron--open');
    (label.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(chevron?.classList).not.toContain('stl-nav-chevron--open');
  });
});
