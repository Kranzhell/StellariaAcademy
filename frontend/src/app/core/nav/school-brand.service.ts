import { Injectable, inject } from '@angular/core';
import { Observable, catchError, map, of, shareReplay } from 'rxjs';

import { IdentityService } from '@features/identity/identity.service';
import { resolvePublicAssetUrl } from '@features/identity/identity-brand/identity-brand.component';


export interface SchoolBrand {
  readonly name: string;
  readonly logoUrl: string | null;
}

const FALLBACK: SchoolBrand = { name: 'Stellaria Academy', logoUrl: null };

@Injectable({ providedIn: 'root' })
export class SchoolBrandService {
  private readonly identity = inject(IdentityService);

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
