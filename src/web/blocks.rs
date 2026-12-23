use askama::Template;
use axum::extract::{Path, Query, State};
use axum::response::Html;
use axum::routing::get;
use axum::Router;
use serde::Deserialize;

use digy_dep::db::{self, Block, BlockDetail, Blockchain};
use crate::policy::{Action, Nav};

use super::{found, render, require, AppError, AppState, AuthUser};

const PAGE_SIZE: i64 = 50;
const STATUSES: [&str; 3] = ["pending", "confirmed", "orphaned"];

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
}

#[derive(Template)]
#[template(path = "blocks.html")]
struct BlocksTemplate {
    nav: Nav,
    chains: Vec<Blockchain>,
    statuses: &'static [&'static str],
    chain: String,
    status: String,
    found_count: i64,
    page: i64,
    prev_href: Option<String>,
    next_href: Option<String>,
    blocks: Vec<BlockView>,
}

#[derive(Template)]
#[template(path = "block.html")]
struct BlockTemplate {
    nav: Nav,
    block: BlockDetailView,
}

struct BlockView {
    blockchain_key: String,
    number: i64,
    block_hash: String,
    issued_at: String,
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
    let found_count = db::count_blocks(&state.pool, chain.as_deref(), status.as_deref()).await?;
    let page = normalize_page(query.page.as_deref(), found_count);
    let offset = (page - 1) * PAGE_SIZE;
    let blocks = db::list_blocks_page(
        &state.pool,
        chain.as_deref(),
        status.as_deref(),
        PAGE_SIZE,
        offset,
    )
    .await?
    .into_iter()
    .map(BlockView::from)
    .collect();

    let last = last_page(found_count);
    let prev_href = (page > 1).then(|| blocks_href(chain.as_deref(), status.as_deref(), page - 1));
    let next_href = (page < last).then(|| blocks_href(chain.as_deref(), status.as_deref(), page + 1));

    render(BlocksTemplate {
        nav: Nav::new(&user, "blocks"),
        chains: db::list_blockchains(&state.pool).await?,
        statuses: &STATUSES,
        chain: chain.unwrap_or_default(),
        status: status.unwrap_or_default(),
        found_count,
        page,
        prev_href,
        next_href,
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
    render(BlockTemplate {
        nav: Nav::new(&user, "blocks"),
        block: BlockDetailView::from(block),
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

fn blocks_href(chain: Option<&str>, status: Option<&str>, page: i64) -> String {
    let mut parts = Vec::new();
    if let Some(chain) = chain {
        parts.push(format!("chain={chain}"));
    }
    if let Some(status) = status {
        parts.push(format!("status={status}"));
    }
    if page > 1 {
        parts.push(format!("page={page}"));
    }
    if parts.is_empty() {
        "/blocks".to_string()
    } else {
        format!("/blocks?{}", parts.join("&"))
    }
}

impl From<Block> for BlockView {
    fn from(block: Block) -> Self {
        Self {
            blockchain_key: block.blockchain_key,
            number: block.number,
            block_hash: block.block_hash,
            issued_at: block.issued_at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            confirmation_status: block.confirmation_status,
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
