use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

#[derive(Debug, Clone, FromRow)]
pub struct Blockchain {
    pub key: String,
    pub name: String,
    pub node_url: String,
    pub adapter: String,
    pub enabled: bool,
    pub poll_interval_secs: i32,
    pub min_confirmations: i32,
    pub processed_height: i64,
    pub node_height: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct Block {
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

#[derive(Debug, Clone, FromRow)]
pub struct Asset {
    pub key: String,
    pub name: String,
    pub code: String,
    pub symbol: String,
    pub display_precision: i32,
}

#[derive(Debug, Clone, FromRow)]
pub struct AssetBlockchain {
    pub key: String,
    pub asset_key: String,
    pub symbol: String,
    pub blockchain_key: String,
    pub is_native: bool,
    pub token_contract_address: Option<String>,
    pub token_standard: Option<String>,
    pub decimals: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone, FromRow)]
pub struct Address {
    pub id: i64,
    pub blockchain_key: String,
    pub address: String,
    pub address_type: String,
    pub status: String,
    pub blockchain_processing_enabled: bool,
    pub comment: Option<String>,
    pub metadata: serde_json::Value,
    pub cluster_id: Option<i64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct AdminUser {
    pub id: i64,
    pub email: String,
    pub username: String,
    pub role: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, FromRow)]
pub struct AdminUserAuth {
    pub id: i64,
    pub username: String,
    pub role: String,
    pub enabled: bool,
    pub password_hash: String,
}

pub async fn list_blockchains(pool: &PgPool) -> Result<Vec<Blockchain>> {
    sqlx::query_as::<_, Blockchain>(
        "SELECT key, name, node_url, adapter, enabled, poll_interval_secs, min_confirmations, processed_height, node_height
         FROM blockchains
         ORDER BY key",
    )
    .fetch_all(pool)
    .await
    .context("не удалось прочитать список сетей")
}

pub async fn get_blockchain(pool: &PgPool, key: &str) -> Result<Option<Blockchain>> {
    sqlx::query_as::<_, Blockchain>(
        "SELECT key, name, node_url, adapter, enabled, poll_interval_secs, min_confirmations, processed_height, node_height
         FROM blockchains
         WHERE key = $1",
    )
    .bind(key)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать сеть")
}

pub async fn set_blockchain_enabled(pool: &PgPool, key: &str, enabled: bool) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE blockchains
         SET enabled = $2, updated_at = now()
         WHERE key = $1",
    )
    .bind(key)
    .bind(enabled)
    .execute(pool)
    .await
    .context("не удалось обновить статус сети")?;

    Ok(result.rows_affected() > 0)
}

pub async fn create_blockchain(
    pool: &PgPool,
    key: &str,
    name: &str,
    adapter: &str,
    node_url: &str,
    poll_interval_secs: i32,
    min_confirmations: i32,
    enabled: bool,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, poll_interval_secs, min_confirmations, enabled, options
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, jsonb_build_object('poll_interval_secs', $5::int))",
    )
    .bind(key)
    .bind(name)
    .bind(node_url)
    .bind(adapter)
    .bind(poll_interval_secs)
    .bind(min_confirmations)
    .bind(enabled)
    .execute(pool)
    .await
    .context("не удалось создать сеть")?;
    Ok(())
}

pub async fn update_blockchain(
    pool: &PgPool,
    key: &str,
    name: &str,
    adapter: &str,
    node_url: &str,
    poll_interval_secs: i32,
    min_confirmations: i32,
    enabled: bool,
) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE blockchains
         SET name = $2,
             adapter = $3,
             node_url = $4,
             poll_interval_secs = $5,
             min_confirmations = $6,
             enabled = $7,
             options = jsonb_set(options, '{poll_interval_secs}', to_jsonb($5::int), true),
             updated_at = now()
         WHERE key = $1",
    )
    .bind(key)
    .bind(name)
    .bind(adapter)
    .bind(node_url)
    .bind(poll_interval_secs)
    .bind(min_confirmations)
    .bind(enabled)
    .execute(pool)
    .await
    .context("не удалось сохранить сеть")?;

    Ok(result.rows_affected() > 0)
}

