import { Component } from '@angular/core';

import { ComingSoonComponent } from '@shared/coming-soon/coming-soon.component';

@Component({
  selector: 'stl-enrollment-home',
  imports: [ComingSoonComponent],
  template: `
    <stl-coming-soon
      featureName="Matrícula"
      featureDescription="Asignaturas, cursos, asignaciones docentes y matrículas de estudiantes. Próximamente podrás abrir periodos de inscripción y dar seguimiento al estado de cada matrícula."
      icon="how_to_reg" />
  `,
})
export class HomeComponent {}