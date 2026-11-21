import { Component, computed, inject } from '@angular/core';
import { RouterLink, RouterLinkActive } from '@angular/router';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { IconComponent } from '@shared/icon/icon.component';

@Component({
  selector: 'stl-enrollment-home',
  imports: [RouterLink, IconComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  private readonly session = inject(SessionService);

  protected readonly showScopeBanner = computed(() => this.session.role() === Role.Teacher);
}