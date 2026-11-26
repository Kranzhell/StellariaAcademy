use async_trait::async_trait;
use loco_rs::{
    Result,
    app::{AppContext, Hooks, Initializer},
    bgworker::{BackgroundWorker, Queue},
    boot::{BootResult, StartMode, create_app},
    config::Config,
    controller::AppRoutes,
    db::truncate_table,
    environment::Environment,
    task::Tasks,
};
use migration::Migrator;
use std::path::Path;

#[allow(unused_imports)]
use crate::{
    controllers, models::_entities::users, services::school_profile::SchoolProfileCache, tasks,
    workers::downloader::DownloadWorker,
};

pub struct App;

#[async_trait]
impl Hooks for App {
    fn app_name() -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn app_version() -> String {
        format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            option_env!("BUILD_SHA")
                .or(option_env!("GITHUB_SHA"))
                .unwrap_or("dev")
        )
    }

    async fn boot(
        mode: StartMode,
        environment: &Environment,
        config: Config,
    ) -> Result<BootResult> {
        create_app::<Self, Migrator>(mode, environment, config).await
    }

    /// Cada instancia de la app (incluido cada `TestApp`) recibe su propia
    /// caché de identidad del plantel: nunca se comparte entre tests paralelos.
    async fn after_context(ctx: AppContext) -> Result<AppContext> {
        // Fallo rápido: un JWT_SECRET ausente ya revienta al renderizar la YAML,
        // pero un secreto presente e inválido solo se descubriría al firmar el
        // primer token. En producción preferimos no arrancar.
        if ctx.environment == Environment::Production {
            let jwt = ctx.config.get_jwt_config()?;
            crate::auth::validate_jwt_secret(&jwt.secret)?;
        }
        ctx.shared_store.insert(SchoolProfileCache::default());
        ctx.shared_store
            .insert(crate::core::login_limit::LoginLimiter::default());
        Ok(ctx)
    }

    async fn initializers(_ctx: &AppContext) -> Result<Vec<Box<dyn Initializer>>> {
        Ok(vec![])
    }

    fn routes(ctx: &AppContext) -> AppRoutes {
        let routes = AppRoutes::with_default_routes()
            .add_route(controllers::academic_calendar::routes())
            .add_route(controllers::auth::routes())
            .add_route(controllers::directory::routes())
            .add_route(controllers::enrollments::routes())
            .add_route(controllers::grading::routes())
            .add_route(controllers::scheduling::routes())
            .add_route(controllers::school_profile::routes())
            .add_route(controllers::users::routes())
            .add_route(controllers::health::routes());

        // Sondas de RBAC disponibles únicamente en tests.
        if ctx.environment == Environment::Test {
            routes
                .add_route(controllers::probe::routes())
                .add_route(controllers::api_fallback::routes())
        } else {
            routes.add_route(controllers::api_fallback::routes())
        }
    }

    async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
        queue.register(DownloadWorker::build(ctx)).await?;
        Ok(())
    }

    fn register_tasks(tasks: &mut Tasks) {
        // Escenario de demostración E2E: `cargo loco task seed`.
        tasks.register(tasks::seed::Seed);
    }

    async fn truncate(ctx: &AppContext) -> Result<()> {
        truncate_table(&ctx.db, users::Entity).await?;
        Ok(())
    }

    async fn seed(_ctx: &AppContext, _base: &Path) -> Result<()> {
        // Sin fixtures: el alta inicial del director se hace por
        // `POST /api/v1/auth/bootstrap` (Fase 1).
        Ok(())
    }
}
