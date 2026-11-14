#!/usr/bin/env node
// seed-dev-data.mjs — Idempotent dev seeder for Stellaria Academy.
//
// Creates a realistic demo dataset (5 teachers, 1 coordinator, 1 admin, ~40
// students, ~25 guardians, 12 subjects, 4 classrooms, 5 courses with
// sections, ~25 course_subjects, ~25 teacher_assignments, ~40 enrollments,
// ~15 schedule_slots, ~12 evaluations, ~30 grades, ~10 term_results) using
// only the public HTTP API. Designed for a fresh-ish `docker compose up` DB
// where only the bootstrap user and the canonical 14 academic levels exist.
//
// Re-runnable: each step checks for an existing record by a natural key
// (email, code, section+level, etc.) and reuses its id instead of erroring.
//
// Usage:
//   node tools/scripts/seed-dev-data.mjs                    # full seed
//   node tools/scripts/seed-dev-data.mjs --reset-bootstrap  # also reset prueba@prueba password
//
// Env overrides:
//   API_BASE              default http://localhost:3000/api/v1
//   ADMIN_EMAIL           default prueba@prueba
//   ADMIN_PASSWORD        default CambiaMe-2026!
//   DB_CONTAINER          default stellaria-postgres
//   DB_USER               default stellaria
//   DB_NAME               default stellaria_academy

import { execFileSync, spawnSync } from "node:child_process";

const API_BASE = process.env.API_BASE ?? "http://localhost:3000/api/v1";
const ADMIN_EMAIL = process.env.ADMIN_EMAIL ?? "prueba@prueba";
const ADMIN_PASSWORD = process.env.ADMIN_PASSWORD ?? "CambiaMe-2026!";
const DB_CONTAINER = process.env.DB_CONTAINER ?? "stellaria-postgres";
const DB_USER = process.env.DB_USER ?? "stellaria";
const DB_NAME = process.env.DB_NAME ?? "stellaria_academy";

const RESET_BOOTSTRAP = process.argv.includes("--reset-bootstrap");

let TOKEN = null;
const STATS = { created: 0, reused: 0, errors: 0 };

// ─────────────────────────────────────────────────────────────────────
// Logging
// ─────────────────────────────────────────────────────────────────────

function log(stage, msg) {
  process.stdout.write(`[${stage.padEnd(18)}] ${msg}\n`);
}

function ok(stage, msg) {
  log(stage, `✓ ${msg}`);
}

function info(stage, msg) {
  log(stage, `· ${msg}`);
}

function warn(stage, msg) {
  log(stage, `! ${msg}`);
}

function fail(stage, msg, err) {
  STATS.errors += 1;
  process.stderr.write(`[${stage.padEnd(18)}] ✗ ${msg}\n`);
  if (err) process.stderr.write(`    ${String(err).split("\n")[0]}\n`);
}

// ─────────────────────────────────────────────────────────────────────
// HTTP helpers
// ─────────────────────────────────────────────────────────────────────

