pub mod addresses;
pub mod save;
pub mod scan;

use anyhow::{Context, Result};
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
    let assets = db::list_enabled_scan_assets(pool, &chain.key)
        .await?
        .into_iter()
        .map(|asset| scan::ScanAsset {
            key: asset.key,
            is_native: asset.is_native,
            token_contract_address: asset
                .token_contract_address
                .map(|address| crate::chain::normalize_address(&chain.adapter, &address)),
            decimals: asset.decimals,
            enabled: asset.enabled,
        })
        .collect::<Vec<_>>();
    let relevant = scan::scan_block(block, &watched, &assets);
    let has_relevant = !relevant.is_empty();

    let mut tx = pool
        .begin()
        .await
        .context("не удалось начать запись разбора блока")?;

    if has_relevant {
        let address_ids =
            addresses::resolve_addresses(&mut tx, &chain.key, &chain.adapter, &relevant).await?;
        save::save_relevant(&mut tx, chain, block_id, block, &relevant, &address_ids).await?;
    }

    db::set_block_has_relevant_transactions(&mut tx, block_id, has_relevant).await?;
    tx.commit()
        .await
        .context("не удалось завершить запись разбора блока")?;
    Ok(has_relevant)
}
