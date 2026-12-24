use askama::Template;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::response::Html;
use axum::routing::get;
use serde::Deserialize;

use crate::policy::{Action, Nav};
use digy_dep::db::{self, Block, BlockDetail, Blockchain, TransactionRow, TransferRow};
use digy_dep::shorten_middle;

use super::sort::{
    SortCol, finish_href, next_dir, normalize_dir, normalize_sort, push_param, sort_mark,
};
use super::{AppError, AppState, AuthUser, found, render, require};

const PAGE_SIZE: i64 = 50;
const STATUSES: [&str; 3] = ["pending", "confirmed", "orphaned"];
const SORTS: [&str; 5] = ["chain", "number", "hash", "time", "status"];
const DEFAULT_SORT: &str = "time";
const DEFAULT_DIR: &str = "desc";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/blocks", get(index))
        .route("/blocks/{chain}/{number}", get(show))
}

#[derive(Debug, Deserialize, Default)]
struct BlocksQuery {
    chain: Option<String>,
    status: Option<String>,
    page: Option<String>,
    sort: Option<String>,
    dir: Option<String>,
}

#[derive(Template)]
#[template(path = "blocks.html")]
struct BlocksTemplate {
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
    sort_number: SortCol,
    sort_hash: SortCol,
    sort_time: SortCol,
    sort_status: SortCol,
    blocks: Vec<BlockView>,
}

#[derive(Template)]
#[template(path = "block.html")]
struct BlockTemplate {
    nav: Nav,
    block: BlockDetailView,
    transactions: Vec<BlockTxView>,
}

struct BlockView {
    blockchain_key: String,
    number: i64,
    block_hash: String,
    block_hash_short: String,
    issued_at: String,
    confirmation_status: String,
    ledger_counts: String,
}

struct BlockTxView {
    blockchain_key: String,
    txid: String,
    issued_at: String,
    confirmation_status: String,
    execution_status: String,
    transfers: Vec<BlockTransferView>,
}

struct BlockTransferView {
    from_address_id: i64,
    to_address_id: i64,
    from_address: String,
    to_address: String,
    amount: String,
    asset_blockchain_key: String,
    confirmation_status: String,
}

struct BlockDetailView {
    blockchain_key: String,
    number: i64,
    block_hash: String,
    issued_at: String,
    confirmation_status: String,
    parent_hash: String,
    timestamp: String,
}

async fn index(
    State(state): State<AppState>,
    Query(query): Query<BlocksQuery>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewBlocks)?;

    let chain = nonempty(query.chain);
    let status = nonempty(query.status);
    let sort = normalize_sort(query.sort.as_deref(), &SORTS, DEFAULT_SORT);
    let dir = normalize_dir(query.dir.as_deref(), DEFAULT_DIR);
    let found_count = db::count_blocks(&state.pool, chain.as_deref(), status.as_deref()).await?;
    let page = normalize_page(query.page.as_deref(), found_count);
    let offset = (page - 1) * PAGE_SIZE;
    let blocks = db::list_blocks_page(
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
    .map(BlockView::from)
    .collect();

    let last = last_page(found_count);
    let prev_href =
        (page > 1).then(|| blocks_href(chain.as_deref(), status.as_deref(), &sort, &dir, page - 1));
    let next_href = (page < last)
        .then(|| blocks_href(chain.as_deref(), status.as_deref(), &sort, &dir, page + 1));

    render(BlocksTemplate {
        nav: Nav::new(&user, "blocks"),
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
        sort_chain: blocks_sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "chain",
            "asc",
        ),
        sort_number: blocks_sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "number",
            "desc",
        ),
        sort_hash: blocks_sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "hash",
            "asc",
        ),
        sort_time: blocks_sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "time",
            "desc",
        ),
        sort_status: blocks_sort_col(
            chain.as_deref(),
            status.as_deref(),
            &sort,
            &dir,
            "status",
            "asc",
        ),
        blocks,
    })
}

async fn show(
    State(state): State<AppState>,
    Path((chain, number)): Path<(String, i64)>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewBlocks)?;
    let block = found(db::get_block(&state.pool, &chain, number).await).await?;
    let transactions = db::list_block_transactions(&state.pool, &chain, number).await?;
    let transfers = db::list_block_transfers(&state.pool, &chain, number).await?;
    render(BlockTemplate {
        nav: Nav::new(&user, "blocks"),
        block: BlockDetailView::from(block),
        transactions: nest_block_transactions(transactions, transfers),
    })
}

fn nest_block_transactions(
    transactions: Vec<TransactionRow>,
    transfers: Vec<TransferRow>,
) -> Vec<BlockTxView> {
    transactions
        .into_iter()
        .map(|tx| {
            let nested = transfers
                .iter()
                .filter(|transfer| transfer.txid == tx.txid)
                .map(|transfer| BlockTransferView {
                    from_address_id: transfer.from_address_id,
                    to_address_id: transfer.to_address_id,
                    from_address: transfer.from_address.clone(),
                    to_address: transfer.to_address.clone(),
                    amount: transfer.amount.clone(),
                    asset_blockchain_key: transfer.asset_blockchain_key.clone(),
                    confirmation_status: transfer.confirmation_status.clone(),
                })
                .collect();
            BlockTxView {
                blockchain_key: tx.blockchain_key,
                txid: tx.txid,
                issued_at: tx.issued_at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                confirmation_status: tx.confirmation_status,
                execution_status: tx.execution_status.unwrap_or_default(),
                transfers: nested,
            }
        })
        .collect()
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

fn blocks_href(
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
    finish_href("/blocks", parts)
}

fn blocks_sort_col(
    chain: Option<&str>,
    status: Option<&str>,
    sort: &str,
    dir: &str,
    column: &str,
    default_dir: &str,
) -> SortCol {
    let next = next_dir(sort, dir, column, default_dir);
    SortCol {
        href: blocks_href(chain, status, column, next, 1),
        mark: sort_mark(sort, dir, column),
    }
}

impl From<Block> for BlockView {
    fn from(block: Block) -> Self {
        Self {
            blockchain_key: block.blockchain_key,
            number: block.number,
            block_hash_short: shorten_middle(&block.block_hash, 20),
            block_hash: block.block_hash,
            issued_at: block.issued_at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            confirmation_status: block.confirmation_status,
            ledger_counts: format!("{} | {}", block.transaction_count, block.transfer_count),
        }
    }
}

impl From<BlockDetail> for BlockDetailView {
    fn from(block: BlockDetail) -> Self {
        let parent_hash = block
            .metadata
            .get("parent_hash")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();
        let timestamp = block
            .metadata
            .get("timestamp")
            .map(|value| value.to_string())
            .unwrap_or_default();
        Self {
            blockchain_key: block.blockchain_key,
            number: block.number,
            block_hash: block.block_hash,
            issued_at: block.issued_at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            confirmation_status: block.confirmation_status,
            parent_hash,
            timestamp,
        }
    }
}
