import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormBuilder, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';
import { Router, provideRouter, withComponentInputBinding } from '@angular/router';
import { vi } from 'vitest';

import { IdentityService } from '../identity.service';
import { SessionService } from '@core/session/session.service';
import { SetupComponent } from './setup.component';

describe('SetupComponent — step1Valid and wizard navigation', () => {
  let fixture: ComponentFixture<SetupComponent>;
  let component: SetupComponent;

  const mockIdentity = { bootstrap: vi.fn<() => { subscribe: Function }>(() => ({ subscribe: () => {} })) };
  const mockSession = { isLoggedIn: vi.fn<() => boolean>(() => false), start: vi.fn() };

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [ReactiveFormsModule, SetupComponent],
      providers: [
        FormBuilder,
        provideRouter([], withComponentInputBinding()),
        { provide: IdentityService, useValue: mockIdentity },
        { provide: SessionService, useValue: mockSession },
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(SetupComponent);
    component = fixture.componentInstance;
    fixture.detectChanges();
  });

  function setField(id: string, value: string): void {
    const input = fixture.debugElement.query(By.css(`#${id}`)).nativeElement as HTMLInputElement;
    input.value = value;
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
  }

  function getNextButton(): HTMLButtonElement {
    const buttons = fixture.debugElement.queryAll(By.css('button[type="button"]'));
    return buttons.find(b => b.nativeElement.textContent?.trim().includes('Siguiente'))!.nativeElement as HTMLButtonElement;
  }

  describe('step1Valid', () => {
    it('is false when first_names and last_names are empty', () => {
      expect(component.step1Valid()).toBe(false);
    });

    it('is false when only first_names is filled', () => {
      setField('setup-first-names', 'Ada');
      expect(component.step1Valid()).toBe(false);
    });

    it('is false when only last_names is filled', () => {
      setField('setup-last-names', 'Lovelace');
      expect(component.step1Valid()).toBe(false);
    });

    it('is true when both first_names and last_names are filled', () => {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      expect(component.step1Valid()).toBe(true);
    });

    it('is false when fields contain only whitespace', () => {
      setField('setup-first-names', '   ');
      setField('setup-last-names', '   ');
      expect(component.step1Valid()).toBe(false);
    });

    it('becomes false again if first_names is cleared after being valid', () => {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      fixture.detectChanges();
      expect(component.step1Valid()).toBe(true);

      setField('setup-first-names', '');
      expect(component.step1Valid()).toBe(false);
    });

    it('becomes false again if last_names is cleared after being valid', () => {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      fixture.detectChanges();
      expect(component.step1Valid()).toBe(true);

      setField('setup-last-names', '');
      expect(component.step1Valid()).toBe(false);
    });
  });

  describe('next button disabled state', () => {
    it('is disabled when step1 fields are empty', () => {
      expect(getNextButton().disabled).toBe(true);
    });

    it('is disabled when only one step1 field is filled', () => {
      setField('setup-first-names', 'Ada');
      expect(getNextButton().disabled).toBe(true);
    });

    it('is enabled when both step1 fields are filled', () => {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      expect(getNextButton().disabled).toBe(false);
    });

    it('becomes disabled again if first_names is cleared after being valid', () => {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      fixture.detectChanges();
      const btn = getNextButton();
      expect(btn.disabled).toBe(false);

      setField('setup-first-names', '');
      expect(btn.disabled).toBe(true);
    });
  });

  describe('next() navigation', () => {
    it('does not advance to step 2 when first_names is empty', () => {
      component.next();
      fixture.detectChanges();
      expect(component.currentStep()).toBe(1);
    });

    it('does not advance to step 2 when last_names is empty', () => {
      setField('setup-first-names', 'Ada');
      component.next();
      fixture.detectChanges();
      expect(component.currentStep()).toBe(1);
    });

    it('advances to step 2 when both first_names and last_names are filled', () => {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      component.next();
      fixture.detectChanges();
      expect(component.currentStep()).toBe(2);
    });

    it('advances from step 2 to step 3', () => {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      component.next();
      fixture.detectChanges();

      component.next();
      fixture.detectChanges();
      expect(component.currentStep()).toBe(3);
    });
  });

  describe('step 3 rendering', () => {
    function navigateToStep3(): void {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      component.next();
      fixture.detectChanges();
      component.next();
      fixture.detectChanges();
    }

    it('renders the email input on step 3', () => {
      navigateToStep3();
      const emailInput = fixture.debugElement.query(By.css('#setup-email'));
      expect(emailInput).toBeTruthy();
    });

    it('renders the password input on step 3', () => {
      navigateToStep3();
      const passwordInput = fixture.debugElement.query(By.css('#setup-password'));
      expect(passwordInput).toBeTruthy();
    });

    it('renders the submit button on step 3', () => {
      navigateToStep3();
      const submitBtn = fixture.debugElement.query(By.css('button[type="submit"]'));
      expect(submitBtn).toBeTruthy();
    });
  });

  describe('next button in step 2', () => {
    function navigateToStep2(): void {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      component.next();
      fixture.detectChanges();
    }

    it('is enabled on step 2 when step2Valid() is true', () => {
      navigateToStep2();
      const btn = getNextButton();
      expect(btn.disabled).toBe(false);
    });

    it('is disabled on step 2 when step2Valid() is false', () => {
      // Make position required to force step2Valid() to be false
      component.form.controls.position.setValidators(
        (c: import('@angular/forms').AbstractControl) => c.value ? null : { required: true }
      );
      component.form.controls.position.updateValueAndValidity();
      fixture.detectChanges();

      navigateToStep2();
      const btn = getNextButton();
      expect(btn.disabled).toBe(true);
    });
  });

  describe('next() step 2 validation', () => {
    it('does not advance to step 3 when step2Valid() is false', () => {
      // Make position required to force step2Valid() to be false
      component.form.controls.position.setValidators(
        (c: import('@angular/forms').AbstractControl) => c.value ? null : { required: true }
      );
      component.form.controls.position.updateValueAndValidity();

      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      component.next();
      fixture.detectChanges();
      expect(component.currentStep()).toBe(2);

      component.next();
      fixture.detectChanges();
      expect(component.currentStep()).toBe(2);
    });
  });

  describe('submit button in step 3', () => {
    function navigateToStep3(): void {
      setField('setup-first-names', 'Ada');
      setField('setup-last-names', 'Lovelace');
      component.next();
      fixture.detectChanges();
      component.next();
      fixture.detectChanges();
    }

    function getSubmitButton(): HTMLButtonElement {
      return fixture.debugElement.query(By.css('button[type="submit"]')).nativeElement as HTMLButtonElement;
    }

    it('is disabled when email and password are empty', () => {
      navigateToStep3();
      expect(getSubmitButton().disabled).toBe(true);
    });

    it('is disabled when only email is filled', () => {
      navigateToStep3();
      const emailInput = fixture.debugElement.query(By.css('#setup-email')).nativeElement as HTMLInputElement;
      emailInput.value = 'ada@example.com';
      emailInput.dispatchEvent(new Event('input'));
      fixture.detectChanges();
      expect(getSubmitButton().disabled).toBe(true);
    });

    it('is enabled when email and password are valid', () => {
      navigateToStep3();

      const emailInput = fixture.debugElement.query(By.css('#setup-email')).nativeElement as HTMLInputElement;
      emailInput.value = 'ada@example.com';
      emailInput.dispatchEvent(new Event('input'));

      const passwordInput = fixture.debugElement.query(By.css('#setup-password')).nativeElement as HTMLInputElement;
      passwordInput.value = 'securepass123';
      passwordInput.dispatchEvent(new Event('input'));

      fixture.detectChanges();
      expect(getSubmitButton().disabled).toBe(false);
    });
  });
});
