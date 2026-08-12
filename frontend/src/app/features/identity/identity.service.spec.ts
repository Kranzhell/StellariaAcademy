import { TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Role } from '@core/auth/permissions';
import { LoginResponse } from './identity.types';
import { IdentityService } from './identity.service';
import { environment } from '@env/environment';

describe('IdentityService', () => {
  let service: IdentityService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(IdentityService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  describe('bootstrap', () => {
    it('should POST to /auth/bootstrap and return the response', () => {
      const request = {
        first_names: 'Ada',
        last_names: 'Lovelace',
        email: 'ada@example.com',
        password: 'a-very-long-password-1234',
      };
      const response = {
        user_id: '00000000-0000-0000-0000-000000000001',
        employee_id: '00000000-0000-0000-0000-000000000002',
        person_id: '00000000-0000-0000-0000-000000000003',
        email: 'ada@example.com',
      };

      let actual: typeof response | undefined;
      service.bootstrap(request).subscribe((r) => (actual = r));

      const req = http.expectOne(`${environment.apiBaseUrl}/auth/bootstrap`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual(request);
      expect(req.request.headers.has('X-Bootstrap-Token')).toBe(false);
      req.flush(response);

      expect(actual).toEqual(response);
    });

    it('should send X-Bootstrap-Token header when a token is provided', () => {
      const request = {
        first_names: 'Ada',
        last_names: 'Lovelace',
        email: 'ada@example.com',
        password: 'a-very-long-password-1234',
      };
      const response = {
        user_id: '00000000-0000-0000-0000-000000000001',
        employee_id: '00000000-0000-0000-0000-000000000002',
        person_id: '00000000-0000-0000-0000-000000000003',
        email: 'ada@example.com',
      };

      service.bootstrap(request, 'dev-bootstrap-token').subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/auth/bootstrap`);
      expect(req.request.headers.get('X-Bootstrap-Token')).toBe('dev-bootstrap-token');
      req.flush(response);
    });
  });

  describe('login', () => {
    it('should POST to /auth/login and return the response', () => {
      const request = { email: 'ada@example.com', password: 'a-very-long-password-1234' };
      const response: LoginResponse = {
        token: 'jwt-fake',
        expires_at: '2026-07-06T12:00:00Z',
        user_id: '00000000-0000-0000-0000-000000000001',
        employee_id: '00000000-0000-0000-0000-000000000002',
        email: 'ada@example.com',
        role: Role.Director,
      };

      let actual: LoginResponse | undefined;
      service.login(request).subscribe((r) => (actual = r));

      const req = http.expectOne(`${environment.apiBaseUrl}/auth/login`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual(request);
      req.flush(response);

      expect(actual).toEqual(response);
    });
  });
});
