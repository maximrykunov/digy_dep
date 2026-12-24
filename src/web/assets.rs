use askama::Template;
use axum::Router;
use axum::extract::{Form, Path, State};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use serde::Deserialize;

use crate::policy::{Action, CurrentUser, Nav};
use digy_dep::db::{self, Asset, AssetBlockchain, Blockchain};

use super::{
    AppError, AppState, AuthUser, FormMeta, checked, finish_save, found, render, require,
    require_key,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/assets", get(index))
        .route("/assets/new", get(new_asset).post(create_asset))
        .route("/assets/{key}/edit", get(edit_asset))
        .route("/assets/{key}", post(update_asset))
        .route("/asset_blockchains/new", get(new_link).post(create_link))
        .route("/asset_blockchains/{key}/edit", get(edit_link))
        .route("/asset_blockchains/{key}", post(update_link))
}

#[derive(Template)]
#[template(path = "assets.html")]
struct IndexTemplate {
    nav: Nav,
    assets: Vec<Asset>,
    asset_blockchains: Vec<LinkView>,
}

#[derive(Template)]
#[template(path = "asset_form.html")]
struct AssetFormTemplate {
    nav: Nav,
    form: FormMeta,
    key_readonly: bool,
    asset: AssetData,
}

#[derive(Template)]
#[template(path = "asset_blockchain_form.html")]
struct LinkFormTemplate {
    nav: Nav,
    form: FormMeta,
    key_readonly: bool,
    row: LinkData,
    assets: Vec<Asset>,
    chains: Vec<Blockchain>,
}

struct LinkView {
    key: String,
    symbol: String,
    blockchain_key: String,
    kind: &'static str,
    token_standard: String,
    decimals: i32,
    contract: String,
    enabled: bool,
}

struct AssetData {
    key: String,
    name: String,
    code: String,
    symbol: String,
    display_precision: i32,
}

struct LinkData {
    key: String,
    asset_key: String,
    blockchain_key: String,
    is_native: bool,
    token_contract_address: String,
    token_standard: String,
    decimals: i32,
    enabled: bool,
}

#[derive(Deserialize)]
struct AssetBody {
    key: Option<String>,
    name: String,
    code: String,
    symbol: String,
    display_precision: i32,
}

#[derive(Deserialize)]
struct LinkBody {
    key: Option<String>,
    asset_key: String,
    blockchain_key: String,
    is_native: Option<String>,
    token_contract_address: String,
    token_standard: String,
    decimals: i32,
    enabled: Option<String>,
}

async fn index(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewAssets)?;
    let assets = db::list_assets(&state.pool).await?;
    let asset_blockchains = db::list_asset_blockchains(&state.pool)
        .await?
        .into_iter()
        .map(LinkView::from)
        .collect();
    render(IndexTemplate {
        nav: Nav::new(&user, "assets"),
        assets,
        asset_blockchains,
    })
}

async fn new_asset(AuthUser(user): AuthUser) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAssets)?;
    render_asset(
        &user,
        "Новый актив",
        "/assets/new",
        false,
        AssetData::empty(),
        None,
    )
}

async fn create_asset(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Form(body): Form<AssetBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAssets)?;
    let data = AssetData::from_body(&body, body.key.as_deref().unwrap_or(""));
    if let Some(error) = validate_asset(&data, true) {
        return Ok(render_asset(
            &user,
            "Новый актив",
            "/assets/new",
            false,
            data,
            Some(error),
        )?
        .into_response());
    }

    finish_save(
        db::create_asset(
            &state.pool,
            &data.key,
            &data.name,
            &data.code,
            &data.symbol,
            data.display_precision,
        )
        .await
        .map(|_| true),
        "Актив с таким ключом уже есть",
        "/assets",
        |error| {
            render_asset(
                &user,
                "Новый актив",
                "/assets/new",
                false,
                data,
                Some(error),
            )
        },
    )
}

async fn edit_asset(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAssets)?;
    let asset = found(db::get_asset(&state.pool, &key).await).await?;
    render_asset(
        &user,
        &format!("Актив {}", asset.symbol),
        &format!("/assets/{key}"),
        true,
        AssetData::from_asset(&asset),
        None,
    )
}

