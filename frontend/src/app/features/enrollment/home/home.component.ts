import { Component, computed, inject } from '@angular/core';
import { RouterLink } from '@angular/router';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { IconComponent } from '@shared/icon/icon.component';
import { SectionTabItem, SectionTabsComponent } from '@shared/section-tabs/section-tabs.component';

@Component({
  selector: 'stl-enrollment-home',
  imports: [RouterLink, IconComponent, SectionTabsComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  protected readonly sectionTabs: readonly SectionTabItem[] = [
    { label: 'Materias', route: '/enrollment/subjects' },
    { label: 'Cursos', route: '/enrollment/courses' },
    { label: 'Asignaciones', route: '/enrollment/teacher-assignments' },
    { label: 'Matrículas', route: '/enrollment/enrollments' },
  ];

  private readonly session = inject(SessionService);

  protected readonly showScopeBanner = computed(() => this.session.role() === Role.Teacher);
}