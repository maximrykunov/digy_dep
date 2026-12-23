use askama::Template;
use axum::extract::{Path, State};
use axum::response::Html;
use axum::routing::get;
use axum::Router;

use digy_dep::db::{self, Block, Blockchain};
use crate::policy::{Action, Nav};

use super::{found, render, require, AppError, AppState, AuthUser};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/blocks", get(index))
        .route("/blockchains/{key}/blocks", get(for_chain))
}

#[derive(Template)]
#[template(path = "blocks.html")]
struct BlocksTemplate {
    nav: Nav,
    title: String,
    chain: Option<Blockchain>,
    blocks: Vec<BlockView>,
}

struct BlockView {
    blockchain_key: String,
    number: i64,
    block_hash: String,
    issued_at: String,
    confirmation_status: String,
}

async fn index(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewBlocks)?;
    let blocks = db::list_all_recent_blocks(&state.pool, 50)
        .await?
        .into_iter()
        .map(BlockView::from)
        .collect();
    render(BlocksTemplate {
        nav: Nav::new(&user, "blocks"),
        title: "Последние блоки".to_string(),
        chain: None,
        blocks,
    })
}

async fn for_chain(
    State(state): State<AppState>,
    Path(key): Path<String>,
    AuthUser(user): AuthUser,
) -> Result<Html<String>, AppError> {
    require(&user, Action::ViewBlocks)?;
    let chain = found(db::get_blockchain(&state.pool, &key).await).await?;
    let blocks = db::list_recent_blocks(&state.pool, &key, 50)
        .await?
        .into_iter()
        .map(BlockView::from)
        .collect();
    render(BlocksTemplate {
        nav: Nav::new(&user, "blocks"),
        title: format!("Последние блоки: {}", chain.name),
        chain: Some(chain),
        blocks,
    })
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