pub async fn list_recent_blocks(
    pool: &PgPool,
    blockchain_key: &str,
    limit: i64,
) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status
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

pub async fn list_assets(pool: &PgPool) -> Result<Vec<Asset>> {
    sqlx::query_as::<_, Asset>(
        "SELECT key, name, code, symbol, display_precision
         FROM assets
         ORDER BY key",
    )
    .fetch_all(pool)
    .await
    .context("не удалось прочитать активы")
}

pub async fn get_asset(pool: &PgPool, key: &str) -> Result<Option<Asset>> {
    sqlx::query_as::<_, Asset>(
        "SELECT key, name, code, symbol, display_precision
         FROM assets
         WHERE key = $1",
    )
    .bind(key)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать актив")
}

pub async fn create_asset(
    pool: &PgPool,
    key: &str,
    name: &str,
    code: &str,
    symbol: &str,
    display_precision: i32,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO assets (key, name, code, symbol, display_precision)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(key)
    .bind(name)
    .bind(code)
    .bind(symbol)
    .bind(display_precision)
    .execute(pool)
    .await
    .context("не удалось создать актив")?;
    Ok(())
}

pub async fn update_asset(
    pool: &PgPool,
    key: &str,
    name: &str,
    code: &str,
    symbol: &str,
    display_precision: i32,
) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE assets
         SET name = $2, code = $3, symbol = $4, display_precision = $5, updated_at = now()
         WHERE key = $1",
    )
    .bind(key)
    .bind(name)
    .bind(code)
    .bind(symbol)
    .bind(display_precision)
    .execute(pool)
    .await
    .context("не удалось сохранить актив")?;

    Ok(result.rows_affected() > 0)
}

pub async fn list_asset_blockchains(pool: &PgPool) -> Result<Vec<AssetBlockchain>> {
    sqlx::query_as::<_, AssetBlockchain>(
        "SELECT ab.key, ab.asset_key, a.symbol, ab.blockchain_key, ab.is_native,
                ab.token_contract_address, ab.token_standard, ab.decimals, ab.enabled
         FROM asset_blockchains ab
         JOIN assets a ON a.key = ab.asset_key
         ORDER BY ab.blockchain_key, ab.is_native DESC, a.symbol",
    )
    .fetch_all(pool)
    .await
    .context("не удалось прочитать активы сетей")
}

pub async fn get_asset_blockchain(pool: &PgPool, key: &str) -> Result<Option<AssetBlockchain>> {
    sqlx::query_as::<_, AssetBlockchain>(
        "SELECT ab.key, ab.asset_key, a.symbol, ab.blockchain_key, ab.is_native,
                ab.token_contract_address, ab.token_standard, ab.decimals, ab.enabled
         FROM asset_blockchains ab
         JOIN assets a ON a.key = ab.asset_key
         WHERE ab.key = $1",
    )
    .bind(key)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать актив сети")
}

pub async fn create_asset_blockchain(
    pool: &PgPool,
    key: &str,
    asset_key: &str,
    blockchain_key: &str,
    is_native: bool,
    token_contract_address: Option<&str>,
    token_standard: Option<&str>,
    decimals: i32,
    enabled: bool,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO asset_blockchains (
             key, asset_key, blockchain_key, is_native, token_contract_address, token_standard, decimals, enabled
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(key)
    .bind(asset_key)
    .bind(blockchain_key)
    .bind(is_native)
    .bind(token_contract_address)
    .bind(token_standard)
    .bind(decimals)
    .bind(enabled)
    .execute(pool)
    .await
    .context("не удалось создать актив сети")?;
    Ok(())
}

pub async fn update_asset_blockchain(
    pool: &PgPool,
    key: &str,
    asset_key: &str,
    blockchain_key: &str,
    is_native: bool,
    token_contract_address: Option<&str>,
    token_standard: Option<&str>,
    decimals: i32,
    enabled: bool,
) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE asset_blockchains
         SET asset_key = $2,
             blockchain_key = $3,
             is_native = $4,
             token_contract_address = $5,
             token_standard = $6,
             decimals = $7,
             enabled = $8,
             updated_at = now()
         WHERE key = $1",
    )
    .bind(key)
    .bind(asset_key)
    .bind(blockchain_key)
    .bind(is_native)
    .bind(token_contract_address)
    .bind(token_standard)
    .bind(decimals)
    .bind(enabled)
    .execute(pool)
    .await
    .context("не удалось сохранить актив сети")?;

    Ok(result.rows_affected() > 0)
}

