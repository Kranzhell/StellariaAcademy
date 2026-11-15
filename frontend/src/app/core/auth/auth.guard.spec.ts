import { TestBed } from '@angular/core/testing';
import { Router, UrlTree, type ActivatedRouteSnapshot, type RouterStateSnapshot } from '@angular/router';

import { authGuard } from './auth.guard';
import { PendingRedirectService } from './pending-redirect.service';
import { SessionService } from '@core/session/session.service';

describe('authGuard', () => {
  let session: SessionService;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({});
    session = TestBed.inject(SessionService);
    TestBed.inject(Router);
  });

  function run(url: string): boolean | UrlTree {
    return TestBed.runInInjectionContext(() =>
      authGuard({} as ActivatedRouteSnapshot, { url } as RouterStateSnapshot),
    ) as boolean | UrlTree;
  }

  it('should allow when there is a session', () => {
    session.start({
      token: 'jwt-fake',
      username: 'admin',
      expires_at: '2026-07-06T12:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: '00000000-0000-0000-0000-000000000002',
      email: 'admin@example.com',
      role: 'director',
    });

    expect(run('/academic-calendar')).toBe(true);
  });

  it('should redirect to a clean /identity/login and remember the intended url', () => {
    const result = run('/academic-calendar');

    expect(result).toBeInstanceOf(UrlTree);
    expect((result as UrlTree).toString()).toBe('/identity/login');
    expect(TestBed.inject(PendingRedirectService).consume()).toBe('/academic-calendar');
  });
});
