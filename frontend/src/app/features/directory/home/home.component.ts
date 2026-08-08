/* Hallmark · macrostructure: Ecosystem Index · tone: warm-neutral · anchor hue: 270 (brand-purple) */
import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';

interface Surface {
  title: string;
  description: string;
  icon: string;
  route: string;
}

// =============================================================================
// HomeComponent (Directory)
// =============================================================================
// Landing post-login del directorio. Macroestructura Ecosystem Index: cuatro
// superficies de descubrimiento (personas, empleados, estudiantes,
// representantes), cada una con un icono, copy honesto y un link a su
// listado. No expone counts porque el backend aun no expone endpoints de
// conteo y Hallmark prohibe inventar metricas.
// =============================================================================

@Component({
  selector: 'stl-directory-home',
  imports: [RouterLink],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  protected readonly surfaces: ReadonlyArray<Surface> = [
    {
      title: 'Personas',
      description: 'Personas de la comunidad sin perfil asignado.',
      icon: 'groups',
      route: '/directory/people',
    },
    {
      title: 'Empleados',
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