pub async fn list_all_recent_blocks(pool: &PgPool, limit: i64) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status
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
) -> Result<Vec<Block>> {
    let order = blocks_order(sort, dir);
    sqlx::query_as::<_, Block>(&format!(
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

const ADDRESS_COLUMNS: &str = "id, blockchain_key, address, address_type, status,
            blockchain_processing_enabled, comment, metadata, cluster_id";

pub async fn count_addresses(
    pool: &PgPool,
    blockchain_key: Option<&str>,
    address_type: Option<&str>,
) -> Result<i64> {
    sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)
         FROM addresses
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND ($2::text IS NULL OR address_type = $2)",
    )
    .bind(blockchain_key)
    .bind(address_type)
    .fetch_one(pool)
    .await
    .context("не удалось посчитать адреса")
}

pub async fn list_addresses_page(
    pool: &PgPool,
    blockchain_key: Option<&str>,
    address_type: Option<&str>,
    sort: Option<&str>,
    dir: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Address>> {
    let order = addresses_order(sort, dir);
    sqlx::query_as::<_, Address>(&format!(
        "SELECT {ADDRESS_COLUMNS}
         FROM addresses
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND ($2::text IS NULL OR address_type = $2)
         ORDER BY {order}
         LIMIT $3 OFFSET $4"
    ))
    .bind(blockchain_key)
    .bind(address_type)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать страницу адресов")
}

pub async fn get_address(pool: &PgPool, id: i64) -> Result<Option<Address>> {
    sqlx::query_as::<_, Address>(&format!(
        "SELECT {ADDRESS_COLUMNS}
         FROM addresses
         WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать адрес")
}

pub async fn create_address(
    pool: &PgPool,
    blockchain_key: &str,
    address: &str,
    address_type: &str,
    status: &str,
    blockchain_processing_enabled: bool,
    comment: Option<&str>,
    metadata: &serde_json::Value,
    cluster_id: Option<i64>,
) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO addresses (
             blockchain_key, address, address_type, status,
             blockchain_processing_enabled, comment, metadata, cluster_id
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id",
    )
    .bind(blockchain_key)
    .bind(address)
    .bind(address_type)
    .bind(status)
    .bind(blockchain_processing_enabled)
    .bind(comment)
    .bind(metadata)
    .bind(cluster_id)
    .fetch_one(pool)
    .await
    .context("не удалось создать адрес")
}

pub async fn update_address(
    pool: &PgPool,
    id: i64,
    blockchain_key: &str,
    address: &str,
    address_type: &str,
    status: &str,
    blockchain_processing_enabled: bool,
    comment: Option<&str>,
    metadata: &serde_json::Value,
    cluster_id: Option<i64>,
) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE addresses
         SET blockchain_key = $2,
             address = $3,
             address_type = $4,
             status = $5,
             blockchain_processing_enabled = $6,
             comment = $7,
             metadata = $8,
             cluster_id = $9,
             updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(blockchain_key)
    .bind(address)
    .bind(address_type)
    .bind(status)
    .bind(blockchain_processing_enabled)
    .bind(comment)
    .bind(metadata)
    .bind(cluster_id)
    .execute(pool)
    .await
    .context("не удалось сохранить адрес")?;

    Ok(result.rows_affected() > 0)
}

pub async fn list_admin_users(pool: &PgPool) -> Result<Vec<AdminUser>> {
    sqlx::query_as::<_, AdminUser>(
        "SELECT id, email, username, role, enabled
         FROM admin_users
         ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .context("не удалось прочитать пользователей админки")
}

pub async fn get_admin_user(pool: &PgPool, id: i64) -> Result<Option<AdminUser>> {
    sqlx::query_as::<_, AdminUser>(
        "SELECT id, email, username, role, enabled
         FROM admin_users
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать пользователя админки")
}

pub async fn find_admin_user_by_username(
    pool: &PgPool,
    username: &str,
) -> Result<Option<AdminUserAuth>> {
    sqlx::query_as::<_, AdminUserAuth>(
        "SELECT id, username, role, enabled, password_hash
         FROM admin_users
         WHERE username = $1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await
    .context("не удалось найти пользователя админки")
}

pub async fn get_admin_user_auth(pool: &PgPool, id: i64) -> Result<Option<AdminUserAuth>> {
    sqlx::query_as::<_, AdminUserAuth>(
        "SELECT id, username, role, enabled, password_hash
         FROM admin_users
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать пользователя админки")
}

pub async fn create_admin_user(
    pool: &PgPool,
    email: &str,
    username: &str,
    role: &str,
    enabled: bool,
    password_hash: &str,
) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO admin_users (email, username, role, enabled, password_hash)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(email)
    .bind(username)
    .bind(role)
    .bind(enabled)
    .bind(password_hash)
    .fetch_one(pool)
    .await
    .context("не удалось создать пользователя админки")
}

pub async fn update_admin_user(
    pool: &PgPool,
    id: i64,
    email: &str,
    username: &str,
    role: &str,
    enabled: bool,
    password_hash: Option<&str>,
) -> Result<bool> {
    let result = if let Some(password_hash) = password_hash {
        sqlx::query(
            "UPDATE admin_users
             SET email = $2, username = $3, role = $4, enabled = $5, password_hash = $6, updated_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(email)
        .bind(username)
        .bind(role)
        .bind(enabled)
        .bind(password_hash)
        .execute(pool)
        .await
    } else {
        sqlx::query(
            "UPDATE admin_users
             SET email = $2, username = $3, role = $4, enabled = $5, updated_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(email)
        .bind(username)
        .bind(role)
        .bind(enabled)
        .execute(pool)
        .await
    }
    .context("не удалось сохранить пользователя админки")?;

    Ok(result.rows_affected() > 0)
}

pub async fn upsert_seed_admin_user(
    pool: &PgPool,
    email: &str,
    username: &str,
    role: &str,
    password_hash: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO admin_users (email, username, role, enabled, password_hash)
         VALUES ($1, $2, $3, TRUE, $4)
         ON CONFLICT (username) DO UPDATE
         SET password_hash = CASE
             WHEN admin_users.password_hash = '' THEN EXCLUDED.password_hash
             ELSE admin_users.password_hash
         END",
    )
    .bind(email)
    .bind(username)
    .bind(role)
    .bind(password_hash)
    .execute(pool)
    .await
    .context("не удалось записать seed-пользователя")?;
    Ok(())
}

use std::collections::BTreeSet;

use crate::chain::ChainBlock;

pub async fn list_block_numbers_from(
    pool: &PgPool,
    blockchain_key: &str,
    from_number: i64,
) -> Result<BTreeSet<i64>> {
    let numbers = sqlx::query_scalar::<_, i64>(
        "SELECT number FROM blocks
         WHERE blockchain_key = $1
           AND number >= $2
           AND confirmation_status <> 'orphaned'
         ORDER BY number",
    )
    .bind(blockchain_key)
    .bind(from_number)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать номера блоков")?;
    Ok(numbers.into_iter().collect())
}

pub async fn list_pending_blocks_in_window(
    pool: &PgPool,
    blockchain_key: &str,
    from_number: i64,
    to_number: i64,
) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status
         FROM blocks
         WHERE blockchain_key = $1
           AND confirmation_status = 'pending'
           AND number BETWEEN $2 AND $3
         ORDER BY number",
    )
    .bind(blockchain_key)
    .bind(from_number)
    .bind(to_number)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать pending-блоки")
}

pub async fn current_block_id(
    pool: &PgPool,
    blockchain_key: &str,
    number: i64,
) -> Result<Option<(i64, String, String)>> {
    sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, block_hash, confirmation_status
         FROM blocks
         WHERE blockchain_key = $1
           AND number = $2
           AND confirmation_status <> 'orphaned'",
    )
    .bind(blockchain_key)
    .bind(number)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать текущий блок")
}

pub async fn upsert_pending_block(
    pool: &PgPool,
    blockchain_key: &str,
    block: &ChainBlock,
) -> Result<i64> {
    let mut tx = pool
        .begin()
        .await
        .context("не удалось начать запись блока")?;

    let current = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, block_hash
         FROM blocks
         WHERE blockchain_key = $1
           AND number = $2
           AND confirmation_status <> 'orphaned'
         FOR UPDATE",
    )
    .bind(blockchain_key)
    .bind(block.number)
    .fetch_optional(&mut *tx)
    .await
    .context("не удалось прочитать текущий блок")?;

    if let Some((id, hash)) = current {
        if hash == block.hash {
            tx.commit()
                .await
                .context("не удалось завершить запись блока")?;
            return Ok(id);
        }

        sqlx::query(
            "UPDATE transfers
             SET confirmation_status = 'orphaned', updated_at = now()
             WHERE transaction_id IN (SELECT id FROM transactions WHERE block_id = $1)",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .context("не удалось пометить переводы orphaned")?;

        sqlx::query(
            "UPDATE transactions
             SET confirmation_status = 'orphaned', updated_at = now()
             WHERE block_id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .context("не удалось пометить транзакции orphaned")?;

        sqlx::query(
            "UPDATE blocks
             SET confirmation_status = 'orphaned', updated_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .context("не удалось пометить блок orphaned")?;
    }

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO blocks (
             blockchain_key, block_hash, number, issued_at, confirmation_status, metadata
         ) VALUES ($1, $2, $3, $4, 'pending', $5)
         RETURNING id",
    )
    .bind(blockchain_key)
    .bind(&block.hash)
    .bind(block.number)
    .bind(block.issued_at)
    .bind(&block.metadata)
    .fetch_one(&mut *tx)
    .await
    .context("не удалось сохранить блок")?;

    tx.commit()
        .await
        .context("не удалось завершить запись блока")?;
    Ok(id)
}

pub async fn confirm_blocks_up_to(
    pool: &PgPool,
    blockchain_key: &str,
    max_number: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE blocks
         SET confirmation_status = 'confirmed', updated_at = now()
         WHERE blockchain_key = $1
           AND confirmation_status = 'pending'
           AND number <= $2",
    )
    .bind(blockchain_key)
    .bind(max_number)
    .execute(pool)
    .await
    .context("не удалось подтвердить блоки")?;

    sqlx::query(
        "UPDATE transactions
         SET confirmation_status = 'confirmed', updated_at = now()
         WHERE blockchain_key = $1
           AND confirmation_status = 'pending'
           AND block_id IN (
                SELECT id FROM blocks
                WHERE blockchain_key = $1
                  AND confirmation_status = 'confirmed'
                  AND number <= $2
           )",
    )
    .bind(blockchain_key)
    .bind(max_number)
    .execute(pool)
    .await
    .context("не удалось подтвердить транзакции")?;

    sqlx::query(
        "UPDATE transfers
         SET confirmation_status = 'confirmed', updated_at = now()
         WHERE confirmation_status = 'pending'
           AND transaction_id IN (
                SELECT id FROM transactions
                WHERE blockchain_key = $1
                  AND confirmation_status = 'confirmed'
           )",
    )
    .bind(blockchain_key)
    .execute(pool)
    .await
    .context("не удалось подтвердить переводы")?;
    Ok(())
}

pub async fn max_confirmed_height(pool: &PgPool, blockchain_key: &str) -> Result<i64> {
    let height = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT MAX(number) FROM blocks
         WHERE blockchain_key = $1 AND confirmation_status = 'confirmed'",
    )
    .bind(blockchain_key)
    .fetch_one(pool)
    .await
    .context("не удалось прочитать confirmed_height")?;
    Ok(height.unwrap_or(0))
}

pub async fn list_watched_addresses(
    pool: &PgPool,
    blockchain_key: &str,
    adapter: &str,
) -> Result<std::collections::HashSet<String>> {
    let rows = sqlx::query_scalar::<_, String>(
        "SELECT address FROM addresses
         WHERE blockchain_key = $1 AND blockchain_processing_enabled = TRUE",
    )
    .bind(blockchain_key)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать watched-адреса")?;

    Ok(rows
        .into_iter()
        .map(|address| crate::chain::normalize_address(adapter, &address))
        .collect())
}

pub async fn list_enabled_scan_assets(
    pool: &PgPool,
    blockchain_key: &str,
    adapter: &str,
) -> Result<Vec<crate::processing::scan::ScanAsset>> {
    sqlx::query_as::<_, ScanAssetRow>(
        "SELECT key, is_native, token_contract_address, decimals, enabled
         FROM asset_blockchains
         WHERE blockchain_key = $1 AND enabled = TRUE",
    )
    .bind(blockchain_key)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать активы сети для сканера")
    .map(|rows| {
        rows.into_iter()
            .map(|row| crate::processing::scan::ScanAsset {
                key: row.key,
                is_native: row.is_native,
                token_contract_address: row
                    .token_contract_address
                    .map(|address| crate::chain::normalize_address(adapter, &address)),
                decimals: row.decimals,
                enabled: row.enabled,
            })
            .collect()
    })
}

#[derive(Debug, Clone, FromRow)]
struct ScanAssetRow {
    key: String,
    is_native: bool,
    token_contract_address: Option<String>,
    decimals: i32,
    enabled: bool,
}

pub async fn native_asset_key(pool: &PgPool, blockchain_key: &str) -> Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT key FROM asset_blockchains
         WHERE blockchain_key = $1 AND is_native = TRUE
         LIMIT 1",
    )
    .bind(blockchain_key)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать нативный актив сети")
}

