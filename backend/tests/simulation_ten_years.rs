//! Simulador longitudinal de 10 años escolares (2016-2017 → 2025-2026).
//!
//! Todas las operaciones se hacen por HTTP contra el router real de Loco sobre
//! una base PostgreSQL efímera (`TestApp`). Semilla determinista fija: sin
//! aleatoriedad no reproducible. Se ejecuta explícitamente con:
//!
//! ```sh
//! cargo test --test simulation_ten_years -- --ignored --nocapture
//! ```
//!
//! El objetivo es cazar bugs, regresiones de invariantes y degradación de
//! rendimiento. No arregla código de producción: registra hallazgos no fatales
//! en `findings` y falla con contexto completo ante un status inesperado.

#![allow(dead_code)]
#![allow(unused_variables)]

#[path = "common/mod.rs"]
mod common;

use std::collections::HashMap;
use std::time::Instant;

use axum::http::{HeaderName, HeaderValue};
use common::TestApp;
use serde_json::{Value, json};

const DIRECTOR_USER: &str = "sim.director";
const DIRECTOR_EMAIL: &str = "sim.director@test.edu";
const PASSWORD: &str = "clave-simulador-123";
const FIRST_YEAR: i32 = 2016;
const YEARS: usize = 10;

const LEVELS: [(&str, i64); 9] = [
    ("preschool", 1),
    ("preschool", 2),
    ("preschool", 3),
    ("primary", 1),
    ("primary", 2),
    ("primary", 3),
    ("primary", 4),
    ("primary", 5),
    ("primary", 6),
];

/// Escala EBRA vigente (ADR-0021): E, B, R, A. El literal integral A–E se
/// calcula en servidor a partir de estas notas.
const LETTERS: [&str; 12] = ["E", "B", "R", "A", "E", "B", "R", "A", "B", "R", "E", "A"];

// ── Utilidades deterministas ────────────────────────────────────────────────

/// xorshift64 con semilla fija. Suficiente para una distribución estable de
/// notas y eventos sin añadir dependencias ni reloj al simulador.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn letter(&mut self) -> &'static str {
        LETTERS[self.pick(LETTERS.len())]
    }
}

fn body_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn id_of(body: &Value) -> String {
    body["id"]
        .as_str()
        .expect("la respuesta debe incluir un id")
        .to_string()
}

fn auth(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).expect("header válido"),
    )
}

/// Edad 2–18 años a fecha de hoy (ADR-0024). Se fija el día para que el test
/// sea reproducible; el rango es el que valida el backend.
fn birth_date(year_start: i32, level_number: i64) -> String {
    let natural = year_start - 5 - level_number as i32;
    let clamped = natural.clamp(2008, 2024);
    format!("{clamped:04}-05-10")
}

// ── HTTP ────────────────────────────────────────────────────────────────────

async fn request(
    app: &TestApp,
    method: &str,
    path: &str,
    token: &str,
    body: Option<&Value>,
) -> (u16, Value, String) {
    let (key, value) = auth(token);
    let response = match method {
        "GET" => app.server.get(path).add_header(key, value).await,
        "POST" => {
            app.server
                .post(path)
                .add_header(key, value)
                .json(body.unwrap_or(&json!({})))
                .await
        }
        "PATCH" => {
            app.server
                .patch(path)
                .add_header(key, value)
                .json(body.unwrap_or(&json!({})))
                .await
        }
        "PUT" => {
            app.server
                .put(path)
                .add_header(key, value)
                .json(body.unwrap_or(&json!({})))
                .await
        }
        "DELETE" => app.server.delete(path).add_header(key, value).await,
        other => panic!("método no soportado: {other}"),
    };
    let status = response.status_code().as_u16();
    let text = response.text();
    let parsed = body_json(&text);
    (status, parsed, text)
}

async fn pdf(app: &TestApp, path: &str, token: &str) -> (u16, Vec<u8>, String) {
    let (key, value) = auth(token);
    let response = app.server.get(path).add_header(key, value).await;
    let status = response.status_code().as_u16();
    let bytes = response.as_bytes().to_vec();
    (status, bytes, String::new())
}

// ── Estado de la simulación ─────────────────────────────────────────────────

#[derive(Clone)]
struct Course {
    id: String,
    level: String,
    number: i64,
    section: String,
    homeroom: Option<String>,
    subjects: Vec<Subject>,
}

#[derive(Clone)]
struct Subject {
    id: String,
    course_subject_id: String,
    is_specialty: bool,
}

#[derive(Clone)]
struct YearInfo {
    id: String,
    year_start: i32,
    courses: Vec<Course>,
    terms: Vec<String>,
    sample_course: Option<String>,
    sample_course_subject: Option<String>,
    sample_enrollment: Option<String>,
    sample_evaluation: Option<String>,
    sample_term: Option<String>,
    frozen_subject_name: Option<String>,
    section_target: Option<String>,
}

#[derive(Clone, Copy)]
struct Timing {
    op: &'static str,
    year: usize,
    ms: u128,
}

struct Sim {
    app: TestApp,
    director: String,
    coordinator: String,
    administrative: String,
    /// employee_id → token
    tokens: HashMap<String, String>,
    rng: Rng,
    year: i32,
    step: String,
    findings: Vec<String>,
    timings: Vec<Timing>,
    years: Vec<YearInfo>,
    level_ids: HashMap<String, String>,
    subject_ids: HashMap<String, String>,
    homerooms: Vec<String>,
    specialist: String,
    replacement: String,
    withdrawn_student: Option<String>,
    /// Matrícula de 6.º forzada a `E` en el Año 5 y a `A` en el Año 6.
    repeating_enrollment: Option<String>,
    graduating_enrollment: Option<String>,
}

impl Sim {
    fn fatal(&self, label: &str, endpoint: &str, status: u16, text: &str) -> ! {
        panic!(
            "\nFATAL · año={} · paso={label} · endpoint={endpoint} · status={status}\nBODY: {text}\n",
            self.year
        )
    }

    fn expect(
        &mut self,
        label: &str,
        endpoint: &str,
        actual: u16,
        expected: u16,
        text: &str,
    ) -> Value {
        if actual != expected {
            self.fatal(label, endpoint, actual, text);
        }
        body_json(text)
    }

    async fn call(
        &mut self,
        method: &str,
        endpoint: &str,
        token: &str,
        body: Option<&Value>,
        expected: u16,
    ) -> Value {
        let label = self.step.clone();
        let (status, parsed, text) = request(&self.app, method, endpoint, token, body).await;
        if status != expected {
            self.fatal(&label, endpoint, status, &text);
        }
        parsed
    }

    fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.findings
            .push(format!("Año {} · {}: {}", self.year, self.step, text));
    }

    fn timed(&mut self, op: &'static str, started: Instant) {
        let ms = started.elapsed().as_millis();
        if ms > 500 {
            self.note(format!("operación lenta {op}: {ms} ms"));
        }
        self.timings.push(Timing {
            op,
            year: (self.year - FIRST_YEAR) as usize,
            ms,
        });
    }

    async fn bootstrap(&mut self) {
        self.step = "bootstrap + login Dirección".to_string();
        let body = json!({
            "username": DIRECTOR_USER,
            "email": DIRECTOR_EMAIL,
            "password": PASSWORD,
            "first_names": "Dirección",
            "last_names": "Simulador"
        });
        let (status, _, text) =
            request(&self.app, "POST", "/api/v1/auth/bootstrap", "", Some(&body)).await;
        self.expect("bootstrap", "/api/v1/auth/bootstrap", status, 201, &text);

        let login = json!({ "identifier": DIRECTOR_EMAIL, "password": PASSWORD });
        let (status, parsed, text) =
            request(&self.app, "POST", "/api/v1/auth/login", "", Some(&login)).await;
        let parsed = self.expect("login director", "/api/v1/auth/login", status, 200, &text);
        self.director = parsed["token"].as_str().expect("token").to_string();
    }

    /// Crea empleado + usuario por HTTP, completa el cambio de clave temporal
    /// y devuelve (employee_id, token).
    async fn hire(&mut self, code: &str, kind: &str, email: &str) -> (String, String) {
        self.step = format!("alta empleado {code}");
        let employee_body = json!({
            "person": { "first_names": format!("Sim {code}"), "last_names": "Casa" },
            "employee_type": kind,
            "employee_code": code
        });
        let employee = self
            .call(
                "POST",
                "/api/v1/employees",
                &self.director.clone(),
                Some(&employee_body),
                201,
            )
            .await;
        let employee_id = id_of(&employee);

        let user_body = json!({
            "employee_id": employee_id,
            "username": code.to_lowercase().replace('-', "_"),
            "email": email
        });
        let user = self
            .call(
                "POST",
                "/api/v1/users",
                &self.director.clone(),
                Some(&user_body),
                201,
            )
            .await;
        let temporary = user["temporary_password"]
            .as_str()
            .expect("clave temporal")
            .to_string();
        let login = json!({ "identifier": email, "password": temporary });
        let (status, parsed, text) =
            request(&self.app, "POST", "/api/v1/auth/login", "", Some(&login)).await;
        let parsed = self.expect("login temporal", "/api/v1/auth/login", status, 200, &text);
        let token = parsed["token"].as_str().expect("token").to_string();
        let change = json!({ "current_password": temporary, "new_password": PASSWORD });
        let (status, _, text) = request(
            &self.app,
            "POST",
            "/api/v1/auth/change-password",
            &token,
            Some(&change),
        )
        .await;
        self.expect(
            "cambio de clave",
            "/api/v1/auth/change-password",
            status,
            200,
            &text,
        );
        self.tokens.insert(employee_id.clone(), token.clone());
        (employee_id, token)
    }

    async fn setup_catalog(&mut self) {
        self.step = "catálogo de materias y niveles".to_string();
        let levels = self
            .call(
                "GET",
                "/api/v1/academic-levels",
                &self.director.clone(),
                None,
                200,
            )
            .await;
        for level in levels.as_array().expect("levels") {
            let key = format!(
                "{}:{}",
                level["stage"].as_str().unwrap_or(""),
                level["level_number"].as_i64().unwrap_or(0)
            );
            if level["is_active"] == true {
                self.level_ids.insert(key, id_of(level));
            }
        }
        assert_eq!(self.level_ids.len(), 9, "debe haber 9 niveles activos");

        let catalog = [
            ("Lenguaje Simulado", false, true, true),
            ("Matemática Simulada", false, true, true),
            ("Inglés Simulado", true, false, true),
        ];
        for (name, specialty, preschool, primary) in catalog {
            let body = json!({
                "name": name,
                "is_specialty": specialty,
                "applies_to_preschool": preschool,
                "applies_to_primary": primary
            });
            let created = self
                .call(
                    "POST",
                    "/api/v1/subjects",
                    &self.director.clone(),
                    Some(&body),
                    201,
                )
                .await;
            self.subject_ids.insert(name.to_string(), id_of(&created));
        }
    }

    async fn create_course(
        &mut self,
        year_id: &str,
        level_number: i64,
        stage: &str,
        homeroom: Option<&str>,
    ) -> Course {
        let level_key = format!("{stage}:{level_number}");
        let level_id = self.level_ids[&level_key].clone();
        let body = json!({
            "school_year_id": year_id,
            "academic_level_id": level_id,
            "homeroom_teacher_id": homeroom,
            "max_capacity": 30
        });
        let created = self
            .call(
                "POST",
                "/api/v1/courses",
                &self.director.clone(),
                Some(&body),
                201,
            )
            .await;
        self.course_from(&created, stage, level_number).await
    }

    async fn course_from(&mut self, value: &Value, stage: &str, level_number: i64) -> Course {
        let course_id = id_of(value);
        let path = format!("/api/v1/courses/{course_id}/subjects?page=1&page_size=100");
        let page = self
            .call("GET", &path, &self.director.clone(), None, 200)
            .await;
        let mut subjects = Vec::new();
        for item in page["items"].as_array().expect("course subjects") {
            subjects.push(Subject {
                id: item["subject"]["id"].as_str().unwrap_or("").to_string(),
                course_subject_id: id_of(item),
                is_specialty: item["subject"]["is_specialty"] == true,
            });
        }
        Course {
            id: course_id,
            level: stage.to_string(),
            number: level_number,
            section: value["section"].as_str().unwrap_or("U").to_string(),
            homeroom: value["homeroom_teacher_id"].as_str().map(str::to_string),
            subjects,
        }
    }

    async fn list_courses(&mut self, year_id: &str) -> Vec<Value> {
        let path = format!("/api/v1/courses?school_year_id={year_id}&page=1&page_size=100");
        let page = self
            .call("GET", &path, &self.director.clone(), None, 200)
            .await;
        page["items"].as_array().expect("cursos").clone()
    }

    async fn terms_of(&mut self, year_id: &str) -> Vec<String> {
        let path = format!("/api/v1/school-years/{year_id}/terms");
        let terms = self
            .call("GET", &path, &self.director.clone(), None, 200)
            .await;
        terms
            .as_array()
            .expect("lapsos")
            .iter()
            .map(id_of)
            .collect()
    }

    async fn create_student(&mut self, code: &str, year_start: i32, level_number: i64) -> String {
        let body = json!({
            "person": {
                "first_names": format!("Niño {code}"),
                "last_names": "Simulador",
                "birth_date": birth_date(year_start, level_number)
            }
        });
        let created = self
            .call(
                "POST",
                "/api/v1/students",
                &self.director.clone(),
                Some(&body),
                201,
            )
            .await;
        id_of(&created)
    }

    async fn enroll(&mut self, student_id: &str, course_id: &str) -> String {
        let body = json!({ "student_id": student_id, "course_id": course_id });
        let created = self
            .call(
                "POST",
                "/api/v1/enrollments",
                &self.director.clone(),
                Some(&body),
                201,
            )
            .await;
        id_of(&created)
    }

    async fn active_enrollments(&mut self, course_id: &str) -> Vec<String> {
        let path =
            format!("/api/v1/enrollments?course_id={course_id}&status=active&page=1&page_size=100");
        let page = self
            .call("GET", &path, &self.director.clone(), None, 200)
            .await;
        page["items"]
            .as_array()
            .expect("matrículas")
            .iter()
            .map(id_of)
            .collect()
    }

    /// Prepara el año: creación, clonación idempotente, promoción, activación y
    /// apertura de los tres lapsos.
    /// Baja de guía y especialista, alta de reemplazos. Se ejecuta ANTES de
    /// clonar para que `clone-structure` deba omitir a los inactivos.
    async fn rotate_staff(&mut self, year_id: &str, year_start: i32) {
        self.step = "rotación docente: baja y reemplazo".to_string();
        let outgoing = self.homerooms[8].clone();
        let endpoint = format!("/api/v1/employees/{outgoing}");
        // Año 4: baja con `ended_on` vencido (B3). Año 7: baja con soft delete.
        let (status, expected, text) = if year_start == 2019 {
            let body = json!({ "ended_on": format!("{year_start}-06-30") });
            let (status, _, text) =
                request(&self.app, "PATCH", &endpoint, &self.director, Some(&body)).await;
            (status, 200, text)
        } else {
            let (status, _, text) =
                request(&self.app, "DELETE", &endpoint, &self.director, None).await;
            (status, 204, text)
        };
        self.expect("baja docente", &endpoint, status, expected, &text);
        let replacement_body = json!({
            "person": {
                "first_names": format!("Reemplazo {year_start}"),
                "last_names": "Simulador"
            },
            "employee_type": "teacher",
            "employee_code": format!("REMP-{year_start}")
        });
        let replacement = self
            .call(
                "POST",
                "/api/v1/employees",
                &self.director.clone(),
                Some(&replacement_body),
                201,
            )
            .await;
        self.replacement = id_of(&replacement);
        self.homerooms[8] = self.replacement.clone();
        let replacement_user = json!({
            "employee_id": self.replacement,
            "username": format!("remp_{year_start}"),
            "email": format!("remp-{year_start}@test.edu")
        });
        let user = self
            .call(
                "POST",
                "/api/v1/users",
                &self.director.clone(),
                Some(&replacement_user),
                201,
            )
            .await;
        let temporary = user["temporary_password"]
            .as_str()
            .expect("temporal")
            .to_string();
        let email = format!("remp-{year_start}@test.edu");
        let login = json!({ "identifier": email, "password": temporary });
        let (status, parsed, text) =
            request(&self.app, "POST", "/api/v1/auth/login", "", Some(&login)).await;
        let parsed = self.expect("login reemplazo", "/api/v1/auth/login", status, 200, &text);
        let token = parsed["token"].as_str().expect("token").to_string();
        let change = json!({ "current_password": temporary, "new_password": PASSWORD });
        let (status, _, text) = request(
            &self.app,
            "POST",
            "/api/v1/auth/change-password",
            &token,
            Some(&change),
        )
        .await;
        self.expect(
            "cambio de clave reemplazo",
            "/api/v1/auth/change-password",
            status,
            200,
            &text,
        );
        self.tokens.insert(self.replacement.clone(), token);
        self.step = "reasignar guía reemplazante".to_string();

        // Rotación también del especialista del año.
        let old_specialist = self.specialist.clone();
        let endpoint = format!("/api/v1/employees/{old_specialist}");
        let (status, _, text) = request(&self.app, "DELETE", &endpoint, &self.director, None).await;
        self.expect("baja especialista", &endpoint, status, 204, &text);
        let email = format!("sim.spec.{year_start}@test.edu");
        let (new_specialist, _) = self
            .hire(&format!("SIM-SPEC-R{year_start}"), "teacher", &email)
            .await;
        let subject_id = self.subject_ids["Inglés Simulado"].clone();
        let delete_path = format!(
            "/api/v1/specialist-assignments?school_year_id={year_id}&subject_id={subject_id}&employee_id={old_specialist}"
        );
        let (status, _, _) = request(&self.app, "DELETE", &delete_path, &self.director, None).await;
        if status != 204 && status != 404 {
            self.note(format!(
                "baja de asignación de especialista devolvió {status} inesperado"
            ));
        }
        self.specialist = new_specialist;
    }

    async fn open_year(&mut self, idx: usize) -> YearInfo {
        let year_start = FIRST_YEAR + idx as i32;
        self.year = year_start;
        self.step = "crear año escolar".to_string();
        let created = self
            .call(
                "POST",
                "/api/v1/school-years",
                &self.director.clone(),
                Some(&json!({ "year_start": year_start })),
                201,
            )
            .await;
        let year_id = id_of(&created);

        let mut courses = Vec::new();
        if idx == 0 {
            self.step = "crear cursos del primer año".to_string();
            for (i, (stage, number)) in LEVELS.iter().enumerate() {
                let teacher = self.homerooms[i].clone();
                courses.push(
                    self.create_course(&year_id, *number, stage, Some(&teacher))
                        .await,
                );
            }
            self.step = "asignar especialista del año".to_string();
            let body = json!({
                "school_year_id": year_id,
                "subject_id": self.subject_ids["Inglés Simulado"],
                "employee_id": self.specialist
            });
            let (status, _, text) = request(
                &self.app,
                "POST",
                "/api/v1/specialist-assignments",
                &self.director,
                Some(&body),
            )
            .await;
            self.expect(
                "asignar especialista",
                "/api/v1/specialist-assignments",
                status,
                201,
                &text,
            );
        } else {
            if idx == 3 || idx == 6 {
                self.rotate_staff(&year_id, year_start).await;
            }
            let source = self.years[idx - 1].id.clone();
            self.step = "clone-structure/preview".to_string();
            let path = format!(
                "/api/v1/school-years/{year_id}/clone-structure/preview?\
                 source_school_year_id={source}&copy_homeroom_team=true&copy_specialists=true"
            );
            let started = Instant::now();
            let preview = self
                .call("GET", &path, &self.director.clone(), None, 200)
                .await;
            self.timed("clone-preview", started);

            self.step = "clone-structure POST".to_string();
            let body = json!({
                "source_school_year_id": source,
                "copy_homeroom_team": true,
                "copy_specialists": true,
                "copy_capacity": true
            });
            let endpoint = format!("/api/v1/school-years/{year_id}/clone-structure");
            let applied = self
                .call("POST", &endpoint, &self.director.clone(), Some(&body), 201)
                .await;
            if idx == 3 || idx == 6 {
                let inactive = applied["skipped_inactive_teachers"]
                    .as_array()
                    .map(Vec::len)
                    .unwrap_or(0);
                if inactive == 0 {
                    self.note("clone-structure no reportó docentes inactivos al rotar");
                }
            }
            if idx == 3 || idx == 6 {
                // Tras clonar ya existen los cursos: asignar al especialista
                // reemplazante para que se le creen las asignaciones por año.
                self.step = "asignar especialista reemplazante".to_string();
                // La clonación copia la asignación del año anterior aunque el
                // empleado ya esté de baja: se retira antes de reasignar.
                let list_path = format!("/api/v1/specialist-assignments?school_year_id={year_id}");
                let list = self
                    .call("GET", &list_path, &self.director.clone(), None, 200)
                    .await;
                for item in list["items"].as_array().expect("especialistas del año") {
                    let path = format!(
                        "/api/v1/specialist-assignments?school_year_id={}&subject_id={}&employee_id={}",
                        year_id,
                        item["subject"]["id"].as_str().unwrap_or(""),
                        item["employee"]["id"].as_str().unwrap_or("")
                    );
                    let (status, _, _) =
                        request(&self.app, "DELETE", &path, &self.director, None).await;
                    if status != 204 && status != 404 {
                        self.note(format!("retirar especialista clonado devolvió {status}"));
                    }
                }
                let body = json!({
                    "school_year_id": year_id,
                    "subject_id": self.subject_ids["Inglés Simulado"],
                    "employee_id": self.specialist
                });
                let (status, _, text) = request(
                    &self.app,
                    "POST",
                    "/api/v1/specialist-assignments",
                    &self.director,
                    Some(&body),
                )
                .await;
                self.expect(
                    "nuevo especialista",
                    "/api/v1/specialist-assignments",
                    status,
                    201,
                    &text,
                );
            }
            let planned = preview["planned_courses"]
                .as_array()
                .map(Vec::len)
                .unwrap_or(0);
            let created_courses = applied["created_courses"].as_u64().unwrap_or(0) as usize;
            let skipped = applied["skipped_existing_courses"]
                .as_array()
                .map(Vec::len)
                .unwrap_or(0);
            if planned != created_courses + skipped {
                self.note(format!(
                    "clone preview/aplicado discrepantes: planned={planned} created={created_courses} skipped={skipped}"
                ));
            }

            self.step = "clone-structure POST idempotente".to_string();
            let repeated = self
                .call("POST", &endpoint, &self.director.clone(), Some(&body), 201)
                .await;
            for field in [
                "created_courses",
                "created_course_subjects",
                "created_team_members",
                "created_specialists",
            ] {
                let value = repeated[field].as_u64().unwrap_or(0);
                if value != 0 {
                    self.note(format!("clone idempotente rompió {field}={value}"));
                }
            }

            let mut patched_guide = false;
            for raw in self.list_courses(&year_id).await {
                let stage = raw["academic_level"]["stage"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let number = raw["academic_level"]["level_number"].as_i64().unwrap_or(0);
                let mut course = self.course_from(&raw, &stage, number).await;
                if (idx == 3 || idx == 6) && !patched_guide && number == 6 && stage == "primary" {
                    patched_guide = true;
                    let patch = json!({ "homeroom_teacher_id": self.homerooms[8] });
                    let endpoint = format!("/api/v1/courses/{}", course.id);
                    let updated = self
                        .call(
                            "PATCH",
                            &endpoint,
                            &self.director.clone(),
                            Some(&patch),
                            200,
                        )
                        .await;
                    course.homeroom = updated["homeroom_teacher_id"].as_str().map(str::to_string);
                }
                courses.push(course);
            }

            if idx == 3 {
                self.step = "división de sección 1.er Grado → A + B".to_string();
                let source = courses
                    .iter()
                    .find(|course| course.level == "primary" && course.number == 1)
                    .cloned()
                    .expect("curso de 1.er Grado");
                // El docente de la sección nueva debe estar libre en el año:
                // los nueve guías ya tienen su cargo exclusivo por curso.
                let email = format!("sim.seccion-b.{year_start}@test.edu");
                let (new_homeroom, _) = self
                    .hire(&format!("SIM-SEC-B-{year_start}"), "teacher", &email)
                    .await;
                let new_course = self
                    .create_course(&year_id, 1, "primary", Some(&new_homeroom))
                    .await;
                println!(
                    "Año {year_start} · división de sección: {} → {}",
                    source.section, new_course.section
                );
                courses.push(new_course);
            }
        }

        self.step = "promote-year/preview".to_string();
        if idx > 0 {
            let source = self.years[idx - 1].id.clone();
            let path = format!(
                "/api/v1/school-years/{year_id}/promote-year/preview?source_school_year_id={source}"
            );
            let started = Instant::now();
            let preview = self
                .call("GET", &path, &self.director.clone(), None, 200)
                .await;
            self.timed("promote-preview", started);
            let conflicts = preview["capacity_conflicts"].as_u64().unwrap_or(0);
            let auto_expand = conflicts > 0;
            if auto_expand {
                self.note(format!("sobrecupo detectado en {conflicts} cursos destino"));
            }

            let mut overrides = Vec::new();
            if idx == 3
                && let Some(planned) = preview["planned"].as_array()
            {
                let target = courses
                    .iter()
                    .find(|course| {
                        course.level == "primary" && course.number == 1 && course.section == "B"
                    })
                    .map(|course| course.id.clone());
                let first = courses
                    .iter()
                    .find(|course| {
                        course.level == "primary" && course.number == 1 && course.section == "A"
                    })
                    .map(|course| course.id.clone());
                if let (Some(target), Some(first)) = (target, first) {
                    // Solo se reparte la cohorte que llega a 1.er Grado;
                    // el resto de grados conserva su mapping automático.
                    let mut n = 0;
                    for item in planned {
                        if item["target_course_id"].as_str() == Some(first.as_str()) {
                            if n % 2 == 0 {
                                overrides.push(json!({
                                    "enrollment_id": item["enrollment_id"],
                                    "target_course_id": target
                                }));
                            }
                            n += 1;
                        }
                    }
                }
            }
            let body = json!({
                "source_school_year_id": source,
                "auto_expand_capacity": auto_expand,
                "mapping_overrides": overrides
            });
            let endpoint = format!("/api/v1/school-years/{year_id}/promote-year");
            self.step = "promote-year POST".to_string();
            let applied = self
                .call("POST", &endpoint, &self.director.clone(), Some(&body), 200)
                .await;
            let planned_count = preview["planned_count"].as_u64().unwrap_or(0);
            let created = applied["created_enrollment_ids"]
                .as_array()
                .map(Vec::len)
                .unwrap_or(0) as u64;
            if planned_count != created {
                self.note(format!(
                    "promoción preview/aplicado: planned={planned_count} created={created}"
                ));
            }
            self.step = "promote-year POST idempotente".to_string();
            let repeated = self
                .call("POST", &endpoint, &self.director.clone(), Some(&body), 200)
                .await;
            let repeated_created = repeated["created_enrollment_ids"]
                .as_array()
                .map(Vec::len)
                .unwrap_or(0);
            if repeated_created != 0 {
                self.note(format!(
                    "promoción idempotente creó {repeated_created} matrículas"
                ));
            }
        }

        self.step = "activar año y abrir 3 lapsos".to_string();
        let endpoint = format!("/api/v1/school-years/{year_id}");
        let (status, _, text) = request(
            &self.app,
            "PATCH",
            &endpoint,
            &self.director,
            Some(&json!({ "status": "active" })),
        )
        .await;
        self.expect("activar año", &endpoint, status, 200, &text);
        let terms = self.terms_of(&year_id).await;
        assert_eq!(terms.len(), 3, "tres lapsos por año");
        for term in &terms {
            let endpoint = format!("/api/v1/school-years/{year_id}/terms/{term}");
            let (status, _, text) = request(
                &self.app,
                "PATCH",
                &endpoint,
                &self.director,
                Some(&json!({ "is_open": true })),
            )
            .await;
            self.expect("abrir lapso", &endpoint, status, 200, &text);
        }

        YearInfo {
            id: year_id,
            year_start,
            courses,
            terms,
            sample_course: None,
            sample_course_subject: None,
            sample_enrollment: None,
            sample_evaluation: None,
            sample_term: None,
            frozen_subject_name: None,
            section_target: None,
        }
    }

    /// Ingresos, retiros, traslados, reingresos, rotación de catálogo y cambio
    /// de sección con y sin notas.
    async fn inject_events(&mut self, idx: usize, info: &mut YearInfo) {
        self.year = info.year_start;
        self.step = "ingreso anual en 1.er Nivel".to_string();
        let p1 = info
            .courses
            .iter()
            .find(|course| course.level == "preschool" && course.number == 1)
            .expect("curso de 1.er Nivel")
            .clone();
        for n in 1..=2 {
            let code = format!("SIM{}-P1-{n:02}", info.year_start);
            let student = self.create_student(&code, info.year_start, 1).await;
            self.enroll(&student, &p1.id).await;
        }

        if idx % 3 == 1 {
            self.step = "ingreso intermedio en 3.er Grado".to_string();
            let g3 = info
                .courses
                .iter()
                .find(|course| course.level == "primary" && course.number == 3)
                .expect("curso de 3.er Grado")
                .clone();
            let code = format!("SIM{}-G3-01", info.year_start);
            let student = self.create_student(&code, info.year_start, 3).await;
            self.enroll(&student, &g3.id).await;
        }

        self.step = "retiro / traslado / cancelación auditados".to_string();
        let candidates = self.active_enrollments(&p1.id).await;
        if let Some(enrollment) = candidates.first() {
            let status = match idx % 3 {
                0 => "withdrawn",
                1 => "transferred",
                _ => "cancelled",
            };
            if idx == 2 {
                self.withdrawn_student = Some(enrollment.clone());
            }
            let endpoint = format!("/api/v1/enrollments/{enrollment}");
            let body = json!({
                "status": status,
                "reason": format!("Evento simulado {status} año {}", info.year_start)
            });
            let (code, _, text) =
                request(&self.app, "PATCH", &endpoint, &self.director, Some(&body)).await;
            self.expect("cambio de estado", &endpoint, code, 200, &text);
        }

        if idx == 4 {
            self.step = "reingreso de estudiante retirado en el Año 3".to_string();
            if let Some(student) = self.withdrawn_student.clone() {
                let path = format!("/api/v1/enrollments/{student}");
                let detail = self
                    .call("GET", &path, &self.director.clone(), None, 200)
                    .await;
                let student_id = detail["student_id"]
                    .as_str()
                    .expect("student id")
                    .to_string();
                let g1 = info
                    .courses
                    .iter()
                    .find(|course| course.level == "primary" && course.number == 1)
                    .expect("curso de 1.er Grado")
                    .clone();
                self.enroll(&student_id, &g1.id).await;
            } else {
                self.note("no hubo matrícula retirada en el Año 3 para reingresar");
            }
        }

        if idx == 3 || idx == 6 {
            self.step = "cambios en catálogo de materias".to_string();
            let suffix = info.year_start;
            for (name, new_name) in [
                ("Lenguaje Simulado", format!("Lenguaje Simulado v{suffix}")),
                (
                    "Matemática Simulada",
                    format!("Matemática Simulada v{suffix}"),
                ),
            ] {
                let id = self.subject_ids[&name.to_string()].clone();
                let endpoint = format!("/api/v1/subjects/{id}");
                let (status, _, text) = request(
                    &self.app,
                    "PATCH",
                    &endpoint,
                    &self.director,
                    Some(&json!({ "name": new_name })),
                )
                .await;
                self.expect("renombrar materia", &endpoint, status, 200, &text);
                self.subject_ids.insert(name.to_string(), id);
            }
            let body = json!({
                "name": format!("Nueva Materia {suffix}"),
                "is_specialty": false,
                "applies_to_preschool": false,
                "applies_to_primary": true
            });
            let created = self
                .call(
                    "POST",
                    "/api/v1/subjects",
                    &self.director.clone(),
                    Some(&body),
                    201,
                )
                .await;
            let new_id = id_of(&created);
            self.step = "retirar materia antigua del catálogo (soft delete)".to_string();
            let endpoint = format!("/api/v1/subjects/{new_id}");
            let (status, _, text) =
                request(&self.app, "DELETE", &endpoint, &self.director, None).await;
            self.expect("retirar materia", &endpoint, status, 204, &text);
        }

        if idx == 3 {
            self.step = "cambio de sección antes de cargar notas".to_string();
            let g1_courses: Vec<Course> = info
                .courses
                .iter()
                .filter(|course| course.level == "primary" && course.number == 1)
                .cloned()
                .collect();
            let mut moved = false;
            for (i, g1) in g1_courses.iter().enumerate() {
                let enrollments = self.active_enrollments(&g1.id).await;
                let Some(enrollment) = enrollments.first() else {
                    continue;
                };
                let Some(sibling) = g1_courses.iter().find(|course| course.id != g1.id) else {
                    continue;
                };
                let endpoint = format!("/api/v1/enrollments/{enrollment}/section");
                let status = request(
                    &self.app,
                    "PATCH",
                    &endpoint,
                    &self.director,
                    Some(&json!({ "course_id": sibling.id })),
                )
                .await
                .0;
                if status != 200 {
                    self.fatal(
                        "mover sección sin notas",
                        &endpoint,
                        status,
                        "ver body de la petición",
                    );
                }
                info.sample_enrollment = Some(enrollment.clone());
                info.section_target = Some(g1.id.clone());
                moved = true;
                let _ = i;
                break;
            }
            if !moved {
                self.note("no había matrícula activa en 1.er Grado para mover de sección");
            }
        }
    }

    /// Evaluación realista de los tres lapsos, cierre de lapso y cierre de año.
    async fn evaluate_and_close(&mut self, idx: usize, info: &mut YearInfo) {
        let year_id = info.id.clone();
        self.year = info.year_start;

        // Repitiente de 6.º Grado: se fuerza `E` en el Año 5 y `A` en el Año 6
        // para verificar la cadena repitente → egresado.
        if idx == 4 {
            self.step = "seleccionar repitiente de 6.º Grado".to_string();
            if let Some(course) = info
                .courses
                .iter()
                .find(|course| course.level == "primary" && course.number == 6)
            {
                self.repeating_enrollment =
                    self.active_enrollments(&course.id).await.first().cloned();
            }
        }
        if idx == 5 {
            self.step = "localizar egresado del año anterior".to_string();
            if let Some(previous) = self.repeating_enrollment.clone() {
                let path = format!("/api/v1/enrollments/{previous}");
                let detail = self
                    .call("GET", &path, &self.director.clone(), None, 200)
                    .await;
                let student = detail["student_id"].as_str().unwrap_or("").to_string();
                let path = format!(
                    "/api/v1/enrollments?student_id={student}&school_year_id={year_id}&page=1&page_size=10"
                );
                let page = self
                    .call("GET", &path, &self.director.clone(), None, 200)
                    .await;
                self.graduating_enrollment = page["items"][0]["id"].as_str().map(str::to_string);
            }
        }

        for (course_index, course) in info.courses.clone().iter().enumerate() {
            let enrollments = self.active_enrollments(&course.id).await;
            if enrollments.is_empty() {
                continue;
            }
            if info.sample_course.is_none() && course.level == "primary" {
                info.sample_course = Some(course.id.clone());
                info.sample_term = Some(info.terms[0].clone());
                if info.sample_enrollment.is_none() {
                    info.sample_enrollment = Some(enrollments[0].clone());
                }
            }

            for subject in &course.subjects {
                if info.sample_course_subject.is_none()
                    && course.level == "primary"
                    && !subject.is_specialty
                {
                    info.sample_course_subject = Some(subject.course_subject_id.clone());
                }
                let writer = if subject.is_specialty {
                    self.specialist.clone()
                } else {
                    course
                        .homeroom
                        .clone()
                        .unwrap_or_else(|| self.director.clone())
                };
                let token = self
                    .tokens
                    .get(&writer)
                    .cloned()
                    .unwrap_or_else(|| self.director.clone());

                for (term_index, term) in info.terms.iter().enumerate() {
                    self.step = format!(
                        "evaluación {} / {} / lapso {}",
                        course.level,
                        course.number,
                        term_index + 1
                    );
                    let evaluation_body = json!({
                        "term_id": term,
                        "title": format!("Indicador {}-{}-{}", course.number, term_index + 1, course_index),
                        "weight_percentage": null,
                        "teacher_assignment_id": null,
                        "auto_publish": true
                    });
                    let endpoint = format!(
                        "/api/v1/course-subjects/{}/evaluations",
                        subject.course_subject_id
                    );
                    let evaluation =
                        request(&self.app, "POST", &endpoint, &token, Some(&evaluation_body)).await;
                    if evaluation.0 != 201 {
                        let detail = format!(
                            "{} | curso {}-{} sección {} · materia especialidad={} · writer={} · {}",
                            evaluation.2,
                            course.level,
                            course.number,
                            course.section,
                            subject.is_specialty,
                            writer,
                            term
                        );
                        self.fatal("crear evaluación", &endpoint, evaluation.0, &detail);
                    }
                    let evaluation_id = id_of(&evaluation.1);
                    if info.sample_evaluation.is_none() && course.level == "primary" {
                        info.sample_evaluation = Some(evaluation_id.clone());
                    }

                    for enrollment in &enrollments {
                        let skip = idx == 5
                            && course.level == "primary"
                            && course.number == 1
                            && term_index == 2
                            && enrollment == enrollments.first().expect("hay matrículas activas");
                        if skip {
                            continue;
                        }
                        let (field, value) = if course.level == "preschool" {
                            ("descriptive_progress", "consolidated")
                        } else if Some(enrollment.as_str()) == self.repeating_enrollment.as_deref()
                            && idx == 4
                        {
                            // `A` es el literal más bajo de EBRA: integral E → repite.
                            ("qualitative_ebra", "A")
                        } else if Some(enrollment.as_str()) == self.graduating_enrollment.as_deref()
                            && idx == 5
                        {
                            // `E` es el más alto: integral A → egresa.
                            ("qualitative_ebra", "E")
                        } else {
                            ("qualitative_ebra", self.rng.letter())
                        };
                        let grade = json!({ field: value });
                        let endpoint =
                            format!("/api/v1/evaluations/{evaluation_id}/grades/{enrollment}");
                        let response =
                            request(&self.app, "PUT", &endpoint, &token, Some(&grade)).await;
                        if response.0 != 200 {
                            self.fatal("cargar nota", &endpoint, response.0, &response.2);
                        }
                    }

                    self.step = "calcular resultado de lapso".to_string();
                    let calculate_body = if course.level == "preschool" {
                        json!({
                            "results": enrollments.iter().map(|enrollment| json!({
                                "enrollment_id": enrollment,
                                "descriptive_summary": "Participa y comparte con el grupo."
                            })).collect::<Vec<_>>()
                        })
                    } else {
                        json!({})
                    };
                    let endpoint = format!(
                        "/api/v1/course-subjects/{}/terms/{}/results/calculate",
                        subject.course_subject_id, term
                    );
                    let response = request(
                        &self.app,
                        "POST",
                        &endpoint,
                        &self.director,
                        Some(&calculate_body),
                    )
                    .await;
                    if response.0 != 200 {
                        self.fatal("calcular lapso", &endpoint, response.0, &response.2);
                    }
                }
            }
        }

        // Los tres lapsos se cierran después de cargar todas las notas: cerrar
        // el primero dentro del bucle bloquearía la escritura en el siguiente.
        for (term_index, term) in info.terms.iter().enumerate() {
            self.step = format!("impacto y cierre del lapso {}", term_index + 1);
            let endpoint = format!("/api/v1/school-years/{year_id}/terms/{term}/close-impact");
            let response = request(&self.app, "GET", &endpoint, &self.director, None).await;
            if response.0 != 200 {
                self.fatal("close-impact de lapso", &endpoint, response.0, &response.2);
            }
            let unresolved = response.1["enrollments_without_result"]
                .as_u64()
                .unwrap_or(0);
            // En el Año 6 se deja a un estudiante de 1.er Grado sin notas en el
            // tercer lapso a propósito: es el caso `unresolved_enrollments`.
            if unresolved > 0 && !(idx == 5 && term_index == 2) {
                self.note(format!(
                    "lapso {} con {unresolved} matrículas sin resultado en el cierre",
                    term_index + 1
                ));
            }
            let endpoint = format!("/api/v1/school-years/{year_id}/terms/{term}");
            let response = request(
                &self.app,
                "PATCH",
                &endpoint,
                &self.director,
                Some(&json!({ "is_open": false })),
            )
            .await;
            if response.0 != 200 {
                self.fatal("cerrar lapso", &endpoint, response.0, &response.2);
            }
        }

        if idx == 3 {
            self.step = "cambio de sección después de cargar notas".to_string();
            if let Some(enrollment) = info.sample_enrollment.clone() {
                let detail_path = format!("/api/v1/enrollments/{enrollment}");
                let _detail = self
                    .call("GET", &detail_path, &self.director.clone(), None, 200)
                    .await;
                if let Some(sibling) = info.section_target.clone() {
                    let endpoint = format!("/api/v1/enrollments/{enrollment}/section");
                    let response = request(
                        &self.app,
                        "PATCH",
                        &endpoint,
                        &self.director,
                        Some(&json!({ "course_id": sibling })),
                    )
                    .await;
                    if response.0 != 409 {
                        self.fatal(
                            "mover sección con notas debía fallar 409",
                            &endpoint,
                            response.0,
                            &response.2,
                        );
                    }
                }
            }
        }

        self.step = "congelar nombre de materia en el cierre".to_string();
        if let Some(term) = info.terms.first().cloned() {
            let mut candidates: Vec<String> = info
                .sample_course_subject
                .iter()
                .cloned()
                .collect::<Vec<_>>();
            for course in &info.courses {
                for subject in &course.subjects {
                    if !subject.is_specialty {
                        candidates.push(subject.course_subject_id.clone());
                    }
                }
            }
            let mut dangling = Vec::new();
            for cs in candidates {
                let path = format!("/api/v1/gradebook?course_subject_id={cs}&term_id={term}");
                let (status, book, text) =
                    request(&self.app, "GET", &path, &self.director, None).await;
                if status == 200 {
                    if info.frozen_subject_name.is_none() {
                        info.frozen_subject_name = Some(
                            book["course_subject"]["subject_name"]
                                .as_str()
                                .unwrap_or("")
                                .to_string(),
                        );
                        info.sample_course_subject = Some(cs.clone());
                    }
                } else if status == 404 {
                    dangling.push((cs, text));
                } else {
                    self.fatal("gradebook al congelar nombre", &path, status, &text);
                }
            }
            if !dangling.is_empty() {
                self.note(format!(
                    "{} course_subjects con materia retirada del catálogo devuelven 404 en /gradebook (ej. {}): {}",
                    dangling.len(),
                    dangling[0].0,
                    dangling[0].1
                ));
            }
        }

        self.step = "close-impact de año".to_string();
        let endpoint = format!("/api/v1/school-years/{year_id}/close-impact");
        let started = Instant::now();
        let impact = self
            .call("GET", &endpoint, &self.director.clone(), None, 200)
            .await;
        self.timed("close-impact", started);
        let projected_promoted = impact["projected"]["promoted"].as_u64().unwrap_or(0);
        let projected_repeating = impact["projected"]["repeating"].as_u64().unwrap_or(0);
        let projected_graduated = impact["projected"]["graduated"].as_u64().unwrap_or(0);
        let total_unresolved = impact["total_unresolved"].as_u64().unwrap_or(0);
        let listed = impact["unresolved_enrollments"]
            .as_array()
            .map(Vec::len)
            .unwrap_or(0);
        if total_unresolved > listed as u64 {
            self.note(format!(
                "close-impact limita la lista a {listed} de {total_unresolved} no resueltas"
            ));
        }
        if idx == 5 && total_unresolved == 0 {
            self.note("el año con nota incompleta no reportó unresolved_enrollments");
        }

        self.step = "cerrar año escolar".to_string();
        let endpoint = format!("/api/v1/school-years/{year_id}");
        let started = Instant::now();
        let (status, _, text) = request(
            &self.app,
            "PATCH",
            &endpoint,
            &self.director,
            Some(&json!({ "status": "closed" })),
        )
        .await;
        self.timed("close_year", started);
        self.expect("cerrar año", &endpoint, status, 200, &text);

        self.step = "verificar proyección vs aplicado".to_string();
        let (status, page, text) = request(
            &self.app,
            "GET",
            &format!("/api/v1/enrollments?school_year_id={year_id}&page=1&page_size=100"),
            &self.director,
            None,
        )
        .await;
        let page = self.expect(
            "listar matrículas",
            "/api/v1/enrollments",
            status,
            200,
            &text,
        );
        let mut promoted = 0_u64;
        let mut repeating = 0_u64;
        let mut graduated = 0_u64;
        for item in page["items"].as_array().expect("matrículas") {
            match item["status"].as_str().unwrap_or("") {
                "promoted" => promoted += 1,
                "repeating" => repeating += 1,
                "graduated" => graduated += 1,
                _ => {}
            }
        }
        if promoted < projected_promoted
            || repeating < projected_repeating
            || graduated < projected_graduated
        {
            self.note(format!(
                "cierre aplicó menos de lo proyectado: promovidos {promoted}/{projected_promoted}, repitentes {repeating}/{projected_repeating}, egresados {graduated}/{projected_graduated}"
            ));
        }

        self.step = "verificar repitiente/egresado y Preescolar sin reprobados".to_string();
        for (label, enrollment) in [
            ("repitiente 6.º", self.repeating_enrollment.clone()),
            ("egresado", self.graduating_enrollment.clone()),
        ] {
            if let (Some(id), Some(expected)) = (
                enrollment,
                if label == "repitiente 6.º" && idx == 4 {
                    Some("repeating")
                } else if label == "egresado" && idx == 5 {
                    Some("graduated")
                } else {
                    None
                },
            ) {
                let path = format!("/api/v1/enrollments/{id}");
                let detail = self
                    .call("GET", &path, &self.director.clone(), None, 200)
                    .await;
                if detail["status"].as_str() != Some(expected) {
                    self.note(format!(
                        "{label}: estado {} en lugar de {expected}",
                        detail["status"]
                    ));
                }
            }
        }
        let preschool_courses: Vec<String> = info
            .courses
            .iter()
            .filter(|course| course.level == "preschool")
            .map(|course| course.id.clone())
            .collect();
        for course_id in preschool_courses {
            let path = format!(
                "/api/v1/enrollments?course_id={course_id}&status=repeating&page=1&page_size=10"
            );
            let (status, page, text) = request(&self.app, "GET", &path, &self.director, None).await;
            let page = self.expect("reprobados en Preescolar", &path, status, 200, &text);
            let count = page["total_items"].as_u64().unwrap_or(0);
            if count > 0 {
                self.note(format!("Preescolar con {count} matrículas repitentes"));
            }
        }
    }

    /// Verificación histórica al final del Año 10.
    async fn verify_history(&mut self) {
        for idx in [0usize, 4, 8, 9] {
            let info = self.years[idx].clone();
            self.year = info.year_start;
            let term = info.terms[0].clone();
            let mut sampled_course = info.sample_course.clone();

            self.step = "lectura histórica gradebook".to_string();
            if let (Some(cs), Some(sample_term)) =
                (info.sample_course_subject.clone(), Some(term.clone()))
            {
                let path =
                    format!("/api/v1/gradebook?course_subject_id={cs}&term_id={sample_term}");
                let started = Instant::now();
                let book = self
                    .call("GET", &path, &self.director.clone(), None, 200)
                    .await;
                self.timed("gradebook", started);
                if sampled_course.is_none() {
                    sampled_course = book["course_subject"]["course_id"]
                        .as_str()
                        .map(str::to_string);
                }
                if let Some(expected) = info.frozen_subject_name.clone() {
                    let actual = book["course_subject"]["subject_name"]
                        .as_str()
                        .unwrap_or("");
                    if actual != expected {
                        self.fatal(
                            "nombre de materia histórico alterado",
                            &path,
                            200,
                            &format!("esperado={expected} actual={actual}"),
                        );
                    }
                }
                if book["school_year_status"].as_str() != Some("closed") {
                    self.note("gradebook histórico no reporta school_year_status=closed");
                }
            }

            self.step = "auditoría histórica".to_string();
            let path = format!(
                "/api/v1/grading/audit-summary?school_year_id={}&term_id={}",
                info.id, term
            );
            let started = Instant::now();
            let summary = self
                .call("GET", &path, &self.director.clone(), None, 200)
                .await;
            self.timed("audit-summary", started);
            if summary["courses"].as_array().map(Vec::len).unwrap_or(0) == 0 {
                self.note("audit-summary histórico devolvió 0 cursos");
            }

            self.step = "boletín JSON histórico".to_string();
            if let Some(enrollment) = info.sample_enrollment.clone() {
                let path = format!("/api/v1/enrollments/{enrollment}/report-card");
                let response = request(&self.app, "GET", &path, &self.director, None).await;
                if response.0 != 200 {
                    self.fatal("boletín JSON histórico", &path, response.0, &response.2);
                }
            }

            self.step = "boletín PDF individual histórico".to_string();
            if let Some(enrollment) = info.sample_enrollment.clone() {
                let path =
                    format!("/api/v1/enrollments/{enrollment}/report-card/pdf?term_id={term}");
                let (status, bytes, _) = pdf(&self.app, &path, &self.director).await;
                if status != 200 || !bytes.starts_with(b"%PDF-") {
                    self.fatal("PDF individual histórico", &path, status, "no es PDF");
                }
            }

            self.step = "boletín PDF por lote histórico".to_string();
            if let Some(course) = sampled_course.clone() {
                let path = format!("/api/v1/courses/{course}/report-cards/pdf?term_id={term}");
                let started = Instant::now();
                let (status, bytes, _) = pdf(&self.app, &path, &self.director).await;
                self.timed("pdf-batch", started);
                if status != 200 || !bytes.starts_with(b"%PDF-") {
                    self.fatal("PDF lote histórico", &path, status, "no es PDF");
                }
            }

            self.step = "intento de escritura en año cerrado".to_string();
            if let (Some(evaluation), Some(enrollment)) = (
                info.sample_evaluation.clone(),
                info.sample_enrollment.clone(),
            ) {
                let path = format!("/api/v1/evaluations/{evaluation}/grades/{enrollment}");
                let response = request(
                    &self.app,
                    "PUT",
                    &path,
                    &self.director,
                    Some(&json!({ "qualitative_ebra": "A" })),
                )
                .await;
                if response.0 != 409 && response.0 != 403 {
                    self.fatal(
                        "escritura en año cerrado debía ser rechazada",
                        &path,
                        response.0,
                        &response.2,
                    );
                }
            }
        }
    }

    fn print_report(&self) {
        println!("\n=== TELEMETRÍA (ms) · Año 1 / Año 5 / Año 10 ===");
        println!(
            "{:<20} {:>10} {:>10} {:>10}",
            "operación", "Año 1", "Año 5", "Año 10"
        );
        for op in [
            "clone-preview",
            "promote-preview",
            "close-impact",
            "close_year",
            "gradebook",
            "audit-summary",
            "pdf-batch",
        ] {
            let mut values = [String::from("—"), String::from("—"), String::from("—")];
            for timing in &self.timings {
                if timing.op == op {
                    let slot = match timing.year {
                        0 => 0,
                        4 => 1,
                        9 => 2,
                        _ => continue,
                    };
                    values[slot] = format!("{}", timing.ms);
                }
            }
            println!(
                "{:<20} {:>10} {:>10} {:>10}",
                op, values[0], values[1], values[2]
            );
        }
        println!("\n=== HALLAZGOS ({}) ===", self.findings.len());
        for finding in &self.findings {
            println!("- {finding}");
        }
        if self.findings.is_empty() {
            println!("- (ninguno)");
        }
    }
}

