use sea_orm_migration::{prelude::*, sea_orm::ConnectionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // ─────────────────────────────────────────────────────────────────
        // EXTENSIONS
        // ─────────────────────────────────────────────────────────────────
        exec(manager, "CREATE EXTENSION IF NOT EXISTS pgcrypto").await?;
        exec(manager, "CREATE EXTENSION IF NOT EXISTS citext").await?;
        exec(manager, "CREATE EXTENSION IF NOT EXISTS btree_gist").await?;

        // ─────────────────────────────────────────────────────────────────
        // ENUMS
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TYPE public.document_type AS ENUM ('V', 'E', 'P')",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.gender_type AS ENUM ('male', 'female', 'other', 'unspecified')",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.employee_type AS ENUM (
                'teacher', 'administrative', 'director', 'coordinator'
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.user_status AS ENUM ('active', 'inactive', 'blocked')",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.academic_stage AS ENUM (
                'primary', 'middle_general', 'high_school', 'other'
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.enrollment_status AS ENUM (
                'active', 'withdrawn', 'transferred', 'promoted',
                'repeating', 'graduated', 'cancelled'
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.teacher_assignment_status AS ENUM ('active', 'inactive')",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.teacher_assignment_role AS ENUM (
                'primary', 'co_teacher', 'assistant', 'substitute'
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.grading_scale_type AS ENUM (
                'quantitative_0_20', 'qualitative_letters'
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.qualitative_grade_type AS ENUM (
                'E', 'B', 'R', 'A', 'C', 'D'
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE TYPE public.evaluation_status AS ENUM (
                'draft', 'published', 'closed', 'cancelled'
            )",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TRIGGER FUNCTION
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            r#"
            CREATE OR REPLACE FUNCTION update_updated_at_column()
            RETURNS TRIGGER AS $$
            BEGIN
                NEW.updated_at = NOW();
                RETURN NEW;
            END;
            $$ LANGUAGE plpgsql
            "#,
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: people
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.people (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                first_names varchar(100) NOT NULL,
                last_names varchar(100) NOT NULL,
                document_type public.document_type,
                document_number varchar(30),
                birth_date date,
                gender public.gender_type NOT NULL DEFAULT 'unspecified',
                address text,
                phone varchar(30),
                email citext,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_people_document_pair CHECK (
                    (document_type IS NULL AND document_number IS NULL)
                    OR
                    (document_type IS NOT NULL AND document_number IS NOT NULL)
                )
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_people_document_active
                ON public.people (document_type, document_number)
                WHERE deleted_at IS NULL
                  AND document_type IS NOT NULL
                  AND document_number IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_people_name_active
                ON public.people (last_names, first_names)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: employees
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.employees (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                person_id uuid NOT NULL UNIQUE
                    REFERENCES public.people(id) ON DELETE RESTRICT,
                employee_code varchar(30),
                employee_type public.employee_type NOT NULL,
                position varchar(100),
                specialty varchar(150),
                hired_on date,
                ended_on date,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_employees_dates CHECK (
                    ended_on IS NULL OR hired_on IS NULL OR ended_on >= hired_on
                )
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_employees_code_active
                ON public.employees (employee_code)
                WHERE deleted_at IS NULL AND employee_code IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_employees_type_active
                ON public.employees (employee_type)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: users
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.users (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                employee_id uuid UNIQUE
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                email citext NOT NULL UNIQUE,
                password_hash text,
                external_auth_subject varchar(255) UNIQUE,
                status public.user_status NOT NULL DEFAULT 'active',
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                CONSTRAINT chk_users_auth_source CHECK (
                    password_hash IS NOT NULL OR external_auth_subject IS NOT NULL
                )
            )",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: students
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.students (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                person_id uuid NOT NULL UNIQUE
                    REFERENCES public.people(id) ON DELETE RESTRICT,
                student_code varchar(50),
                admission_date date,
                exit_date date,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_students_dates CHECK (
                    exit_date IS NULL OR admission_date IS NULL OR exit_date >= admission_date
                )
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_students_code_active
                ON public.students (student_code)
                WHERE deleted_at IS NULL AND student_code IS NOT NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: guardians
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.guardians (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                person_id uuid NOT NULL UNIQUE
                    REFERENCES public.people(id) ON DELETE RESTRICT,
                occupation varchar(150),
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz
            )",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: student_guardians
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.student_guardians (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                student_id uuid NOT NULL
                    REFERENCES public.students(id) ON DELETE RESTRICT,
                guardian_id uuid NOT NULL
                    REFERENCES public.guardians(id) ON DELETE RESTRICT,
                relationship varchar(50) NOT NULL,
                is_primary boolean NOT NULL DEFAULT false,
                can_pick_up boolean NOT NULL DEFAULT false,
                receives_notifications boolean NOT NULL DEFAULT true,
                created_at timestamptz NOT NULL DEFAULT now(),
                CONSTRAINT ux_student_guardian UNIQUE (student_id, guardian_id)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_student_primary_guardian
                ON public.student_guardians (student_id)
                WHERE is_primary = true",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: school_years
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.school_years (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                code varchar(20) NOT NULL UNIQUE,
                name varchar(100) NOT NULL,
                start_date date NOT NULL,
                end_date date NOT NULL,
                period daterange GENERATED ALWAYS AS (
                    daterange(start_date, end_date, '[]')
                ) STORED,
                is_current boolean NOT NULL DEFAULT false,
                is_archived boolean NOT NULL DEFAULT false,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                CONSTRAINT chk_school_year_dates CHECK (end_date >= start_date),
                CONSTRAINT ex_school_years_no_overlap
                    EXCLUDE USING gist (period WITH &&)
                    WHERE (is_archived = false)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_school_years_one_current
                ON public.school_years (is_current)
                WHERE is_current = true",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: academic_terms
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.academic_terms (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                school_year_id uuid NOT NULL
                    REFERENCES public.school_years(id) ON DELETE RESTRICT,
                term_number smallint NOT NULL,
                name varchar(50),
                start_date date NOT NULL,
                end_date date NOT NULL,
                period daterange GENERATED ALWAYS AS (
                    daterange(start_date, end_date, '[]')
                ) STORED,
                is_open boolean NOT NULL DEFAULT false,
                force_open boolean NOT NULL DEFAULT false,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                CONSTRAINT chk_academic_terms_number CHECK (term_number BETWEEN 1 AND 6),
                CONSTRAINT chk_academic_terms_dates CHECK (end_date >= start_date),
                CONSTRAINT ux_academic_terms_year_number UNIQUE (school_year_id, term_number),
                CONSTRAINT ex_academic_terms_no_overlap_per_year
                    EXCLUDE USING gist (
                        school_year_id WITH =,
                        period WITH &&
                    )
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_academic_terms_school_year
                ON public.academic_terms (school_year_id, term_number)",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: academic_levels
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.academic_levels (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                level_number smallint NOT NULL UNIQUE,
                name varchar(80) NOT NULL,
                stage public.academic_stage NOT NULL DEFAULT 'primary',
                default_grading_scale public.grading_scale_type NOT NULL DEFAULT 'quantitative_0_20',
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                CONSTRAINT chk_academic_levels_number CHECK (level_number > 0)
            )",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: subjects
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.subjects (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                code varchar(30),
                name varchar(100) NOT NULL,
                is_specialty boolean NOT NULL DEFAULT false,
                report_card_order integer,
                default_grading_scale public.grading_scale_type NOT NULL DEFAULT 'quantitative_0_20',
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_subjects_report_order CHECK (
                    report_card_order IS NULL OR report_card_order > 0
                )
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_subjects_code_active
                ON public.subjects (code)
                WHERE deleted_at IS NULL AND code IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_subjects_name_active
                ON public.subjects (name)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: courses
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.courses (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                school_year_id uuid NOT NULL
                    REFERENCES public.school_years(id) ON DELETE RESTRICT,
                academic_level_id uuid NOT NULL
                    REFERENCES public.academic_levels(id) ON DELETE RESTRICT,
                section varchar(10) NOT NULL,
                homeroom_teacher_id uuid
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                max_capacity integer NOT NULL DEFAULT 30,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_courses_capacity CHECK (max_capacity > 0),
                CONSTRAINT ux_courses_id_school_year UNIQUE (id, school_year_id)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_courses_year_level_section_active
                ON public.courses (school_year_id, academic_level_id, section)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_courses_year_level_active
                ON public.courses (school_year_id, academic_level_id)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_courses_homeroom_teacher
                ON public.courses (homeroom_teacher_id)
                WHERE homeroom_teacher_id IS NOT NULL AND deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: course_subjects
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.course_subjects (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                course_id uuid NOT NULL
                    REFERENCES public.courses(id) ON DELETE RESTRICT,
                subject_id uuid NOT NULL
                    REFERENCES public.subjects(id) ON DELETE RESTRICT,
                grading_scale public.grading_scale_type NOT NULL DEFAULT 'quantitative_0_20',
                weekly_hours smallint NOT NULL DEFAULT 0,
                report_card_order integer,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_course_subjects_weekly_hours CHECK (weekly_hours >= 0),
                CONSTRAINT chk_course_subjects_report_order CHECK (
                    report_card_order IS NULL OR report_card_order > 0
                ),
                CONSTRAINT ux_course_subjects_id_course UNIQUE (id, course_id),
                CONSTRAINT ux_course_subjects_id_subject UNIQUE (id, subject_id)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_course_subjects_course_subject_active
                ON public.course_subjects (course_id, subject_id)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_course_subjects_subject_active
                ON public.course_subjects (subject_id)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: teacher_assignments
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.teacher_assignments (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                course_subject_id uuid NOT NULL
                    REFERENCES public.course_subjects(id) ON DELETE RESTRICT,
                employee_id uuid NOT NULL
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                role public.teacher_assignment_role NOT NULL DEFAULT 'primary',
                status public.teacher_assignment_status NOT NULL DEFAULT 'active',
                valid_from date,
                valid_until date,
                workload_percentage numeric(5,2) NOT NULL DEFAULT 100.00,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_teacher_assignments_dates CHECK (
                    valid_until IS NULL OR valid_from IS NULL OR valid_until >= valid_from
                ),
                CONSTRAINT chk_teacher_assignments_workload CHECK (
                    workload_percentage >= 0 AND workload_percentage <= 100
                ),
                CONSTRAINT ux_teacher_assignments_id_employee_course_subject
                    UNIQUE (id, employee_id, course_subject_id)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_teacher_assignments_employee_active
                ON public.teacher_assignments (employee_id)
                WHERE deleted_at IS NULL AND status = 'active'",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_teacher_assignments_course_subject_active
                ON public.teacher_assignments (course_subject_id)
                WHERE deleted_at IS NULL AND status = 'active'",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_teacher_assignments_one_primary_active
                ON public.teacher_assignments (course_subject_id)
                WHERE deleted_at IS NULL AND status = 'active' AND role = 'primary'",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_teacher_assignments_no_duplicate_active
                ON public.teacher_assignments (course_subject_id, employee_id, role)
                WHERE deleted_at IS NULL AND status = 'active'",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: enrollments
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.enrollments (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                student_id uuid NOT NULL
                    REFERENCES public.students(id) ON DELETE RESTRICT,
                school_year_id uuid NOT NULL,
                course_id uuid NOT NULL,
                status public.enrollment_status NOT NULL DEFAULT 'active',
                enrollment_date date NOT NULL DEFAULT current_date,
                withdrawal_date date,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT fk_enrollments_course_school_year
                    FOREIGN KEY (course_id, school_year_id)
                    REFERENCES public.courses(id, school_year_id)
                    ON DELETE RESTRICT,
                CONSTRAINT chk_enrollments_dates CHECK (
                    withdrawal_date IS NULL OR withdrawal_date >= enrollment_date
                ),
                CONSTRAINT ux_enrollments_id_course UNIQUE (id, course_id),
                CONSTRAINT ux_enrollments_id_student UNIQUE (id, student_id)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_enrollments_student_year
                ON public.enrollments (student_id, school_year_id)",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_enrollments_course_status
                ON public.enrollments (course_id, status)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_enrollments_year_status
                ON public.enrollments (school_year_id, status)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_enrollments_one_current_per_student_year
                ON public.enrollments (student_id, school_year_id)
                WHERE deleted_at IS NULL AND status IN ('active', 'promoted')",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_enrollments_student_course_active
                ON public.enrollments (student_id, course_id)
                WHERE deleted_at IS NULL AND status = 'active'",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: evaluations
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.evaluations (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                course_subject_id uuid NOT NULL
                    REFERENCES public.course_subjects(id) ON DELETE RESTRICT,
                term_id uuid NOT NULL
                    REFERENCES public.academic_terms(id) ON DELETE RESTRICT,
                teacher_assignment_id uuid
                    REFERENCES public.teacher_assignments(id) ON DELETE RESTRICT,
                evaluation_number integer NOT NULL,
                title varchar(150) NOT NULL,
                description text,
                status public.evaluation_status NOT NULL DEFAULT 'draft',
                weight_percentage numeric(5,2),
                due_on date,
                created_by_employee_id uuid
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                published_at timestamptz,
                closed_at timestamptz,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_evaluations_number CHECK (evaluation_number > 0),
                CONSTRAINT chk_evaluations_weight CHECK (
                    weight_percentage IS NULL
                    OR (weight_percentage >= 0 AND weight_percentage <= 100)
                ),
                CONSTRAINT chk_evaluations_publication CHECK (
                    published_at IS NULL OR status IN ('published', 'closed', 'cancelled')
                ),
                CONSTRAINT chk_evaluations_closed CHECK (
                    closed_at IS NULL OR status IN ('closed', 'cancelled')
                ),
                CONSTRAINT ux_evaluations_id_course_subject UNIQUE (id, course_subject_id)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_evaluations_course_subject_term_number_active
                ON public.evaluations (course_subject_id, term_id, evaluation_number)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_evaluations_course_subject_term
                ON public.evaluations (course_subject_id, term_id)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_evaluations_term_status
                ON public.evaluations (term_id, status)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: student_evaluation_grades
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.student_evaluation_grades (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                enrollment_id uuid NOT NULL
                    REFERENCES public.enrollments(id) ON DELETE RESTRICT,
                course_subject_id uuid NOT NULL,
                evaluation_id uuid NOT NULL,
                graded_by_employee_id uuid
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                quantitative_grade numeric(5,2),
                qualitative_grade public.qualitative_grade_type,
                observation text,
                graded_at timestamptz NOT NULL DEFAULT now(),
                voided_at timestamptz,
                voided_by_employee_id uuid
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                void_reason text,
                supersedes_grade_id uuid
                    REFERENCES public.student_evaluation_grades(id) ON DELETE RESTRICT,
                CONSTRAINT fk_grades_evaluation_course_subject
                    FOREIGN KEY (evaluation_id, course_subject_id)
                    REFERENCES public.evaluations(id, course_subject_id)
                    ON DELETE RESTRICT,
                CONSTRAINT chk_grades_single_grade_type CHECK (
                    (
                        quantitative_grade IS NOT NULL
                        AND qualitative_grade IS NULL
                        AND quantitative_grade >= 0
                        AND quantitative_grade <= 20
                    )
                    OR
                    (
                        quantitative_grade IS NULL
                        AND qualitative_grade IS NOT NULL
                    )
                ),
                CONSTRAINT chk_grades_void_data CHECK (
                    (
                        voided_at IS NULL
                        AND voided_by_employee_id IS NULL
                        AND void_reason IS NULL
                    )
                    OR
                    (
                        voided_at IS NOT NULL
                        AND voided_by_employee_id IS NOT NULL
                        AND void_reason IS NOT NULL
                    )
                )
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_grades_current_per_enrollment_evaluation
                ON public.student_evaluation_grades (enrollment_id, evaluation_id)
                WHERE voided_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_grades_evaluation_current
                ON public.student_evaluation_grades (evaluation_id)
                WHERE voided_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_grades_enrollment_current
                ON public.student_evaluation_grades (enrollment_id)
                WHERE voided_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_grades_supersedes
                ON public.student_evaluation_grades (supersedes_grade_id)
                WHERE supersedes_grade_id IS NOT NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: term_subject_results
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.term_subject_results (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                enrollment_id uuid NOT NULL
                    REFERENCES public.enrollments(id) ON DELETE RESTRICT,
                course_subject_id uuid NOT NULL
                    REFERENCES public.course_subjects(id) ON DELETE RESTRICT,
                term_id uuid NOT NULL
                    REFERENCES public.academic_terms(id) ON DELETE RESTRICT,
                quantitative_final numeric(5,2),
                qualitative_final public.qualitative_grade_type,
                calculated_at timestamptz NOT NULL DEFAULT now(),
                closed_at timestamptz,
                closed_by_employee_id uuid
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                CONSTRAINT chk_term_results_single_grade_type CHECK (
                    (
                        quantitative_final IS NOT NULL
                        AND qualitative_final IS NULL
                        AND quantitative_final >= 0
                        AND quantitative_final <= 20
                    )
                    OR
                    (
                        quantitative_final IS NULL
                        AND qualitative_final IS NOT NULL
                    )
                )
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_term_subject_results
                ON public.term_subject_results (enrollment_id, course_subject_id, term_id)",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_term_subject_results_term_course_subject
                ON public.term_subject_results (term_id, course_subject_id)",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: classrooms
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.classrooms (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                code varchar(30) NOT NULL UNIQUE,
                name varchar(100),
                capacity integer,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT chk_classrooms_capacity CHECK (
                    capacity IS NULL OR capacity > 0
                )
            )",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: schedule_slots
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.schedule_slots (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                school_year_id uuid NOT NULL
                    REFERENCES public.school_years(id) ON DELETE RESTRICT,
                term_id uuid
                    REFERENCES public.academic_terms(id) ON DELETE RESTRICT,
                course_id uuid NOT NULL
                    REFERENCES public.courses(id) ON DELETE RESTRICT,
                course_subject_id uuid NOT NULL,
                teacher_assignment_id uuid NOT NULL,
                teacher_employee_id uuid NOT NULL,
                classroom_id uuid
                    REFERENCES public.classrooms(id) ON DELETE RESTRICT,
                day_of_week smallint NOT NULL,
                starts_at time NOT NULL,
                ends_at time NOT NULL,
                time_minutes int4range GENERATED ALWAYS AS (
                    int4range(
                        ((EXTRACT(HOUR FROM starts_at)::int * 60) + EXTRACT(MINUTE FROM starts_at)::int),
                        ((EXTRACT(HOUR FROM ends_at)::int * 60) + EXTRACT(MINUTE FROM ends_at)::int),
                        '[)'
                    )
                ) STORED,
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                deleted_at timestamptz,
                CONSTRAINT fk_schedule_course_subject_course
                    FOREIGN KEY (course_subject_id, course_id)
                    REFERENCES public.course_subjects(id, course_id)
                    ON DELETE RESTRICT,
                CONSTRAINT fk_schedule_teacher_assignment_consistency
                    FOREIGN KEY (teacher_assignment_id, teacher_employee_id, course_subject_id)
                    REFERENCES public.teacher_assignments(id, employee_id, course_subject_id)
                    ON DELETE RESTRICT,
                CONSTRAINT chk_schedule_day_of_week CHECK (day_of_week BETWEEN 1 AND 7),
                CONSTRAINT chk_schedule_time CHECK (ends_at > starts_at),
                CONSTRAINT ex_schedule_no_course_overlap
                    EXCLUDE USING gist (
                        school_year_id WITH =,
                        course_id WITH =,
                        day_of_week WITH =,
                        time_minutes WITH &&
                    )
                    WHERE (deleted_at IS NULL),
                CONSTRAINT ex_schedule_no_teacher_overlap
                    EXCLUDE USING gist (
                        school_year_id WITH =,
                        teacher_employee_id WITH =,
                        day_of_week WITH =,
                        time_minutes WITH &&
                    )
                    WHERE (deleted_at IS NULL),
                CONSTRAINT ex_schedule_no_classroom_overlap
                    EXCLUDE USING gist (
                        school_year_id WITH =,
                        classroom_id WITH =,
                        day_of_week WITH =,
                        time_minutes WITH &&
                    )
                    WHERE (deleted_at IS NULL AND classroom_id IS NOT NULL)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_schedule_teacher
                ON public.schedule_slots (school_year_id, teacher_employee_id, day_of_week)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_schedule_course
                ON public.schedule_slots (school_year_id, course_id, day_of_week)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_schedule_classroom
                ON public.schedule_slots (school_year_id, classroom_id, day_of_week)
                WHERE deleted_at IS NULL AND classroom_id IS NOT NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // TABLE: academic_audit_logs
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE TABLE public.academic_audit_logs (
                id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                actor_user_id uuid
                    REFERENCES public.users(id) ON DELETE SET NULL,
                actor_employee_id uuid
                    REFERENCES public.employees(id) ON DELETE SET NULL,
                entity_table varchar(100) NOT NULL,
                entity_id uuid NOT NULL,
                action varchar(50) NOT NULL,
                before_data jsonb,
                after_data jsonb,
                reason text,
                occurred_at timestamptz NOT NULL DEFAULT now(),
                CONSTRAINT chk_audit_action_not_blank CHECK (length(trim(action)) > 0),
                CONSTRAINT chk_audit_entity_table_not_blank CHECK (length(trim(entity_table)) > 0)
            )",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_audit_entity
                ON public.academic_audit_logs (entity_table, entity_id, occurred_at DESC)",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_audit_actor_user
                ON public.academic_audit_logs (actor_user_id, occurred_at DESC)
                WHERE actor_user_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_audit_actor_employee
                ON public.academic_audit_logs (actor_employee_id, occurred_at DESC)
                WHERE actor_employee_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_audit_after_data_gin
                ON public.academic_audit_logs USING gin (after_data)",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // UPDATE TRIGGERS
        // ─────────────────────────────────────────────────────────────────
        let tables_with_updated_at = [
            "people",
            "employees",
            "users",
            "students",
            "guardians",
            "school_years",
            "academic_terms",
            "academic_levels",
            "subjects",
            "courses",
            "course_subjects",
            "teacher_assignments",
            "enrollments",
            "evaluations",
            "classrooms",
            "schedule_slots",
        ];

        for table in tables_with_updated_at {
            exec(
                manager,
                &format!(
                    "CREATE TRIGGER trg_{table}_updated_at \
                     BEFORE UPDATE ON public.{table} \
                     FOR EACH ROW EXECUTE FUNCTION update_updated_at_column()"
                ),
            )
            .await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Drop tables in reverse dependency order
        let tables = [
            "academic_audit_logs",
            "schedule_slots",
            "classrooms",
            "term_subject_results",
            "student_evaluation_grades",
            "evaluations",
            "enrollments",
            "teacher_assignments",
            "course_subjects",
            "courses",
            "subjects",
            "academic_levels",
            "academic_terms",
            "school_years",
            "student_guardians",
            "guardians",
            "students",
            "users",
            "employees",
            "people",
        ];

        for table in tables {
            exec(
                manager,
                &format!("DROP TABLE IF EXISTS public.{table} CASCADE"),
            )
            .await?;
        }

        // Drop enums
        let enums = [
            "evaluation_status",
            "qualitative_grade_type",
            "grading_scale_type",
            "teacher_assignment_role",
            "teacher_assignment_status",
            "enrollment_status",
            "academic_stage",
            "user_status",
            "employee_type",
            "gender_type",
            "document_type",
        ];

        for e in enums {
            exec(manager, &format!("DROP TYPE IF EXISTS public.{e} CASCADE")).await?;
        }

        // Drop function and extensions
        exec(
            manager,
            "DROP FUNCTION IF EXISTS update_updated_at_column CASCADE",
        )
        .await?;
        exec(manager, "DROP EXTENSION IF EXISTS btree_gist CASCADE").await?;
        exec(manager, "DROP EXTENSION IF EXISTS citext CASCADE").await?;
        exec(manager, "DROP EXTENSION IF EXISTS pgcrypto CASCADE").await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
