use std::sync::Arc;

use anyhow::{Context, Result, bail};
use sqlx::PgPool;
use tokio::task::JoinSet;

use crate::chain::{ChainBlockFull, ChainClient};
use crate::db::{self, Blockchain};
use crate::processing;

use super::BATCH_SIZE;
use super::logic::{contiguous_height, next_missing_heights, pending_window};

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
            let full = client.full_block_by_number(tip.number).await?;
            save_full_block(pool, &chain, &full).await?;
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
    let pending_failed = refresh_pending(pool, &chain, client.clone(), pending).await?;

    let existing = db::list_block_numbers_from(pool, &chain.key, processed_height + 1).await?;
    let missing = next_missing_heights(processed_height, node_height, &existing, BATCH_SIZE);
    let batch_failed = fetch_and_store(pool, &chain, client.clone(), missing).await?;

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

async fn refresh_pending<C>(
    pool: &PgPool,
    chain: &Blockchain,
    client: Arc<C>,
    pending: Vec<db::Block>,
) -> Result<bool>
where
    C: ChainClient + Send + Sync + 'static,
{
    let mut failed = false;
    for block in pending {
        match client.block_by_number(block.number).await {
            Ok(header) if header.hash == block.block_hash && block.transactions_scanned => {}
            Ok(header) if header.hash == block.block_hash => {
                match client.full_block_by_number(block.number).await {
                    Ok(full) => save_full_block(pool, chain, &full).await?,
                    Err(error) => {
                        failed = true;
                        eprintln!(
                            "{}: не удалось прочитать блок {}: {error:#}",
                            chain.key, block.number
                        );
                    }
                }
            }
            Ok(_) => match client.full_block_by_number(block.number).await {
                Ok(full) => save_full_block(pool, chain, &full).await?,
                Err(error) => {
                    failed = true;
                    eprintln!(
                        "{}: не удалось прочитать блок {}: {error:#}",
                        chain.key, block.number
                    );
                }
            },
            Err(error) => {
                failed = true;
                eprintln!(
                    "{}: не удалось прочитать блок {}: {error:#}",
                    chain.key, block.number
                );
            }
        }
    }
    Ok(failed)
}

async fn fetch_and_store<C>(
    pool: &PgPool,
    chain: &Blockchain,
    client: Arc<C>,
    numbers: Vec<i64>,
) -> Result<bool>
where
    C: ChainClient + Send + Sync + 'static,
{
    let mut joins = JoinSet::new();
    for number in numbers {
        let client = client.clone();
        joins.spawn(async move { (number, client.full_block_by_number(number).await) });
    }

    let mut failed = false;
    while let Some(joined) = joins.join_next().await {
        match joined {
            Ok((_, Ok(full))) => {
                save_full_block(pool, chain, &full).await?;
            }
            Ok((number, Err(error))) => {
                failed = true;
                eprintln!(
                    "{}: не удалось прочитать блок {number}: {error:#}",
                    chain.key
                );
            }
            Err(error) => {
                failed = true;
                eprintln!("{}: задача чтения блока оборвалась: {error}", chain.key);
            }
        }
    }
    Ok(failed)
}

async fn save_full_block(pool: &PgPool, chain: &Blockchain, full: &ChainBlockFull) -> Result<()> {
    if let Some((block_id, hash, _)) =
        db::current_block_id(pool, &chain.key, full.header.number).await?
    {
        if hash == full.header.hash {
            processing::process_block(pool, chain, block_id, full).await?;
            return Ok(());
        }
    }

    let block_id = db::upsert_pending_block(pool, &chain.key, &full.header).await?;
    processing::process_block(pool, chain, block_id, full).await?;
    Ok(())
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