async fn update_asset(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
    Form(body): Form<AssetBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAssets)?;
    found(db::get_asset(&state.pool, &key).await).await?;
    let data = AssetData::from_body(&body, &key);
    let action = format!("/assets/{key}");
    let title = format!("Актив {}", data.symbol);
    if let Some(error) = validate_asset(&data, false) {
        return Ok(render_asset(&user, &title, &action, true, data, Some(error))?.into_response());
    }

    finish_save(
        db::update_asset(
            &state.pool,
            &key,
            &data.name,
            &data.code,
            &data.symbol,
            data.display_precision,
        )
        .await,
        "Актив с таким ключом уже есть",
        "/assets",
        |error| render_asset(&user, &title, &action, true, data, Some(error)),
    )
}

async fn new_link(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAssets)?;
    render_link(
        &state,
        &user,
        "Новая связка актива и сети",
        "/asset_blockchains/new",
        false,
        LinkData::empty(),
        None,
    )
    .await
}

async fn create_link(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Form(body): Form<LinkBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAssets)?;
    let data = LinkData::from_body(&body, body.key.as_deref().unwrap_or(""));
    if let Some(error) = validate_link(&data, true) {
        return Ok(render_link(
            &state,
            &user,
            "Новая связка актива и сети",
            "/asset_blockchains/new",
            false,
            data,
            Some(error),
        )
        .await?
        .into_response());
    }

    let key = data.key.clone();
    save_link(
        &state,
        &user,
        &key,
        "Новая связка актива и сети",
        "/asset_blockchains/new",
        data,
    )
    .await
}

async fn edit_link(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAssets)?;
    let row = found(db::get_asset_blockchain(&state.pool, &key).await).await?;
    render_link(
        &state,
        &user,
        &format!("Связка {}", row.key),
        &format!("/asset_blockchains/{key}"),
        true,
        LinkData::from_row(&row),
        None,
    )
    .await
}

async fn update_link(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
    Form(body): Form<LinkBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAssets)?;
    found(db::get_asset_blockchain(&state.pool, &key).await).await?;
    let data = LinkData::from_body(&body, &key);
    let action = format!("/asset_blockchains/{key}");
    let title = format!("Связка {}", data.key);
    if let Some(error) = validate_link(&data, false) {
        return Ok(
            render_link(&state, &user, &title, &action, true, data, Some(error))
                .await?
                .into_response(),
        );
    }

    save_link(&state, &user, &key, &title, &action, data).await
}

async fn save_link(
    state: &AppState,
    user: &CurrentUser,
    key: &str,
    title: &str,
    action: &str,
    data: LinkData,
) -> Result<Response, AppError> {
    let saved = if action.ends_with("/new") {
        db::create_asset_blockchain(
            &state.pool,
            &data.key,
            &data.asset_key,
            &data.blockchain_key,
            data.is_native,
            empty_to_none(&data.token_contract_address),
            empty_to_none(&data.token_standard),
            data.decimals,
            data.enabled,
        )
        .await
        .map(|_| true)
    } else {
        db::update_asset_blockchain(
            &state.pool,
            key,
            &data.asset_key,
            &data.blockchain_key,
            data.is_native,
            empty_to_none(&data.token_contract_address),
            empty_to_none(&data.token_standard),
            data.decimals,
            data.enabled,
        )
        .await
    };

    match saved {
        Ok(true) => Ok(axum::response::Redirect::to("/assets").into_response()),
        Ok(false) => Err(AppError::NotFound),
        Err(error) if super::is_unique_violation(&error) => Ok(render_link(
            state,
            user,
            title,
            action,
            !action.ends_with("/new"),
            data,
            Some(
                "Такая связка уже есть: ключ, пара актив/сеть, контракт или native-актив"
                    .to_string(),
            ),
        )
        .await?
        .into_response()),
        Err(error) => Err(error.into()),
    }
}

fn render_asset(
    user: &CurrentUser,
    title: &str,
    action: &str,
    key_readonly: bool,
    asset: AssetData,
    error: Option<String>,
) -> Result<Html<String>, AppError> {
    render(AssetFormTemplate {
        nav: Nav::new(user, "assets"),
        form: FormMeta::new(title, action, "/assets", "к списку assets", error),
        key_readonly,
        asset,
    })
}

