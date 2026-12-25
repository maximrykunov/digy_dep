use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use super::order::{blocks_order, transactions_order, transfers_order};

#[derive(Debug, Clone, FromRow)]
pub struct Block {
    pub blockchain_key: String,
    pub number: i64,
    pub block_hash: String,
    pub issued_at: DateTime<Utc>,
    pub confirmation_status: String,
    pub transactions_scanned: bool,
}

#[derive(Debug, Clone, FromRow)]
pub struct BlockPage {
    pub blockchain_key: String,
    pub number: i64,
    pub block_hash: String,
    pub issued_at: DateTime<Utc>,
    pub confirmation_status: String,
    pub transaction_count: i64,
    pub transfer_count: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct BlockDetail {
    pub blockchain_key: String,
    pub number: i64,
    pub block_hash: String,
    pub issued_at: DateTime<Utc>,
    pub confirmation_status: String,
    pub metadata: serde_json::Value,
}

pub async fn list_recent_blocks(
    pool: &PgPool,
    blockchain_key: &str,
    limit: i64,
) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status, transactions_scanned
         FROM blocks
         WHERE blockchain_key = $1
           AND confirmation_status <> 'orphaned'
         ORDER BY number DESC
         LIMIT $2",
    )
    .bind(blockchain_key)
    .bind(limit)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать блоки")
}

pub async fn list_all_recent_blocks(pool: &PgPool, limit: i64) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status, transactions_scanned
         FROM blocks
         WHERE confirmation_status <> 'orphaned'
         ORDER BY issued_at DESC, number DESC
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать блоки")
}

pub async fn count_blocks(pool: &PgPool, chain: Option<&str>, status: Option<&str>) -> Result<i64> {
    sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)
         FROM blocks
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND (
                ($2::text IS NULL AND confirmation_status <> 'orphaned')
                OR confirmation_status = $2
           )",
    )
    .bind(chain)
    .bind(status)
    .fetch_one(pool)
    .await
    .context("не удалось посчитать блоки")
}

pub async fn list_blocks_page(
    pool: &PgPool,
    chain: Option<&str>,
    status: Option<&str>,
    sort: Option<&str>,
    dir: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<BlockPage>> {
    let order = blocks_order(sort, dir);
    sqlx::query_as::<_, BlockPage>(&format!(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status,
                (SELECT COUNT(*) FROM transactions tx WHERE tx.block_id = blocks.id)
                    AS transaction_count,
                (SELECT COUNT(*) FROM transfers t
                   JOIN transactions tx ON tx.id = t.transaction_id
                  WHERE tx.block_id = blocks.id)
                    AS transfer_count
         FROM blocks
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND (
                ($2::text IS NULL AND confirmation_status <> 'orphaned')
                OR confirmation_status = $2
           )
         ORDER BY {order}
         LIMIT $3 OFFSET $4"
    ))
    .bind(chain)
    .bind(status)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать страницу блоков")
}

#[derive(Debug, Clone, FromRow)]
pub struct TransactionRow {
    pub id: i64,
    pub blockchain_key: String,
    pub txid: String,
    pub block_number: Option<i64>,
    pub issued_at: DateTime<Utc>,
    pub confirmation_status: String,
    pub execution_status: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct TransactionDetail {
    pub id: i64,
    pub blockchain_key: String,
    pub txid: String,
    pub block_number: Option<i64>,
    pub issued_at: DateTime<Utc>,
    pub confirmation_status: String,
    pub execution_status: Option<String>,
    pub fee_amount: Option<String>,
    pub fee_asset_blockchain_key: Option<String>,
    pub raw_data: serde_json::Value,
}

#[derive(Debug, Clone, FromRow)]
pub struct TransferRow {
    pub id: i64,
    pub blockchain_key: String,
    pub txid: String,
    pub from_address_id: i64,
    pub to_address_id: i64,
    pub from_address: String,
    pub to_address: String,
    pub amount: String,
    pub asset_blockchain_key: String,
    pub confirmation_status: String,
}

pub async fn count_transactions(
    pool: &PgPool,
    chain: Option<&str>,
    status: Option<&str>,
) -> Result<i64> {
    sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)
         FROM transactions
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND (
                ($2::text IS NULL AND confirmation_status <> 'orphaned')
                OR confirmation_status = $2
           )",
    )
    .bind(chain)
    .bind(status)
    .fetch_one(pool)
    .await
    .context("не удалось посчитать транзакции")
}

pub async fn list_transactions_page(
    pool: &PgPool,
    chain: Option<&str>,
    status: Option<&str>,
    sort: Option<&str>,
    dir: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<TransactionRow>> {
    let order = transactions_order(sort, dir);
    sqlx::query_as::<_, TransactionRow>(&format!(
        "SELECT id, blockchain_key, txid, block_number, issued_at,
                confirmation_status, execution_status
         FROM transactions
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND (
                ($2::text IS NULL AND confirmation_status <> 'orphaned')
                OR confirmation_status = $2
           )
         ORDER BY {order}
         LIMIT $3 OFFSET $4"
    ))
    .bind(chain)
    .bind(status)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать страницу транзакций")
}

pub async fn count_transfers(
    pool: &PgPool,
    chain: Option<&str>,
    status: Option<&str>,
) -> Result<i64> {
    sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)
         FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         WHERE ($1::text IS NULL OR tx.blockchain_key = $1)
           AND (
                ($2::text IS NULL AND t.confirmation_status <> 'orphaned')
                OR t.confirmation_status = $2
           )",
    )
    .bind(chain)
    .bind(status)
    .fetch_one(pool)
    .await
    .context("не удалось посчитать переводы")
}