pub async fn find_or_create_external_address(
    pool: &PgPool,
    blockchain_key: &str,
    adapter: &str,
    address: &str,
) -> Result<i64> {
    let normalized = crate::chain::normalize_address(adapter, address);
    let existing = if adapter == "ethereum" {
        sqlx::query_scalar::<_, i64>(
            "SELECT id FROM addresses
             WHERE blockchain_key = $1 AND lower(address) = lower($2)",
        )
        .bind(blockchain_key)
        .bind(&normalized)
        .fetch_optional(pool)
        .await
    } else {
        sqlx::query_scalar::<_, i64>(
            "SELECT id FROM addresses
             WHERE blockchain_key = $1 AND address = $2",
        )
        .bind(blockchain_key)
        .bind(&normalized)
        .fetch_optional(pool)
        .await
    }
    .context("не удалось найти адрес")?;

    if let Some(id) = existing {
        return Ok(id);
    }

    sqlx::query_scalar(
        "INSERT INTO addresses (
             blockchain_key, address, address_type, status,
             blockchain_processing_enabled, metadata
         ) VALUES ($1, $2, 'external', 'active', FALSE, '{}'::jsonb)
         RETURNING id",
    )
    .bind(blockchain_key)
    .bind(&normalized)
    .fetch_one(pool)
    .await
    .context("не удалось создать external-адрес")
}

