use std::env;
use std::net::SocketAddr;

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, SaltString};
use rand_core::OsRng;

/// Runtime configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    /// Argon2id PHC hash string for the admin password, if configured.
    /// When `None`, admin login is disabled while the public site runs normally.
    pub admin_password_hash: Option<String>,
    pub cookie_secure: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("invalid BIND_ADDR '{0}': {1}")]
    InvalidBindAddr(String, std::net::AddrParseError),
    #[error("invalid ADMIN_PASSWORD_HASH: {0}")]
    InvalidPasswordHash(String),
    #[error("failed to hash ADMIN_PASSWORD: {0}")]
    HashingFailed(String),
}

impl Config {
    /// Load configuration from process environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        let bind_raw = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
        let bind_addr = bind_raw
            .parse::<SocketAddr>()
            .map_err(|e| ConfigError::InvalidBindAddr(bind_raw, e))?;

        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite://data/ai-pulse.db?mode=rwc".to_string());

        let admin_hash_env = env::var("ADMIN_PASSWORD_HASH").ok();
        let admin_password_env = env::var("ADMIN_PASSWORD").ok();
        let admin_password_hash =
            resolve_admin_password_hash(admin_hash_env.as_deref(), admin_password_env.as_deref())?;

        let cookie_secure = env::var("COOKIE_SECURE")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);

        Ok(Self {
            bind_addr,
            database_url,
            admin_password_hash,
            cookie_secure,
        })
    }

    /// Returns `true` when admin authentication is enabled.
    pub fn admin_enabled(&self) -> bool {
        self.admin_password_hash.is_some()
    }
}

/// Resolve an optional Argon2id PHC password hash from either a pre-hashed string
/// or a plaintext password (which is immediately hashed in memory with a random salt).
/// Returns `Ok(None)` when neither is provided or both are blank.
pub fn resolve_admin_password_hash(
    password_hash: Option<&str>,
    password: Option<&str>,
) -> Result<Option<String>, ConfigError> {
    if let Some(raw_hash) = password_hash.map(str::trim).filter(|s| !s.is_empty()) {
        PasswordHash::new(raw_hash).map_err(|e| ConfigError::InvalidPasswordHash(e.to_string()))?;
        return Ok(Some(raw_hash.to_string()));
    }

    if let Some(raw_password) = password.filter(|s| !s.trim().is_empty()) {
        let salt = SaltString::generate(&mut OsRng);
        let hashed = Argon2::default()
            .hash_password(raw_password.as_bytes(), &salt)
            .map_err(|e| ConfigError::HashingFailed(e.to_string()))?
            .to_string();
        return Ok(Some(hashed));
    }

    Ok(None)
}
