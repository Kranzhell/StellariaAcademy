import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { By } from '@angular/platform-browser';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { PersonResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { PersonEditDialogComponent } from './person-edit-dialog.component';

const person: PersonResponse = {
  id: '00000000-0000-0000-0000-000000000010',
  first_names: 'Ada',
  last_names: 'Lovelace',
  document_type: 'V',
  document_number: '14820310',
  birth_date: '1990-01-15',
  gender: 'female',
  address: 'Calle Principal',
  phone: '04141234567',
  email: 'ada@example.com',
};

const withoutDocument: PersonResponse = {
  ...person,
  document_type: null,
  document_number: null,
};

describe('PersonEditDialogComponent', () => {
  let fixture: ComponentFixture<PersonEditDialogComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    if (!HTMLDialogElement.prototype.showModal) {
      HTMLDialogElement.prototype.showModal = function (): void {
        this.setAttribute('open', '');
      };
    }
    if (!HTMLDialogElement.prototype.close) {
      HTMLDialogElement.prototype.close = function (): void {
        this.removeAttribute('open');
      };
    }
    await TestBed.configureTestingModule({
      imports: [PersonEditDialogComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  function render(value: PersonResponse = person): void {
    fixture = TestBed.createComponent(PersonEditDialogComponent);
    fixture.componentRef.setInput('person', value);
    fixture.componentRef.setInput('open', true);
    fixture.detectChanges();
  }

  function submit(): void {
    const button = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
      .nativeElement as HTMLButtonElement;
    button.click();
    fixture.detectChanges();
  }

  it('abre precargado con los datos de la persona (documento en tabular-nums)', () => {
    render();
    const names = fixture.debugElement.query(By.css('#person-edit-first-names'))
      .nativeElement as HTMLInputElement;
    expect(names.value).toBe('Ada');
    const document = fixture.debugElement.query(By.css('#person-edit-document-number'))
      .nativeElement as HTMLInputElement;
    expect(document.value).toBe('14.820.310');
    expect(document.classList.contains('tabular-nums')).toBe(true);
    expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
  });

  it('PATCHea los datos y el documento, emite saved y cierra el diálogo', () => {
    render();
    const saved = vi.fn();
    const openChange = vi.fn();
    fixture.componentInstance.saved.subscribe(saved);
    fixture.componentInstance.openChange.subscribe(openChange);

    const names = fixture.debugElement.query(By.css('#person-edit-first-names'))
      .nativeElement as HTMLInputElement;
    names.value = 'Ada Maria';
    names.dispatchEvent(new Event('input'));
    const document = fixture.debugElement.query(By.css('#person-edit-document-number'))
      .nativeElement as HTMLInputElement;
    document.value = '14.820.311';
    document.dispatchEvent(new Event('input', { bubbles: true }));
    const phone = fixture.debugElement.query(By.css('#person-edit-phone'))
      .nativeElement as HTMLInputElement;
    phone.value = '04141231234';
    phone.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();

    expect(document.value).toBe('14.820.311');
    expect(phone.value).toBe('0414-123.1234');

    submit();

    const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual({
      first_names: 'Ada Maria',
      last_names: 'Lovelace',
      gender: 'female',
      birth_date: '1990-01-15',
      email: 'ada@example.com',
      phone: '0414-123.1234',
      address: 'Calle Principal',
      document_type: 'V',
      document_number: '14820311',
    });
    req.flush({ ...person, first_names: 'Ada Maria', document_number: '14820311' });
    fixture.detectChanges();

    expect(saved).toHaveBeenCalledWith(expect.objectContaining({ id: person.id }));
    expect(openChange).toHaveBeenCalledWith(false);
  });

  it('409 person_document_taken muestra alerta inline bajo el documento SIN cerrar', () => {
    render();
    const saved = vi.fn();
    const openChange = vi.fn();
    fixture.componentInstance.saved.subscribe(saved);
    fixture.componentInstance.openChange.subscribe(openChange);

    submit();
    const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
    req.flush(
      { error: 'person_document_taken', message: 'Este documento ya pertenece a otra persona' },
      { status: 409, statusText: 'Conflict' },
    );
    fixture.detectChanges();

    const error = fixture.debugElement.query(By.css('[data-testid="person-document-error"]'));
    expect(error).not.toBeNull();
    expect(error.nativeElement.textContent).toContain('ya pertenece a otra persona');
    expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
    expect(saved).not.toHaveBeenCalled();
    expect(openChange).not.toHaveBeenCalled();
  });

  it('una persona sin cédula guarda el resto de campos sin enviar documento', () => {
    render(withoutDocument);
    fixture.componentInstance.openChange.subscribe((open) =>
      fixture.componentRef.setInput('open', open),
    );
    const names = fixture.debugElement.query(By.css('#person-edit-last-names'))
      .nativeElement as HTMLInputElement;
    names.value = 'Lovelace Byron';
    names.dispatchEvent(new Event('input'));
    fixture.detectChanges();

    submit();
    const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
    expect(req.request.body.document_type).toBeUndefined();
    expect(req.request.body.document_number).toBeUndefined();
    expect(req.request.body.last_names).toBe('Lovelace Byron');
    req.flush({ ...withoutDocument, last_names: 'Lovelace Byron' });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('dialog[open]'))).toBeNull();
  });

  it('el submit solo se deshabilita mientras submitting()', () => {
    render();
    const button = () =>
      fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement as HTMLButtonElement;

    // Formulario inválido: el botón sigue habilitado.
    const names = fixture.debugElement.query(By.css('#person-edit-first-names'))
      .nativeElement as HTMLInputElement;
    names.value = '';
    names.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(button().disabled).toBe(false);

    names.value = 'Ada';
    names.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    button().click();
    fixture.detectChanges();
    expect(button().disabled).toBe(true);

    http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`).flush(person);
    fixture.detectChanges();
    expect(button().disabled).toBe(false);
  });
});
