mod common;

use chrono::{TimeZone, Utc};
use digy_dep::chain::{ChainBlock, ChainBlockFull, ChainLog, ChainTx};
use digy_dep::db;
use digy_dep::processing;
use serde_json::json;
use tokio::sync::Mutex;

use common::TestPool;

const TEST_CHAIN: &str = "tx_store";
static TX_STORE_LOCK: Mutex<()> = Mutex::const_new(());

fn header(number: i64, hash: &str) -> ChainBlock {
    ChainBlock {
        number,
        hash: hash.to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
        metadata: json!({"parent_hash": "0xparent", "timestamp": 1_700_000_000}),
    }
}

async fn pool() -> TestPool {
    let pool = TestPool::open(TEST_CHAIN, &TX_STORE_LOCK).await;
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ($1, 'Tx Store', 'http://example', 'ethereum', 12, FALSE, 12)",
    )
    .bind(TEST_CHAIN)
    .execute(&*pool)
    .await
    .unwrap();
    pool
}

#[tokio::test]
async fn transactions_table_accepts_pending_row() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let block_id: i64 = sqlx::query_scalar(
        "SELECT id FROM blocks WHERE blockchain_key = $1 AND number = 10 AND confirmation_status <> 'orphaned'",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO transactions (
             blockchain_key, block_id, txid, issued_at, metadata, raw_data, block_number
         ) VALUES ($1, $2, '0xtx', now(), '{}'::jsonb, '{}'::jsonb, 10)",
    )
    .bind(TEST_CHAIN)
    .bind(block_id)
    .execute(&*pool)
    .await
    .expect("таблица transactions должна принимать строку");
}

#[tokio::test]
async fn hash_change_keeps_orphaned_block_row() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "hash-a"))
        .await
        .unwrap();
    db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "hash-b"))
        .await
        .unwrap();

    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT block_hash, confirmation_status
         FROM blocks
         WHERE blockchain_key = $1 AND number = 10
         ORDER BY id",
    )
    .bind(TEST_CHAIN)
    .fetch_all(&*pool)
    .await
    .unwrap();

    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], ("hash-a".to_string(), "orphaned".to_string()));
    assert_eq!(rows[1], ("hash-b".to_string(), "pending".to_string()));
}

const WATCH: &str = "0x1111111111111111111111111111111111111111";
const FROM: &str = "0x2222222222222222222222222222222222222222";
const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";

async fn seed_processing(pool: &sqlx::PgPool, processing_enabled: bool) {
    sqlx::query(
        "INSERT INTO assets (key, name, code, symbol, display_precision)
         VALUES ('tx_store_eth', 'ETH', 'ETH', 'ETH', 8),
                ('tx_store_usdt', 'USDT', 'USDT', 'USDT', 2)
         ON CONFLICT (key) DO NOTHING",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO asset_blockchains (
             key, asset_key, blockchain_key, is_native, token_contract_address, token_standard, decimals, enabled
         ) VALUES
             ('eth_tx_store', 'tx_store_eth', $1, TRUE, NULL, NULL, 18, TRUE),
             ('usdt_tx_store', 'tx_store_usdt', $1, FALSE, $2, 'ERC20', 6, TRUE)",
    )
    .bind(TEST_CHAIN)
    .bind(USDT)
    .execute(pool)
    .await
    .unwrap();
    db::create_address(
        pool,
        TEST_CHAIN,
        WATCH,
        "deposit",
        "active",
        processing_enabled,
        None,
        &json!({}),
        None,
    )
    .await
    .unwrap();
}

fn native_full(status: &str) -> ChainBlockFull {
    ChainBlockFull {
        header: header(10, "h10"),
        transactions: vec![ChainTx {
            txid: "0xnative".to_string(),
            from: Some(FROM.to_string()),
            to: Some(WATCH.to_string()),
            value: "1000000000000000000".to_string(),
            execution_status: Some(status.to_string()),
            fee_raw: Some("21000".to_string()),
            logs: vec![],
            raw_data: json!({"hash": "0xnative"}),
        }],
    }
}

