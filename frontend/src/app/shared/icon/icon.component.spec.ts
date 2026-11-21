import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';

import { IconComponent } from './icon.component';
import type { IconName } from './icon.registry';

@Component({
  imports: [IconComponent],
  template: `<stl-icon [name]="name" class="text-xl" />`,
})
class TestHostComponent {
  name: IconName = 'add';
}

describe('IconComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [IconComponent, TestHostComponent],
    }).compileComponents();
    fixture = TestBed.createComponent(TestHostComponent);
  });

  it('renderiza los paths de un nombre conocido', () => {
    fixture.componentInstance.name = 'add';
    fixture.detectChanges();

    const svg = fixture.debugElement.query(By.css('svg'));
    expect(svg).toBeTruthy();
    expect(svg.nativeElement.getAttribute('viewBox')).toBe('0 0 24 24');
    expect(svg.nativeElement.getAttribute('aria-hidden')).toBe('true');
    const paths = fixture.debugElement.queryAll(By.css('svg path'));
    expect(paths.length).toBeGreaterThan(0);
    expect(paths.every((p) => Boolean(p.nativeElement.getAttribute('d')))).toBe(true);
  });

  it('no renderiza paths para un nombre desconocido', () => {
    fixture.componentInstance.name = 'no_existe' as IconName;
    fixture.detectChanges();

    expect(fixture.debugElement.queryAll(By.css('svg path')).length).toBe(0);
  });
});
