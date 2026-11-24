import { TestBed } from '@angular/core/testing';

import { Permission, Role } from '@core/auth/permissions';
import { TEST_SESSION_STORAGE_KEY } from '@core/errors/api-error';
import { LoginResponse } from '@features/identity/identity.types';

import { SessionService } from './session.service';

function makeLogin(role: Role): LoginResponse {
  return {
    token: 'jwt-fake',
    username: 'ada.lovelace',
    expires_at: '2026-07-06T12:00:00Z',
    user_id: '00000000-0000-0000-0000-000000000001',
    employee_id: '00000000-0000-0000-0000-000000000002',
    email: `${role}@example.com`,
    role,
  };
}

function futureIso(minutes: number): string {
  return new Date(Date.now() + minutes * 60_000).toISOString();
}

describe('SessionService', () => {
  let service: SessionService;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({});
    service = TestBed.inject(SessionService);
  });

  afterEach(() => {
    sessionStorage.clear();
  });

  it('should start unauthenticated', () => {
    expect(service.isLoggedIn()).toBe(false);
    expect(service.token()).toBeNull();
    expect(service.user()).toBeNull();
    expect(service.role()).toBeNull();
  });

  describe('start', () => {
    it('should populate token, user, and expiry', () => {
      service.start(makeLogin(Role.Director));

      expect(service.token()).toBe('jwt-fake');
      expect(service.user()?.email).toBe('director@example.com');
      expect(service.user()?.role).toBe(Role.Director);
      expect(service.role()).toBe(Role.Director);
      expect(service.isLoggedIn()).toBe(true);
      expect(service.expiresAt()?.toISOString()).toBe('2026-07-06T12:00:00.000Z');
    });
  });

  describe('mustChangePassword', () => {
    it('se persiste al iniciar y se limpia tras el cambio sin cerrar la sesión', () => {
      service.start({ ...makeLogin(Role.Teacher), must_change_password: true });
      expect(service.mustChangePassword()).toBe(true);
      expect(
        JSON.parse(sessionStorage.getItem(TEST_SESSION_STORAGE_KEY) ?? '{}').mustChangePassword,
      ).toBe(true);

      service.clearMustChangePassword();
      expect(service.mustChangePassword()).toBe(false);
      expect(service.isLoggedIn()).toBe(true);
      expect(
        JSON.parse(sessionStorage.getItem(TEST_SESSION_STORAGE_KEY) ?? '{}').mustChangePassword,
      ).toBe(false);
    });

    it('lo activa el interceptor y se desecha al cerrar sesión', () => {
      service.start(makeLogin(Role.Teacher));
      service.markMustChangePassword();
      expect(service.mustChangePassword()).toBe(true);
      service.clear();
      expect(service.mustChangePassword()).toBe(false);
    });
  });

  describe('clear', () => {
    it('should reset all state', () => {
      service.start(makeLogin(Role.Director));
      service.clear();

      expect(service.isLoggedIn()).toBe(false);
      expect(service.token()).toBeNull();
      expect(service.user()).toBeNull();
      expect(service.role()).toBeNull();
      expect(service.expiresAt()).toBeNull();
    });
  });

  describe('hasPermission', () => {
    it('should return false when not logged in', () => {
      expect(service.hasPermission(Permission.UserRead)).toBe(false);
    });

    it('should reflect role-to-permission mapping', () => {
      service.start(makeLogin(Role.Teacher));
      expect(service.hasPermission(Permission.GradeRead)).toBe(true);
      expect(service.hasPermission(Permission.UserRead)).toBe(false);
      expect(service.hasPermission(Permission.EmployeeRead)).toBe(false);
    });

    it('should delegate grade writing and keep consolidation for Director', () => {
      service.start(makeLogin(Role.Director));
      for (const permission of Object.values(Permission)) {
        const delegated =
          permission === Permission.EvaluationManage || permission === Permission.GradeManage;
        expect(service.hasPermission(permission)).toBe(!delegated);
      }
    });
  });

  describe('hasAnyPermission', () => {
    it('should return true if at least one permission matches', () => {
      service.start(makeLogin(Role.Administrative));
      expect(
        service.hasAnyPermission([Permission.UserRead, Permission.GuardianManage]),
      ).toBe(true);
    });

    it('should return false if no permission matches', () => {
      service.start(makeLogin(Role.Teacher));
      expect(
        service.hasAnyPermission([Permission.UserRead, Permission.EmployeeRead]),
      ).toBe(false);
    });

    it('should return false when not logged in', () => {
      expect(service.hasAnyPermission([Permission.GradeRead])).toBe(false);
    });
  });

  describe('sessionStorage persistence', () => {
    it('persists the session on start and hydrates it on a fresh instance (F5)', () => {
      service.start({ ...makeLogin(Role.Coordinator), expires_at: futureIso(60) });

      const restored = new SessionService();

      expect(restored.isLoggedIn()).toBe(true);
      expect(restored.token()).toBe('jwt-fake');
      expect(restored.user()?.email).toBe('coordinator@example.com');
      expect(restored.role()).toBe(Role.Coordinator);
    });

    it('discards an expired persisted session on hydration', () => {
      service.start({ ...makeLogin(Role.Director), expires_at: futureIso(60) });
      const stale = JSON.parse(sessionStorage.getItem('stellaria.session.v1') ?? '{}') as {
        expiresAt: string;
      };
      sessionStorage.setItem(
        'stellaria.session.v1',
        JSON.stringify({ ...stale, expiresAt: new Date(Date.now() - 60_000).toISOString() }),
      );

      const restored = new SessionService();

      expect(restored.isLoggedIn()).toBe(false);
      expect(sessionStorage.getItem('stellaria.session.v1')).toBeNull();
    });

    it('removes the persisted session on clear', () => {
      service.start({ ...makeLogin(Role.Director), expires_at: futureIso(60) });
      expect(sessionStorage.getItem('stellaria.session.v1')).not.toBeNull();

      service.clear();

      expect(sessionStorage.getItem('stellaria.session.v1')).toBeNull();
    });
  });
});