pub async fn list_transfers_page(
    pool: &PgPool,
    chain: Option<&str>,
    status: Option<&str>,
    sort: Option<&str>,
    dir: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<TransferRow>> {
    let order = transfers_order(sort, dir);
    sqlx::query_as::<_, TransferRow>(&format!(
        "SELECT t.id, tx.blockchain_key, tx.txid,
                t.from_address_id, t.to_address_id,
                fa.address AS from_address, ta.address AS to_address,
                t.amount::text AS amount, t.asset_blockchain_key, t.confirmation_status
         FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         JOIN addresses fa ON fa.id = t.from_address_id
         JOIN addresses ta ON ta.id = t.to_address_id
         WHERE ($1::text IS NULL OR tx.blockchain_key = $1)
           AND (
                ($2::text IS NULL AND t.confirmation_status <> 'orphaned')
                OR t.confirmation_status = $2
           )
         ORDER BY {order}
         LIMIT $3 OFFSET $4"
    ))
    .bind(chain)
    .bind(status)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать страницу переводов")
}

pub async fn get_transaction(
    pool: &PgPool,
    blockchain_key: &str,
    txid: &str,
) -> Result<Option<TransactionDetail>> {
    sqlx::query_as::<_, TransactionDetail>(
        "SELECT tx.id, tx.blockchain_key, tx.txid, tx.block_number, tx.issued_at,
                tx.confirmation_status, tx.execution_status,
                tx.fee_amount::text AS fee_amount, tx.fee_asset_blockchain_key,
                tx.raw_data
         FROM transactions tx
         WHERE tx.blockchain_key = $1
           AND tx.txid = $2
         ORDER BY CASE WHEN tx.confirmation_status = 'orphaned' THEN 1 ELSE 0 END, tx.id DESC
         LIMIT 1",
    )
    .bind(blockchain_key)
    .bind(txid)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать транзакцию")
}

pub async fn list_transaction_transfers(
    pool: &PgPool,
    transaction_id: i64,
) -> Result<Vec<TransferRow>> {
    sqlx::query_as::<_, TransferRow>(
        "SELECT t.id, tx.blockchain_key, tx.txid,
                t.from_address_id, t.to_address_id,
                fa.address AS from_address, ta.address AS to_address,
                t.amount::text AS amount, t.asset_blockchain_key, t.confirmation_status
         FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         JOIN addresses fa ON fa.id = t.from_address_id
         JOIN addresses ta ON ta.id = t.to_address_id
         WHERE t.transaction_id = $1
         ORDER BY t.id",
    )
    .bind(transaction_id)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать переводы транзакции")
}

pub async fn list_block_transactions(
    pool: &PgPool,
    blockchain_key: &str,
    number: i64,
) -> Result<Vec<TransactionRow>> {
    sqlx::query_as::<_, TransactionRow>(
        "SELECT tx.id, tx.blockchain_key, tx.txid, tx.block_number, tx.issued_at,
                tx.confirmation_status, tx.execution_status
         FROM transactions tx
         JOIN blocks b ON b.id = tx.block_id
         WHERE b.blockchain_key = $1
           AND b.number = $2
           AND b.confirmation_status <> 'orphaned'
         ORDER BY tx.id",
    )
    .bind(blockchain_key)
    .bind(number)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать транзакции блока")
}

pub async fn list_block_transfers(
    pool: &PgPool,
    blockchain_key: &str,
    number: i64,
) -> Result<Vec<TransferRow>> {
    sqlx::query_as::<_, TransferRow>(
        "SELECT t.id, tx.blockchain_key, tx.txid,
                t.from_address_id, t.to_address_id,
                fa.address AS from_address, ta.address AS to_address,
                t.amount::text AS amount, t.asset_blockchain_key, t.confirmation_status
         FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         JOIN blocks b ON b.id = tx.block_id
         JOIN addresses fa ON fa.id = t.from_address_id
         JOIN addresses ta ON ta.id = t.to_address_id
         WHERE b.blockchain_key = $1
           AND b.number = $2
           AND b.confirmation_status <> 'orphaned'
         ORDER BY t.id",
    )
    .bind(blockchain_key)
    .bind(number)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать переводы блока")
}

pub async fn list_address_transfers(
    pool: &PgPool,
    address_id: i64,
    limit: i64,
) -> Result<Vec<TransferRow>> {
    sqlx::query_as::<_, TransferRow>(
        "SELECT t.id, tx.blockchain_key, tx.txid,
                t.from_address_id, t.to_address_id,
                fa.address AS from_address, ta.address AS to_address,
                t.amount::text AS amount, t.asset_blockchain_key, t.confirmation_status
         FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         JOIN addresses fa ON fa.id = t.from_address_id
         JOIN addresses ta ON ta.id = t.to_address_id
         WHERE (t.from_address_id = $1 OR t.to_address_id = $1)
           AND t.confirmation_status <> 'orphaned'
         ORDER BY tx.issued_at DESC, t.id DESC
         LIMIT $2",
    )
    .bind(address_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать переводы адреса")
}

pub async fn get_block(
    pool: &PgPool,
    blockchain_key: &str,
    number: i64,
) -> Result<Option<BlockDetail>> {
    sqlx::query_as::<_, BlockDetail>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status, metadata
         FROM blocks
         WHERE blockchain_key = $1
           AND number = $2
           AND confirmation_status <> 'orphaned'",
    )
    .bind(blockchain_key)
    .bind(number)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать блок")
}
