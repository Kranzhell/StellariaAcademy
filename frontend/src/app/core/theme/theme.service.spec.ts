import { DOCUMENT } from '@angular/common';
import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { ThemeService, THEME_STORAGE_KEY } from './theme.service';

class FakeMediaQuery {
  matches: boolean;
  private readonly listeners: Array<(event: MediaQueryListEvent) => void> = [];

  constructor(matches: boolean) {
    this.matches = matches;
  }

  addEventListener(_: string, listener: (event: MediaQueryListEvent) => void): void {
    this.listeners.push(listener);
  }

  emit(matches: boolean): void {
    this.matches = matches;
    for (const listener of this.listeners) {
      listener({ matches } as MediaQueryListEvent);
    }
  }
}

describe('ThemeService', () => {
  let media: FakeMediaQuery;
  let store: Map<string, string>;
  let meta: {
    value: string;
    getAttribute: (name: string) => string | null;
    setAttribute: (name: string, value: string) => void;
  };
  let root: { setAttribute: (name: string, value: string) => void; style: { colorScheme: string } };

  beforeEach(() => {
    TestBed.resetTestingModule();
    store = new Map<string, string>();
    media = new FakeMediaQuery(false);
    meta = {
      value: '#F6F7FB',
      getAttribute: (name) => (name === 'content' ? meta.value : null),
      setAttribute: (name, value) => {
        if (name === 'content') meta.value = value;
      },
    };
    root = { setAttribute: vi.fn(), style: { colorScheme: '' } };
    vi.stubGlobal('matchMedia', () => media);
    TestBed.configureTestingModule({
      providers: [
        {
          provide: DOCUMENT,
          useValue: {
            documentElement: root,
            querySelector: () => meta,
            defaultView: {
              localStorage: {
                getItem: (key: string) => store.get(key) ?? null,
                setItem: (key: string, value: string) => void store.set(key, value),
              },
            },
          },
        },
      ],
    });
  });

  it('aplica el tema claro por defecto cuando el sistema está en claro', () => {
    const service = TestBed.inject(ThemeService);
    expect(service.preference()).toBe('system');
    expect(service.resolved()).toBe('light');
    expect(root.setAttribute).toHaveBeenCalledWith('data-theme', 'light');
    expect(meta.getAttribute('content')).toBe('#F6F7FB');
  });

  it('persiste la preferencia y actualiza el meta theme-color', () => {
    const service = TestBed.inject(ThemeService);
    service.setPreference('dark');
    expect(service.resolved()).toBe('dark');
    expect(root.setAttribute).toHaveBeenCalledWith('data-theme', 'dark');
    expect(root.style.colorScheme).toBe('dark');
    expect(meta.getAttribute('content')).toBe('#0E1320');
    expect(store.get(THEME_STORAGE_KEY)).toBe('dark');
  });

  it('recupera la preferencia guardada al iniciar', () => {
    store.set(THEME_STORAGE_KEY, 'dark');
    const service = TestBed.inject(ThemeService);
    expect(service.preference()).toBe('dark');
    expect(service.resolved()).toBe('dark');
  });

  it('reacciona a cambios del tema del sistema cuando la preferencia es Sistema', () => {
    const service = TestBed.inject(ThemeService);
    expect(service.resolved()).toBe('light');
    media.emit(true);
    expect(service.resolved()).toBe('dark');
    expect(root.setAttribute).toHaveBeenCalledWith('data-theme', 'dark');
  });

  it('cicla claro → oscuro → sistema', () => {
    const service = TestBed.inject(ThemeService);
    service.setPreference('light');
    service.cycle();
    expect(service.preference()).toBe('dark');
    service.cycle();
    expect(service.preference()).toBe('system');
    service.cycle();
    expect(service.preference()).toBe('light');
  });
});
