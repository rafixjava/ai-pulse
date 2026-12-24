use std::str::FromStr;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

/// Open a SQLite connection pool with foreign keys and WAL mode enabled,
/// then run embedded migrations.
pub async fn init_pool(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal);

    let max_connections = if database_url.contains(":memory:") {
        1
    } else {
        5
    };

    let pool = SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    Ok(pool)
}

/// Returns the most recent `updated_at` timestamp (formatted as `YYYY-MM-DD`)
/// across all published (non-draft) entries, or `None` if no entries are published yet.
pub async fn latest_published_date(pool: &SqlitePool) -> Result<Option<String>, sqlx::Error> {
    let latest: Option<String> = sqlx::query_scalar(
        "SELECT substr(MAX(updated_at), 1, 10) FROM entries WHERE is_draft = 0",
    )
    .fetch_one(pool)
    .await?;

    Ok(latest)
}
