use ai_pulse::db::{init_pool, latest_published_date};
use ai_pulse::models::{PolicyStatus, Sector, is_valid_iso_date, is_valid_source_url};
use ai_pulse::seed::seed_entries;
use ai_pulse::{AppState, build_router};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn seed_loads_51_drafts_covering_all_sectors_policies_and_models() {
    let pool = init_pool("sqlite::memory:").await.unwrap();

    let first = seed_entries(&pool).await.unwrap();
    assert_eq!(first.inserted, 51);
    assert_eq!(first.updated, 0);
    assert_eq!(first.removed, 0);
    assert_eq!(first.skipped, 0);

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

    // All 8 sectors must be covered, and each has a milestone from Mar 2025 onward.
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
        let recent_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM entries
             WHERE category = 'sector' AND sector = ? AND entry_date >= '2025-03-01'",
        )
        .bind(expected.as_str())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(
            recent_count >= 1,
            "missing Mar 2025 - Dec 2026 milestone for sector: {}",
            expected.as_str()
        );
    }

    // Bangladesh must be included, and all 5 policy statuses covered.
    let bangladesh_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM policy_details WHERE country = 'Bangladesh'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(bangladesh_count, 2);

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

    // Specific requested fixes must be present in seeded rows.
    let (sb24_status, sb24_date): (String, String) = sqlx::query_as(
        "SELECT p.status, e.entry_date
         FROM entries e JOIN policy_details p ON p.entry_id = e.id
         WHERE e.slug = 'us-colorado-sb24-205-2024'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(sb24_status, "repealed");
    assert_eq!(sb24_date, "2026-05-14");

    let (sb26_status, sb26_date, sb26_body): (String, String, String) = sqlx::query_as(
        "SELECT p.status, e.entry_date, e.body
         FROM entries e JOIN policy_details p ON p.entry_id = e.id
         WHERE e.slug = 'us-colorado-sb26-189-2026'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(sb26_status, "passed");
    assert_eq!(sb26_date, "2026-05-14");
    assert!(sb26_body.contains("2027-01-01"));

    let (bd_v2_status, bd_v2_draft, bd_v2_verified): (String, i64, Option<String>) =
        sqlx::query_as(
            "SELECT p.status, e.is_draft, e.verified_at
             FROM entries e JOIN policy_details p ON p.entry_id = e.id
             WHERE e.slug = 'bangladesh-national-ai-policy-2026-2030-draft-v2'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(bd_v2_status, "proposed");
    assert_eq!(bd_v2_draft, 1);
    assert_eq!(bd_v2_verified, None);

    let bd_cso_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM entries WHERE slug = 'bangladesh-cyber-security-ordinance-2025'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(bd_cso_count, 0);

    let claude_date: String = sqlx::query_scalar(
        "SELECT entry_date FROM entries WHERE slug = 'anthropic-claude-3-5-sonnet-2024'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(claude_date, "2024-06-20");

    let (ds_date, ds_license, ds_url): (String, Option<String>, String) = sqlx::query_as(
        "SELECT e.entry_date, m.license, e.source_url
         FROM entries e JOIN model_details m ON m.entry_id = e.id
         WHERE e.slug = 'deepseek-r1-2025'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ds_date, "2025-01-20");
    assert_eq!(ds_license.as_deref(), Some("MIT License"));
    assert_eq!(ds_url, "https://api-docs.deepseek.com/news/news250120/");

    let eo_title: String = sqlx::query_scalar(
        "SELECT title FROM entries WHERE slug = 'us-eo-14110-revoked-2025'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(eo_title.to_lowercase().contains("revoked"));

    // Sector, policy, model, and FTS counts match.
    let sector_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM entries WHERE category = 'sector'")
            .fetch_one(&pool)
            .await
            .unwrap();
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
    assert_eq!(sector_count, 21);
    assert_eq!(policy_count, 11);
    assert_eq!(model_count, 19);
    assert_eq!(fts_count, 51);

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
    assert!(!html.contains("GPT-5"));
}

#[tokio::test]
async fn seed_updates_stale_drafts_removes_retired_drafts_and_never_touches_approved() {
    let pool = init_pool("sqlite::memory:").await.unwrap();

    let first = seed_entries(&pool).await.unwrap();
    assert_eq!(first.inserted, 51);

    // Simulate stale unapproved drafts from Milestone 2.
    sqlx::query(
        "UPDATE entries
         SET title = 'Stale EO 14110 Title', updated_at = '2026-01-01T00:00:00Z'
         WHERE slug = 'us-eo-14110-revoked-2025'",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "UPDATE entries
         SET entry_date = '2024-05-17', updated_at = '2026-01-01T00:00:00Z'
         WHERE slug = 'us-colorado-sb24-205-2024'",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE policy_details
         SET status = 'passed'
         WHERE entry_id = (SELECT id FROM entries WHERE slug = 'us-colorado-sb24-205-2024')",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "UPDATE model_details
         SET license = NULL
         WHERE entry_id = (SELECT id FROM entries WHERE slug = 'deepseek-r1-2025')",
    )
    .execute(&pool)
    .await
    .unwrap();

    // Insert the retired draft slug as an unapproved draft.
    sqlx::query(
        "INSERT INTO entries (
            slug, title, summary, body, entry_date, category, sector,
            source_url, source_name, is_draft, verified_at, created_at, updated_at
         ) VALUES (
            'bangladesh-cyber-security-ordinance-2025',
            'Old BD Ordinance', 'Summary', 'Body', '2026-04-10', 'policy', NULL,
            'http://bdlaws.minlaw.gov.bd/act-1538.html', 'Laws of Bangladesh',
            1, NULL, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'
         )",
    )
    .execute(&pool)
    .await
    .unwrap();
    let old_id: i64 = sqlx::query_scalar(
        "SELECT id FROM entries WHERE slug = 'bangladesh-cyber-security-ordinance-2025'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO policy_details (entry_id, country, country_code, status, instrument_type, issuing_body)
         VALUES (?, 'Bangladesh', 'BD', 'repealed', 'Ordinance', 'Ministry of Law')",
    )
    .bind(old_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO entries_fts (entry_id, title, summary, body, source_name, sector, country, company, capabilities)
         VALUES (?, 'Old BD Ordinance', 'Summary', 'Body', 'Laws of Bangladesh', '', 'Bangladesh', '', '')",
    )
    .bind(old_id)
    .execute(&pool)
    .await
    .unwrap();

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

    // Re-running seed must refresh the 3 stale drafts, delete the retired draft, and skip the rest.
    let second = seed_entries(&pool).await.unwrap();
    assert_eq!(second.inserted, 0);
    assert_eq!(second.updated, 3);
    assert_eq!(second.removed, 1);
    assert_eq!(second.skipped, 48);

    // Running a third time must be a complete no-op.
    let third = seed_entries(&pool).await.unwrap();
    assert_eq!(third.inserted, 0);
    assert_eq!(third.updated, 0);
    assert_eq!(third.removed, 0);
    assert_eq!(third.skipped, 51);

    // Verify stale drafts and FTS were refreshed.
    let eo_title: String = sqlx::query_scalar(
        "SELECT title FROM entries WHERE slug = 'us-eo-14110-revoked-2025'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(eo_title.contains("(Revoked)"));

    let fts_revoked_match: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM entries_fts WHERE entries_fts MATCH 'Revoked'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(fts_revoked_match >= 1);

    let (sb24_status, sb24_date): (String, String) = sqlx::query_as(
        "SELECT p.status, e.entry_date
         FROM entries e JOIN policy_details p ON p.entry_id = e.id
         WHERE e.slug = 'us-colorado-sb24-205-2024'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(sb24_status, "repealed");
    assert_eq!(sb24_date, "2026-05-14");

    let ds_license: Option<String> = sqlx::query_scalar(
        "SELECT m.license
         FROM entries e JOIN model_details m ON m.entry_id = e.id
         WHERE e.slug = 'deepseek-r1-2025'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ds_license.as_deref(), Some("MIT License"));

    // Retired draft and its FTS row must be gone.
    let total_entries: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entries")
        .fetch_one(&pool)
        .await
        .unwrap();
    let total_fts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entries_fts")
        .fetch_one(&pool)
        .await
        .unwrap();
    let old_fts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM entries_fts WHERE entry_id = ?")
            .bind(old_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(total_entries, 51);
    assert_eq!(total_fts, 51);
    assert_eq!(old_fts, 0);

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

    // If the retired slug had been approved, seed_entries must NOT delete it.
    sqlx::query(
        "INSERT INTO entries (
            slug, title, summary, body, entry_date, category, sector,
            source_url, source_name, is_draft, verified_at, created_at, updated_at
         ) VALUES (
            'bangladesh-cyber-security-ordinance-2025',
            'Approved BD Ordinance', 'Summary', 'Body', '2026-04-10', 'policy', NULL,
            'http://bdlaws.minlaw.gov.bd/act-1538.html', 'Laws of Bangladesh',
            0, ?, ?, ?
         )",
    )
    .bind(approved_at)
    .bind(approved_at)
    .bind(approved_at)
    .execute(&pool)
    .await
    .unwrap();

    let fourth = seed_entries(&pool).await.unwrap();
    assert_eq!(fourth.removed, 0);
    assert_eq!(fourth.skipped, 52);
    let kept_approved: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM entries WHERE slug = 'bangladesh-cyber-security-ordinance-2025' AND is_draft = 0",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept_approved, 1);
}
