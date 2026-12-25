use askama::Template;
use axum::extract::{Form, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;

use crate::auth;
use crate::policy::CurrentUser;
use digy_dep::db;

use super::error::AppError;
use super::helpers::render;
use super::AppState;

pub struct AuthUser(pub CurrentUser);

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

#[derive(Template)]
#[template(path = "login.html")]
pub(super) struct LoginTemplate {
    error: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct LoginForm {
    username: String,
    password: String,
}

pub(super) async fn require_login(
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

pub(super) async fn login_form() -> Result<Html<String>, AppError> {
    render(LoginTemplate { error: None })
}

pub(super) async fn login(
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

pub(super) async fn logout(jar: CookieJar) -> impl IntoResponse {
    (
        jar.add(auth::clear_session_cookie()),
        Redirect::to("/login"),
    )
}

pub(super) async fn home(AuthUser(user): AuthUser) -> Redirect {
    Redirect::to(user.home_path())
}