async fn render_link(
    state: &AppState,
    user: &CurrentUser,
    title: &str,
    action: &str,
    key_readonly: bool,
    row: LinkData,
    error: Option<String>,
) -> Result<Html<String>, AppError> {
    render(LinkFormTemplate {
        nav: Nav::new(user, "assets"),
        form: FormMeta::new(title, action, "/assets", "к списку assets", error),
        key_readonly,
        row,
        assets: db::list_assets(&state.pool).await?,
        chains: db::list_blockchains(&state.pool).await?,
    })
}

fn validate_asset(data: &AssetData, creating: bool) -> Option<String> {
    if creating {
        if let Some(error) = require_key(&data.key, "актива") {
            return Some(error);
        }
    }
    if data.name.is_empty() || data.code.is_empty() || data.symbol.is_empty() {
        return Some("Имя, код и символ обязательны".to_string());
    }
    if data.display_precision < 0 {
        return Some("Точность не может быть отрицательной".to_string());
    }
    None
}

fn validate_link(data: &LinkData, creating: bool) -> Option<String> {
    if creating {
        if let Some(error) = require_key(&data.key, "связки") {
            return Some(error);
        }
    }
    if data.asset_key.is_empty() || data.blockchain_key.is_empty() {
        return Some("Актив и сеть обязательны".to_string());
    }
    if data.decimals < 0 {
        return Some("Decimals не может быть отрицательным".to_string());
    }
    if data.is_native && !data.token_contract_address.is_empty() {
        return Some("У native-актива не должно быть адреса контракта".to_string());
    }
    if !data.is_native && data.token_contract_address.is_empty() {
        return Some("У токена нужен адрес контракта".to_string());
    }
    None
}

fn empty_to_none(value: &str) -> Option<&str> {
    if value.is_empty() { None } else { Some(value) }
}

impl LinkView {
    fn from(row: AssetBlockchain) -> Self {
        Self {
            key: row.key,
            symbol: row.symbol,
            blockchain_key: row.blockchain_key,
            kind: if row.is_native { "native" } else { "token" },
            token_standard: row.token_standard.unwrap_or_else(|| "-".to_string()),
            decimals: row.decimals,
            contract: row
                .token_contract_address
                .unwrap_or_else(|| "-".to_string()),
            enabled: row.enabled,
        }
    }
}

impl AssetData {
    fn empty() -> Self {
        Self {
            key: String::new(),
            name: String::new(),
            code: String::new(),
            symbol: String::new(),
            display_precision: 2,
        }
    }

    fn from_asset(asset: &Asset) -> Self {
        Self {
            key: asset.key.clone(),
            name: asset.name.clone(),
            code: asset.code.clone(),
            symbol: asset.symbol.clone(),
            display_precision: asset.display_precision,
        }
    }

    fn from_body(body: &AssetBody, key: &str) -> Self {
        Self {
            key: key.trim().to_string(),
            name: body.name.trim().to_string(),
            code: body.code.trim().to_string(),
            symbol: body.symbol.trim().to_string(),
            display_precision: body.display_precision,
        }
    }
}

impl LinkData {
    fn empty() -> Self {
        Self {
            key: String::new(),
            asset_key: String::new(),
            blockchain_key: String::new(),
            is_native: false,
            token_contract_address: String::new(),
            token_standard: String::new(),
            decimals: 6,
            enabled: true,
        }
    }

    fn from_row(row: &AssetBlockchain) -> Self {
        Self {
            key: row.key.clone(),
            asset_key: row.asset_key.clone(),
            blockchain_key: row.blockchain_key.clone(),
            is_native: row.is_native,
            token_contract_address: row.token_contract_address.clone().unwrap_or_default(),
            token_standard: row.token_standard.clone().unwrap_or_default(),
            decimals: row.decimals,
            enabled: row.enabled,
        }
    }

    fn from_body(body: &LinkBody, key: &str) -> Self {
        Self {
            key: key.trim().to_string(),
            asset_key: body.asset_key.trim().to_string(),
            blockchain_key: body.blockchain_key.trim().to_string(),
            is_native: checked(&body.is_native),
            token_contract_address: body.token_contract_address.trim().to_string(),
            token_standard: body.token_standard.trim().to_string(),
            decimals: body.decimals,
            enabled: checked(&body.enabled),
        }
    }
}
