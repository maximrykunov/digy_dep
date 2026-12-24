use askama::Template;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::response::Html;
use axum::routing::get;
use serde::Deserialize;

use crate::policy::{Action, Nav};
use digy_dep::db::{self, Blockchain, TransactionDetail, TransactionRow, TransferRow};

use super::sort::{
    SortCol, finish_href, next_dir, normalize_dir, normalize_sort, push_param, sort_mark,
};
use super::{AppError, AppState, AuthUser, found, render, require};

const PAGE_SIZE: i64 = 50;
const STATUSES: [&str; 3] = ["pending", "confirmed", "orphaned"];
const SORTS: [&str; 6] = ["chain", "txid", "block", "time", "status", "execution"];
const DEFAULT_SORT: &str = "time";
const DEFAULT_DIR: &str = "desc";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/transactions", get(index))
        .route("/transactions/{chain}/{txid}", get(show))
}

#[derive(Debug, Deserialize, Default)]
struct TransactionsQuery {
    chain: Option<String>,
    status: Option<String>,
    page: Option<String>,
    sort: Option<String>,
    dir: Option<String>,
}

#[derive(Template)]
#[template(path = "transactions.html")]
struct TransactionsTemplate {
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
    sort_block: SortCol,
    sort_time: SortCol,
    sort_status: SortCol,
    sort_execution: SortCol,
    transactions: Vec<TransactionView>,
}

struct TransactionView {
    blockchain_key: String,
    txid: String,
    block_number: String,
    issued_at: String,
    confirmation_status: String,
    execution_status: String,
}

#[derive(Template)]
#[template(path = "transaction.html")]
struct TransactionTemplate {
    nav: Nav,
    tx: TransactionDetailView,
    transfers: Vec<TransactionTransferView>,
}

struct TransactionDetailView {
    blockchain_key: String,
    txid: String,
    block_number: String,
    issued_at: String,
    confirmation_status: String,
    execution_status: String,
    fee_amount: String,
    fee_asset_blockchain_key: String,
    raw_data: String,
}

struct TransactionTransferView {
    from_address_id: i64,
    to_address_id: i64,
    from_address: String,
    to_address: String,
    amount: String,
    asset_blockchain_key: String,
    confirmation_status: String,
}

async fn index(
    State(state): State<AppState>,
    Query(query): Query<TransactionsQuery>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewTransactions)?;

    let chain = nonempty(query.chain);
    let status = nonempty(query.status);
    let sort = normalize_sort(query.sort.as_deref(), &SORTS, DEFAULT_SORT);
    let dir = normalize_dir(query.dir.as_deref(), DEFAULT_DIR);
    let found_count =
        db::count_transactions(&state.pool, chain.as_deref(), status.as_deref()).await?;
    let page = normalize_page(query.page.as_deref(), found_count);
    let offset = (page - 1) * PAGE_SIZE;
    let transactions = db::list_transactions_page(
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
    .map(TransactionView::from)
    .collect();

    let last = last_page(found_count);
    let prev_href = (page > 1).then(|| {
        list_href(
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            page - 1,
        )
    });
    let next_href = (page < last).then(|| {
        list_href(
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            page + 1,
        )
    });

    render(TransactionsTemplate {
        nav: Nav::new(&user, "transactions"),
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
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "chain",
            "asc",
        ),
        sort_txid: sort_col(
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "txid",
            "asc",
        ),
        sort_block: sort_col(
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "block",
            "desc",
        ),
        sort_time: sort_col(
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "time",
            "desc",
        ),
        sort_status: sort_col(
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "status",
            "asc",
        ),
        sort_execution: sort_col(
            "/transactions",
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "execution",
            "asc",
        ),
        transactions,
    })
}

async fn show(
    State(state): State<AppState>,
    Path((chain, txid)): Path<(String, String)>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewTransactions)?;
    let tx = found(db::get_transaction(&state.pool, &chain, &txid).await).await?;
    let transfers = db::list_transaction_transfers(&state.pool, tx.id).await?;
    render(TransactionTemplate {
        nav: Nav::new(&user, "transactions"),
        tx: TransactionDetailView::from(tx),
        transfers: transfers
            .into_iter()
            .map(TransactionTransferView::from)
            .collect(),
    })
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

fn list_href(
    path: &str,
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
    finish_href(path, parts)
}

fn sort_col(
    path: &str,
    chain: Option<&str>,
    status: Option<&str>,
    sort: &str,
    dir: &str,
    column: &str,
    default_dir: &str,
) -> SortCol {
    let next = next_dir(sort, dir, column, default_dir);
    SortCol {
        href: list_href(path, chain, status, column, next, 1),
        mark: sort_mark(sort, dir, column),
    }
}

impl From<TransactionRow> for TransactionView {
    fn from(row: TransactionRow) -> Self {
        Self {
            blockchain_key: row.blockchain_key,
            txid: row.txid,
            block_number: row
                .block_number
                .map(|number| number.to_string())
                .unwrap_or_default(),
            issued_at: row.issued_at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            confirmation_status: row.confirmation_status,
            execution_status: row.execution_status.unwrap_or_default(),
        }
    }
}

impl From<TransactionDetail> for TransactionDetailView {
    fn from(row: TransactionDetail) -> Self {
        Self {
            blockchain_key: row.blockchain_key,
            txid: row.txid,
            block_number: row
                .block_number
                .map(|number| number.to_string())
                .unwrap_or_default(),
            issued_at: row.issued_at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            confirmation_status: row.confirmation_status,
            execution_status: row.execution_status.unwrap_or_default(),
            fee_amount: row.fee_amount.unwrap_or_default(),
            fee_asset_blockchain_key: row.fee_asset_blockchain_key.unwrap_or_default(),
            raw_data: serde_json::to_string_pretty(&row.raw_data)
                .unwrap_or_else(|_| row.raw_data.to_string()),
        }
    }
}

impl From<TransferRow> for TransactionTransferView {
    fn from(row: TransferRow) -> Self {
        Self {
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
