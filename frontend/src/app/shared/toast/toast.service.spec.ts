import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { TestBed } from '@angular/core/testing';

import { ToastService } from './toast.service';

describe('ToastService', () => {
  let service: ToastService;

  beforeEach(() => {
    vi.useFakeTimers();
    TestBed.configureTestingModule({});
    service = TestBed.inject(ToastService);
  });

  afterEach(() => {
    service.clear();
    vi.useRealTimers();
  });

  it('adds success, error and info toasts with their tone', () => {
    service.success('Curso creado');
    service.error('No se pudo eliminar');
    service.info('Sin permisos para esta sección');

    expect(service.toasts().map((toast) => toast.tone)).toEqual([
      'success',
      'error',
      'info',
    ]);
  });

  it('ignores empty messages', () => {
    service.success('   ');
    expect(service.toasts()).toHaveLength(0);
  });

  it('auto-dismisses after five seconds', () => {
    service.success('Curso creado');
    expect(service.toasts()).toHaveLength(1);

    vi.advanceTimersByTime(5000);

    expect(service.toasts()).toHaveLength(0);
  });

  it('caps the visible list at four toasts', () => {
    for (let i = 0; i < 6; i++) {
      service.info(`Toast ${i}`);
    }

    const texts = service.toasts().map((toast) => toast.text);
    expect(texts).toHaveLength(4);
    expect(texts[0]).toBe('Toast 2');
    expect(texts[3]).toBe('Toast 5');
  });

  it('dismisses a toast immediately by id', () => {
    service.success('Curso creado');
    const id = service.toasts()[0].id;

    service.dismiss(id);

    expect(service.toasts()).toHaveLength(0);
  });
});
