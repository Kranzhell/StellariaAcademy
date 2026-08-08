import { Component } from '@angular/core';

import { ComingSoonComponent } from '@shared/coming-soon/coming-soon.component';

@Component({
  selector: 'stl-grading-home',
  imports: [ComingSoonComponent],
  template: `
    <stl-coming-soon
      featureName="Calificaciones"
      featureDescription="Evaluaciones, registro de notas y consulta de resultados por periodo. Próximamente podrás crear evaluaciones y capturar calificaciones."
      icon="grade" />
  `,
})
export class HomeComponent {}