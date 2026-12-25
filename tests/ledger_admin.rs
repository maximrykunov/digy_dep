mod common;

use chrono::{TimeZone, Utc};
use digy_dep::chain::ChainBlock;
use digy_dep::db;
use serde_json::json;
use tokio::sync::Mutex;

use common::TestPool;

const TEST_CHAIN: &str = "ledger_admin";
static LEDGER_TEST_LOCK: Mutex<()> = Mutex::const_new(());

fn header(number: i64, hash: &str) -> ChainBlock {
    ChainBlock {
        number,
        hash: hash.to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000 + number, 0).unwrap(),
        metadata: json!({"parent_hash": format!("p{number}"), "timestamp": number}),
    }
}

async fn pool() -> TestPool {
    let pool = TestPool::open(TEST_CHAIN, &LEDGER_TEST_LOCK).await;
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ($1, 'Ledger Admin', 'http://example', 'ethereum', 12, FALSE, 12)",
    )
    .bind(TEST_CHAIN)
    .execute(&*pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO assets (key, name, code, symbol, display_precision)
         VALUES ('ledger_eth', 'ETH', 'ETH', 'ETH', 8)
         ON CONFLICT (key) DO NOTHING",
    )
    .execute(&*pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO asset_blockchains (
             key, asset_key, blockchain_key, is_native, decimals, enabled
         ) VALUES ('eth_ledger_admin', 'ledger_eth', $1, TRUE, 18, TRUE)",
    )
    .bind(TEST_CHAIN)
    .execute(&*pool)
    .await
    .unwrap();

    let from_id = db::create_address(
        &*pool,
        TEST_CHAIN,
        "0xaaa",
        "external",
        "active",
        false,
        None,
        &json!({}),
        None,
    )
    .await
    .unwrap();
    let to_id = db::create_address(
        &*pool,
        TEST_CHAIN,
        "0xbbb",
        "deposit",
        "active",
        true,
        None,
        &json!({}),
        None,
    )
    .await
    .unwrap();

    let pending_block = db::upsert_pending_block(&*pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    let confirmed_block = db::upsert_pending_block(&*pool, TEST_CHAIN, &header(11, "h11"))
        .await
        .unwrap();
    db::confirm_blocks_up_to(&*pool, TEST_CHAIN, 11)
        .await
        .unwrap();
    let later_block = db::upsert_pending_block(&*pool, TEST_CHAIN, &header(12, "h12"))
        .await
        .unwrap();

    insert_tx_and_transfer(
        &*pool,
        pending_block,
        10,
        "0xpending",
        "pending",
        from_id,
        to_id,
    )
    .await;
    insert_tx_and_transfer(
        &*pool,
        confirmed_block,
        11,
        "0xconfirmed",
        "confirmed",
        from_id,
        to_id,
    )
    .await;
    insert_tx_and_transfer(&*pool, later_block, 12, "0xlater", "pending", from_id, to_id).await;

    pool
}

async fn insert_tx_and_transfer(
    pool: &sqlx::PgPool,
    block_id: i64,
    block_number: i64,
    txid: &str,
    status: &str,
    from_id: i64,
    to_id: i64,
) {
    let tx_id: i64 = sqlx::query_scalar(
        "INSERT INTO transactions (
             blockchain_key, block_id, txid, issued_at, metadata, raw_data,
             confirmation_status, execution_status, block_number
         ) VALUES ($1, $2, $3, now(), '{}'::jsonb, '{}'::jsonb, $4, 'success', $5)
         RETURNING id",
    )
    .bind(TEST_CHAIN)
    .bind(block_id)
    .bind(txid)
    .bind(status)
    .bind(block_number)
    .fetch_one(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO transfers (
             transaction_id, from_address_id, to_address_id, amount,
             asset_blockchain_key, confirmation_status, metadata
         ) VALUES ($1, $2, $3, 1.5, 'eth_ledger_admin', $4, '{}'::jsonb)",
    )
    .bind(tx_id)
    .bind(from_id)
    .bind(to_id)
    .bind(status)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn transactions_page_returns_count_and_at_most_fifty_rows() {
    let pool = pool().await;
    let total = db::count_transactions(&*pool, None, None).await.unwrap();
    let page = db::list_transactions_page(&*pool, None, None, None, None, 50, 0)
        .await
        .unwrap();

    assert!(total >= 3);
    assert!(page.len() <= 50);
    assert_eq!(page.len() as i64, total.min(50));
}

