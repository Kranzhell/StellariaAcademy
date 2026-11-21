import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { beforeEach, describe, expect, it } from 'vitest';

import { environment } from '@env/environment';

import { IdentityBrandComponent } from './identity-brand.component';

const API_ORIGIN = new URL(environment.apiBaseUrl).origin;

describe('IdentityBrandComponent', () => {
  let fixture: ComponentFixture<IdentityBrandComponent>;

  beforeEach(async () => {
    await TestBed.configureTestingModule({ imports: [IdentityBrandComponent] }).compileComponents();
    fixture = TestBed.createComponent(IdentityBrandComponent);
  });

  it('usa el nombre real del plantel', () => {
    fixture.componentRef.setInput('schoolName', 'U.E. Colegio San José');
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('U.E. Colegio San José');
  });

  it('cae a Stellaria Academy cuando el nombre está vacío o solo con espacios', () => {
    fixture.componentRef.setInput('schoolName', '   ');
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Stellaria Academy');
    expect(fixture.nativeElement.textContent).not.toContain('   ');
  });

  it('renderiza el logo público con el ETag como versión de caché', () => {
    fixture.componentRef.setInput('schoolName', 'Colegio Demo');
    fixture.componentRef.setInput('logoUrl', '/api/v1/auth/public-logo');
    fixture.componentRef.setInput('logoEtag', '"sp-123-456"');
    fixture.detectChanges();
    const img = fixture.debugElement.query(By.css('img')).nativeElement as HTMLImageElement;
    expect(img.getAttribute('src')).toBe(`${API_ORIGIN}/api/v1/auth/public-logo?v=sp-123-456`);
  });

  it('reinicia el fallback cuando cambia la URL del logo', () => {
    fixture.componentRef.setInput('logoUrl', '/api/v1/auth/public-logo?old');
    fixture.detectChanges();
    fixture.debugElement.query(By.css('img')).nativeElement.dispatchEvent(new Event('error'));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('img'))).toBeFalsy();

    fixture.componentRef.setInput('logoUrl', '/api/v1/auth/public-logo');
    fixture.componentRef.setInput('logoEtag', '"sp-nuevo-123"');
    fixture.detectChanges();
    const img = fixture.debugElement.query(By.css('img')).nativeElement as HTMLImageElement;
    expect(img.getAttribute('src')).toBe(`${API_ORIGIN}/api/v1/auth/public-logo?v=sp-nuevo-123`);
  });

  it('cae al escudo SVG cuando la imagen falla', () => {
    fixture.componentRef.setInput('logoUrl', '/api/v1/auth/public-logo');
    fixture.detectChanges();
    const img = fixture.debugElement.query(By.css('img')).nativeElement as HTMLImageElement;
    img.dispatchEvent(new Event('error'));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('img'))).toBeFalsy();
    expect(fixture.debugElement.query(By.css('svg'))).toBeTruthy();
  });
});