pub async fn set_block_has_relevant_transactions(
    pool: &PgPool,
    block_id: i64,
    has_relevant: bool,
) -> Result<()> {
    sqlx::query(
        "UPDATE blocks
         SET has_relevant_transactions = $2, updated_at = now()
         WHERE id = $1",
    )
    .bind(block_id)
    .bind(has_relevant)
    .execute(pool)
    .await
    .context("не удалось обновить has_relevant_transactions")?;
    Ok(())
}

pub async fn insert_transaction(
    pool: &PgPool,
    blockchain_key: &str,
    block_id: i64,
    txid: &str,
    issued_at: DateTime<Utc>,
    block_number: i64,
    execution_status: Option<&str>,
    fee_amount: Option<&str>,
    fee_asset_blockchain_key: Option<&str>,
    raw_data: &serde_json::Value,
) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO transactions (
             blockchain_key, block_id, txid, issued_at, metadata, raw_data,
             execution_status, fee_amount, fee_asset_blockchain_key, block_number
         ) VALUES ($1, $2, $3, $4, '{}'::jsonb, $5, $6, $7::numeric, $8, $9)
         ON CONFLICT (block_id, txid) DO UPDATE
         SET updated_at = transactions.updated_at
         RETURNING id",
    )
    .bind(blockchain_key)
    .bind(block_id)
    .bind(txid)
    .bind(issued_at)
    .bind(raw_data)
    .bind(execution_status)
    .bind(fee_amount)
    .bind(fee_asset_blockchain_key)
    .bind(block_number)
    .fetch_one(pool)
    .await
    .context("не удалось сохранить транзакцию")
}

