import { Component, inject } from '@angular/core';
import { Router, RouterLink } from '@angular/router';

import { SessionService } from '@core/session/session.service';

@Component({
  selector: 'stl-identity-home',
  imports: [RouterLink],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  protected readonly session = inject(SessionService);
  private readonly router = inject(Router);

  logout(): void {
    this.session.clear();
    void this.router.navigate(['/identity/login']);
  }
}