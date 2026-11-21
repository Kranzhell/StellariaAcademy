import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { ThemeService } from '@core/theme/theme.service';
import { ThemeToggleComponent } from './theme-toggle.component';

describe('ThemeToggleComponent', () => {
  let fixture: ComponentFixture<ThemeToggleComponent>;
  const theme = {
    preference: vi.fn(() => 'system' as 'light' | 'dark' | 'system'),
    setPreference: vi.fn(),
    cycle: vi.fn(),
  };

  beforeEach(async () => {
    vi.clearAllMocks();
    await TestBed.configureTestingModule({
      imports: [ThemeToggleComponent],
      providers: [{ provide: ThemeService, useValue: theme }],
    }).compileComponents();
    fixture = TestBed.createComponent(ThemeToggleComponent);
    fixture.detectChanges();
  });

  it('muestra las tres opciones en escritorio', () => {
    const buttons = fixture.debugElement.queryAll(By.css('[role="group"] button'));
    expect(buttons.map((b) => b.nativeElement.textContent.trim())).toEqual([
      'Claro',
      'Oscuro',
      'Sistema',
    ]);
  });

  it('marca como presionada la preferencia activa y la cambia al pulsar', () => {
    const options = fixture.debugElement.queryAll(By.css('[role="group"] button'));
    expect(options[2]!.nativeElement.getAttribute('aria-pressed')).toBe('true');
    options[1]!.nativeElement.click();
    expect(theme.setPreference).toHaveBeenCalledWith('dark');
  });

  it('tiene un botón compacto con etiqueta accesible', () => {
    const compact = fixture.debugElement.query(By.css('button[aria-label^="Tema:"]'));
    expect(compact).toBeTruthy();
    compact.nativeElement.click();
    expect(theme.cycle).toHaveBeenCalled();
  });
});
