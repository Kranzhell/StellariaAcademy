import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { environment } from '@env/environment';

import { SchoolProfileComponent } from './school-profile.component';
import { SchoolProfile } from './school-profile.types';

const profile: SchoolProfile = {
  country_header: 'República Bolivariana de Venezuela',
  school_name: null,
  ministry_header: 'Ministerio de Educación',
  tax_id: null,
  dea_code: null,
  location: null,
  has_logo: false,
  updated_at: '2026-11-18T00:00:00Z',
};

const withLogo: SchoolProfile = { ...profile, school_name: 'Escuela Demo', has_logo: true };

describe('SchoolProfileComponent', () => {
  let fixture: ComponentFixture<SchoolProfileComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [SchoolProfileComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(SchoolProfileComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/school-profile`).flush(profile);
    fixture.detectChanges();
  });

  afterEach(() => http.verify());

  it('carga el membrete y muestra la vista previa viva', () => {
    const component = fixture.componentInstance as SchoolProfileComponent;
    expect(component['form'].controls.country_header.value).toBe(profile.country_header);
    expect(
      fixture.debugElement.query(By.css('[data-testid="no-logo"]')).nativeElement.textContent,
    ).toContain('Sin logo');

    component['form'].controls.school_name.setValue('Escuela Nueva');
    fixture.detectChanges();
    const preview = fixture.debugElement.query(
      By.css('[data-testid="letterhead-preview"]'),
    ).nativeElement as HTMLElement;
    expect(preview.textContent).toContain('Escuela Nueva');
  });

  it('guarda los textos normalizados', () => {
    const component = fixture.componentInstance as SchoolProfileComponent;
    component['form'].controls.school_name.setValue('  Escuela Demo  ');
    component['form'].controls.tax_id.setValue(' RIF. J-1 ');
    fixture.detectChanges();

    fixture.debugElement.query(By.css('[data-testid="save-profile"]')).nativeElement.click();
    const request = http.expectOne(`${environment.apiBaseUrl}/school-profile`);
    expect(request.request.method).toBe('PATCH');
    expect(request.request.body).toEqual({
      country_header: profile.country_header,
      school_name: 'Escuela Demo',
      ministry_header: profile.ministry_header,
      tax_id: 'RIF. J-1',
      dea_code: null,
      location: null,
    });
    request.flush(withLogo);
    // El perfil con logo dispara la descarga autenticada del mismo.
    http
      .expectOne((req) => req.url === `${environment.apiBaseUrl}/school-profile/logo`)
      .flush(new Blob(['PNG']));
    fixture.detectChanges();
  });

  it('rechaza archivos que no son PNG/JPEG o superan 1 MB', () => {
    const input = fixture.debugElement.query(By.css('[data-testid="logo-file"]')).nativeElement as HTMLInputElement;
    const invalid = new File([new Uint8Array([1])], 'logo.svg', { type: 'image/svg+xml' });
    Object.defineProperty(input, 'files', { value: [invalid], configurable: true });
    input.dispatchEvent(new Event('change'));
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="profile-error"]')).nativeElement.textContent,
    ).toContain('PNG o JPEG');
  });

  it('sube el logo y lo muestra con el parámetro de versión', () => {
    const input = fixture.debugElement.query(By.css('[data-testid="logo-file"]')).nativeElement as HTMLInputElement;
    const file = new File([new Uint8Array([1, 2, 3])], 'logo.png', { type: 'image/png' });
    Object.defineProperty(input, 'files', { value: [file], configurable: true });
    input.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    fixture.debugElement.query(By.css('[data-testid="upload-logo"]')).nativeElement.click();
    const upload = http.expectOne(`${environment.apiBaseUrl}/school-profile/logo`);
    expect(upload.request.method).toBe('PUT');
    upload.flush(withLogo);

    const logo = http.expectOne(
      (req) => req.url === `${environment.apiBaseUrl}/school-profile/logo`,
    );
    expect(logo.request.params.get('v')).toBe(withLogo.updated_at);
    logo.flush(new Blob(['PNG']));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="logo-preview"]'))).toBeTruthy();
  });

  it('quita el logo', () => {
    const component = fixture.componentInstance as SchoolProfileComponent;
    component['profile'].set(withLogo);
    fixture.detectChanges();
    fixture.debugElement.query(By.css('[data-testid="remove-logo"]')).nativeElement.click();
    const request = http.expectOne(`${environment.apiBaseUrl}/school-profile/logo`);
    expect(request.request.method).toBe('DELETE');
    request.flush(profile);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="no-logo"]'))).toBeTruthy();
  });
});
