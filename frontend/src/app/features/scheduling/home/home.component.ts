import { Component } from '@angular/core';

import { ComingSoonComponent } from '@shared/coming-soon/coming-soon.component';

@Component({
  selector: 'stl-scheduling-home',
  imports: [ComingSoonComponent],
  template: `
    <stl-coming-soon
      featureName="Horario"
      featureDescription="Aulas y horarios de clase por curso y docente. Próximamente podrás asignar bloques horarios y resolver conflictos de disponibilidad."
      icon="schedule" />
  `,
})
export class HomeComponent {}