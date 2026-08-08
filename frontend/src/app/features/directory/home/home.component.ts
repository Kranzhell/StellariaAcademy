import { Component } from '@angular/core';

import { ComingSoonComponent } from '@shared/coming-soon/coming-soon.component';

@Component({
  selector: 'stl-directory-home',
  imports: [ComingSoonComponent],
  template: `
    <stl-coming-soon
      featureName="Directorio"
      featureDescription="Personas, empleados, estudiantes y representantes en un único directorio. Próximamente podrás consultar y mantener la información de contacto de cada miembro de la comunidad."
      icon="groups" />
  `,
})
export class HomeComponent {}