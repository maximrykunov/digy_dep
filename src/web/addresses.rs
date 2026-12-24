use askama::Template;
use axum::Router;
use axum::extract::{Form, Path, Query, State};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::policy::{Action, CurrentUser, Nav};
use digy_dep::db::{self, Address, Blockchain, TransferRow};

use super::sort::{
    SortCol, finish_href, next_dir, normalize_dir, normalize_sort, push_param, sort_mark,
};
use super::{AppError, AppState, AuthUser, FormMeta, checked, found, render, require};

const PAGE_SIZE: i64 = 50;
const ADDRESS_TYPES: [&str; 4] = ["deposit", "withdraw", "external", "service"];
const STATUSES: [&str; 3] = ["free", "active", "archived"];
const SORTS: [&str; 7] = [
    "id",
    "chain",
    "address",
    "type",
    "status",
    "processing",
    "comment",
];
const DEFAULT_SORT: &str = "id";
const DEFAULT_DIR: &str = "desc";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/addresses", get(index))
        .route("/addresses/new", get(new_form).post(create))
        .route("/addresses/{id}/edit", get(edit_form))
        .route("/addresses/{id}", get(show).post(update))
}

#[derive(Debug, Deserialize, Default)]
struct AddressesQuery {
    blockchain_key: Option<String>,
    address_type: Option<String>,
    page: Option<String>,
    sort: Option<String>,
    dir: Option<String>,
}

#[derive(Template)]
#[template(path = "addresses.html")]
struct IndexTemplate {
    nav: Nav,
    chains: Vec<Blockchain>,
    address_types: &'static [&'static str],
    blockchain_key: String,
    address_type: String,
    sort: String,
    dir: String,
    found_count: i64,
    page: i64,
    prev_href: Option<String>,
    next_href: Option<String>,
    sort_id: SortCol,
    sort_chain: SortCol,
    sort_address: SortCol,
    sort_type: SortCol,
    sort_status: SortCol,
    sort_processing: SortCol,
    sort_comment: SortCol,
    addresses: Vec<AddressView>,
}

#[derive(Template)]
#[template(path = "address_form.html")]
struct FormTemplate {
    nav: Nav,
    form: FormMeta,
    chains: Vec<Blockchain>,
    address_types: &'static [&'static str],
    statuses: &'static [&'static str],
    address: FormData,
}

struct AddressView {
    id: i64,
    blockchain_key: String,
    address: String,
    address_type: String,
    status: String,
    blockchain_processing_enabled: bool,
    comment: String,
}

#[derive(Template)]
#[template(path = "address.html")]
struct AddressTemplate {
    nav: Nav,
    address: AddressDetailView,
    transfers: Vec<AddressTransferView>,
}

struct AddressDetailView {
    id: i64,
    blockchain_key: String,
    address: String,
    address_type: String,
    status: String,
    blockchain_processing_enabled: bool,
    comment: String,
    cluster_id: String,
    metadata: String,
}

struct AddressTransferView {
    blockchain_key: String,
    txid: String,
    from_address_id: i64,
    to_address_id: i64,
    from_address: String,
    to_address: String,
    amount: String,
    asset_blockchain_key: String,
    confirmation_status: String,
}

struct FormData {
    blockchain_key: String,
    address: String,
    address_type: String,
    status: String,
    blockchain_processing_enabled: bool,
    comment: String,
    cluster_id: String,
    metadata: String,
}

#[derive(Deserialize)]
struct FormBody {
    blockchain_key: String,
    address: String,
    address_type: String,
    status: String,
    blockchain_processing_enabled: Option<String>,
    comment: String,
    cluster_id: String,
    metadata: String,
}

async fn index(
    State(state): State<AppState>,
    Query(query): Query<AddressesQuery>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewAddresses)?;

    let blockchain_key = nonempty(query.blockchain_key);
    let address_type = nonempty(query.address_type);
    let sort = normalize_sort(query.sort.as_deref(), &SORTS, DEFAULT_SORT);
    let dir = normalize_dir(query.dir.as_deref(), DEFAULT_DIR);
    let found_count = db::count_addresses(
        &state.pool,
        blockchain_key.as_deref(),
        address_type.as_deref(),
    )
    .await?;
    let page = normalize_page(query.page.as_deref(), found_count);
    let offset = (page - 1) * PAGE_SIZE;
    let addresses = db::list_addresses_page(
        &state.pool,
        blockchain_key.as_deref(),
        address_type.as_deref(),
        Some(&sort),
        Some(&dir),
        PAGE_SIZE,
        offset,
    )
    .await?
    .into_iter()
    .map(AddressView::from)
    .collect();

    let last = last_page(found_count);
    let prev_href = (page > 1).then(|| {
        addresses_href(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            page - 1,
        )
    });
    let next_href = (page < last).then(|| {
        addresses_href(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            page + 1,
        )
    });

    render(IndexTemplate {
        nav: Nav::new(&user, "addresses"),
        chains: db::list_blockchains(&state.pool).await?,
        address_types: &ADDRESS_TYPES,
        blockchain_key: blockchain_key.clone().unwrap_or_default(),
        address_type: address_type.clone().unwrap_or_default(),
        sort: sort.clone(),
        dir: dir.clone(),
        found_count,
        page,
        prev_href,
        next_href,
        sort_id: addresses_sort_col(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            "id",
            "desc",
        ),
        sort_chain: addresses_sort_col(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            "chain",
            "asc",
        ),
        sort_address: addresses_sort_col(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            "address",
            "asc",
        ),
        sort_type: addresses_sort_col(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            "type",
            "asc",
        ),
        sort_status: addresses_sort_col(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            "status",
            "asc",
        ),
        sort_processing: addresses_sort_col(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            "processing",
            "desc",
        ),
        sort_comment: addresses_sort_col(
            blockchain_key.as_deref(),
            address_type.as_deref(),
            &sort,
            &dir,
            "comment",
            "asc",
        ),
        addresses,
    })
}