#[tokio::test]
async fn transaction_filters_narrow_list_and_count() {
    let pool = pool().await;

    let chain_total = db::count_transactions(&*pool, Some(TEST_CHAIN), None)
        .await
        .unwrap();
    let chain_page = db::list_transactions_page(&*pool, Some(TEST_CHAIN), None, None, None, 50, 0)
        .await
        .unwrap();
    assert_eq!(chain_total, 3);
    assert_eq!(chain_page.len(), 3);
    assert!(
        chain_page
            .iter()
            .all(|row| row.blockchain_key == TEST_CHAIN)
    );

    let confirmed_total = db::count_transactions(&*pool, Some(TEST_CHAIN), Some("confirmed"))
        .await
        .unwrap();
    let confirmed_page = db::list_transactions_page(
        &*pool,
        Some(TEST_CHAIN),
        Some("confirmed"),
        None,
        None,
        50,
        0,
    )
    .await
    .unwrap();
    assert_eq!(confirmed_total, 1);
    assert_eq!(confirmed_page.len(), 1);
    assert_eq!(confirmed_page[0].txid, "0xconfirmed");

    let unknown_total = db::count_transactions(&*pool, Some("missing_chain"), Some("pending"))
        .await
        .unwrap();
    assert_eq!(unknown_total, 0);
}

#[tokio::test]
async fn transfers_page_returns_count_and_at_most_fifty_rows() {
    let pool = pool().await;
    let total = db::count_transfers(&*pool, None, None).await.unwrap();
    let page = db::list_transfers_page(&*pool, None, None, None, None, 50, 0)
        .await
        .unwrap();

    assert!(total >= 3);
    assert!(page.len() <= 50);
    assert_eq!(page.len() as i64, total.min(50));
}

#[tokio::test]
async fn transfer_filters_narrow_list_and_count() {
    let pool = pool().await;

    let chain_total = db::count_transfers(&*pool, Some(TEST_CHAIN), None)
        .await
        .unwrap();
    let chain_page = db::list_transfers_page(&*pool, Some(TEST_CHAIN), None, None, None, 50, 0)
        .await
        .unwrap();
    assert_eq!(chain_total, 3);
    assert_eq!(chain_page.len(), 3);
    assert!(
        chain_page
            .iter()
            .all(|row| row.blockchain_key == TEST_CHAIN)
    );

    let pending_total = db::count_transfers(&*pool, Some(TEST_CHAIN), Some("pending"))
        .await
        .unwrap();
    let pending_page =
        db::list_transfers_page(&*pool, Some(TEST_CHAIN), Some("pending"), None, None, 50, 0)
            .await
            .unwrap();
    assert_eq!(pending_total, 2);
    assert_eq!(pending_page.len(), 2);
    assert!(
        pending_page
            .iter()
            .all(|row| row.confirmation_status == "pending")
    );

    let unknown_total = db::count_transfers(&*pool, Some("missing_chain"), Some("pending"))
        .await
        .unwrap();
    assert_eq!(unknown_total, 0);
}

#[tokio::test]
async fn transactions_can_be_sorted_by_txid() {
    let pool = pool().await;
    let asc = db::list_transactions_page(
        &*pool,
        Some(TEST_CHAIN),
        None,
        Some("txid"),
        Some("asc"),
        50,
        0,
    )
    .await
    .unwrap();
    let desc = db::list_transactions_page(
        &*pool,
        Some(TEST_CHAIN),
        None,
        Some("txid"),
        Some("desc"),
        50,
        0,
    )
    .await
    .unwrap();

    assert_eq!(
        asc.iter().map(|row| row.txid.as_str()).collect::<Vec<_>>(),
        vec!["0xconfirmed", "0xlater", "0xpending"]
    );
    assert_eq!(
        desc.iter().map(|row| row.txid.as_str()).collect::<Vec<_>>(),
        vec!["0xpending", "0xlater", "0xconfirmed"]
    );
}

#[tokio::test]
async fn transfers_can_be_sorted_by_txid() {
    let pool = pool().await;
    let asc = db::list_transfers_page(
        &*pool,
        Some(TEST_CHAIN),
        None,
        Some("txid"),
        Some("asc"),
        50,
        0,
    )
    .await
    .unwrap();
    let desc = db::list_transfers_page(
        &*pool,
        Some(TEST_CHAIN),
        None,
        Some("txid"),
        Some("desc"),
        50,
        0,
    )
    .await
    .unwrap();

    assert_eq!(
        asc.iter().map(|row| row.txid.as_str()).collect::<Vec<_>>(),
        vec!["0xconfirmed", "0xlater", "0xpending"]
    );
    assert_eq!(
        desc.iter().map(|row| row.txid.as_str()).collect::<Vec<_>>(),
        vec!["0xpending", "0xlater", "0xconfirmed"]
    );
}

