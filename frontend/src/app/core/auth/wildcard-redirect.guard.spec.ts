import { TestBed } from '@angular/core/testing';
import { Router, UrlTree, type ActivatedRouteSnapshot, type RouterStateSnapshot } from '@angular/router';

import { SessionService } from '@core/session/session.service';
import { wildcardRedirectGuard } from './wildcard-redirect.guard';

describe('wildcardRedirectGuard', () => {
  let session: SessionService;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({});
    session = TestBed.inject(SessionService);
    TestBed.inject(Router);
  });

  function run(): UrlTree {
    return TestBed.runInInjectionContext(() =>
      wildcardRedirectGuard({} as ActivatedRouteSnapshot, {} as RouterStateSnapshot),
    ) as UrlTree;
  }

  it('should redirect to /dashboard when the user is logged in', () => {
    session.start({
      token: 'jwt-fake',
      username: 'admin',
      expires_at: '2026-07-06T12:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: '00000000-0000-0000-0000-000000000002',
      email: 'admin@example.com',
      role: 'director',
    });

    expect(run().toString()).toBe('/dashboard');
  });

  it('should redirect to /identity/login when the user is not logged in', () => {
    expect(run().toString()).toBe('/identity/login');
  });
});