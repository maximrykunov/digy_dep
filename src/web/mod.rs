mod addresses;
mod assets;
mod blockchains;
mod blocks;
mod sort;
mod transactions;
mod transfers;
mod users;

use askama::Template;
use axum::Router;
use axum::extract::{Form, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;
use sqlx::PgPool;

use crate::auth;
use crate::policy::{Action, CurrentUser};
use digy_dep::db;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub session_secret: String,
}

pub struct AuthUser(pub CurrentUser);

pub struct FormMeta {
    pub title: String,
    pub action: String,
    pub back_href: &'static str,
    pub back_label: &'static str,
    pub error: Option<String>,
}

impl FormMeta {
    fn new(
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

pub fn router(pool: PgPool, session_secret: String) -> Router {
    let state = AppState {
        pool,
        session_secret,
    };

    Router::new()
        .route("/static/admin.css", get(static_admin_css))
        .route(
            "/static/fonts/geist-latin-wght-normal.woff2",
            get(static_font_latin),
        )
        .route(
            "/static/fonts/geist-latin-ext-wght-normal.woff2",
            get(static_font_latin_ext),
        )
        .route(
            "/static/fonts/geist-cyrillic-wght-normal.woff2",
            get(static_font_cyrillic),
        )
        .route("/login", get(login_form).post(login))
        .route("/logout", post(logout))
        .route("/", get(home))
        .merge(blockchains::routes())
        .merge(assets::routes())
        .merge(blocks::routes())
        .merge(addresses::routes())
        .merge(transactions::routes())
        .merge(transfers::routes())
        .merge(users::routes())
        .layer(middleware::from_fn_with_state(state.clone(), require_login))
        .with_state(state)
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<CurrentUser>()
            .cloned()
            .map(AuthUser)
            .ok_or(AppError::Unauthorized)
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

pub(super) fn is_unique_violation(error: &anyhow::Error) -> bool {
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

#[derive(Template)]
#[template(path = "login.html")]
struct LoginTemplate {
    error: Option<String>,
}

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
}

async fn require_login(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if path == "/login" || path.starts_with("/static/") {
        return next.run(request).await;
    }

    let cookie = request
        .headers()
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok());

    let Some(user_id) = auth::user_id_from_cookie(cookie, &state.session_secret) else {
        return Redirect::to("/login").into_response();
    };

    match db::get_admin_user_auth(&state.pool, user_id).await {
        Ok(Some(user)) if user.enabled => {
            request.extensions_mut().insert(CurrentUser {
                id: user.id,
                username: user.username,
                role: user.role,
            });
            next.run(request).await
        }
        Ok(_) => Redirect::to("/login").into_response(),
        Err(error) => {
            eprintln!("auth error: {error:#}");
            (StatusCode::INTERNAL_SERVER_ERROR, "Внутренняя ошибка").into_response()
        }
    }
}

async fn static_admin_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../../static/admin.css"),
    )
}

async fn static_font_latin() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "font/woff2")],
        include_bytes!("../../static/fonts/geist-latin-wght-normal.woff2").as_slice(),
    )
}

async fn static_font_latin_ext() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "font/woff2")],
        include_bytes!("../../static/fonts/geist-latin-ext-wght-normal.woff2").as_slice(),
    )
}

async fn static_font_cyrillic() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "font/woff2")],
        include_bytes!("../../static/fonts/geist-cyrillic-wght-normal.woff2").as_slice(),
    )
}

async fn login_form() -> Result<Html<String>, AppError> {
    render(LoginTemplate { error: None })
}

async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let username = form.username.trim();
    let Some(user) = db::find_admin_user_by_username(&state.pool, username).await? else {
        return Ok(render(LoginTemplate {
            error: Some("Неверный логин или пароль".to_string()),
        })?
        .into_response());
    };

    if !user.enabled || !auth::verify_password(&form.password, &user.password_hash) {
        return Ok(render(LoginTemplate {
            error: Some("Неверный логин или пароль".to_string()),
        })?
        .into_response());
    }

    let current = CurrentUser {
        id: user.id,
        username: user.username,
        role: user.role,
    };
    let jar = jar.add(auth::session_cookie(current.id, &state.session_secret));
    Ok((jar, Redirect::to(current.home_path())).into_response())
}

async fn logout(jar: CookieJar) -> impl IntoResponse {
    (
        jar.add(auth::clear_session_cookie()),
        Redirect::to("/login"),
    )
}

async fn home(AuthUser(user): AuthUser) -> Redirect {
    Redirect::to(user.home_path())
}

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