#[tokio::test]
async fn get_transaction_returns_row_and_transfers() {
    let pool = pool().await;
    let tx = db::get_transaction(&*pool, TEST_CHAIN, "0xconfirmed")
        .await
        .unwrap()
        .expect("confirmed tx");

    assert_eq!(tx.blockchain_key, TEST_CHAIN);
    assert_eq!(tx.txid, "0xconfirmed");
    assert_eq!(tx.block_number, Some(11));
    assert_eq!(tx.confirmation_status, "confirmed");
    assert_eq!(tx.execution_status.as_deref(), Some("success"));
    assert_eq!(tx.raw_data, json!({}));

    let transfers = db::list_transaction_transfers(&*pool, tx.id)
        .await
        .unwrap();
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0].from_address, "0xaaa");
    assert_eq!(transfers[0].to_address, "0xbbb");
    assert_eq!(transfers[0].amount, "1.500000000000000000");
}

#[tokio::test]
async fn get_transaction_missing_returns_none() {
    let pool = pool().await;
    let tx = db::get_transaction(&*pool, TEST_CHAIN, "0xmissing")
        .await
        .unwrap();
    assert!(tx.is_none());
}

async fn address_id(pool: &sqlx::PgPool, address: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM addresses WHERE blockchain_key = $1 AND address = $2")
        .bind(TEST_CHAIN)
        .bind(address)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn list_address_transfers_returns_from_and_to_newest_first() {
    let pool = pool().await;
    let from_id = address_id(&*pool, "0xaaa").await;
    let to_id = address_id(&*pool, "0xbbb").await;

    let from_rows = db::list_address_transfers(&*pool, from_id, 50)
        .await
        .unwrap();
    let to_rows = db::list_address_transfers(&*pool, to_id, 50).await.unwrap();

    assert_eq!(
        from_rows
            .iter()
            .map(|row| row.txid.as_str())
            .collect::<Vec<_>>(),
        vec!["0xlater", "0xconfirmed", "0xpending"]
    );
    assert_eq!(
        to_rows
            .iter()
            .map(|row| row.txid.as_str())
            .collect::<Vec<_>>(),
        vec!["0xlater", "0xconfirmed", "0xpending"]
    );
    assert_eq!(from_rows[0].from_address_id, from_id);
    assert_eq!(from_rows[0].to_address_id, to_id);
    assert_eq!(from_rows[0].from_address, "0xaaa");
    assert_eq!(from_rows[0].to_address, "0xbbb");
}

#[tokio::test]
async fn list_address_transfers_hides_orphaned() {
    let pool = pool().await;
    let from_id = address_id(&*pool, "0xaaa").await;
    let to_id = address_id(&*pool, "0xbbb").await;
    let block_id: i64 = sqlx::query_scalar(
        "SELECT id FROM blocks WHERE blockchain_key = $1 AND number = 12",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();
    insert_tx_and_transfer(
        &*pool,
        block_id,
        12,
        "0xorphaned",
        "orphaned",
        from_id,
        to_id,
    )
    .await;

    let rows = db::list_address_transfers(&*pool, from_id, 50)
        .await
        .unwrap();
    assert!(rows.iter().all(|row| row.txid != "0xorphaned"));
    assert_eq!(rows.len(), 3);
}

#[tokio::test]
async fn list_address_transfers_returns_at_most_fifty_latest() {
    let pool = pool().await;
    let from_id = address_id(&*pool, "0xaaa").await;
    let to_id = address_id(&*pool, "0xbbb").await;
    let block_id: i64 = sqlx::query_scalar(
        "SELECT id FROM blocks WHERE blockchain_key = $1 AND number = 12",
    )
    .bind(TEST_CHAIN)
    .fetch_one(&*pool)
    .await
    .unwrap();

    for index in 0..50 {
        insert_tx_and_transfer(
            &*pool,
            block_id,
            12,
            &format!("0xextra{index:02}"),
            "pending",
            from_id,
            to_id,
        )
        .await;
    }

    let rows = db::list_address_transfers(&*pool, from_id, 50)
        .await
        .unwrap();
    assert_eq!(rows.len(), 50);
    assert_eq!(rows[0].txid, "0xextra49");
    assert!(rows.iter().all(|row| row.txid != "0xpending"));
}
