import { Injectable, inject } from '@angular/core';
import { Observable, catchError, map, of, shareReplay } from 'rxjs';

import { IdentityService } from '@features/identity/identity.service';
import { resolvePublicAssetUrl } from '@features/identity/identity-brand/identity-brand.component';

// =============================================================================
// SchoolBrandService
// =============================================================================
// Identidad real del plantel para la cabecera del Shell. Reutiliza
// `/auth/public-context` (la misma fuente corregida en el Bloque 1) en lugar
// de duplicar la lectura de `/school-profile`: una sola petición compartida
// por instancia, con resolución del logo según el entorno y fallback limpio
// al wordmark SVG si no hay escudo o falla la carga.
// =============================================================================

export interface SchoolBrand {
  readonly name: string;
  readonly logoUrl: string | null;
}

const FALLBACK: SchoolBrand = { name: 'Stellaria Academy', logoUrl: null };

@Injectable({ providedIn: 'root' })
export class SchoolBrandService {
  private readonly identity = inject(IdentityService);

  /** Una sola petición por instancia; nunca se repite al navegar. */
  readonly brand$: Observable<SchoolBrand> = this.identity.publicContext().pipe(
    map((context): SchoolBrand => {
      const name = context.school_name?.trim();
      const logo = context.logo_url?.trim();
      return {
        name: name && name.length > 0 ? name : FALLBACK.name,
        logoUrl: logo ? resolvePublicAssetUrl(logo) : null,
      };
    }),
    catchError(() => of(FALLBACK)),
    shareReplay({ bufferSize: 1, refCount: false }),
  );
}
