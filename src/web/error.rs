use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};

pub enum AppError {
    NotFound,
    Forbidden,
    Unauthorized,
    BadRequest,
    Anyhow(anyhow::Error),
    Template(askama::Error),
}

impl From<anyhow::Error> for AppError {
    fn from(error: anyhow::Error) -> Self {
        Self::Anyhow(error)
    }
}

impl From<askama::Error> for AppError {
    fn from(error: askama::Error) -> Self {
        Self::Template(error)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::NotFound => (StatusCode::NOT_FOUND, "Объект не найден").into_response(),
            Self::Forbidden => (StatusCode::FORBIDDEN, "Недостаточно прав").into_response(),
            Self::Unauthorized => Redirect::to("/login").into_response(),
            Self::BadRequest => (StatusCode::BAD_REQUEST, "Некорректный запрос").into_response(),
            Self::Anyhow(error) => {
                eprintln!("admin error: {error:#}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Внутренняя ошибка").into_response()
            }
            Self::Template(error) => {
                eprintln!("template error: {error}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Ошибка шаблона").into_response()
            }
        }
    }
}
