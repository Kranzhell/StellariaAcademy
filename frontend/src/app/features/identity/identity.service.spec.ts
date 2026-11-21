import { TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Role } from '@core/auth/permissions';
import { BootstrapResponse, LoginResponse } from './identity.types';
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

  describe('publicContext', () => {
    it('normaliza un payload camelCase al contrato snake_case', () => {
      service.publicContext().subscribe((context) => {
        expect(context.school_name).toBe('Escuela Demo');
        expect(context.logo_url).toBe('/api/v1/auth/public-logo');
        expect(context.setup_available).toBe(false);
      });
      const req = http.expectOne(`${environment.apiBaseUrl}/auth/public-context`);
      req.flush({
        initialized: true,
        smtpConfigured: false,
        schoolName: 'Escuela Demo',
        logoEtag: '"sp-1-2"',
        logoUrl: '/api/v1/auth/public-logo',
        setupAvailable: false,
      });
    });

    it('hace GET /auth/public-context sin JWT', () => {
      service.publicContext().subscribe();
      const req = http.expectOne(`${environment.apiBaseUrl}/auth/public-context`);
      expect(req.request.method).toBe('GET');
      expect(req.request.headers.has('Authorization')).toBe(false);
      req.flush({
        initialized: false,
        smtp_configured: false,
        school_name: 'Colegio Demo',
        logo_etag: null,
        logo_url: null,
        setup_available: true,
      });
    });
  });

  describe('bootstrap', () => {
    it('should POST the director payload to /auth/bootstrap without extra headers', () => {
      const request = {
        first_names: 'Ada',
        last_names: 'Lovelace',
        username: 'ada.lovelace',
        email: 'ada@example.com',
        password: 'a-very-long-password-1234',
        document_type: 'V' as const,
        document_number: '12345678',
      };
      const response: BootstrapResponse = {
        user_id: '00000000-0000-0000-0000-000000000001',
        username: 'ada.lovelace',
        email: 'ada@example.com',
        role: Role.Director,
        employee_id: '00000000-0000-0000-0000-000000000010',
      };

      let actual: BootstrapResponse | undefined;
      service.bootstrap(request).subscribe((r) => (actual = r));

      const req = http.expectOne(`${environment.apiBaseUrl}/auth/bootstrap`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual(request);
      expect(req.request.headers.has('X-Bootstrap-Token')).toBe(false);
      req.flush(response);

      expect(actual).toEqual(response);
    });
  });

  describe('login', () => {
    it('should POST the identifier to /auth/login and return the response', () => {
      const request = { identifier: 'ada.lovelace', password: 'a-very-long-password-1234' };
      const response: LoginResponse = {
        token: 'jwt-fake',
        username: 'ada.lovelace',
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

  describe('forgot', () => {
    it('should POST the email to /auth/forgot', () => {
      service.forgot({ email: 'ada@example.com' }).subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/auth/forgot`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({ email: 'ada@example.com' });
      req.flush(null);
    });
  });

  describe('reset', () => {
    it('should POST token and password to /auth/reset', () => {
      service.reset({ token: 'reset-token', password: 'new-password-123' }).subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/auth/reset`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        token: 'reset-token',
        password: 'new-password-123',
      });
      req.flush(null);
    });
  });
});
