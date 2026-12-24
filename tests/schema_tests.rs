use ai_pulse::config::resolve_admin_password_hash;
use ai_pulse::db::{init_pool, latest_published_date};
use ai_pulse::models::{is_valid_iso_date, is_valid_source_url};
use argon2::password_hash::{PasswordHash, PasswordVerifier};
use argon2::Argon2;

async fn memory_pool() -> sqlx::SqlitePool {
    init_pool("sqlite::memory:")
        .await
        .expect("in-memory sqlite pool should initialize")
}

#[tokio::test]
async fn sector_requires_non_null_valid_sector() {
    let pool = memory_pool().await;

    // Explicit NULL sector for category = 'sector' MUST fail.
    let null_err = sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, created_at, updated_at)
         VALUES ('null-sector', 'Test', 'Summary', '2025-01-15', 'sector', NULL, 'https://example.org', '2025-01-15T00:00:00Z', '2025-01-15T00:00:00Z')",
    )
    .execute(&pool)
    .await;
    assert!(
        null_err.is_err(),
        "category='sector' with sector=NULL must be rejected by CHECK constraint"
    );

    // Unknown sector value MUST fail.
    let invalid_err = sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, created_at, updated_at)
         VALUES ('bad-sector', 'Test', 'Summary', '2025-01-15', 'sector', 'mining', 'https://example.org', '2025-01-15T00:00:00Z', '2025-01-15T00:00:00Z')",
    )
    .execute(&pool)
    .await;
    assert!(invalid_err.is_err(), "unknown sector must be rejected");

    // Non-sector entry with non-NULL sector MUST fail.
    let policy_with_sector = sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, created_at, updated_at)
         VALUES ('policy-sector', 'Test', 'Summary', '2025-01-15', 'policy', 'healthcare', 'https://example.org', '2025-01-15T00:00:00Z', '2025-01-15T00:00:00Z')",
    )
    .execute(&pool)
    .await;
    assert!(
        policy_with_sector.is_err(),
        "non-sector category with non-NULL sector must be rejected"
    );

    // All 8 valid sectors succeed and default to draft with verified_at = NULL.
    for sector in [
        "healthcare",
        "education",
        "software",
        "robotics",
        "finance",
        "agriculture",
        "science",
        "defence",
    ] {
        let slug = format!("valid-{sector}");
        sqlx::query(
            "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, created_at, updated_at)
             VALUES (?, 'Test', 'Summary', '2025-01-15', 'sector', ?, 'https://example.org', '2025-01-15T00:00:00Z', '2025-01-15T00:00:00Z')",
        )
        .bind(&slug)
        .bind(sector)
        .execute(&pool)
        .await
        .unwrap_or_else(|e| panic!("sector '{sector}' should be allowed: {e}"));

        let (is_draft, verified_at): (i64, Option<String>) =
            sqlx::query_as("SELECT is_draft, verified_at FROM entries WHERE slug = ?")
                .bind(&slug)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(is_draft, 1, "new entries must default to draft");
        assert!(verified_at.is_none(), "draft verified_at must default to NULL");
    }
}

#[tokio::test]
async fn policy_supports_adopted_and_derives_year_from_entry_date() {
    let pool = memory_pool().await;

    let id: i64 = sqlx::query_scalar(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, created_at, updated_at)
         VALUES ('bd-strategy', 'National AI Strategy', 'Summary', '2024-03-10', 'policy', NULL, 'https://example.gov.bd/ai', '2024-03-10T00:00:00Z', '2024-03-10T00:00:00Z')
         RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO policy_details (entry_id, country, country_code, status, instrument_type, issuing_body)
         VALUES (?, 'Bangladesh', 'BD', 'adopted', 'National Strategy', 'ICT Division')",
    )
    .bind(id)
    .execute(&pool)
    .await
    .expect("adopted status should be accepted");

    let derived_year: i64 = sqlx::query_scalar(
        "SELECT CAST(substr(e.entry_date, 1, 4) AS INTEGER)
         FROM entries e
         JOIN policy_details p ON p.entry_id = e.id
         WHERE e.id = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(derived_year, 2024);

    // Ensure policy_year column is not stored on policy_details.
    let cols: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info('policy_details')")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(!cols.iter().any(|c| c == "policy_year"));

    // Invalid policy status must fail.
    let bad_status = sqlx::query(
        "INSERT INTO policy_details (entry_id, country, status) VALUES (?, 'Bangladesh', 'rumored')",
    )
    .bind(id)
    .execute(&pool)
    .await;
    assert!(bad_status.is_err());

    // Cascade delete removes policy_details row.
    sqlx::query("DELETE FROM entries WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM policy_details")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);
}

