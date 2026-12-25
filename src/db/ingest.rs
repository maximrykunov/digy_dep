use std::collections::BTreeSet;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::chain::ChainBlock;

use super::ledger::Block;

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
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status, transactions_scanned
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
    let mut tx = pool
        .begin()
        .await
        .context("не удалось начать подтверждение блоков")?;

    sqlx::query(
        "UPDATE blocks
         SET confirmation_status = 'confirmed', updated_at = now()
         WHERE blockchain_key = $1
           AND confirmation_status = 'pending'
           AND number <= $2",
    )
    .bind(blockchain_key)
    .bind(max_number)
    .execute(&mut *tx)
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
    .execute(&mut *tx)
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
    .execute(&mut *tx)
    .await
    .context("не удалось подтвердить переводы")?;

    tx.commit()
        .await
        .context("не удалось завершить подтверждение блоков")?;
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

#[derive(Debug, Clone, FromRow)]
pub struct EnabledScanAsset {
    pub key: String,
    pub is_native: bool,
    pub token_contract_address: Option<String>,
    pub decimals: i32,
    pub enabled: bool,
}

pub async fn list_enabled_scan_assets(
    pool: &PgPool,
    blockchain_key: &str,
) -> Result<Vec<EnabledScanAsset>> {
    sqlx::query_as::<_, EnabledScanAsset>(
        "SELECT key, is_native, token_contract_address, decimals, enabled
         FROM asset_blockchains
         WHERE blockchain_key = $1 AND enabled = TRUE",
    )
    .bind(blockchain_key)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать активы сети для сканера")
}

pub async fn native_asset_key(
    conn: &mut sqlx::PgConnection,
    blockchain_key: &str,
) -> Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT key FROM asset_blockchains
         WHERE blockchain_key = $1 AND is_native = TRUE
         LIMIT 1",
    )
    .bind(blockchain_key)
    .fetch_optional(&mut *conn)
    .await
    .context("не удалось прочитать нативный актив сети")
}

pub async fn find_or_create_external_address(
    conn: &mut sqlx::PgConnection,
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
        .fetch_optional(&mut *conn)
        .await
    } else {
        sqlx::query_scalar::<_, i64>(
            "SELECT id FROM addresses
             WHERE blockchain_key = $1 AND address = $2",
        )
        .bind(blockchain_key)
        .bind(&normalized)
        .fetch_optional(&mut *conn)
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
    .fetch_one(&mut *conn)
    .await
    .context("не удалось создать external-адрес")
}

pub async fn set_block_has_relevant_transactions(
    conn: &mut sqlx::PgConnection,
    block_id: i64,
    has_relevant: bool,
) -> Result<()> {
    sqlx::query(
        "UPDATE blocks
         SET has_relevant_transactions = $2,
             transactions_scanned = TRUE,
             updated_at = now()
         WHERE id = $1",
    )
    .bind(block_id)
    .bind(has_relevant)
    .execute(&mut *conn)
    .await
    .context("не удалось обновить has_relevant_transactions")?;
    Ok(())
}

pub async fn insert_transaction(
    conn: &mut sqlx::PgConnection,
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
    .fetch_one(&mut *conn)
    .await
    .context("не удалось сохранить транзакцию")
}

pub async fn insert_address_transaction(
    conn: &mut sqlx::PgConnection,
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
    .execute(&mut *conn)
    .await
    .context("не удалось сохранить роль адреса")?;
    Ok(())
}

pub async fn insert_transfer(
    conn: &mut sqlx::PgConnection,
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
    .execute(&mut *conn)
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
