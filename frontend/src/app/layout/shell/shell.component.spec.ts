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

  function setup(role: Role, homeroom = false): void {
    sessionStorage.clear();
    localStorage.clear();
    TestBed.resetTestingModule();
    isHomeroom = signal(homeroom);
    TestBed.configureTestingModule({
      imports: [ShellComponent],
      providers: [
        provideRouter([
          { path: 'dashboard', children: [] },
          { path: 'grading/gradebook', children: [] },
          { path: 'enrollment/enrollments', children: [] },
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

  function navLabels(): string[] {
    return fixture.debugElement
      .queryAll(By.css('aside.stl-sidebar nav[aria-label="Navegación principal"] a'))
      .map(
        (link) =>
          (link.nativeElement as HTMLElement).querySelector('.stl-nav-text')?.textContent?.trim() ??
          '',
      );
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
    const toggle = fixture.debugElement.query(
      By.css('button[aria-label="Mostrar Matrícula"]'),
    );
    expect(toggle).not.toBeNull();
    expect(navLabels()).not.toContain('Cursos');
    (toggle.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    const labels = navLabels();
    for (const expected of ['Cursos', 'Materias', 'Asignaciones', 'Matrículas']) {
      expect(labels).toContain(expected);
    }
    expect(
      fixture.debugElement.query(By.css('button[aria-label="Ocultar Matrícula"]')),
    ).not.toBeNull();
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
      const toggle = fixture.debugElement.query(
        By.css(`button[aria-label="Mostrar ${parent}"]`),
      );
      expect(toggle).not.toBeNull();
      (toggle.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();
      for (const child of children) {
        expect(navLabels()).toContain(child);
      }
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
});
