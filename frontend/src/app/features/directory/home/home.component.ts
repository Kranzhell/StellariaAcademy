/* Hallmark · macrostructure: Ecosystem Index · tone: warm-neutral · anchor hue: 270 (brand-purple) */
import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';
import { IconComponent } from '@shared/icon/icon.component';
import type { IconName } from '@shared/icon/icon.registry';

interface Surface {
  title: string;
  description: string;
  icon: IconName;
  route: string;
}

// =============================================================================
// HomeComponent (Directory)
// =============================================================================
// Landing post-login del directorio. Macroestructura Ecosystem Index: tres
// superficies operativas (estudiantes, representantes y personal), cada una con
// un icono, copy honesto y un link a su listado. Las personas se consultan
// desde el perfil vinculado de cada rol, no como entrada independiente. No
// expone counts porque el backend aun no expone endpoints de conteo y Hallmark
// prohibe inventar metricas.
// =============================================================================

@Component({
  selector: 'stl-directory-home',
  imports: [RouterLink, IconComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  protected readonly surfaces: ReadonlyArray<Surface> = [
    {
      title: 'Personal del Plantel',
      description: 'Docentes, administrativos, directores y coordinadores.',
      icon: 'badge',
      route: '/directory/employees',
    },
    {
      title: 'Estudiantes',
      description: 'Estudiantes matriculados y sus representantes vinculados.',
      icon: 'school',
      route: '/directory/students',
    },
    {
      title: 'Representantes',
      description: 'Padres, madres y otros representantes de los estudiantes.',
      icon: 'family_restroom',
      route: '/directory/guardians',
    },
  ];
}