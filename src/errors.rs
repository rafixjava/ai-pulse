use askama::Template;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

/// Render an Askama template into an Axum HTML response.
pub fn render_template<T: Template>(template: &T) -> Result<Html<String>, AppError> {
    template
        .render()
        .map(Html)
        .map_err(|e| AppError::Internal(format!("template render failed: {e}")))
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorTemplate<'a> {
    page_title: &'a str,
    meta_description: &'a str,
    active_nav: &'a str,
    last_updated: Option<&'a str>,
    status_code: u16,
    heading: &'a str,
    message: &'a str,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("not found")]
    NotFound,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, heading, message) = match &self {
            AppError::NotFound => (
                StatusCode::NOT_FOUND,
                "Page not found",
                "The page or entry you requested does not exist.",
            ),
            AppError::Database(err) => {
                tracing::error!(error = %err, "database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Database error",
                    "An unexpected database error occurred. Please try again shortly.",
                )
            }
            AppError::Internal(msg) => {
                tracing::error!(error = %msg, "internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Something went wrong",
                    "An unexpected server error occurred. Please try again shortly.",
                )
            }
        };

        let page_title = format!("{} — AI Pulse", heading);
        let template = ErrorTemplate {
            page_title: &page_title,
            meta_description: "AI Pulse error page.",
            active_nav: "",
            last_updated: None,
            status_code: status.as_u16(),
            heading,
            message,
        };

        match template.render() {
            Ok(html) => (status, Html(html)).into_response(),
            Err(_) => (status, message.to_string()).into_response(),
        }
    }
}