async fn show(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewAddresses)?;
    let row = found(db::get_address(&state.pool, id).await).await?;
    let transfers = db::list_address_transfers(&state.pool, row.id, PAGE_SIZE).await?;
    render(AddressTemplate {
        nav: Nav::new(&user, "addresses"),
        address: AddressDetailView::from(row),
        transfers: transfers
            .into_iter()
            .map(AddressTransferView::from)
            .collect(),
    })
}

async fn new_form(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAddresses)?;
    render_form(
        &state,
        &user,
        "Новый адрес",
        "/addresses/new",
        FormData::empty(),
        None,
    )
    .await
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Form(body): Form<FormBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAddresses)?;
    let data = FormData::from_body(&body);
    if let Some(error) = validate(&data) {
        return Ok(render_form(
            &state,
            &user,
            "Новый адрес",
            "/addresses/new",
            data,
            Some(error),
        )
        .await?
        .into_response());
    }

    save_address(&state, &user, None, "Новый адрес", "/addresses/new", data).await
}

async fn edit_form(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ManageAddresses)?;
    let row = found(db::get_address(&state.pool, id).await).await?;
    render_form(
        &state,
        &user,
        &format!("Адрес {}", row.address),
        &format!("/addresses/{id}"),
        FormData::from_row(&row),
        None,
    )
    .await
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    AuthUser(user): AuthUser,
    Form(body): Form<FormBody>,
) -> Result<Response, AppError> {
    require(&user, Action::ManageAddresses)?;
    found(db::get_address(&state.pool, id).await).await?;
    let data = FormData::from_body(&body);
    let action = format!("/addresses/{id}");
    let title = format!("Адрес {}", data.address);
    if let Some(error) = validate(&data) {
        return Ok(
            render_form(&state, &user, &title, &action, data, Some(error))
                .await?
                .into_response(),
        );
    }

    save_address(&state, &user, Some(id), &title, &action, data).await
}

async fn save_address(
    state: &AppState,
    user: &CurrentUser,
    id: Option<i64>,
    title: &str,
    action: &str,
    data: FormData,
) -> Result<Response, AppError> {
    let metadata = parse_metadata(&data.metadata).expect("validated metadata");
    let cluster_id = parse_cluster_id(&data.cluster_id).expect("validated cluster_id");
    let saved = if let Some(id) = id {
        db::update_address(
            &state.pool,
            id,
            &data.blockchain_key,
            &data.address,
            &data.address_type,
            &data.status,
            data.blockchain_processing_enabled,
            empty_to_none(&data.comment),
            &metadata,
            cluster_id,
        )
        .await
    } else {
        db::create_address(
            &state.pool,
            &data.blockchain_key,
            &data.address,
            &data.address_type,
            &data.status,
            data.blockchain_processing_enabled,
            empty_to_none(&data.comment),
            &metadata,
            cluster_id,
        )
        .await
        .map(|_| true)
    };

    match saved {
        Ok(true) => Ok(Redirect::to("/addresses").into_response()),
        Ok(false) => Err(AppError::NotFound),
        Err(error) if super::is_unique_violation(&error) => Ok(render_form(
            state,
            user,
            title,
            action,
            data,
            Some("Такой адрес в этой сети уже есть".to_string()),
        )
        .await?
        .into_response()),
        Err(error) => Err(error.into()),
    }
}

async fn render_form(
    state: &AppState,
    user: &CurrentUser,
    title: &str,
    action: &str,
    address: FormData,
    error: Option<String>,
) -> Result<Html<String>, AppError> {
    render(FormTemplate {
        nav: Nav::new(user, "addresses"),
        form: FormMeta::new(title, action, "/addresses", "к списку addresses", error),
        chains: db::list_blockchains(&state.pool).await?,
        address_types: &ADDRESS_TYPES,
        statuses: &STATUSES,
        address,
    })
}

fn validate(data: &FormData) -> Option<String> {
    if data.blockchain_key.is_empty() || data.address.is_empty() {
        return Some("Сеть и адрес обязательны".to_string());
    }
    if !ADDRESS_TYPES.contains(&data.address_type.as_str()) {
        return Some("Тип должен быть deposit, withdraw, external или service".to_string());
    }
    if !STATUSES.contains(&data.status.as_str()) {
        return Some("Статус должен быть free, active или archived".to_string());
    }
    if parse_metadata(&data.metadata).is_err() {
        return Some("Metadata должен быть JSON-объектом".to_string());
    }
    if parse_cluster_id(&data.cluster_id).is_err() {
        return Some("Cluster ID должен быть целым числом".to_string());
    }
    None
}

