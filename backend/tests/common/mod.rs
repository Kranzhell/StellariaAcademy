//! Infraestructura de tests de integración: base de datos plantilla.
//!
//! Patrón:
//!   1. Una sola vez por proceso (`tokio::sync::OnceCell`) y serializado entre
//!      procesos con un advisory lock de PostgreSQL, se crea la base plantilla
//!      `stellaria_test_template` y se le aplican las migraciones.
//!   2. La plantilla se recrea cuando cambia el hash de las migraciones
//!      (calculado en compile-time con `include_str!`).
//!   3. Cada test llama `TestApp::spawn()`, que crea una base efímera
//!      `test_<uuid>` con `CREATE DATABASE ... WITH TEMPLATE` y arranca Loco
//!      contra ella (sin correr migraciones: ya vienen en la plantilla).
//!   4. Al terminar el test, `TestApp` se elimina (`DROP DATABASE ... WITH
//!      (FORCE)`) desde un hilo con runtime propio. Además, al iniciar se
//!      barren bases `test_%` huérfanas que no tengan conexiones activas.
//!
//! Configuración: `TEST_ADMIN_DATABASE_URL` (default con las credenciales de
//! `.env.example`), apuntando a la base de administración `postgres`.

#![allow(dead_code)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::net::SocketAddr;

use loco_rs::{
    TestServer,
    app::{AppContext, Hooks},
    boot::StartMode,
    environment::Environment,
    testing::request::RequestConfig,
};
use migration::Migrator;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, Statement};
use serde_json::Value;
use tokio::sync::OnceCell;
use url::Url;
use uuid::Uuid;

use stellaria_core::app::App;

/// Base plantilla con el schema migrado.
const TEMPLATE_DB: &str = "stellaria_test_template";
/// Prefijo de las bases efímeras por test.
const TEST_DB_PREFIX: &str = "test_";
/// Conexión a la base de administración (credenciales de `.env.example`).
const DEFAULT_ADMIN_URL: &str = "postgres://stellaria:stellaria@localhost:5432/postgres";
/// Advisory lock que serializa la creación de la plantilla entre procesos.
const ADVISORY_LOCK_SQL: &str =
    "SELECT pg_advisory_lock(hashtext('stellaria_test_template_setup')::bigint)";
const ADVISORY_UNLOCK_SQL: &str =
    "SELECT pg_advisory_unlock(hashtext('stellaria_test_template_setup')::bigint)";

/// URL de la base de administración.
fn admin_url() -> String {
    std::env::var("TEST_ADMIN_DATABASE_URL").unwrap_or_else(|_| DEFAULT_ADMIN_URL.to_string())
}

/// Construye la URL de una base concreta reutilizando credenciales/host/port.
fn url_for_database(db_name: &str) -> String {
    let mut url = Url::parse(&admin_url()).expect("TEST_ADMIN_DATABASE_URL must be a valid URL");
    url.set_path(&format!("/{db_name}"));
    url.to_string()
}

/// Comilla un identificador de PostgreSQL (nuestros nombres son seguros, pero
/// no queremos depender de ello).
fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Hash de las migraciones embebido en el binario de test. Cambia cuando
/// cambia el código de las migraciones y provoca la recreación de la plantilla.
fn migration_hash() -> String {
    let mut hasher = DefaultHasher::new();
    include_str!("../../migration/src/m0001_baseline_schema.rs").hash(&mut hasher);
    include_str!("../../migration/src/m0002_seed_academic_levels.rs").hash(&mut hasher);
    include_str!("../../migration/src/m0003_users_username.rs").hash(&mut hasher);
    include_str!("../../migration/src/m0004_course_team_and_subject_stages.rs").hash(&mut hasher);
    include_str!("../../migration/src/m0005_school_profile.rs").hash(&mut hasher);
    include_str!("../../migration/src/m0006_users_must_change_password.rs").hash(&mut hasher);
    include_str!("../../migration/src/m0007_subject_name_snapshot.rs").hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

async fn connect(url: &str) -> DatabaseConnection {
    Database::connect(url)
        .await
        .unwrap_or_else(|err| panic!("could not connect to PostgreSQL at {url}: {err}"))
}

async fn execute(conn: &DatabaseConnection, sql: &str) {
    conn.execute_unprepared(sql)
        .await
        .unwrap_or_else(|err| panic!("test infrastructure query failed: {sql}\n{err}"));
}

/// Barre bases `test_%` sin conexiones activas (restos de corridas caídas).
async fn sweep_stale_databases(admin: &DatabaseConnection) {
    let stmt = Statement::from_string(
        admin.get_database_backend(),
        "SELECT d.datname AS name FROM pg_database d \
         WHERE d.datname LIKE 'test#_%' ESCAPE '#' \
           AND NOT EXISTS ( \
               SELECT 1 FROM pg_stat_activity a WHERE a.datname = d.datname \
           )"
        .to_string(),
    );
    let rows = admin
        .query_all_raw(stmt)
        .await
        .expect("stale test database query should succeed");

    for row in rows {
        let name: String = row.try_get("", "name").expect("datname column");
        execute(
            admin,
            &format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                quote_ident(&name)
            ),
        )
        .await;
    }
}

