/* Hallmark · macrostructure: Bento Grid · tone: warm-neutral · anchor hue: 270 (brand-purple) */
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
// HomeComponent (AcademicCalendar)
// =============================================================================
// Landing post-login del calendario académico. Macroestructura Bento Grid: tres
// superficies de descubrimiento (años escolares, lapsos, niveles académicos),
// cada una con icono, copy honesto y enlace a su listado. Los lapsos no
// tienen ruta propia porque viven anidados dentro del detalle de cada año.
// =============================================================================

@Component({
  selector: 'stl-academic-calendar-home',
  imports: [RouterLink, IconComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  protected readonly surfaces: ReadonlyArray<Surface> = [
    {
      title: 'Años escolares',
      description: 'Periodos anuales que organizan el calendario lectivo.',
      icon: 'calendar_month',
      route: '/academic-calendar/school-years',
    },
    {
      title: 'Niveles académicos',
      description: 'Grados y etapas que estructuran el plan de estudios.',
      icon: 'stacked_bar_chart',
      route: '/academic-calendar/academic-levels',
    },
  ];
}