pub async fn insert_address_transaction(
    pool: &PgPool,
    address_id: i64,
    transaction_id: i64,
    role: i32,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO address_transactions (address_id, transaction_id, role)
         VALUES ($1, $2, $3)
         ON CONFLICT (address_id, transaction_id, role) DO NOTHING",
    )
    .bind(address_id)
    .bind(transaction_id)
    .bind(role)
    .execute(pool)
    .await
    .context("не удалось сохранить роль адреса")?;
    Ok(())
}

pub async fn insert_transfer(
    pool: &PgPool,
    transaction_id: i64,
    from_address_id: i64,
    to_address_id: i64,
    amount: &str,
    asset_blockchain_key: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO transfers (
             transaction_id, from_address_id, to_address_id, amount, asset_blockchain_key, metadata
         ) VALUES ($1, $2, $3, $4::numeric, $5, '{}'::jsonb)
         ON CONFLICT (transaction_id, from_address_id, to_address_id, asset_blockchain_key) DO NOTHING",
    )
    .bind(transaction_id)
    .bind(from_address_id)
    .bind(to_address_id)
    .bind(amount)
    .bind(asset_blockchain_key)
    .execute(pool)
    .await
    .context("не удалось сохранить перевод")?;
    Ok(())
}

pub async fn update_chain_heights(
    pool: &PgPool,
    blockchain_key: &str,
    processed_height: i64,
    confirmed_height: i64,
    node_height: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE blockchains
         SET processed_height = $2,
             confirmed_height = $3,
             node_height = $4,
             updated_at = now()
         WHERE key = $1",
    )
    .bind(blockchain_key)
    .bind(processed_height)
    .bind(confirmed_height)
    .bind(node_height)
    .execute(pool)
    .await
    .context("не удалось обновить высоты сети")?;
    Ok(())
}