/// Comprueba que la plantilla exista y tenga el hash de migraciones actual.
async fn template_is_fresh(admin: &DatabaseConnection, hash: &str) -> bool {
    let stmt = Statement::from_string(
        admin.get_database_backend(),
        format!(
            "SELECT shobj_description(oid, 'pg_database') AS value \
             FROM pg_database WHERE datname = '{TEMPLATE_DB}'"
        ),
    );

    match admin.query_one_raw(stmt).await {
        Ok(Some(row)) => row
            .try_get::<Option<String>>("", "value")
            .ok()
            .flatten()
            .is_some_and(|stored| stored == hash),
        _ => false,
    }
}

/// Crea/recrea la plantilla si hace falta. Se ejecuta una sola vez por proceso,
/// serializado entre procesos con un advisory lock de PostgreSQL.
async fn ensure_template_inner() {
    let hash = migration_hash();
    let admin = connect(&admin_url()).await;

    execute(&admin, ADVISORY_LOCK_SQL).await;

    sweep_stale_databases(&admin).await;

    if !template_is_fresh(&admin, &hash).await {
        execute(
            &admin,
            &format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                quote_ident(TEMPLATE_DB)
            ),
        )
        .await;
        execute(
            &admin,
            &format!("CREATE DATABASE {}", quote_ident(TEMPLATE_DB)),
        )
        .await;

        let template = connect(&url_for_database(TEMPLATE_DB)).await;
        loco_rs::db::migrate::<Migrator>(&template)
            .await
            .expect("migrations should apply to the template database");
        template
            .close()
            .await
            .expect("template connection should close");

        execute(
            &admin,
            &format!(
                "COMMENT ON DATABASE {} IS '{hash}'",
                quote_ident(TEMPLATE_DB)
            ),
        )
        .await;
    }

    execute(&admin, ADVISORY_UNLOCK_SQL).await;
    admin.close().await.expect("admin connection should close");
}

static TEMPLATE_READY: OnceCell<()> = OnceCell::const_new();

/// Garantiza que la plantilla exista y esté al día (una sola vez por proceso).
pub async fn ensure_template() {
    TEMPLATE_READY.get_or_init(ensure_template_inner).await;
}

/// App Loco levantada contra una base de datos efímera exclusiva del test.
///
/// Al hacer `Drop` elimina la base (`DROP DATABASE ... WITH (FORCE)`).
pub struct TestApp {
    pub server: TestServer,
    pub app_context: AppContext,
    db_name: String,
}

impl TestApp {
    /// Crea una base efímera desde la plantilla y arranca la app contra ella,
    /// con los ajustes por defecto de `config/test.yaml`.
    pub async fn spawn() -> Self {
        Self::spawn_inner(None).await
    }

    /// Igual que `spawn`, pero sobreescribe el bloque `settings:` de Loco en
    /// memoria (sin variables de entorno globales ni carreras entre tests).
    pub async fn spawn_with_settings(settings: Value) -> Self {
        Self::spawn_inner(Some(settings)).await
    }

    async fn spawn_inner(settings: Option<Value>) -> Self {
        ensure_template().await;

        let db_name = format!("{TEST_DB_PREFIX}{}", Uuid::new_v4().simple());

        let admin = connect(&admin_url()).await;
        execute(
            &admin,
            &format!(
                "CREATE DATABASE {} WITH TEMPLATE {}",
                quote_ident(&db_name),
                quote_ident(TEMPLATE_DB)
            ),
        )
        .await;
        admin.close().await.expect("admin connection should close");

        let mut config = <App as Hooks>::load_config(&Environment::Test)
            .await
            .expect("test config should load");
        config.database.uri = url_for_database(&db_name);
        // El schema ya viene de la plantilla: nada de migrar ni recrear aquí.
        config.database.auto_migrate = false;
        config.database.dangerously_truncate = false;
        config.database.dangerously_recreate = false;
        if let Some(settings) = settings {
            config.settings = Some(settings);
        }

        let boot = <App as Hooks>::boot(StartMode::ServerOnly, &Environment::Test, config)
            .await
            .expect("app should boot against the ephemeral database");
        let router = boot.router.expect("boot should produce a router");
        let server = TestServer::new_with_config(
            router.into_make_service_with_connect_info::<SocketAddr>(),
            RequestConfig::default(),
        )
        .expect("test server should start");

        Self {
            server,
            app_context: boot.app_context,
            db_name,
        }
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let db_name = self.db_name.clone();
        let admin_url = admin_url();

        // Limpieza síncrona en un hilo con runtime propio: garantiza el DROP
        // antes de que termine el test y no depende del runtime ambiente
        // (que puede estar en shutdown o no existir en un Drop).
        let cleanup = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("cleanup runtime should build");

            runtime.block_on(async {
                let admin = Database::connect(&admin_url)
                    .await
                    .expect("admin connection for cleanup");
                admin
                    .execute_unprepared(&format!(
                        "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                        quote_ident(&db_name)
                    ))
                    .await
                    .expect("ephemeral test database should drop");
                let _ = admin.close().await;
            });
        });

        cleanup.join().expect("cleanup thread should not panic");
    }
}
