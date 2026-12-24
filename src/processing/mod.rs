pub mod addresses;
pub mod save;
pub mod scan;

use anyhow::Result;
use sqlx::PgPool;

use crate::chain::ChainBlockFull;
use crate::db::{self, Blockchain};

pub async fn process_block(
    pool: &PgPool,
    chain: &Blockchain,
    block_id: i64,
    block: &ChainBlockFull,
) -> Result<bool> {
    let watched = db::list_watched_addresses(pool, &chain.key, &chain.adapter).await?;
    let assets = db::list_enabled_scan_assets(pool, &chain.key, &chain.adapter).await?;
    let relevant = scan::scan_block(block, &watched, &assets);
    let has_relevant = !relevant.is_empty();

    if has_relevant {
        let address_ids =
            addresses::resolve_addresses(pool, &chain.key, &chain.adapter, &relevant).await?;
        save::save_relevant(pool, chain, block_id, block, &relevant, &address_ids).await?;
    }

    db::set_block_has_relevant_transactions(pool, block_id, has_relevant).await?;
    Ok(has_relevant)
}
