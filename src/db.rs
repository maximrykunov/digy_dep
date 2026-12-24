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

pub async fn list_recent_blocks(pool: &PgPool, blockchain_key: &str, limit: i64) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status
         FROM blocks
         WHERE blockchain_key = $1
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
         ORDER BY issued_at DESC, number DESC
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать блоки")
}

pub async fn count_blocks(
    pool: &PgPool,
    chain: Option<&str>,
    status: Option<&str>,
) -> Result<i64> {
    sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)
         FROM blocks
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND ($2::text IS NULL OR confirmation_status = $2)",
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
    limit: i64,
    offset: i64,
) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status
         FROM blocks
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND ($2::text IS NULL OR confirmation_status = $2)
         ORDER BY issued_at DESC, number DESC
         LIMIT $3 OFFSET $4",
    )
    .bind(chain)
    .bind(status)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать страницу блоков")
}

pub async fn get_block(
    pool: &PgPool,
    blockchain_key: &str,
    number: i64,
) -> Result<Option<BlockDetail>> {
    sqlx::query_as::<_, BlockDetail>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status, metadata
         FROM blocks
         WHERE blockchain_key = $1 AND number = $2",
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
    limit: i64,
    offset: i64,
) -> Result<Vec<Address>> {
    sqlx::query_as::<_, Address>(&format!(
        "SELECT {ADDRESS_COLUMNS}
         FROM addresses
         WHERE ($1::text IS NULL OR blockchain_key = $1)
           AND ($2::text IS NULL OR address_type = $2)
         ORDER BY id DESC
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
         WHERE blockchain_key = $1 AND number >= $2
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

pub async fn upsert_pending_block(
    pool: &PgPool,
    blockchain_key: &str,
    block: &ChainBlock,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO blocks (
             blockchain_key, block_hash, number, issued_at, confirmation_status, metadata
         ) VALUES ($1, $2, $3, $4, 'pending', $5)
         ON CONFLICT (blockchain_key, number) DO UPDATE
         SET block_hash = EXCLUDED.block_hash,
             issued_at = EXCLUDED.issued_at,
             metadata = EXCLUDED.metadata,
             confirmation_status = 'pending',
             updated_at = now()
         WHERE blocks.block_hash IS DISTINCT FROM EXCLUDED.block_hash",
    )
    .bind(blockchain_key)
    .bind(&block.hash)
    .bind(block.number)
    .bind(block.issued_at)
    .bind(&block.metadata)
    .execute(pool)
    .await
    .context("не удалось сохранить блок")?;
    Ok(())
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
