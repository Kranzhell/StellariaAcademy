import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';

import { ShellComponent } from './shell.component';

describe('ShellComponent', () => {
  let fixture: ComponentFixture<ShellComponent>;

  function navLabels(role: Role): string[] {
    sessionStorage.clear();
    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      imports: [ShellComponent],
      providers: [provideRouter([]), provideHttpClient(), provideHttpClientTesting()],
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
    return fixture.debugElement
      .queryAll(By.css('nav[aria-label="Navegación principal"] a'))
      .map(
        (link) =>
          (link.nativeElement as HTMLElement).querySelectorAll('span')[1]?.textContent?.trim() ??
          '',
      );
  }

  it('teacher ve solo la navegación SAGAC (panel, planilla, curso, horario y boletines)', () => {
    const labels = navLabels(Role.Teacher);
    expect(labels).toContain('Panel');
    expect(labels).toContain('Planilla de Notas');
    expect(labels).toContain('Mi Curso / Estudiantes');
    expect(labels).toContain('Mi Horario');
    expect(labels).toContain('Boletines');
    expect(labels).not.toContain('Calendario');
    expect(labels).not.toContain('Directorio');
    expect(labels).not.toContain('Matrícula');
    expect(labels).not.toContain('Calificaciones');
  });

  it('administrative ve directorio, matrículas, horarios y boletines, sin planilla', () => {
    const labels = navLabels(Role.Administrative);
    expect(labels).toContain('Directorio');
    expect(labels).toContain('Matrícula');
    expect(labels).toContain('Horario');
    expect(labels).toContain('Boletines');
    expect(labels).not.toContain('Planilla de Notas');
    expect(labels).not.toContain('Mi Horario');
  });

  it('director conserva la navegación administrativa completa', () => {
    const labels = navLabels(Role.Director);
    expect(labels).toContain('Calendario');
    expect(labels).toContain('Directorio');
    expect(labels).toContain('Matrícula');
    expect(labels).toContain('Calificaciones');
    expect(labels).not.toContain('Planilla de Notas');
    expect(labels).toContain('Identidad');
  });

  it('solo la Dirección ve el enlace de identidad del plantel', () => {
    expect(navLabels(Role.Coordinator)).not.toContain('Identidad');
    expect(navLabels(Role.Administrative)).not.toContain('Identidad');
    expect(navLabels(Role.Teacher)).not.toContain('Identidad');
  });
});