#[tokio::test]
#[ignore = "simulador longitudinal: ejecutar explícitamente con --ignored --nocapture"]
async fn simulation_ten_years() {
    let app = TestApp::spawn().await;
    let mut sim = Sim {
        app,
        director: String::new(),
        coordinator: String::new(),
        administrative: String::new(),
        tokens: HashMap::new(),
        rng: Rng(0x5A71_2026_2016),
        year: FIRST_YEAR,
        step: "inicio".to_string(),
        findings: Vec::new(),
        timings: Vec::new(),
        years: Vec::new(),
        level_ids: HashMap::new(),
        subject_ids: HashMap::new(),
        homerooms: Vec::new(),
        specialist: String::new(),
        replacement: String::new(),
        withdrawn_student: None,
        repeating_enrollment: None,
        graduating_enrollment: None,
    };

    sim.bootstrap().await;
    sim.step = "alta de roles".to_string();
    let (coordinator, _) = sim
        .hire("SIM-COORD", "coordinator", "sim.coord@test.edu")
        .await;
    sim.coordinator = sim.tokens[&coordinator].clone();
    let (administrative, _) = sim
        .hire("SIM-ADMIN", "administrative", "sim.admin@test.edu")
        .await;
    sim.administrative = sim.tokens[&administrative].clone();
    for i in 0..9 {
        let (employee, _) = sim
            .hire(
                &format!("SIM-DOC-{i:02}"),
                "teacher",
                &format!("sim.doc.{i:02}@test.edu"),
            )
            .await;
        sim.homerooms.push(employee);
    }
    let (specialist, _) = sim.hire("SIM-SPEC", "teacher", "sim.spec@test.edu").await;
    sim.specialist = specialist;

    // Los roles de Coordinación y Administración se ejercitan en lecturas: el
    // simulador usa Dirección para escribir y verifica que ambos lean 200.
    sim.step = "verificación de roles no directivos".to_string();
    let (status, _, text) = request(
        &sim.app,
        "GET",
        "/api/v1/academic-levels",
        &sim.coordinator,
        None,
    )
    .await;
    sim.expect(
        "Coordinación lee niveles",
        "/api/v1/academic-levels",
        status,
        200,
        &text,
    );
    let (status, _, text) = request(
        &sim.app,
        "GET",
        "/api/v1/academic-levels",
        &sim.administrative,
        None,
    )
    .await;
    sim.expect(
        "Administración lee niveles",
        "/api/v1/academic-levels",
        status,
        200,
        &text,
    );

    sim.setup_catalog().await;

    for idx in 0..YEARS {
        sim.year = FIRST_YEAR + idx as i32;
        let mut info = sim.open_year(idx).await;
        sim.inject_events(idx, &mut info).await;
        sim.evaluate_and_close(idx, &mut info).await;
        sim.years.push(info);
    }

    sim.step = "volumen total a 10 años".to_string();
    for (label, path) in [
        ("matrículas", "/api/v1/enrollments?page=1&page_size=1"),
        ("cursos", "/api/v1/courses?page=1&page_size=1"),
        ("años escolares", "/api/v1/school-years?page=1&page_size=1"),
    ] {
        let (status, page, text) = request(&sim.app, "GET", path, &sim.director, None).await;
        let page = sim.expect("contar volumen", path, status, 200, &text);
        println!(
            "volumen a 10 años · {label}: {} registros",
            page["total_items"]
        );
    }

    sim.verify_history().await;
    sim.print_report();
    assert!(
        sim.findings.is_empty(),
        "el simulador terminó con {} hallazgos:\n{}",
        sim.findings.len(),
        sim.findings.join("\n")
    );
}
