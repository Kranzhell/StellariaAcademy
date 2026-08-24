import { TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { describe, expect, it, beforeEach, afterEach, inject } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GradingService } from './grading.service';
import { environment } from '@env/environment';

describe('GradingService', () => {
  let service: GradingService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(GradingService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => {
    http.verify();
  });

  it('getGradebook hace GET /gradebook con course_subject_id y term_id', () => {
    service.getGradebook('cs-1', 't-1').subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/gradebook`,
    );
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('course_subject_id')).toBe('cs-1');
    expect(req.request.params.get('term_id')).toBe('t-1');
    req.flush({});
  });

  it('getMyScope hace GET /my-scope sin params', () => {
    service.getMyScope().subscribe();
    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/my-scope`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.keys().length).toBe(0);
    req.flush({ stages: [], course_subjects: [] });
  });
});
