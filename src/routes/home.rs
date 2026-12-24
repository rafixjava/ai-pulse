use askama::Template;
use axum::extract::State;
use axum::response::Html;

use crate::AppState;
use crate::db::latest_published_date;
use crate::errors::{AppError, render_template};
use crate::models::{PolicyStatus, Sector};

#[derive(Template)]
#[template(path = "home.html")]
struct HomeTemplate<'a> {
    page_title: &'a str,
    meta_description: &'a str,
    active_nav: &'a str,
    last_updated: Option<&'a str>,
    published_count: i64,
    sectors: &'static [Sector],
    policy_statuses: &'static [PolicyStatus],
}

/// Foundation Home view for Milestone 1.
/// Displays real counts from SQLite (drafts are strictly excluded from public views).
pub async fn index(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let last_updated = latest_published_date(&state.pool).await?;

    let published_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM entries WHERE is_draft = 0")
            .fetch_one(&state.pool)
            .await?;

    let template = HomeTemplate {
        page_title: "AI Pulse — AI Progress & Policy Tracker",
        meta_description: "Verified tracker of AI sector milestones, government AI laws and adopted strategies, and major model releases.",
        active_nav: "home",
        last_updated: last_updated.as_deref(),
        published_count,
        sectors: &Sector::ALL,
        policy_statuses: &PolicyStatus::ALL,
    };

    render_template(&template)
}
