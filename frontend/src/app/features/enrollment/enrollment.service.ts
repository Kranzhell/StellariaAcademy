import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  CourseResponse,
  CourseSubjectResponse,
  EnrollmentResponse,
  ListCourseSubjectsParams,
  ListCoursesParams,
  ListEnrollmentsParams,
  ListSubjectsParams,
  ListTeacherAssignmentsParams,
  Page,
  SubjectResponse,
  TeacherAssignmentResponse,
} from './enrollment.types';

// =============================================================================
// EnrollmentService
// =============================================================================
// Cliente HTTP del feature enrollment. Cubre los 17 endpoints GET del backend
// (read-only MVP, Iteración 12): 5 listados paginados, 5 gets por id, 1
// sub-recurso de course_subjects. La creación, edición, borrado y el flujo
// de PATCH (state machine de enrollments) se difieren a iteraciones futuras.
//
// El docente (Teacher) ve los cursos donde es homeroom-teacher y los
// listados asociados (course_subjects, teacher_assignments, enrollments de
// esos cursos). El filtrado homeroom se aplica en cliente sobre los datos
// ya cargados (banner + filtro client-side); el backend no aplica
// TeacherScope sobre enrollments (ADR-0009 D4 limita la superficie a
// Grade* + schedule_slots).
// =============================================================================

@Service()
export class EnrollmentService {
  private readonly http = inject(HttpClient);

  // ── Subjects ───────────────────────────────────────────────────────────────

  listSubjects(params?: ListSubjectsParams): Observable<Page<SubjectResponse>> {
    return this.http.get<Page<SubjectResponse>>('/subjects', {
      params: this.buildParams(params),
    });
  }

  getSubject(id: string): Observable<SubjectResponse> {
    return this.http.get<SubjectResponse>(`/subjects/${id}`);
  }

  // ── Courses ────────────────────────────────────────────────────────────────

  listCourses(params?: ListCoursesParams): Observable<Page<CourseResponse>> {
    return this.http.get<Page<CourseResponse>>('/courses', {
      params: this.buildParams(params),
    });
  }

  getCourse(id: string): Observable<CourseResponse> {
    return this.http.get<CourseResponse>(`/courses/${id}`);
  }

  // ── Course subjects (sub-recurso de /courses/{id}/subjects) ──────────────

  listCourseSubjects(
    courseId: string,
    params?: ListCourseSubjectsParams,
  ): Observable<Page<CourseSubjectResponse>> {
    return this.http.get<Page<CourseSubjectResponse>>(`/courses/${courseId}/subjects`, {
      params: this.buildParams(params),
    });
  }

  // ── Teacher assignments ──────────────────────────────────────────────────

  listTeacherAssignments(
    params?: ListTeacherAssignmentsParams,
  ): Observable<Page<TeacherAssignmentResponse>> {
    return this.http.get<Page<TeacherAssignmentResponse>>('/teacher-assignments', {
      params: this.buildParams(params),
    });
  }

  getTeacherAssignment(id: string): Observable<TeacherAssignmentResponse> {
    return this.http.get<TeacherAssignmentResponse>(`/teacher-assignments/${id}`);
  }

  // ── Enrollments ───────────────────────────────────────────────────────────

  listEnrollments(params?: ListEnrollmentsParams): Observable<Page<EnrollmentResponse>> {
    return this.http.get<Page<EnrollmentResponse>>('/enrollments', {
      params: this.buildParams(params),
    });
  }

  getEnrollment(id: string): Observable<EnrollmentResponse> {
    return this.http.get<EnrollmentResponse>(`/enrollments/${id}`);
  }

  // ── Helpers ────────────────────────────────────────────────────────────────

  private buildParams(params?: object): HttpParams {
    let httpParams = new HttpParams();
    if (!params) {
      return httpParams;
    }
    for (const [key, value] of Object.entries(params)) {
      if (value === undefined || value === null || value === '') {
        continue;
      }
      httpParams = httpParams.set(key, String(value));
    }
    return httpParams;
  }
}