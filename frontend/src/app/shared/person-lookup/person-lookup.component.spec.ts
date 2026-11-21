import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { provideRouter } from '@angular/router';
import { Subject, of, throwError } from 'rxjs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { DirectoryService } from '@features/directory/directory.service';
import { PersonSearchHit } from '@features/directory/directory.types';
import { PersonLookupComponent } from './person-lookup.component';

const hit = (overrides: Partial<PersonSearchHit> = {}): PersonSearchHit => ({
  id: 'person-1',
  first_names: 'Ana',
  last_names: 'Pérez',
  document_type: 'V',
  document_number: '14820310',
  birth_date: null,
  gender: 'female',
  address: null,
  phone: null,
  email: null,
  profiles: { employee: null, student: null, guardian: null },
  linked_students_count: 0,
  ...overrides,
});

describe('PersonLookupComponent', () => {
  let fixture: ComponentFixture<PersonLookupComponent>;
  let search: ReturnType<typeof vi.fn<() => unknown>>;

  beforeEach(async () => {
    search = vi.fn(() => of({ items: [] }));
    await TestBed.configureTestingModule({
      imports: [PersonLookupComponent],
      providers: [
        provideRouter([]),
        { provide: DirectoryService, useValue: { searchPeople: search } },
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(PersonLookupComponent);
    fixture.detectChanges();
  });

  afterEach(() => vi.useRealTimers());

  function typeDocument(value = '14820310'): void {
    const input = fixture.debugElement.query(By.css('input')).nativeElement as HTMLInputElement;
    input.value = value;
    input.dispatchEvent(new Event('input'));
  }

  it('no consulta nada con menos de 4 dígitos (documento opcional)', () => {
    vi.useFakeTimers();
    typeDocument('123');
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    expect(search).not.toHaveBeenCalled();
    expect(fixture.debugElement.query(By.css('[data-testid="lookup-searching"]'))).toBeFalsy();
  });

  it('muestra Buscando en LAN mientras la petición está en vuelo', () => {
    search.mockReturnValue(new Subject());
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="lookup-searching"]'))).toBeTruthy();
  });

  it('muestra la persona encontrada con chips y botón Reutilizar datos', () => {
    search.mockReturnValue(
      of({
        items: [
          hit({
            profiles: {
              employee: null,
              student: { id: 'stu-1', student_code: 'EST-0004' },
              guardian: { id: 'gua-1', occupation: null },
            },
            linked_students_count: 2,
          }),
        ],
      }),
    );
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    const found = fixture.debugElement.query(By.css('[data-testid="lookup-found"]'));
    expect(found).toBeTruthy();
    expect(found.nativeElement.textContent).toContain('Ana Pérez');
    expect(found.nativeElement.textContent).toContain('EST-0004');
    expect(found.nativeElement.textContent).toContain('Representante · 2 estudiantes');
    expect(search).toHaveBeenCalledWith({ document_type: 'V', document_number: '14820310' });
  });

  it('muestra «Ya es estudiante (EST-####)» y Ver ficha en lugar de reutilizar', () => {
    fixture.componentRef.setInput('context', 'student');
    search.mockReturnValue(
      of({
        items: [
          hit({
            profiles: {
              employee: null,
              student: { id: 'stu-1', student_code: 'EST-0004' },
              guardian: null,
            },
          }),
        ],
      }),
    );
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    const badge = fixture.debugElement.query(By.css('[data-testid="lookup-already"]'));
    expect(badge.nativeElement.textContent).toContain('Ya es estudiante (EST-0004)');
    const link = fixture.debugElement.query(By.css('a[href="/directory/students/stu-1"]'));
    expect(link).toBeTruthy();
    expect(fixture.nativeElement.textContent).not.toContain('Reutilizar datos');
  });

  it('muestra No registrada aún cuando no hay resultados', () => {
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="lookup-not-found"]'))).toBeTruthy();
  });

  it('muestra error LAN con Reintentar y reintenta al pulsarlo', () => {
    search.mockReturnValue(throwError(() => ({ status: 0, message: 'Network Error' })));
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('No se pudo consultar la red local');
    const retry = fixture.debugElement.queryAll(By.css('button')).find((b) =>
      b.nativeElement.textContent.includes('Reintentar'),
    );
    expect(retry).toBeTruthy();
    retry!.nativeElement.click();
    fixture.detectChanges();
    expect(search).toHaveBeenCalledTimes(2);
  });

  it('por defecto en contexto guardian reutiliza por guardian_id si ya es representante', () => {
    fixture.componentRef.setInput('context', 'guardian');
    search.mockReturnValue(
      of({ items: [hit({ profiles: { employee: null, student: null, guardian: { id: 'gua-1', occupation: null } } })] }),
    );
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    const emitted = vi.fn();
    fixture.componentInstance.reuse.subscribe(emitted);
    const button = fixture.debugElement.queryAll(By.css('button')).find((b) =>
      b.nativeElement.textContent.includes('Reutilizar como representante'),
    );
    expect(button).toBeTruthy();
    button!.nativeElement.click();
    expect(emitted).toHaveBeenCalledWith(expect.objectContaining({ id: 'person-1' }));
    expect(fixture.debugElement.query(By.css('[data-testid="lookup-already"]'))).toBeFalsy();
  });

  it('con blockExistingGuardian bloquea al que ya es representante y enlaza su ficha', () => {
    fixture.componentRef.setInput('context', 'guardian');
    fixture.componentRef.setInput('blockExistingGuardian', true);
    search.mockReturnValue(
      of({ items: [hit({ profiles: { employee: null, student: null, guardian: { id: 'gua-1', occupation: 'Madre' } } })] }),
    );
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    const badge = fixture.debugElement.query(By.css('[data-testid="lookup-already"]'));
    expect(badge.nativeElement.textContent).toContain('Ya es representante');
    expect(fixture.debugElement.query(By.css('a[href="/directory/guardians/gua-1"]'))).toBeTruthy();
    expect(fixture.nativeElement.textContent).not.toContain('Reutilizar como representante');
    const emitted = vi.fn();
    fixture.componentInstance.reuse.subscribe(emitted);
    expect(emitted).not.toHaveBeenCalled();
  });

  it('con blockExistingGuardian usa «Usar esta persona» si aún no tiene perfil', () => {
    fixture.componentRef.setInput('context', 'guardian');
    fixture.componentRef.setInput('blockExistingGuardian', true);
    search.mockReturnValue(
      of({ items: [hit({ profiles: { employee: null, student: null, guardian: null } })] }),
    );
    vi.useFakeTimers();
    typeDocument();
    vi.advanceTimersByTime(500);
    fixture.detectChanges();
    const emitted = vi.fn();
    fixture.componentInstance.reuse.subscribe(emitted);
    const button = fixture.debugElement.queryAll(By.css('button')).find((b) =>
      b.nativeElement.textContent.includes('Usar esta persona'),
    );
    expect(button).toBeTruthy();
    button!.nativeElement.click();
    expect(emitted).toHaveBeenCalledWith(expect.objectContaining({ id: 'person-1' }));
  });
});
