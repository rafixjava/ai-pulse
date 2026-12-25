use ai_pulse::config::Config;
use ai_pulse::db::init_pool;
use ai_pulse::{AppState, build_router};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("ai_pulse=info,tower_http=info")),
        )
        .init();

    let config = Config::from_env()?;

    // Ensure the parent directory exists when using a file-backed SQLite database.
    if let Some(path) = config
        .database_url
        .strip_prefix("sqlite://")
        .and_then(|s| s.split('?').next())
        && !path.is_empty()
        && path != ":memory:"
        && let Some(parent) = std::path::Path::new(path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let pool = init_pool(&config.database_url).await?;
    let report = ai_pulse::seed::seed_entries(&pool).await?;
    tracing::info!(
        inserted = report.inserted,
        updated = report.updated,
        removed = report.removed,
        skipped = report.skipped,
        "seed check complete (new/updated entries saved as drafts)"
    );

    if config.admin_enabled() {
        tracing::info!("admin authentication enabled (Argon2id)");
    } else {
        tracing::warn!(
            "ADMIN_PASSWORD and ADMIN_PASSWORD_HASH are unset; admin login is disabled while the public site remains active"
        );
    }

    let state = AppState {
        pool,
        admin_password_hash: config.admin_password_hash,
        cookie_secure: config.cookie_secure,
    };

    let app = build_router(state);
    let listener = TcpListener::bind(config.bind_addr).await?;
    tracing::info!(addr = %config.bind_addr, "AI Pulse listening");

    axum::serve(listener, app).await?;

    Ok(())
}
