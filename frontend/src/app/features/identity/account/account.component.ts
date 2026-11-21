import { Component, computed, inject } from '@angular/core';
import { RouterLink } from '@angular/router';

import { roleLabel } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AvatarPillComponent } from '@shared/avatar-pill/avatar-pill.component';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// AccountComponent
// =============================================================================
// Pagina 'Mi cuenta' del feature identity. Iteracion 3 sustituye el
// antiguo 'home' (que era solo un placeholder con 'Sesion iniciada').
// Aqui vivira el CRUD de usuarios en iteraciones futuras. Por ahora
// muestra la identidad actual, el rol, la fecha de expiracion de la
// sesion y un enlace a 'Cerrar sesion' (texto plano, no boton rojo).
// =============================================================================

@Component({
  selector: 'stl-identity-account',
  imports: [RouterLink, AvatarPillComponent, IconComponent],
  templateUrl: './account.component.html',
  styleUrl: './account.component.scss',
})
export class AccountComponent {
  private readonly session = inject(SessionService);

  protected readonly user = this.session.user;
  protected readonly expiresAt = this.session.expiresAt;
  protected readonly roleLabel = roleLabel;

  protected readonly expiryLabel = computed(() => {
    const d = this.expiresAt();
    if (d === null) {
      return null;
    }
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    }).format(d);
  });
}