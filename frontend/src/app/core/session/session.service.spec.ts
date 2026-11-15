import { TestBed } from '@angular/core/testing';

import { Permission, Role } from '@core/auth/permissions';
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

describe('SessionService', () => {
  let service: SessionService;

  beforeEach(() => {
    TestBed.configureTestingModule({});
    service = TestBed.inject(SessionService);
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

    it('should give all permissions to Director', () => {
      service.start(makeLogin(Role.Director));
      for (const permission of Object.values(Permission)) {
        expect(service.hasPermission(permission)).toBe(true);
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
});