#[tokio::test]
async fn date_url_checks_and_last_updated_ignores_drafts() {
    let pool = memory_pool().await;

    let bad_date = sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, created_at, updated_at)
         VALUES ('bad-date', 'Test', 'Summary', '2025/01/01', 'model', NULL, 'https://example.org', '2025-01-01T00:00:00Z', '2025-01-01T00:00:00Z')",
    )
    .execute(&pool)
    .await;
    assert!(bad_date.is_err());

    let bad_url = sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, created_at, updated_at)
         VALUES ('bad-url', 'Test', 'Summary', '2025-01-01', 'model', NULL, 'ftp://example.org/file', '2025-01-01T00:00:00Z', '2025-01-01T00:00:00Z')",
    )
    .execute(&pool)
    .await;
    assert!(bad_url.is_err());

    // Draft entry must not affect latest_published_date.
    sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, is_draft, created_at, updated_at)
         VALUES ('draft-item', 'Draft', 'Summary', '2026-05-01', 'model', NULL, 'https://example.org', 1, '2026-05-01T00:00:00Z', '2026-05-01T00:00:00Z')",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(latest_published_date(&pool).await.unwrap(), None);

    // Published entry updates latest_published_date.
    sqlx::query(
        "INSERT INTO entries (slug, title, summary, entry_date, category, sector, source_url, is_draft, verified_at, created_at, updated_at)
         VALUES ('pub-item', 'Published', 'Summary', '2025-06-15', 'model', NULL, 'https://example.org', 0, '2025-06-20T00:00:00Z', '2025-06-15T00:00:00Z', '2025-06-20T00:00:00Z')",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        latest_published_date(&pool).await.unwrap().as_deref(),
        Some("2025-06-20")
    );
}

#[test]
fn validation_helpers_and_admin_password_resolution() {
    assert!(is_valid_source_url("https://example.org/report"));
    assert!(is_valid_source_url("http://example.org"));
    assert!(!is_valid_source_url("javascript:alert(1)"));
    assert!(!is_valid_source_url("https://"));
    assert!(!is_valid_source_url("https://example.org/with space"));

    assert!(is_valid_iso_date("2025-02-28"));
    assert!(!is_valid_iso_date("2025-02-30"));
    assert!(!is_valid_iso_date("2025-2-8"));

    // Neither set -> admin disabled cleanly.
    assert!(resolve_admin_password_hash(None, None).unwrap().is_none());
    assert!(resolve_admin_password_hash(Some("   "), Some("")).unwrap().is_none());

    // Plaintext -> hashed with Argon2id and verifiable.
    let hashed = resolve_admin_password_hash(None, Some("correct-horse-battery-staple"))
        .unwrap()
        .expect("should produce hash");
    assert!(hashed.starts_with("$argon2"));
    let parsed = PasswordHash::new(&hashed).unwrap();
    assert!(
        Argon2::default()
            .verify_password(b"correct-horse-battery-staple", &parsed)
            .is_ok()
    );

    // Invalid PHC hash string -> error.
    assert!(resolve_admin_password_hash(Some("not-a-hash"), None).is_err());

    // Valid pre-hashed string takes precedence.
    let kept = resolve_admin_password_hash(Some(&hashed), Some("other")).unwrap().unwrap();
    assert_eq!(kept, hashed);
}