#[tokio::test]
async fn native_transfer_creates_transaction_roles_and_external_sender() {
    let pool = pool().await;
    seed_processing(&pool, true).await;
    let block_id = db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let chain = db::get_blockchain(&pool, TEST_CHAIN)
        .await
        .unwrap()
        .unwrap();

    processing::process_block(&pool, &chain, block_id, &native_full("success"))
        .await
        .unwrap();

    let tx_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE blockchain_key = $1")
            .bind(TEST_CHAIN)
            .fetch_one(&*pool)
            .await
            .unwrap();
    let transfer_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         WHERE tx.blockchain_key = $1",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();
    let external_type: String = sqlx::query_scalar(
        "SELECT address_type FROM addresses WHERE blockchain_key = $1 AND address = $2",
    )
    .bind(TEST_CHAIN)
    .bind(FROM)
    .fetch_one(&*pool)
    .await
    .unwrap();

    assert_eq!(tx_count, 1);
    assert_eq!(transfer_count, 1);
    assert_eq!(external_type, "external");

    let block_txs = db::list_block_transactions(&pool, TEST_CHAIN, 10)
        .await
        .unwrap();
    let block_transfers = db::list_block_transfers(&pool, TEST_CHAIN, 10)
        .await
        .unwrap();
    assert_eq!(block_txs.len(), 1);
    assert_eq!(block_txs[0].txid, "0xnative");
    assert_eq!(block_transfers.len(), 1);
    assert_eq!(block_transfers[0].txid, "0xnative");
    assert_eq!(block_transfers[0].to_address, WATCH);
}

