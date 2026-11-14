use loco_rs::testing::prelude::*;
use serial_test::serial;
use stellaria_core::app::App;

#[tokio::test]
#[serial]
async fn healthz_is_ok() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request.get("/healthz").await;
        assert_eq!(response.status_code(), 200);

        let body: serde_json::Value =
            serde_json::from_str(&response.text()).expect("valid JSON body");
        assert_eq!(body["ok"], true);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn readyz_pings_the_database() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request.get("/readyz").await;
        assert_eq!(response.status_code(), 200);

        let body: serde_json::Value =
            serde_json::from_str(&response.text()).expect("valid JSON body");
        assert_eq!(body["ok"], true);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn baseline_migration_seeds_fifteen_academic_levels() {
    request::<App, _, _>(|_request, ctx| async move {
        use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};

        let stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT COUNT(*)::bigint AS count FROM public.academic_levels".to_owned(),
        );
        let row = ctx
            .db
            .query_one_raw(stmt)
            .await
            .expect("query should run")
            .expect("query should return a row");
        let count: i64 = row.try_get("", "count").expect("count column");
        assert_eq!(count, 15, "el seed debe tener 15 niveles académicos");

        let stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT COUNT(*)::bigint AS count FROM public.academic_levels \
             WHERE stage = 'high_school' AND level_number = 6 AND is_active = false"
                .to_owned(),
        );
        let row = ctx
            .db
            .query_one_raw(stmt)
            .await
            .expect("query should run")
            .expect("query should return a row");
        let count: i64 = row.try_get("", "count").expect("count column");
        assert_eq!(count, 1, "el 6.to Año debe sembrarse inactivo");
    })
    .await;
}
