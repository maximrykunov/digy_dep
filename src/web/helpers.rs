use askama::Template;
use axum::response::{Html, IntoResponse, Redirect, Response};

use crate::policy::{Action, CurrentUser};

use super::error::AppError;

pub struct FormMeta {
    pub title: String,
    pub action: String,
    pub back_href: &'static str,
    pub back_label: &'static str,
    pub error: Option<String>,
}

impl FormMeta {
    pub fn new(
        title: impl Into<String>,
        action: impl Into<String>,
        back_href: &'static str,
        back_label: &'static str,
        error: Option<String>,
    ) -> Self {
        Self {
            title: title.into(),
            action: action.into(),
            back_href,
            back_label,
            error,
        }
    }
}

pub fn require(user: &CurrentUser, action: Action) -> Result<(), AppError> {
    if user.allows(action) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub fn require_key(key: &str, what: &str) -> Option<String> {
    if key.is_empty() {
        Some(format!("Ключ {what} обязателен"))
    } else {
        None
    }
}

pub fn checked(value: &Option<String>) -> bool {
    value.is_some()
}

pub async fn found<T>(value: Result<Option<T>, anyhow::Error>) -> Result<T, AppError> {
    value?.ok_or(AppError::NotFound)
}

pub fn finish_save(
    saved: Result<bool, anyhow::Error>,
    unique_message: &'static str,
    redirect_to: &'static str,
    render_error: impl FnOnce(String) -> Result<Html<String>, AppError>,
) -> Result<Response, AppError> {
    match saved {
        Ok(true) => Ok(Redirect::to(redirect_to).into_response()),
        Ok(false) => Err(AppError::NotFound),
        Err(error) if is_unique_violation(&error) => {
            Ok(render_error(unique_message.to_string())?.into_response())
        }
        Err(error) => Err(error.into()),
    }
}

pub fn render(template: impl Template) -> Result<Html<String>, AppError> {
    Ok(Html(template.render()?))
}

pub fn is_unique_violation(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<sqlx::Error>())
        .any(|db_error| {
            db_error
                .as_database_error()
                .and_then(|database| database.code())
                .as_deref()
                == Some("23505")
        })
}