#[tokio::test]
async fn block_list_counts_saved_transactions_and_transfers() {
    let pool = pool().await;
    seed_processing(&pool, true).await;
    db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();

    let empty = db::list_blocks_page(&pool, Some(TEST_CHAIN), None, None, None, 50, 0)
        .await
        .unwrap();
    assert_eq!(empty.len(), 1);
    assert_eq!(empty[0].transaction_count, 0);
    assert_eq!(empty[0].transfer_count, 0);

    let block_id: i64 = sqlx::query_scalar(
        "SELECT id FROM blocks WHERE blockchain_key = $1 AND number = 10 AND confirmation_status <> 'orphaned'",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();
    let chain = db::get_blockchain(&pool, TEST_CHAIN)
        .await
        .unwrap()
        .unwrap();
    processing::process_block(&pool, &chain, block_id, &native_full("success"))
        .await
        .unwrap();

    let filled = db::list_blocks_page(&pool, Some(TEST_CHAIN), None, None, None, 50, 0)
        .await
        .unwrap();
    assert_eq!(filled.len(), 1);
    assert_eq!(filled[0].transaction_count, 1);
    assert_eq!(filled[0].transfer_count, 1);
}

#[tokio::test]
async fn token_log_creates_transfer_for_watched_recipient() {
    let pool = pool().await;
    seed_processing(&pool, true).await;
    let block_id = db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let chain = db::get_blockchain(&pool, TEST_CHAIN)
        .await
        .unwrap()
        .unwrap();
    let full = ChainBlockFull {
        header: header(10, "h10"),
        transactions: vec![ChainTx {
            txid: "0xtoken".to_string(),
            from: Some(FROM.to_string()),
            to: Some(USDT.to_string()),
            value: "0".to_string(),
            execution_status: Some("success".to_string()),
            fee_raw: Some("50000".to_string()),
            logs: vec![ChainLog {
                contract: USDT.to_string(),
                topics: vec![
                    "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef"
                        .to_string(),
                    format!(
                        "0x000000000000000000000000{}",
                        FROM.trim_start_matches("0x")
                    ),
                    format!(
                        "0x000000000000000000000000{}",
                        WATCH.trim_start_matches("0x")
                    ),
                ],
                data: "0x0f4240".to_string(),
            }],
            raw_data: json!({"hash": "0xtoken"}),
        }],
    };

    processing::process_block(&pool, &chain, block_id, &full)
        .await
        .unwrap();

    let asset: String = sqlx::query_scalar(
        "SELECT t.asset_blockchain_key FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         WHERE tx.blockchain_key = $1",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(asset, "usdt_tx_store");
}

#[tokio::test]
async fn failed_transaction_is_saved_without_transfer() {
    let pool = pool().await;
    seed_processing(&pool, true).await;
    let block_id = db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let chain = db::get_blockchain(&pool, TEST_CHAIN)
        .await
        .unwrap()
        .unwrap();

    processing::process_block(&pool, &chain, block_id, &native_full("failure"))
        .await
        .unwrap();

    let status: String =
        sqlx::query_scalar("SELECT execution_status FROM transactions WHERE blockchain_key = $1")
            .bind(TEST_CHAIN)
            .fetch_one(&*pool)
            .await
            .unwrap();
    let transfer_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         WHERE tx.blockchain_key = $1",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(status, "failure");
    assert_eq!(transfer_count, 0);
}

#[tokio::test]
async fn disabled_address_does_not_create_transaction() {
    let pool = pool().await;
    seed_processing(&pool, false).await;
    let block_id = db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let chain = db::get_blockchain(&pool, TEST_CHAIN)
        .await
        .unwrap()
        .unwrap();

    processing::process_block(&pool, &chain, block_id, &native_full("success"))
        .await
        .unwrap();

    let tx_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE blockchain_key = $1")
            .bind(TEST_CHAIN)
            .fetch_one(&*pool)
            .await
            .unwrap();
    assert_eq!(tx_count, 0);
}

#[tokio::test]
async fn повторный_разбор_не_дублирует_строки() {
    let pool = pool().await;
    seed_processing(&pool, true).await;
    let block_id = db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let chain = db::get_blockchain(&pool, TEST_CHAIN)
        .await
        .unwrap()
        .unwrap();
    let full = native_full("success");

    processing::process_block(&pool, &chain, block_id, &full)
        .await
        .unwrap();
    processing::process_block(&pool, &chain, block_id, &full)
        .await
        .unwrap();

    let tx_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE blockchain_key = $1")
            .bind(TEST_CHAIN)
            .fetch_one(&*pool)
            .await
            .unwrap();
    let transfer_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         WHERE tx.blockchain_key = $1",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(tx_count, 1);
    assert_eq!(transfer_count, 1);
}

#[tokio::test]
async fn failed_save_rolls_back_the_whole_block() {
    let pool = pool().await;
    seed_processing(&pool, true).await;
    let block_id = db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let chain = db::get_blockchain(&pool, TEST_CHAIN)
        .await
        .unwrap()
        .unwrap();

    sqlx::query(
        "CREATE OR REPLACE FUNCTION tx_store_fail_txid() RETURNS trigger AS $$
         BEGIN
           IF NEW.txid = '0xfail' THEN
             RAISE EXCEPTION 'учебный отказ записи';
           END IF;
           RETURN NEW;
         END;
         $$ LANGUAGE plpgsql",
    )
    .execute(&*pool)
    .await
    .unwrap();
    sqlx::query("DROP TRIGGER IF EXISTS tx_store_fail_txid ON transactions")
        .execute(&*pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TRIGGER tx_store_fail_txid
         BEFORE INSERT ON transactions
         FOR EACH ROW EXECUTE FUNCTION tx_store_fail_txid()",
    )
    .execute(&*pool)
    .await
    .unwrap();

    let mut full = native_full("success");
    full.transactions.push(ChainTx {
        txid: "0xfail".to_string(),
        from: Some(FROM.to_string()),
        to: Some(WATCH.to_string()),
        value: "1000000000000000000".to_string(),
        execution_status: Some("success".to_string()),
        fee_raw: Some("21000".to_string()),
        logs: vec![],
        raw_data: json!({"hash": "0xfail"}),
    });

    let result = processing::process_block(&pool, &chain, block_id, &full).await;

    sqlx::query("DROP TRIGGER IF EXISTS tx_store_fail_txid ON transactions")
        .execute(&*pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION IF EXISTS tx_store_fail_txid()")
        .execute(&*pool)
        .await
        .ok();

    assert!(result.is_err(), "разбор должен упасть на второй транзакции");

    let tx_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE blockchain_key = $1")
            .bind(TEST_CHAIN)
            .fetch_one(&*pool)
            .await
            .unwrap();
    let transfer_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         WHERE tx.blockchain_key = $1",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();
    let scanned: bool = sqlx::query_scalar(
        "SELECT transactions_scanned FROM blocks WHERE id = $1",
    )
    .bind(block_id)
    .fetch_one(&*pool)
    .await
    .unwrap();

    assert_eq!(tx_count, 0, "частично сохранённые транзакции должны откатиться");
    assert_eq!(transfer_count, 0);
    assert!(!scanned, "неудачный разбор не должен помечать блок разобранным");
}
