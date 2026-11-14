import { TestBed } from '@angular/core/testing';

import { DEFAULT_REDIRECT, PendingRedirectService } from './pending-redirect.service';

describe('PendingRedirectService', () => {
  let service: PendingRedirectService;

  beforeEach(() => {
    TestBed.configureTestingModule({});
    service = TestBed.inject(PendingRedirectService);
  });

  it('falls back to the default redirect when nothing was remembered', () => {
    expect(service.consume()).toBe(DEFAULT_REDIRECT);
    expect(DEFAULT_REDIRECT).toBe('/dashboard');
  });

  it('returns and clears the remembered url', () => {
    service.remember('/grading/grades');

    expect(service.consume()).toBe('/grading/grades');
    expect(service.consume()).toBe(DEFAULT_REDIRECT);
  });

  it('accepts a custom fallback', () => {
    expect(service.consume('/identity/setup')).toBe('/identity/setup');
  });

  it('discards the pending url on clear', () => {
    service.remember('/directory/people');
    service.clear();

    expect(service.consume()).toBe(DEFAULT_REDIRECT);
  });
});
