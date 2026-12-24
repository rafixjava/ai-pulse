use ai_pulse::db::{init_pool, latest_published_date};
use ai_pulse::models::{PolicyStatus, Sector, is_valid_iso_date, is_valid_source_url};
use ai_pulse::seed::seed_entries;
use ai_pulse::{AppState, build_router};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn seed_loads_30_drafts_covering_all_sectors_policies_and_models() {
    let pool = init_pool("sqlite::memory:").await.unwrap();

    let first = seed_entries(&pool).await.unwrap();
    assert_eq!(first.inserted, 30);
    assert_eq!(first.skipped, 0);
    assert!((20..=30).contains(&first.inserted));

    // Every entry must be a draft with verified_at = NULL.
    let published: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entries WHERE is_draft = 0")
        .fetch_one(&pool)
        .await
        .unwrap();
    let verified: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM entries WHERE verified_at IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(published, 0);
    assert_eq!(verified, 0);
    assert_eq!(latest_published_date(&pool).await.unwrap(), None);

    // Every entry must have a valid ISO date and valid http/https source URL.
    let rows: Vec<(String, String, String, String)> =
        sqlx::query_as("SELECT title, summary, entry_date, source_url FROM entries")
            .fetch_all(&pool)
            .await
            .unwrap();
    for (title, summary, entry_date, source_url) in rows {
        assert!(!title.trim().is_empty());
        assert!(!summary.trim().is_empty());
        assert!(is_valid_iso_date(&entry_date), "invalid date: {entry_date}");
        assert!(
            is_valid_source_url(&source_url),
            "invalid source url: {source_url}"
        );
    }

    // All 8 sectors must be covered.
    let sectors: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT sector FROM entries WHERE category = 'sector' ORDER BY sector",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for expected in Sector::ALL {
        assert!(
            sectors.iter().any(|s| s == expected.as_str()),
            "missing sector: {}",
            expected.as_str()
        );
    }

    // Bangladesh must be included, and all 5 policy statuses covered.
    let bangladesh_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM policy_details WHERE country = 'Bangladesh'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(bangladesh_count >= 2);

    let statuses: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT status FROM policy_details ORDER BY status")
            .fetch_all(&pool)
            .await
            .unwrap();
    for expected in PolicyStatus::ALL {
        assert!(
            statuses.iter().any(|s| s == expected.as_str()),
            "missing policy status: {}",
            expected.as_str()
        );
    }

    // Policy, model, and FTS counts match.
    let policy_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM policy_details")
        .fetch_one(&pool)
        .await
        .unwrap();
    let model_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM model_details")
        .fetch_one(&pool)
        .await
        .unwrap();
    let fts_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entries_fts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(policy_count, 10);
    assert_eq!(model_count, 9);
    assert_eq!(fts_count, 30);

    // Public Home page must still hide all seeded drafts.
    let app = build_router(AppState {
        pool,
        admin_password_hash: None,
        cookie_secure: false,
    });
    let response = app
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8(body.to_vec()).unwrap();
    assert!(html.contains("Published records: <strong class=\"num\">0</strong>"));
    assert!(html.contains("No published entries yet"));
    assert!(!html.contains("WHO releases"));
    assert!(!html.contains("GPT-4"));
}

#[tokio::test]
async fn seed_is_idempotent_and_never_overwrites_approved_entries() {
    let pool = init_pool("sqlite::memory:").await.unwrap();

    let first = seed_entries(&pool).await.unwrap();
    assert_eq!(first.inserted, 30);

    // Approve and customize one seeded entry (plus a policy entry).
    let approved_at = "2026-12-24T10:15:00Z";
    sqlx::query(
        "UPDATE entries
         SET title = 'Reviewed EU AI Act Title',
             summary = 'Human-edited verified summary.',
             is_draft = 0,
             verified_at = ?,
             updated_at = ?
         WHERE slug = 'eu-ai-act-entry-into-force-2024'",
    )
    .bind(approved_at)
    .bind(approved_at)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "UPDATE policy_details
         SET issuing_body = 'Reviewed Body'
         WHERE entry_id = (SELECT id FROM entries WHERE slug = 'eu-ai-act-entry-into-force-2024')",
    )
    .execute(&pool)
    .await
    .unwrap();

    // Run seed a second time.
    let second = seed_entries(&pool).await.unwrap();
    assert_eq!(second.inserted, 0);
    assert_eq!(second.skipped, 30);

    // Counts remain unchanged.
    let total_entries: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entries")
        .fetch_one(&pool)
        .await
        .unwrap();
    let total_fts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entries_fts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total_entries, 30);
    assert_eq!(total_fts, 30);

    // Approved entry and its customized fields must remain completely intact.
    let (title, summary, is_draft, verified_at, issuing_body): (String, String, i64, Option<String>, String) =
        sqlx::query_as(
            "SELECT e.title, e.summary, e.is_draft, e.verified_at, p.issuing_body
             FROM entries e
             JOIN policy_details p ON p.entry_id = e.id
             WHERE e.slug = 'eu-ai-act-entry-into-force-2024'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

    assert_eq!(title, "Reviewed EU AI Act Title");
    assert_eq!(summary, "Human-edited verified summary.");
    assert_eq!(is_draft, 0);
    assert_eq!(verified_at.as_deref(), Some(approved_at));
    assert_eq!(issuing_body, "Reviewed Body");
}
