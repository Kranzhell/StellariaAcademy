import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';

import { ToastContainerComponent } from './toast-container.component';
import { ToastService } from './toast.service';

describe('ToastContainerComponent', () => {
  let fixture: ComponentFixture<ToastContainerComponent>;
  let service: ToastService;

  beforeEach(async () => {
    vi.useFakeTimers();
    await TestBed.configureTestingModule({ imports: [ToastContainerComponent] }).compileComponents();
    fixture = TestBed.createComponent(ToastContainerComponent);
    service = TestBed.inject(ToastService);
    fixture.detectChanges();
  });

  afterEach(() => {
    service.clear();
    vi.useRealTimers();
  });

  it('renders one live-region toast per message', () => {
    service.success('Curso creado');
    service.error('No se pudo eliminar');
    fixture.detectChanges();

    const toasts = fixture.debugElement.queryAll(By.css('[data-testid="toast"]'));
    expect(toasts).toHaveLength(2);
    expect(toasts[0].nativeElement.textContent).toContain('Curso creado');
    expect(toasts[1].nativeElement.getAttribute('role')).toBe('alert');
  });

  it('removes the toast when its close button is clicked', () => {
    service.info('Sin permisos para esta sección');
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('button[aria-label="Cerrar notificación"]'))
      .nativeElement.click();
    fixture.detectChanges();

    expect(service.toasts()).toHaveLength(0);
  });
});
