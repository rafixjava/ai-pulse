use ai_pulse::db::init_pool;
use ai_pulse::{AppState, build_router};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn test_app(admin_password_hash: Option<String>) -> (axum::Router, sqlx::SqlitePool) {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = build_router(AppState {
        pool: pool.clone(),
        admin_password_hash,
        cookie_secure: false,
    });
    (app, pool)
}

#[tokio::test]
async fn health_endpoint_reports_ok_and_admin_state() {
    let (app, _pool) = test_app(None).await;

    let response = app
        .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(response.headers().get("x-frame-options").unwrap(), "DENY");

    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["database"], "ok");
    assert_eq!(json["admin_enabled"], false);
}

#[tokio::test]
async fn home_page_renders_and_hides_draft_entries() {
    let (app, pool) = test_app(None).await;

    // Seed a draft entry — must remain invisible on public Home page.
    sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, is_draft, created_at, updated_at)
         VALUES ('hidden-draft', 'Secret Draft', 'Unverified', '2026-01-01', 'sector', 'healthcare', 'https://example.org', 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8(body.to_vec()).unwrap();

    assert!(html.contains("AI Pulse"));
    assert!(html.contains("No published entries yet"));
    assert!(html.contains("Published records: <strong class=\"num\">0</strong>"));
    assert!(html.contains("Adopted"));
    assert!(!html.contains("Secret Draft"));
}

#[tokio::test]
async fn static_assets_including_vendored_chartjs_are_served() {
    let (app, _pool) = test_app(None).await;

    for path in [
        "/static/css/style.css",
        "/static/js/theme.js",
        "/static/js/chart.umd.min.js",
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "asset {path} must return 200");
    }
}
