use serde_json::Value;

use crate::common::TestApp;

#[tokio::test]
async fn healthz_is_ok() {
    let app = TestApp::spawn().await;

    let response = app.server.get("/healthz").await;
    assert_eq!(response.status_code(), 200);

    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["ok"], true);
}

#[tokio::test]
async fn readyz_pings_the_database() {
    let app = TestApp::spawn().await;

    let response = app.server.get("/readyz").await;
    assert_eq!(response.status_code(), 200);

    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["ok"], true);
}

#[tokio::test]
async fn baseline_migration_seeds_fifteen_academic_levels() {
    use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};

    let app = TestApp::spawn().await;

    let stmt = Statement::from_string(
        DatabaseBackend::Postgres,
        "SELECT COUNT(*)::bigint AS count FROM public.academic_levels".to_owned(),
    );
    let row = app
        .app_context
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
    let row = app
        .app_context
        .db
        .query_one_raw(stmt)
        .await
        .expect("query should run")
        .expect("query should return a row");
    let count: i64 = row.try_get("", "count").expect("count column");
    assert_eq!(count, 1, "el 6.to Año debe sembrarse inactivo");
}
