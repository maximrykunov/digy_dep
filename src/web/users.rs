use askama::Template;
use axum::Router;
use axum::extract::{Form, Path, State};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use serde::Deserialize;

use crate::auth;
use crate::policy::{self, Action, CurrentUser, Nav};
use digy_dep::db::{self, AdminUser};

use super::{AppError, AppState, AuthUser, FormMeta, checked, finish_save, found, render, require};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin_users", get(index))
        .route("/admin_users/new", get(new_form).post(create))
        .route("/admin_users/{id}/edit", get(edit_form))
        .route("/admin_users/{id}", post(update))
}

#[derive(Template)]
#[template(path = "admin_users.html")]
struct IndexTemplate {
    nav: Nav,
    users: Vec<AdminUser>,
}

#[derive(Template)]
#[template(path = "admin_user_form.html")]
struct FormTemplate {
    nav: Nav,
    form: FormMeta,
    user: FormData,
    roles: &'static [&'static str],
    password_required: bool,
}

struct FormData {
    email: String,
    username: String,
    role: String,
    enabled: bool,
}

#[derive(Deserialize)]
struct FormBody {
    email: String,
    username: String,
    role: String,
    password: String,
    enabled: Option<String>,
}

async fn index(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAdminUsers)?;
    let users = db::list_admin_users(&state.pool).await?;
    render(IndexTemplate {
        nav: Nav::new(&user, "admin_users"),
        users,
    })
}

async fn new_form(AuthUser(user): AuthUser) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAdminUsers)?;
    render_form(
        &user,
        "Новый пользователь",
        "/admin_users/new",
        true,
        FormData {
            email: String::new(),
            username: String::new(),
            role: "viewer".to_string(),
            enabled: true,
        },
        None,
    )
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Form(body): Form<FormBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAdminUsers)?;
    let data = FormData::from_body(&body);
    let password = body.password.trim().to_string();
    if let Some(error) = validate(&data, &password, true) {
        return Ok(render_form(
            &user,
            "Новый пользователь",
            "/admin_users/new",
            true,
            data,
            Some(error),
        )?
        .into_response());
    }

    let password_hash = auth::hash_password(&password)?;
    finish_save(
        db::create_admin_user(
            &state.pool,
            &data.email,
            &data.username,
            &data.role,
            data.enabled,
            &password_hash,
        )
        .await
        .map(|_| true),
        "Такой email или username уже есть",
        "/admin_users",
        |error| {
            render_form(
                &user,
                "Новый пользователь",
                "/admin_users/new",
                true,
                data,
                Some(error),
            )
        },
    )
}

async fn edit_form(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAdminUsers)?;
    let existing = found(db::get_admin_user(&state.pool, id).await).await?;
    render_form(
        &user,
        &format!("Пользователь {}", existing.username),
        &format!("/admin_users/{id}"),
        false,
        FormData::from_user(&existing),
        None,
    )
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    AuthUser(user): AuthUser,
    Form(body): Form<FormBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAdminUsers)?;
    found(db::get_admin_user(&state.pool, id).await).await?;
    let data = FormData::from_body(&body);
    let password = body.password.trim().to_string();
    let action = format!("/admin_users/{id}");
    let title = format!("Пользователь {}", data.username);
    if let Some(error) = validate(&data, &password, false) {
        return Ok(render_form(&user, &title, &action, false, data, Some(error))?.into_response());
    }

    let password_hash = if password.is_empty() {
        None
    } else {
        Some(auth::hash_password(&password)?)
    };

    finish_save(
        db::update_admin_user(
            &state.pool,
            id,
            &data.email,
            &data.username,
            &data.role,
            data.enabled,
            password_hash.as_deref(),
        )
        .await,
        "Такой email или username уже есть",
        "/admin_users",
        |error| render_form(&user, &title, &action, false, data, Some(error)),
    )
}

fn render_form(
    user: &CurrentUser,
    title: &str,
    action: &str,
    password_required: bool,
    form_user: FormData,
    error: Option<String>,
) -> Result<Html<String>, AppError> {
    render(FormTemplate {
        nav: Nav::new(user, "admin_users"),
        form: FormMeta::new(title, action, "/admin_users", "к списку admin_users", error),
        user: form_user,
        roles: &policy::ROLES,
        password_required,
    })
}

fn validate(data: &FormData, password: &str, password_required: bool) -> Option<String> {
    if data.email.is_empty() || data.username.is_empty() {
        return Some("Email и username обязательны".to_string());
    }
    if !policy::ROLES.contains(&data.role.as_str()) {
        return Some("Роль должна быть viewer, operator или admin".to_string());
    }
    if password_required && password.len() < 4 {
        return Some("Пароль должен быть не короче 4 символов".to_string());
    }
    if !password_required && !password.is_empty() && password.len() < 4 {
        return Some("Пароль должен быть не короче 4 символов".to_string());
    }
    None
}

impl FormData {
    fn from_user(user: &AdminUser) -> Self {
        Self {
            email: user.email.clone(),
            username: user.username.clone(),
            role: user.role.clone(),
            enabled: user.enabled,
        }
    }

    fn from_body(body: &FormBody) -> Self {
        Self {
            email: body.email.trim().to_string(),
            username: body.username.trim().to_string(),
            role: body.role.trim().to_string(),
            enabled: checked(&body.enabled),
        }
    }
}