fn sort_dir(dir: Option<&str>, default: &'static str) -> &'static str {
    match dir {
        Some("asc") => "ASC",
        Some("desc") => "DESC",
        _ => default,
    }
}

fn blocks_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("chain") => format!("blockchain_key {dir}, number DESC"),
        Some("number") => format!("number {dir}, blockchain_key ASC"),
        Some("hash") => format!("block_hash {dir}, number DESC"),
        Some("time") => format!("issued_at {dir}, number DESC"),
        Some("status") => format!("confirmation_status {dir}, number DESC"),
        _ => "issued_at DESC, number DESC".to_string(),
    }
}

fn transactions_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("chain") => format!("blockchain_key {dir}, id DESC"),
        Some("txid") => format!("txid {dir}, id DESC"),
        Some("block") => format!("block_number {dir} NULLS LAST, id DESC"),
        Some("time") => format!("issued_at {dir}, id DESC"),
        Some("status") => format!("confirmation_status {dir}, id DESC"),
        Some("execution") => format!("execution_status {dir} NULLS LAST, id DESC"),
        _ => "issued_at DESC, id DESC".to_string(),
    }
}

fn transfers_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("chain") => format!("tx.blockchain_key {dir}, t.id DESC"),
        Some("txid") => format!("tx.txid {dir}, t.id DESC"),
        Some("from") => format!("fa.address {dir}, t.id DESC"),
        Some("to") => format!("ta.address {dir}, t.id DESC"),
        Some("amount") => format!("t.amount {dir}, t.id DESC"),
        Some("asset") => format!("t.asset_blockchain_key {dir}, t.id DESC"),
        Some("status") => format!("t.confirmation_status {dir}, t.id DESC"),
        _ => "t.id DESC".to_string(),
    }
}

fn addresses_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("id") => format!("id {dir}"),
        Some("chain") => format!("blockchain_key {dir}, id DESC"),
        Some("address") => format!("address {dir}, id DESC"),
        Some("type") => format!("address_type {dir}, id DESC"),
        Some("status") => format!("status {dir}, id DESC"),
        Some("processing") => format!("blockchain_processing_enabled {dir}, id DESC"),
        Some("comment") => format!("comment {dir} NULLS LAST, id DESC"),
        _ => "id DESC".to_string(),
    }
}
