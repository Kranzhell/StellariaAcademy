import { Component, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';

import { BottomSheetComponent } from './bottom-sheet.component';

@Component({
  imports: [BottomSheetComponent],
  template: `
    <stl-bottom-sheet [open]="open()" (closed)="open.set(false)" title="Navegación">
      <p>Contenido</p>
    </stl-bottom-sheet>
  `,
})
class TestHostComponent {
  open = signal(false);
}

describe('BottomSheetComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;

  beforeEach(async () => {
    await TestBed.configureTestingModule({ imports: [BottomSheetComponent] }).compileComponents();
    fixture = TestBed.createComponent(TestHostComponent);
    host = fixture.componentInstance;
    fixture.detectChanges();
  });

  afterEach(() => {
    document.body.style.overflow = '';
  });

  it('locks body scroll while open and restores it on close', () => {
    host.open.set(true);
    fixture.detectChanges();
    expect(document.body.style.overflow).toBe('hidden');

    host.open.set(false);
    fixture.detectChanges();
    expect(document.body.style.overflow).toBe('');
  });

  it('emits closed when Escape is pressed while open', () => {
    host.open.set(true);
    fixture.detectChanges();

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    fixture.detectChanges();

    expect(host.open()).toBe(false);
  });

  it('closes when the backdrop is clicked', () => {
    host.open.set(true);
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('button[aria-label="Cerrar panel"]'))
      .nativeElement.click();
    fixture.detectChanges();

    expect(host.open()).toBe(false);
  });
});
