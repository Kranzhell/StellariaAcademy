import { Component } from '@angular/core';

import { ComingSoonComponent } from '@shared/coming-soon/coming-soon.component';

@Component({
  selector: 'stl-teacher-home',
  imports: [ComingSoonComponent],
  template: `
    <stl-coming-soon
      featureName="Docentes"
      featureDescription="Gestiona el personal docente: asignaturas, cursos, asignaciones y disponibilidad. Próximamente podrás crear perfiles de docentes y vincularlos a cursos."
      icon="school" />
  `,
})
export class HomeComponent {}