fn parse_metadata(raw: &str) -> Result<Value, ()> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    match serde_json::from_str::<Value>(trimmed) {
        Ok(Value::Object(map)) => Ok(Value::Object(map)),
        _ => Err(()),
    }
}

fn parse_cluster_id(raw: &str) -> Result<Option<i64>, ()> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed.parse::<i64>().map(Some).map_err(|_| ())
}

fn empty_to_none(value: &str) -> Option<&str> {
    if value.is_empty() { None } else { Some(value) }
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn last_page(total: i64) -> i64 {
    if total <= 0 {
        1
    } else {
        (total + PAGE_SIZE - 1) / PAGE_SIZE
    }
}

fn normalize_page(raw: Option<&str>, total: i64) -> i64 {
    let last = last_page(total);
    let parsed = raw.and_then(|value| value.parse::<i64>().ok()).unwrap_or(1);
    parsed.clamp(1, last)
}

fn addresses_href(
    blockchain_key: Option<&str>,
    address_type: Option<&str>,
    sort: &str,
    dir: &str,
    page: i64,
) -> String {
    let mut parts = Vec::new();
    push_param(&mut parts, "blockchain_key", blockchain_key);
    push_param(&mut parts, "address_type", address_type);
    if sort != DEFAULT_SORT || dir != DEFAULT_DIR {
        push_param(&mut parts, "sort", Some(sort));
        push_param(&mut parts, "dir", Some(dir));
    }
    if page > 1 {
        parts.push(format!("page={page}"));
    }
    finish_href("/addresses", parts)
}

fn addresses_sort_col(
    blockchain_key: Option<&str>,
    address_type: Option<&str>,
    sort: &str,
    dir: &str,
    column: &str,
    default_dir: &str,
) -> SortCol {
    let next = next_dir(sort, dir, column, default_dir);
    SortCol {
        href: addresses_href(blockchain_key, address_type, column, next, 1),
        mark: sort_mark(sort, dir, column),
    }
}

impl From<Address> for AddressView {
    fn from(row: Address) -> Self {
        Self {
            id: row.id,
            blockchain_key: row.blockchain_key,
            address: row.address,
            address_type: row.address_type,
            status: row.status,
            blockchain_processing_enabled: row.blockchain_processing_enabled,
            comment: row.comment.unwrap_or_default(),
        }
    }
}

impl From<Address> for AddressDetailView {
    fn from(row: Address) -> Self {
        Self {
            id: row.id,
            blockchain_key: row.blockchain_key,
            address: row.address,
            address_type: row.address_type,
            status: row.status,
            blockchain_processing_enabled: row.blockchain_processing_enabled,
            comment: row.comment.unwrap_or_default(),
            cluster_id: row
                .cluster_id
                .map(|value| value.to_string())
                .unwrap_or_default(),
            metadata: serde_json::to_string_pretty(&row.metadata)
                .unwrap_or_else(|_| row.metadata.to_string()),
        }
    }
}

impl From<TransferRow> for AddressTransferView {
    fn from(row: TransferRow) -> Self {
        Self {
            blockchain_key: row.blockchain_key,
            txid: row.txid,
            from_address_id: row.from_address_id,
            to_address_id: row.to_address_id,
            from_address: row.from_address,
            to_address: row.to_address,
            amount: row.amount,
            asset_blockchain_key: row.asset_blockchain_key,
            confirmation_status: row.confirmation_status,
        }
    }
}

impl FormData {
    fn empty() -> Self {
        Self {
            blockchain_key: String::new(),
            address: String::new(),
            address_type: "deposit".to_string(),
            status: "active".to_string(),
            blockchain_processing_enabled: false,
            comment: String::new(),
            cluster_id: String::new(),
            metadata: "{}".to_string(),
        }
    }

    fn from_row(row: &Address) -> Self {
        Self {
            blockchain_key: row.blockchain_key.clone(),
            address: row.address.clone(),
            address_type: row.address_type.clone(),
            status: row.status.clone(),
            blockchain_processing_enabled: row.blockchain_processing_enabled,
            comment: row.comment.clone().unwrap_or_default(),
            cluster_id: row
                .cluster_id
                .map(|value| value.to_string())
                .unwrap_or_default(),
            metadata: row.metadata.to_string(),
        }
    }

    fn from_body(body: &FormBody) -> Self {
        Self {
            blockchain_key: body.blockchain_key.trim().to_string(),
            address: body.address.trim().to_string(),
            address_type: body.address_type.trim().to_string(),
            status: body.status.trim().to_string(),
            blockchain_processing_enabled: checked(&body.blockchain_processing_enabled),
            comment: body.comment.trim().to_string(),
            cluster_id: body.cluster_id.trim().to_string(),
            metadata: body.metadata.trim().to_string(),
        }
    }
}
