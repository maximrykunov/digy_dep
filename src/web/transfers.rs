use askama::Template;
use axum::Router;
use axum::extract::{Query, State};
use axum::response::Html;
use axum::routing::get;
use serde::Deserialize;

use crate::policy::{Action, Nav};
use digy_dep::db::{self, Blockchain};

use super::list::{PAGE_SIZE, last_page, nonempty, normalize_page, page_offset};
use super::sort::{
    SortCol, finish_href, next_dir, normalize_dir, normalize_sort, push_param, sort_mark,
};
use super::views::TransferView;
use super::{AppError, AppState, AuthUser, render, require};
const STATUSES: [&str; 3] = ["pending", "confirmed", "orphaned"];
const SORTS: [&str; 7] = ["chain", "txid", "from", "to", "amount", "asset", "status"];
const DEFAULT_SORT: &str = "id";
const DEFAULT_DIR: &str = "desc";

pub fn routes() -> Router<AppState> {
    Router::new().route("/transfers", get(index))
}

#[derive(Debug, Deserialize, Default)]
struct TransfersQuery {
    chain: Option<String>,
    status: Option<String>,
    page: Option<String>,
    sort: Option<String>,
    dir: Option<String>,
}

#[derive(Template)]
#[template(path = "transfers.html")]
struct TransfersTemplate {
    nav: Nav,
    chains: Vec<Blockchain>,
    statuses: &'static [&'static str],
    chain: String,
    status: String,
    sort: String,
    dir: String,
    found_count: i64,
    page: i64,
    prev_href: Option<String>,
    next_href: Option<String>,
    sort_chain: SortCol,
    sort_txid: SortCol,
    sort_from: SortCol,
    sort_to: SortCol,
    sort_amount: SortCol,
    sort_asset: SortCol,
    sort_status: SortCol,
    transfers: Vec<TransferView>,
}

async fn index(
    State(state): State<AppState>,
    Query(query): Query<TransfersQuery>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewTransfers)?;

    let chain = nonempty(query.chain);
    let status = nonempty(query.status);
    let sort = normalize_sort(query.sort.as_deref(), &SORTS, DEFAULT_SORT);
    let dir = normalize_dir(query.dir.as_deref(), DEFAULT_DIR);
    let found_count = db::count_transfers(&state.pool, chain.as_deref(), status.as_deref()).await?;
    let page = normalize_page(query.page.as_deref(), found_count);
    let offset = page_offset(page);
    let transfers = db::list_transfers_page(
        &state.pool,
        chain.as_deref(),
        status.as_deref(),
        Some(&sort),
        Some(&dir),
        PAGE_SIZE,
        offset,
    )
    .await?
    .into_iter()
    .map(TransferView::from)
    .collect();

    let last = last_page(found_count);
    let prev_href =
        (page > 1).then(|| list_href(chain.as_deref(), status.as_deref(), &sort, &dir, page - 1));
    let next_href = (page < last)
        .then(|| list_href(chain.as_deref(), status.as_deref(), &sort, &dir, page + 1));

    render(TransfersTemplate {
        nav: Nav::new(&user, "transfers"),
        chains: db::list_blockchains(&state.pool).await?,
        statuses: &STATUSES,
        chain: chain.clone().unwrap_or_default(),
        status: status.clone().unwrap_or_default(),
        sort: sort.clone(),
        dir: dir.clone(),
        found_count,
        page,
        prev_href,
        next_href,
        sort_chain: sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "chain",
            "asc",
        ),
        sort_txid: sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "txid",
            "asc",
        ),
        sort_from: sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "from",
            "asc",
        ),
        sort_to: sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "to",
            "asc",
        ),
        sort_amount: sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "amount",
            "desc",
        ),
        sort_asset: sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "asset",
            "asc",
        ),
        sort_status: sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "status",
            "asc",
        ),
        transfers,
    })
}

fn list_href(
    chain: Option<&str>,
    status: Option<&str>,
    sort: &str,
    dir: &str,
    page: i64,
) -> String {
    let mut parts = Vec::new();
    push_param(&mut parts, "chain", chain);
    push_param(&mut parts, "status", status);
    if sort != DEFAULT_SORT || dir != DEFAULT_DIR {
        push_param(&mut parts, "sort", Some(sort));
        push_param(&mut parts, "dir", Some(dir));
    }
    if page > 1 {
        parts.push(format!("page={page}"));
    }
    finish_href("/transfers", parts)
}

fn sort_col(
    chain: Option<&str>,
    status: Option<&str>,
    sort: &str,
    dir: &str,
    column: &str,
    default_dir: &str,
) -> SortCol {
    let next = next_dir(sort, dir, column, default_dir);
    SortCol {
        href: list_href(chain, status, column, next, 1),
        mark: sort_mark(sort, dir, column),
    }
}

