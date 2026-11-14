import { TestBed } from '@angular/core/testing';
import { Router, UrlTree, type ActivatedRouteSnapshot, type RouterStateSnapshot } from '@angular/router';

import { authGuard } from './auth.guard';
import { SessionService } from '@core/session/session.service';

describe('authGuard', () => {
  let session: SessionService;

  beforeEach(() => {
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

  it('should redirect to /identity/login with returnUrl when not logged in', () => {
    const result = run('/academic-calendar');

    expect(result).toBeInstanceOf(UrlTree);
    const tree = result as UrlTree;
    expect(tree.toString()).toContain('/identity/login');
    expect(tree.toString()).toContain('returnUrl=%2Facademic-calendar');
  });
});
