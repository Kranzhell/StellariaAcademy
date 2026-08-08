import { Component } from '@angular/core';

import { ComingSoonComponent } from '@shared/coming-soon/coming-soon.component';

@Component({
  selector: 'stl-academic-calendar-home',
  imports: [ComingSoonComponent],
  template: `
    <stl-coming-soon
      featureName="Calendario académico"
      featureDescription="Gestiona años escolares, lapsos y niveles. Próximamente podrás crear y editar periodos académicos desde aquí."
      icon="calendar_month" />
  `,
})
export class HomeComponent {}