async function api(method, path, body = null) {
  const headers = { "Content-Type": "application/json" };
  if (TOKEN) headers.Authorization = `Bearer ${TOKEN}`;
  const res = await fetch(`${API_BASE}${path}`, {
    method,
    headers,
    body: body === null ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  const data = text ? safeJson(text) : null;
  if (!res.ok) {
    const msg = data?.message ?? data?.error ?? res.statusText;
    const code = data?.error ?? "http_error";
    const err = new Error(`${res.status} ${code}: ${msg}`);
    err.status = res.status;
    err.code = code;
    err.body = data;
    throw err;
  }
  return data;
}

function safeJson(text) {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

async function paged(method, path, pageSize = 100) {
  const items = [];
  let cursor = null;
  do {
    const qs = new URLSearchParams();
    if (path.includes("limit=")) {
      // Path already carries its own query string; don't append a duplicate.
    } else {
      qs.set("limit", String(pageSize));
    }
    if (cursor) qs.set("cursor", cursor);
    const sep = path.includes("?") ? "&" : "?";
    const tail = qs.toString() ? `${sep}${qs}` : "";
    const page = await api(method, `${path}${tail}`);
    items.push(...(page.items ?? []));
    cursor = page.next_cursor ?? null;
  } while (cursor);
  return items;
}

async function login() {
  // `identifier` acepta email o alias de acceso (users.username).
  const res = await api("POST", "/auth/login", {
    identifier: ADMIN_EMAIL,
    password: ADMIN_PASSWORD,
  });
  TOKEN = res.token;
  ok("login", `${res.username || res.email || ADMIN_EMAIL} · role=${res.role}`);
  return res;
}

// ─────────────────────────────────────────────────────────────────────
// Step 0 — ensure the bootstrap Director has the known password
// ─────────────────────────────────────────────────────────────────────

async function ensureAdminPassword() {
  // Try the login first.
  try {
    const res = await fetch(`${API_BASE}/auth/login`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ identifier: ADMIN_EMAIL, password: ADMIN_PASSWORD }),
    });
    if (res.ok) {
      ok("password", `admin already on ${ADMIN_PASSWORD}`);
      return;
    }
  } catch {}

  if (!RESET_BOOTSTRAP) {
    throw new Error(
      `Login failed for ${ADMIN_EMAIL} with ${ADMIN_PASSWORD}. ` +
        `Re-run with --reset-bootstrap to force the known password.`,
    );
  }

  // Reset via docker exec + uv + argon2-cffi (no system pip needed).
  info("password", `computing Argon2id hash via uv (this takes ~10s the first time)`);
  const hashScript = `
from argon2 import PasswordHasher
print(PasswordHasher().hash(${JSON.stringify(ADMIN_PASSWORD)}))
`;
  const uv = spawnSync(
    "uv",
    ["run", "--no-project", "--with", "argon2-cffi", "python", "-c", hashScript],
    { encoding: "utf8" },
  );
  if (uv.status !== 0) {
    throw new Error(`uv/argon2-cffi failed:\n${uv.stderr}`);
  }
  const hash = uv.stdout.trim();

  // Escape single quotes for the SQL literal.
  const safeHash = hash.replace(/'/g, "''");
  const sql = `UPDATE users SET password_hash = '${safeHash}' WHERE email = '${ADMIN_EMAIL.replace(
    /'/g,
    "''",
  )}'`;
  execFileSync("docker", ["exec", DB_CONTAINER, "psql", "-U", DB_USER, "-d", DB_NAME, "-c", sql], {
    stdio: ["ignore", "pipe", "inherit"],
  });
  ok("password", `reset ${ADMIN_EMAIL} password hash to ${ADMIN_PASSWORD}`);
}

// ─────────────────────────────────────────────────────────────────────
// Helpers: find-or-create by natural key
// ─────────────────────────────────────────────────────────────────────

async function findOrCreate(method, path, body, findExisting, label) {
  try {
    const existing = await findExisting();
    if (existing) {
      STATS.reused += 1;
      return existing;
    }
  } catch {}
  try {
    const res = await api(method, path, body);
    STATS.created += 1;
    return res;
  } catch (err) {
    // Handle unique conflicts as "already exists" by re-fetching.
    if (err.status === 409) {
      const existing = await findExisting();
      if (existing) {
        STATS.reused += 1;
        return existing;
      }
    }
    throw err;
  }
}

// ─────────────────────────────────────────────────────────────────────
// Step 1 — academic calendar (mark current year, open term 1)
// ─────────────────────────────────────────────────────────────────────

async function setupAcademicCalendar() {
  const years = await paged("GET", "/school-years?limit=100");
  const sy = years.find((y) => !y.is_archived);
  if (!sy) throw new Error("no active school year found");

  if (!sy.is_current) {
    await api("PATCH", `/school-years/${sy.id}`, { is_current: true });
    ok("calendar", `marked ${sy.code} as current`);
  } else {
    info("calendar", `${sy.code} already current`);
  }

  const terms = await paged("GET", `/school-years/${sy.id}/terms?limit=10`);
  const term1 = terms.find((t) => t.term_number === 1);
  if (!term1) throw new Error("term 1 not found");
  if (!term1.is_open) {
    await api("PATCH", `/school-years/${sy.id}/terms/${term1.id}`, { is_open: true });
    ok("calendar", `opened ${term1.name}`);
  } else {
    info("calendar", `${term1.name} already open`);
  }

  return { schoolYear: sy, term1 };
}

// ─────────────────────────────────────────────────────────────────────
// Step 2 — directory (people + employees)
// ─────────────────────────────────────────────────────────────────────

const STAFF = [
  {
    key: "coord-pedro",
    first_names: "Pedro Ramón",
    last_names: "Suárez Mendoza",
    document: ["V", "18456789"],
    gender: "male",
    phone: "04141112233",
    email: "pedro.suarez@stellaria.test",
    type: "coordinator",
    position: "Coordinador Académico",
    specialty: "Coordinación pedagógica",
  },
  {
    key: "doc-maria",
    first_names: "María Fernanda",
    last_names: "Rodríguez Silva",
    document: ["V", "15678901"],
    gender: "female",
    phone: "04241112233",
    email: "maria.rodriguez@stellaria.test",
    type: "teacher",
    position: "Docente",
    specialty: "Matemática",
  },
  {
    key: "doc-jose",
    first_names: "José Antonio",
    last_names: "Pérez Hernández",
    document: ["V", "17890123"],
    gender: "male",
    phone: "04261234567",
    email: "jose.perez@stellaria.test",
    type: "teacher",
    position: "Docente",
    specialty: "Castellano y Literatura",
  },
  {
    key: "doc-luis",
    first_names: "Luis Eduardo",
    last_names: "Martínez Castro",
    document: ["V", "19234567"],
    gender: "male",
    phone: "04161234567",
    email: "luis.martinez@stellaria.test",
    type: "teacher",
    position: "Docente",
    specialty: "Ciencias Naturales / Biología",
  },
  {
    key: "doc-ana",
    first_names: "Ana Lucía",
    last_names: "González Ramírez",
    document: ["V", "21345678"],
    gender: "female",
    phone: "04141234567",
    email: "ana.gonzalez@stellaria.test",
    type: "teacher",
    position: "Docente",
    specialty: "Ciencias Sociales / Geografía e Historia",
  },
  {
    key: "doc-carlos",
    first_names: "Carlos Andrés",
    last_names: "López Vargas",
    document: ["V", "22789123"],
    gender: "male",
    phone: "04261237890",
    email: "carlos.lopez@stellaria.test",
    type: "teacher",
    position: "Docente",
    specialty: "Inglés",
  },
  {
    key: "admin-rosa",
    first_names: "Rosa María",
    last_names: "Castillo Bermúdez",
    document: ["V", "10987654"],
    gender: "female",
    phone: "02125551234",
    email: "rosa.castillo@stellaria.test",
    type: "administrative",
    position: "Asistente Administrativo",
    specialty: null,
  },
];

async function seedDirectory() {
  const employees = await paged("GET", "/employees?limit=100");
  // We look up persons by (first_names, last_names) tuple. Document_number would also work but
  // collides with pre-existing employees (Prueba Director = V 12345678).
  const byName = new Map();
  for (const e of employees) {
    const key = `${e.person?.first_names ?? ""} ${e.person?.last_names ?? ""}`;
    if (!byName.has(key)) byName.set(key, e);
  }

  const out = {};
  for (const s of STAFF) {
    const nameKey = `${s.first_names} ${s.last_names}`;
    let employee = byName.get(nameKey);
    if (employee) {
      STATS.reused += 1;
    } else {
      const personBody = {
        first_names: s.first_names,
        last_names: s.last_names,
        document_type: s.document[0],
        document_number: s.document[1],
        gender: s.gender,
        phone: s.phone,
        email: s.email,
      };
      try {
        const created = await api("POST", "/employees", {
          person: personBody,
          employee_type: s.type,
          position: s.position,
          specialty: s.specialty,
          hired_on: "2024-09-01",
        });
        employee = created;
        STATS.created += 1;
        byName.set(nameKey, created);
      } catch (err) {
        if (err.status === 409) {
          const refreshed = await paged("GET", "/employees?limit=100");
          employee = refreshed.find(
            (e) =>
              `${e.person?.first_names ?? ""} ${e.person?.last_names ?? ""}` ===
              nameKey,
          );
          STATS.reused += 1;
        } else {
          throw err;
        }
      }
    }
    out[s.key] = employee;
    info("directory", `${s.type.padEnd(13)} ${s.first_names} ${s.last_names}`);
  }
  return out;
}

// ─────────────────────────────────────────────────────────────────────
// Step 3 — subjects
// ─────────────────────────────────────────────────────────────────────

const SUBJECTS = [
  { code: "MAT", name: "Matemática", scale: "quantitative_1_20", order: 1 },
  { code: "CAST", name: "Castellano y Literatura", scale: "qualitative_letters_a_e", order: 2 },
  { code: "CN", name: "Ciencias Naturales", scale: "qualitative_letters_a_e", order: 3 },
  { code: "CS", name: "Ciencias Sociales", scale: "qualitative_letters_a_e", order: 4 },
  { code: "ING", name: "Inglés", scale: "qualitative_letters_a_e", order: 5 },
  { code: "EF", name: "Educación Física", scale: "qualitative_letters_a_e", order: 6 },
  { code: "ART", name: "Educación Artística", scale: "qualitative_letters_a_e", order: 7 },
  { code: "BIO", name: "Biología", scale: "quantitative_1_20", order: 8 },
  { code: "FIS", name: "Física", scale: "quantitative_1_20", order: 9 },
  { code: "QUI", name: "Química", scale: "quantitative_1_20", order: 10 },
  { code: "GHYC", name: "Geografía, Historia y Ciudadanía", scale: "qualitative_letters_a_e", order: 11 },
  { code: "FSN", name: "Formación para la Soberanía Nacional", scale: "qualitative_letters_a_e", order: 12 },
];

async function seedSubjects() {
  const existing = await paged("GET", "/subjects?limit=100");
  const byCode = new Map(existing.map((s) => [s.code, s]));
  const out = {};
  for (const s of SUBJECTS) {
    let subj = byCode.get(s.code);
    if (subj) {
      STATS.reused += 1;
    } else {
      subj = await api("POST", "/subjects", {
        code: s.code,
        name: s.name,
        is_specialty: false,
        report_card_order: s.order,
        default_grading_scale: s.scale,
      });
      STATS.created += 1;
      ok("subjects", `${s.code.padEnd(6)} ${s.name}`);
    }
    out[s.code] = subj;
  }
  return out;
}

// ─────────────────────────────────────────────────────────────────────
// Step 4 — classrooms
// ─────────────────────────────────────────────────────────────────────

const CLASSROOMS = [
  { code: "AULA-101", name: "Aula 101 — Planta baja", capacity: 35 },
  { code: "AULA-102", name: "Aula 102 — Planta baja", capacity: 35 },
  { code: "LAB-CNT", name: "Laboratorio de Ciencias Naturales", capacity: 25 },
  { code: "TALLER", name: "Taller de Educación Artística", capacity: 20 },
];

async function seedClassrooms() {
  const existing = await paged("GET", "/classrooms?limit=100");
  const byCode = new Map(existing.map((c) => [c.code, c]));
  const out = {};
  for (const c of CLASSROOMS) {
    let room = byCode.get(c.code);
    if (room) {
      STATS.reused += 1;
    } else {
      room = await api("POST", "/classrooms", c);
      STATS.created += 1;
      ok("classrooms", `${c.code.padEnd(10)} ${c.name}`);
    }
    out[c.code] = room;
  }
  return out;
}

// ─────────────────────────────────────────────────────────────────────
// Step 5 — courses
// ─────────────────────────────────────────────────────────────────────

async function getLevelByName(name) {
  const all = await paged("GET", "/academic-levels?limit=100");
  const lvl = all.find((l) => l.name === name);
  if (!lvl) throw new Error(`academic level not found: ${name}`);
  return lvl;
}

async function seedCourses({ schoolYear, staff }) {
  const levels = await paged("GET", "/academic-levels?limit=100");
  const byName = new Map(levels.map((l) => [l.name, l]));

  // 5 courses spanning primary and high_school, with sections
  const blueprint = [
    {
      level: "1° grado",
      section: "A",
      homeroom: staff["doc-maria"],
      max: 30,
    },
    {
      level: "1° grado",
      section: "B",
      homeroom: staff["doc-ana"],
      max: 30,
    },
    {
      level: "3° grado",
      section: "A",
      homeroom: staff["doc-jose"],
      max: 30,
    },
    {
      level: "1° año",
      section: "A",
      homeroom: staff["doc-luis"],
      max: 30,
    },
    {
      level: "5° año",
      section: "A",
      homeroom: staff["doc-carlos"],
      max: 25,
    },
  ];

  const existing = await paged(
    "GET",
    `/courses?school_year_id=${schoolYear.id}&limit=100`,
  );
  const existingKey = (c) =>
    `${c.school_year_id}|${c.academic_level_id}|${c.section}`;

  const out = [];
  for (const c of blueprint) {
    const lvl = byName.get(c.level);
    const found = existing.find(
      (e) =>
        existingKey(e) ===
        `${schoolYear.id}|${lvl.id}|${c.section}`,
    );
    let course = found;
    if (course) {
      STATS.reused += 1;
    } else {
      course = await api("POST", "/courses", {
        school_year_id: schoolYear.id,
        academic_level_id: lvl.id,
        section: c.section,
        homeroom_teacher_id: c.homeroom.id,
        max_capacity: c.max,
      });
      STATS.created += 1;
      ok(
        "courses",
        `${c.level.padEnd(10)} sección ${c.section} · homeroom ${c.homeroom.person.first_names}`,
      );
    }
    out.push({ ...course, level_name: c.level });
  }
  return { courses: out };
}

// ─────────────────────────────────────────────────────────────────────
// Step 6 — course_subjects
// ─────────────────────────────────────────────────────────────────────

// Per course, which subjects and which teacher is primary.
const COURSE_SUBJECTS = {
  "1° grado": ["MAT", "CAST", "CN", "CS", "ING"],
  "3° grado": ["MAT", "CAST", "CN", "CS", "ING", "EF", "ART"],
  "1° año": ["MAT", "CAST", "BIO", "FIS", "QUI", "ING", "CS"],
  "5° año": ["MAT", "CAST", "BIO", "FIS", "QUI", "ING", "GHYC", "FSN"],
};

const SUBJECT_TEACHER = {
  MAT: "doc-maria",
  CAST: "doc-jose",
  CN: "doc-luis",
  CS: "doc-ana",
  ING: "doc-carlos",
  EF: "doc-ana",
  ART: "doc-ana",
  BIO: "doc-luis",
  FIS: "doc-luis",
  QUI: "doc-luis",
  GHYC: "doc-ana",
  FSN: "doc-ana",
};

async function seedCourseSubjects({ courses, subjects, staff }) {
  // List existing course_subjects per course
  const out = [];
  for (const course of courses) {
    const existing = await paged(
      "GET",
      `/courses/${course.id}/subjects?limit=100`,
    );
    const codes = COURSE_SUBJECTS[course.level_name] ?? [];
    for (const code of codes) {
      const subj = subjects[code];
      if (!subj) continue;
      let cs = existing.find((e) => e.subject_id === subj.id);
      if (cs) {
        STATS.reused += 1;
      } else {
        cs = await api("POST", `/courses/${course.id}/subjects`, {
          subject_id: subj.id,
          grading_scale: subj.default_grading_scale,
          weekly_hours: 4,
          report_card_order: subj.report_card_order,
        });
        STATS.created += 1;
      }
      out.push({
        course_subject_id: cs.id,
        course_subject: cs,
        course,
        subject: subj,
        teacher_key: SUBJECT_TEACHER[code],
      });
    }
    info(
      "course_subjects",
      `${course.level_name} ${course.section}: ${codes.length} materias`,
    );
  }
  return out;
}

// ─────────────────────────────────────────────────────────────────────
// Step 7 — teacher_assignments
// ─────────────────────────────────────────────────────────────────────

async function seedTeacherAssignments({ courseSubjectMatrix, staff }) {
  // Group by teacher to enforce single primary per course_subject.
  const existing = await paged(
    "GET",
    "/teacher-assignments?limit=100",
  );

  const out = [];
  for (const cs of courseSubjectMatrix) {
    const teacher = staff[cs.teacher_key];
    if (!teacher) continue;
    const found = existing.find(
      (t) =>
        t.course_subject_id === cs.course_subject_id &&
        t.employee_id === teacher.id,
    );
    let ta;
    if (found) {
      STATS.reused += 1;
      ta = found;
    } else {
      try {
        ta = await api("POST", "/teacher-assignments", {
          course_subject_id: cs.course_subject_id,
          employee_id: teacher.id,
          role: "primary",
          status: "active",
          valid_from: "2026-09-01",
        });
        STATS.created += 1;
      } catch (err) {
        if (err.status === 409) {
          // Re-list and reuse.
          const refreshed = await paged(
            "GET",
            "/teacher-assignments?limit=100",
          );
          ta = refreshed.find(
            (t) =>
              t.course_subject_id === cs.course_subject_id &&
              t.employee_id === teacher.id,
          );
          STATS.reused += 1;
        } else throw err;
      }
    }
    out.push({ ...cs, teacher_assignment: ta });
    info(
      "assignments",
      `${cs.subject.code.padEnd(5)} → ${teacher.person.first_names}`,
    );
  }
  return out;
}

// ─────────────────────────────────────────────────────────────────────
// Step 8 — students + guardians + student_guardians
// ─────────────────────────────────────────────────────────────────────

// 40 students spread across 5 courses (8 per course).
const FIRST_NAMES = [
  "Sofía", "Mateo", "Valentina", "Sebastián", "Isabella", "Santiago",
  "Camila", "Diego", "Luciana", "Adrián", "Mariana", "Emmanuel",
  "Victoria", "Gabriel", "Renata", "Joaquín", "Antonella", "Thiago",
  "Paulina", "Maximiliano", "Catalina", "Benjamín", "Josefina", "Lucas",
  "Fernanda", "Daniel", "Andrea", "Alejandro", "Lucía", "Fernando",
  "Paula", "Ricardo", "Ana Paula", "Iván", "Carolina", "Miguel Ángel",
  "Sara", "Tomás", "Elena", "Andrés",
];
const LAST_NAMES_1 = [
  "García", "Rodríguez", "González", "Hernández", "Martínez",
  "López", "Pérez", "Sánchez", "Ramírez", "Torres",
];
const LAST_NAMES_2 = [
  "Silva", "Mendoza", "Reyes", "Vargas", "Castillo",
  "Morales", "Romero", "Suárez", "Navarro", "Ortega",
];

function pickName(idx, list) {
  return list[idx % list.length];
}

function buildStudentName(i) {
  const first = FIRST_NAMES[i % FIRST_NAMES.length];
  const last1 = pickName(Math.floor(i / FIRST_NAMES.length), LAST_NAMES_1);
  const last2 = pickName(Math.floor(i / (FIRST_NAMES.length * 2)), LAST_NAMES_2);
  return { first, last: `${last1} ${last2}` };
}

function buildGuardianName(i, gender) {
  const first =
    gender === "female"
      ? pickName(i, ["Rosa", "Marta", "Patricia", "Beatriz", "Gabriela", "Yolanda", "Clara", "Lorena"])
      : pickName(i, ["Juan", "Roberto", "Andrés", "Manuel", "Eduardo", "Pablo", "Héctor", "Sergio"]);
  const last1 = pickName(i + 1, LAST_NAMES_1);
  const last2 = pickName(i + 2, LAST_NAMES_2);
  return { first, last: `${last1} ${last2}` };
}

const GUARDIAN_OCCUPATIONS = [
  "Docente",
  "Comerciante",
  "Ingeniero",
  "Médico",
  "Abogado",
  "Enfermero",
  "Administrador",
  "Contador",
  "Diseñador",
  "Carpintero",
  "Electricista",
  "Ama de casa",
];

async function seedStudents({ courses }) {
  const existingStudents = await paged("GET", "/students?limit=100");
  const existingGuardians = await paged("GET", "/guardians?limit=100");

  const byStudentCode = new Map(
    existingStudents
      .filter((s) => s.student_code)
      .map((s) => [s.student_code, s]),
  );

  // Pre-create ~28 guardians; some students will share them.
  const guardiansNeeded = 28;
  const guardians = [];
  for (let i = 0; i < guardiansNeeded; i += 1) {
    const gender = i % 2 === 0 ? "female" : "male";
    const name = buildGuardianName(i, gender);
    const docNum = String(14000000 + i * 1117).slice(0, 8);
    const code = `REP-${String(i + 1).padStart(4, "0")}`;

    let g = existingGuardians.find(
      (e) =>
        e.person?.document_number === docNum ||
        `${e.person?.first_names ?? ""} ${e.person?.last_names ?? ""}` ===
          `${name.first} ${name.last}`,
    );
    if (g) {
      STATS.reused += 1;
    } else {
      try {
        g = await api("POST", "/guardians", {
          person: {
            first_names: name.first,
            last_names: name.last,
            document_type: "V",
            document_number: docNum,
            gender,
            phone: `0414${String(1000000 + i * 1234).slice(-7)}`,
          },
          occupation: GUARDIAN_OCCUPATIONS[i % GUARDIAN_OCCUPATIONS.length],
        });
        STATS.created += 1;
      } catch (err) {
        if (err.status === 409) {
          const refreshed = await paged("GET", "/guardians?limit=100");
          g = refreshed.find(
            (e) => e.person?.document_number === docNum,
          );
          STATS.reused += 1;
        } else throw err;
      }
    }
    guardians.push(g);
  }
  ok("students", `${guardians.length} representatives ready`);

  // Create 8 students per course → 40 total.
  const out = [];
  let studentIdx = 0;
  for (const course of courses) {
    for (let i = 0; i < 8; i += 1) {
      const name = buildStudentName(studentIdx);
      const docNum = String(30000000 + studentIdx * 137).slice(0, 8);
      const code = `STU-${String(studentIdx + 1).padStart(4, "0")}`;

      let s = byStudentCode.get(code);
      if (s) {
        STATS.reused += 1;
      } else {
        try {
          s = await api("POST", "/students", {
            person: {
              first_names: name.first,
              last_names: name.last,
              document_type: "V",
              document_number: docNum,
              gender: studentIdx % 2 === 0 ? "female" : "male",
              birth_date: isoBirthDateFor(studentIdx),
              phone: null,
              address: `Calle ${pickName(studentIdx, ["Bolívar", "Urdaneta", "Independencia", "Sucre", "Miranda", "Páez"])}, nro ${100 + studentIdx}, ${pickName(studentIdx, ["Caracas", "Maracay", "Valencia", "Barquisimeto"])}`,
            },
            student_code: code,
            admission_date: "2024-09-15",
          });
          STATS.created += 1;
        } catch (err) {
          if (err.status === 409) {
            const refreshed = await paged("GET", "/students?limit=100");
            s = refreshed.find((e) => e.student_code === code);
            STATS.reused += 1;
          } else throw err;
        }
      }
      out.push({ student: s, course });
      studentIdx += 1;
    }
    info(
      "students",
      `${course.level_name} ${course.section}: 8 estudiantes`,
    );
  }

  // Link each student to 1-2 guardians
  let linkedCount = 0;
  for (let i = 0; i < out.length; i += 1) {
    const { student } = out[i];
    const g1 = guardians[i % guardians.length];
    try {
      await api("POST", `/students/${student.id}/guardians`, {
        guardian_id: g1.id,
        relationship: i % 3 === 0 ? "Madre" : i % 3 === 1 ? "Padre" : "Representante legal",
        is_primary: true,
        can_pick_up: true,
        receives_notifications: true,
      });
      linkedCount += 1;
      STATS.created += 1;
    } catch (err) {
      // 409 means already linked → silent reuse
      if (err.status !== 409) throw err;
    }
    // Some students (every 4th) get a second guardian
    if (i % 4 === 0) {
      const g2 = guardians[(i + 7) % guardians.length];
      try {
        await api("POST", `/students/${student.id}/guardians`, {
          guardian_id: g2.id,
          relationship: "Tío/Tía",
          is_primary: false,
          can_pick_up: true,
          receives_notifications: false,
        });
        linkedCount += 1;
        STATS.created += 1;
      } catch (err) {
        if (err.status !== 409) throw err;
      }
    }
  }
  ok("students", `${linkedCount} enlaces estudiante↔representante`);
  return out;
}

function isoBirthDateFor(i) {
  // 6-15 years old as of 2026-09-01
  const year = 2026 - (6 + (i % 10));
  const month = String(((i * 3) % 12) + 1).padStart(2, "0");
  const day = String(((i * 5) % 27) + 1).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

// ─────────────────────────────────────────────────────────────────────
// Step 9 — enrollments (one per student)
// ─────────────────────────────────────────────────────────────────────

async function seedEnrollments({ studentCourseMap, schoolYear }) {
  const existing = await paged("GET", `/enrollments?limit=100`);
  const out = [];
  for (const { student, course } of studentCourseMap) {
    let enr = existing.find(
      (e) => e.student_id === student.id && e.school_year_id === schoolYear.id,
    );
    if (enr) {
      STATS.reused += 1;
    } else {
      try {
        enr = await api("POST", "/enrollments", {
          student_id: student.id,
          school_year_id: schoolYear.id,
          course_id: course.id,
          enrollment_date: "2026-09-05",
        });
        STATS.created += 1;
      } catch (err) {
        if (err.status === 409) {
          const refreshed = await paged(
            "GET",
            `/enrollments?school_year_id=${schoolYear.id}&limit=100`,
          );
          enr = refreshed.find((e) => e.student_id === student.id);
          STATS.reused += 1;
        } else throw err;
      }
    }
    out.push({ enrollment: enr, student, course });
  }
  ok("enrollments", `${out.length} matrículas en ${schoolYear.name}`);
  return out;
}

// ─────────────────────────────────────────────────────────────────────
// Step 10 — schedule_slots
// ─────────────────────────────────────────────────────────────────────

async function seedSchedule({ courseSubjectMatrix, term1, schoolYear, classrooms }) {
  const classroomList = Object.values(classrooms);

  // Pick first 12 course_subjects across all courses for a sample schedule.
  const sample = courseSubjectMatrix.slice(0, 12);

  let created = 0;
  for (let i = 0; i < sample.length; i += 1) {
    const cs = sample[i];
    const dayOfWeek = ((i % 5) + 1); // 1 (Mon) .. 5 (Fri)
    const startHour = 7 + Math.floor(i / 5); // 7:00, 8:00, 9:00…
    const startsAt = `${String(startHour).padStart(2, "0")}:00:00`;
    const endsAt = `${String(startHour + 1).padStart(2, "0")}:00:00`;
    const classroom = classroomList[i % classroomList.length];

    try {
      await api("POST", "/schedule-slots", {
        school_year_id: schoolYear.id,
        term_id: term1.id,
        course_id: cs.course.id,
        course_subject_id: cs.course_subject_id,
        teacher_assignment_id: cs.teacher_assignment.id,
        classroom_id: classroom.id,
        day_of_week: dayOfWeek,
        starts_at: startsAt,
        ends_at: endsAt,
      });
      created += 1;
      STATS.created += 1;
    } catch (err) {
      if (err.status !== 409) {
        warn(
          "schedule",
          `slot ${i} falló: ${err.code ?? err.message}`,
        );
      }
    }
  }
  ok("schedule", `${created} bloques (lun-vie, 7-9h)`);
}

// ─────────────────────────────────────────────────────────────────────
// Step 11 — evaluations
// ─────────────────────────────────────────────────────────────────────

async function seedEvaluations({ courseSubjectMatrix, term1, staff }) {
  // Create 1-2 evaluations per course_subject for term 1.
  let created = 0;
  for (let i = 0; i < courseSubjectMatrix.length; i += 1) {
    const cs = courseSubjectMatrix[i];
    // Only every other one gets 2 evaluations, the rest get 1.
    const count = i % 3 === 0 ? 2 : 1;
    for (let n = 1; n <= count; n += 1) {
      const status = n === 1 && i % 4 === 0 ? "draft" : "published";
      try {
        await api("POST", "/evaluations", {
          course_subject_id: cs.course_subject_id,
          term_id: term1.id,
          teacher_assignment_id: cs.teacher_assignment.id,
          evaluation_number: n,
          title: `${cs.subject.name} — ${n === 1 ? "Primera evaluación" : "Segunda evaluación"}`,
          description: `${cs.subject.name} del lapso 1, año escolar ${term1.school_year_id.slice(0, 6)}.`,
          weight_percentage: n === 1 ? 15 : 20,
          due_on: n === 1 ? "2026-10-15" : "2026-11-20",
          status,
        });
        created += 1;
        STATS.created += 1;
      } catch (err) {
        if (err.status !== 409) {
          warn(
            "evaluations",
            `eval ${cs.subject.code}#${n} falló: ${err.code ?? err.message}`,
          );
        }
      }
    }
  }
  ok("evaluations", `${created} evaluaciones creadas en term 1`);
}

// ─────────────────────────────────────────────────────────────────────
// Step 12 — student_evaluation_grades
// ─────────────────────────────────────────────────────────────────────

async function seedGrades({ enrollmentMap, courseSubjectMatrix, term1 }) {
  // Get published evaluations for term 1.
  const evaluations = await paged(
    "GET",
    `/evaluations?term_id=${term1.id}&status=published&limit=100`,
  );
  if (evaluations.length === 0) {
    warn("grades", "no published evaluations found");
    return;
  }

  // Build a course_id → set of enrollments index for fast filtering.
  const enrollmentsByCourse = new Map();
  for (const enr of enrollmentMap) {
    const list = enrollmentsByCourse.get(enr.course.id) ?? [];
    list.push(enr);
    enrollmentsByCourse.set(enr.course.id, list);
  }
  // Build course_subject_id → grading_scale map.
  const scaleByCsId = new Map(
    courseSubjectMatrix.map((cs) => [cs.course_subject_id, cs.subject.default_grading_scale]),
  );

  const letters = ["E", "B", "R", "A"];
  let created = 0;
  for (const ev of evaluations) {
    const courseId = ev.course_subject?.course_id;
    const matching = enrollmentsByCourse.get(courseId) ?? [];
    if (matching.length === 0) continue;
    const useLetter = scaleByCsId.get(ev.course_subject_id) === "qualitative_letters_a_e";

    for (const enr of matching.slice(0, 5)) {
      try {
        if (useLetter) {
          await api("POST", "/grades", {
            enrollment_id: enr.enrollment.id,
            course_subject_id: ev.course_subject_id,
            evaluation_id: ev.id,
            qualitative_grade: letters[Math.floor(Math.random() * letters.length)],
            observation: "Buen desempeño general.",
          });
        } else {
          const numeric = 10 + Math.floor(Math.random() * 10);
          await api("POST", "/grades", {
            enrollment_id: enr.enrollment.id,
            course_subject_id: ev.course_subject_id,
            evaluation_id: ev.id,
            quantitative_grade: numeric,
            observation: "Resultado satisfactorio.",
          });
        }
        created += 1;
        STATS.created += 1;
      } catch (err) {
        if (err.status !== 409 && err.status !== 400) {
          warn(
            "grades",
            `grade eval=${ev.id} student=${enr.enrollment.student_id} falló: ${err.code ?? err.message}`,
          );
        }
      }
    }
  }
  ok("grades", `${created} notas registradas`);
}

// ─────────────────────────────────────────────────────────────────────
// Step 13 — term_subject_results
// ─────────────────────────────────────────────────────────────────────

async function seedTermResults({ enrollmentMap, courseSubjectMatrix, term1, staff }) {
  // Build enrollment_id → course_subjects map by querying per enrollment.
  // Faster: iterate the matrix and find enrollments for each course.
  let created = 0;
  for (const cs of courseSubjectMatrix) {
    const enrollments = enrollmentMap.filter(
      (e) => e.course.id === cs.course.id,
    );
    for (const enr of enrollments.slice(0, 3)) {
      // 3 per (course, subject)
      const useLetter = cs.subject.default_grading_scale === "qualitative_letters_a_e";
      const letter = ["E", "B", "A"][Math.floor(Math.random() * 3)];
      const numeric = (10 + Math.floor(Math.random() * 10)).toString();
      try {
        await api("POST", "/term-results", {
          enrollment_id: enr.enrollment.id,
          course_subject_id: cs.course_subject_id,
          term_id: term1.id,
          quantitative_final: useLetter ? null : Number(numeric),
          qualitative_final: useLetter ? letter : null,
        });
        created += 1;
        STATS.created += 1;
      } catch (err) {
        if (err.status !== 409) {
          warn(
            "term_results",
            `term_result falló: ${err.code ?? err.message}`,
          );
        }
      }
    }
  }
  ok("term_results", `${created} cierres de materia/lapso`);
}

// ─────────────────────────────────────────────────────────────────────
// Step 14 — create users for each employee
// ─────────────────────────────────────────────────────────────────────

const USER_PASSWORD = "CambiaMe-2026!";

/** Deriva un alias válido ([a-z0-9._], empieza por letra) desde el email. */
function usernameFromEmail(email) {
  const local = email.split("@")[0].toLowerCase().replace(/[^a-z0-9._]/g, "");
  if (/^[a-z]/.test(local) && local.length >= 3) return local.slice(0, 32);
  return `u${local}`.slice(0, 32);
}

async function seedUsers({ staff }) {
  const existing = await paged("GET", "/users?limit=100");
  const byEmployeeId = new Map(
    existing.filter((u) => u.employee_id).map((u) => [u.employee_id, u]),
  );

  let created = 0;
  for (const s of STAFF) {
    const employee = staff[s.key];
    if (!employee) continue;
    if (byEmployeeId.has(employee.id)) {
      STATS.reused += 1;
      continue;
    }
    try {
      await api("POST", "/users", {
        employee_id: employee.id,
        username: usernameFromEmail(s.email),
        email: s.email,
        password: USER_PASSWORD,
        status: "active",
      });
      created += 1;
      STATS.created += 1;
      info("users", `${s.email.padEnd(36)} ${s.type}`);
    } catch (err) {
      if (err.status !== 409) {
        warn("users", `user para ${s.email} falló: ${err.code ?? err.message}`);
      }
    }
  }
  ok("users", `${created} cuentas creadas (password: ${USER_PASSWORD})`);
}

// ─────────────────────────────────────────────────────────────────────
// Main
// ─────────────────────────────────────────────────────────────────────

async function main() {
  log("boot", `API_BASE=${API_BASE}`);
  log("boot", `ADMIN_EMAIL=${ADMIN_EMAIL} · DB=${DB_CONTAINER}/${DB_NAME}`);

  await ensureAdminPassword();
  await login();

  const { schoolYear, term1 } = await setupAcademicCalendar();

  const staff = await seedDirectory();
  const subjects = await seedSubjects();
  const classrooms = await seedClassrooms();
  const { courses } = await seedCourses({ schoolYear, staff });
  const courseSubjectMatrix = await seedCourseSubjects({
    courses,
    subjects,
    staff,
  });
  const withAssignments = await seedTeacherAssignments({
    courseSubjectMatrix,
    staff,
  });
  const studentCourseMap = await seedStudents({ courses });
  const enrollmentMap = await seedEnrollments({
    studentCourseMap,
    schoolYear,
  });
  await seedSchedule({
    courseSubjectMatrix: withAssignments,
    term1,
    schoolYear,
    classrooms,
  });
  await seedEvaluations({
    courseSubjectMatrix: withAssignments,
    term1,
    staff,
  });
  await seedGrades({ enrollmentMap, courseSubjectMatrix: withAssignments, term1 });
  await seedTermResults({
    enrollmentMap,
    courseSubjectMatrix: withAssignments,
    term1,
    staff,
  });
  await seedUsers({ staff });

  log("done", `created=${STATS.created} · reused=${STATS.reused} · errors=${STATS.errors}`);
  log("creds", `bootstrap director: prueba@prueba / CambiaMe-2026!`);
  log("creds", `staff accounts: <email from table> / ${USER_PASSWORD}`);
}

main().catch((err) => {
  console.error("\n[FATAL]", err.stack ?? err.message ?? err);
  process.exit(1);
});