use std::sync::Arc;

use anyhow::{Context, Result, bail};
use sqlx::PgPool;
use tokio::task::JoinSet;

use crate::chain::ChainClient;
use crate::db::{self, Blockchain};

use super::logic::{contiguous_height, next_missing_heights, pending_window};
use super::BATCH_SIZE;

pub struct CycleOutcome {
    pub processed_height: i64,
    pub node_height: i64,
    pub caught_up: bool,
}

pub async fn run_cycle<C>(
    pool: &PgPool,
    blockchain_key: &str,
    client: Arc<C>,
) -> Result<CycleOutcome>
where
    C: ChainClient + Send + Sync + 'static,
{
    let chain = db::get_blockchain(pool, blockchain_key)
        .await?
        .context("сеть не найдена")?;
    let tip = client.latest_block().await?;
    let node_height = tip.number;
    let mut processed_height = chain.processed_height;

    if processed_height == 0 {
        let stored = db::list_block_numbers_from(pool, &chain.key, 0).await?;
        if stored.is_empty() {
            db::upsert_pending_block(pool, &chain.key, &tip).await?;
            confirm_and_store(pool, &chain, node_height, node_height).await?;
            return Ok(CycleOutcome {
                processed_height: node_height,
                node_height,
                caught_up: true,
            });
        }

        let start = *stored.iter().next().expect("stored tip");
        processed_height = contiguous_height(start.saturating_sub(1), &stored);
        confirm_and_store(pool, &chain, processed_height, node_height).await?;
    }

    let (from, to) = pending_window(node_height, chain.min_confirmations);
    let pending = db::list_pending_blocks_in_window(pool, &chain.key, from, to).await?;
    let pending_numbers: Vec<i64> = pending.into_iter().map(|block| block.number).collect();
    let pending_failed = fetch_and_store(pool, &chain.key, client.clone(), pending_numbers).await?;

    let existing = db::list_block_numbers_from(pool, &chain.key, processed_height + 1).await?;
    let missing = next_missing_heights(processed_height, node_height, &existing, BATCH_SIZE);
    let batch_failed = fetch_and_store(pool, &chain.key, client.clone(), missing).await?;

    let stored = db::list_block_numbers_from(pool, &chain.key, processed_height + 1).await?;
    processed_height = contiguous_height(processed_height, &stored);
    confirm_and_store(pool, &chain, processed_height, node_height).await?;

    if pending_failed || batch_failed {
        bail!("не удалось прочитать часть блоков сети {}", chain.key);
    }

    Ok(CycleOutcome {
        processed_height,
        node_height,
        caught_up: processed_height >= node_height,
    })
}

async fn fetch_and_store<C>(
    pool: &PgPool,
    blockchain_key: &str,
    client: Arc<C>,
    numbers: Vec<i64>,
) -> Result<bool>
where
    C: ChainClient + Send + Sync + 'static,
{
    let mut joins = JoinSet::new();
    for number in numbers {
        let client = client.clone();
        joins.spawn(async move { (number, client.block_by_number(number).await) });
    }

    let mut failed = false;
    while let Some(joined) = joins.join_next().await {
        match joined {
            Ok((_, Ok(header))) => {
                db::upsert_pending_block(pool, blockchain_key, &header).await?;
            }
            Ok((number, Err(error))) => {
                failed = true;
                eprintln!("{blockchain_key}: не удалось прочитать блок {number}: {error:#}");
            }
            Err(error) => {
                failed = true;
                eprintln!("{blockchain_key}: задача чтения блока оборвалась: {error}");
            }
        }
    }
    Ok(failed)
}

async fn confirm_and_store(
    pool: &PgPool,
    chain: &Blockchain,
    processed_height: i64,
    node_height: i64,
) -> Result<()> {
    let confirm_upto = node_height - i64::from(chain.min_confirmations);
    if confirm_upto >= 0 {
        db::confirm_blocks_up_to(pool, &chain.key, confirm_upto).await?;
    }
    let confirmed_height = db::max_confirmed_height(pool, &chain.key).await?;
    db::update_chain_heights(
        pool,
        &chain.key,
        processed_height,
        confirmed_height,
        node_height,
    )
    .await
}
