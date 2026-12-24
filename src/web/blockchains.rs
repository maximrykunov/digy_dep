use askama::Template;
use axum::Router;
use axum::extract::{Form, Path, State};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use serde::Deserialize;

use crate::policy::{Action, Nav};
use digy_dep::db::{self, Blockchain};

use super::{
    AppError, AppState, AuthUser, FormMeta, checked, finish_save, found, render, require,
    require_key,
};

const ADAPTERS: [&str; 2] = ["ethereum", "tron"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/blockchains", get(index))
        .route("/blockchains/new", get(new_form).post(create))
        .route("/blockchains/{key}/start", post(start))
        .route("/blockchains/{key}/stop", post(stop))
        .route("/blockchains/{key}/edit", get(edit_form))
        .route("/blockchains/{key}", post(update))
}

#[derive(Template)]
#[template(path = "blockchains.html")]
struct IndexTemplate {
    nav: Nav,
    chains: Vec<Blockchain>,
}

#[derive(Template)]
#[template(path = "blockchain_form.html")]
struct FormTemplate {
    nav: Nav,
    form: FormMeta,
    key_readonly: bool,
    adapters: &'static [&'static str],
    chain: FormData,
}

struct FormData {
    key: String,
    name: String,
    adapter: String,
    node_url: String,
    poll_interval_secs: i32,
    min_confirmations: i32,
    enabled: bool,
}

#[derive(Deserialize)]
struct FormBody {
    key: Option<String>,
    name: String,
    adapter: String,
    node_url: String,
    poll_interval_secs: i32,
    min_confirmations: i32,
    enabled: Option<String>,
}

async fn index(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewBlockchains)?;
    let chains = db::list_blockchains(&state.pool).await?;
    render(IndexTemplate {
        nav: Nav::new(&user, "blockchains"),
        chains,
    })
}

async fn start(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Redirect, AppError> {
    require(&user, Action::ManageBlockchains)?;
    set_enabled(&state, &key, true).await
}

async fn stop(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Redirect, AppError> {
    require(&user, Action::ManageBlockchains)?;
    set_enabled(&state, &key, false).await
}

async fn set_enabled(state: &AppState, key: &str, enabled: bool) -> Result<Redirect, AppError> {
    let updated = db::set_blockchain_enabled(&state.pool, key, enabled).await?;
    if !updated {
        return Err(AppError::NotFound);
    }
    Ok(Redirect::to("/blockchains"))
}

async fn new_form(AuthUser(user): AuthUser) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageBlockchains)?;
    render_form(
        &user,
        "Новая сеть",
        "/blockchains/new",
        false,
        FormData::empty(),
        None,
    )
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Form(body): Form<FormBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageBlockchains)?;
    let data = FormData::from_body(&body, body.key.as_deref().unwrap_or(""));
    if let Some(error) = validate(&data, true) {
        return Ok(render_form(
            &user,
            "Новая сеть",
            "/blockchains/new",
            false,
            data,
            Some(error),
        )?
        .into_response());
    }

    finish_save(
        db::create_blockchain(
            &state.pool,
            &data.key,
            &data.name,
            &data.adapter,
            &data.node_url,
            data.poll_interval_secs,
            data.min_confirmations,
            data.enabled,
        )
        .await
        .map(|_| true),
        "Сеть с таким ключом уже есть",
        "/blockchains",
        |error| {
            render_form(
                &user,
                "Новая сеть",
                "/blockchains/new",
                false,
                data,
                Some(error),
            )
        },
    )
}

async fn edit_form(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageBlockchains)?;
    let chain = found(db::get_blockchain(&state.pool, &key).await).await?;
    render_form(
        &user,
        &format!("Сеть {}", chain.name),
        &format!("/blockchains/{key}"),
        true,
        FormData::from_chain(&chain),
        None,
    )
}

async fn update(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
    Form(body): Form<FormBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageBlockchains)?;
    found(db::get_blockchain(&state.pool, &key).await).await?;
    let data = FormData::from_body(&body, &key);
    let action = format!("/blockchains/{key}");
    let title = format!("Сеть {}", data.name);
    if let Some(error) = validate(&data, false) {
        return Ok(render_form(&user, &title, &action, true, data, Some(error))?.into_response());
    }

    finish_save(
        db::update_blockchain(
            &state.pool,
            &key,
            &data.name,
            &data.adapter,
            &data.node_url,
            data.poll_interval_secs,
            data.min_confirmations,
            data.enabled,
        )
        .await,
        "Сеть с таким ключом уже есть",
        "/blockchains",
        |error| render_form(&user, &title, &action, true, data, Some(error)),
    )
}

fn render_form(
    user: &crate::policy::CurrentUser,
    title: &str,
    action: &str,
    key_readonly: bool,
    chain: FormData,
    error: Option<String>,
) -> Result<Html<String>, AppError> {
    render(FormTemplate {
        nav: Nav::new(user, "blockchains"),
        form: FormMeta::new(title, action, "/blockchains", "к списку blockchains", error),
        key_readonly,
        adapters: &ADAPTERS,
        chain,
    })
}

fn validate(data: &FormData, creating: bool) -> Option<String> {
    if creating {
        if let Some(error) = require_key(&data.key, "сети") {
            return Some(error);
        }
    }
    if data.name.is_empty() || data.node_url.is_empty() {
        return Some("Имя и RPC URL обязательны".to_string());
    }
    if !ADAPTERS.contains(&data.adapter.as_str()) {
        return Some("Adapter должен быть ethereum или tron".to_string());
    }
    if data.poll_interval_secs <= 0 {
        return Some("Интервал должен быть больше нуля".to_string());
    }
    if data.min_confirmations < 0 {
        return Some("Число подтверждений не может быть отрицательным".to_string());
    }
    None
}

impl FormData {
    fn empty() -> Self {
        Self {
            key: String::new(),
            name: String::new(),
            adapter: "ethereum".to_string(),
            node_url: String::new(),
            poll_interval_secs: 12,
            min_confirmations: 6,
            enabled: true,
        }
    }

    fn from_chain(chain: &Blockchain) -> Self {
        Self {
            key: chain.key.clone(),
            name: chain.name.clone(),
            adapter: chain.adapter.clone(),
            node_url: chain.node_url.clone(),
            poll_interval_secs: chain.poll_interval_secs,
            min_confirmations: chain.min_confirmations,
            enabled: chain.enabled,
        }
    }

    fn from_body(body: &FormBody, key: &str) -> Self {
        Self {
            key: key.trim().to_string(),
            name: body.name.trim().to_string(),
            adapter: body.adapter.trim().to_string(),
            node_url: body.node_url.trim().to_string(),
            poll_interval_secs: body.poll_interval_secs,
            min_confirmations: body.min_confirmations,
            enabled: checked(&body.enabled),
        }
    }
}
