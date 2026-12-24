use std::ops::Deref;
use std::sync::Arc;

use chrono::{TimeZone, Utc};
use digy_dep::chain::{ChainBlock, ChainBlockFull, ChainTx};
use digy_dep::db;
use digy_dep::worker::cycle::run_cycle;
use digy_dep::worker::fake::FakeClient;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::{Mutex, MutexGuard};

static WORKER_TEST_LOCK: Mutex<()> = Mutex::const_new(());

struct TestPool {
    pool: sqlx::PgPool,
    url: String,
    _guard: MutexGuard<'static, ()>,
}

impl Deref for TestPool {
    type Target = sqlx::PgPool;

    fn deref(&self) -> &Self::Target {
        &self.pool
    }
}

impl Drop for TestPool {
    fn drop(&mut self) {
        let url = self.url.clone();
        let _ = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime for worker_cycle cleanup");
            runtime.block_on(async move {
                let pool = PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .expect("connect for worker_cycle cleanup");
                sqlx::query(
                    "DELETE FROM transfers WHERE transaction_id IN (
                         SELECT id FROM transactions WHERE blockchain_key = 'worker_cycle'
                     )",
                )
                .execute(&pool)
                .await
                .ok();
                sqlx::query(
                    "DELETE FROM address_transactions WHERE transaction_id IN (
                         SELECT id FROM transactions WHERE blockchain_key = 'worker_cycle'
                     )",
                )
                .execute(&pool)
                .await
                .ok();
                sqlx::query("DELETE FROM transactions WHERE blockchain_key = 'worker_cycle'")
                    .execute(&pool)
                    .await
                    .ok();
                sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'worker_cycle'")
                    .execute(&pool)
                    .await
                    .expect("delete worker_cycle blocks");
                sqlx::query("DELETE FROM addresses WHERE blockchain_key = 'worker_cycle'")
                    .execute(&pool)
                    .await
                    .ok();
                sqlx::query("DELETE FROM asset_blockchains WHERE blockchain_key = 'worker_cycle'")
                    .execute(&pool)
                    .await
                    .ok();
                sqlx::query("DELETE FROM blockchains WHERE key = 'worker_cycle'")
                    .execute(&pool)
                    .await
                    .expect("delete worker_cycle chain");
            });
        })
        .join();
    }
}

fn header(number: i64, hash: &str) -> ChainBlock {
    ChainBlock {
        number,
        hash: hash.to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000 + number, 0).unwrap(),
        metadata: json!({"parent_hash": format!("p{number}"), "timestamp": number}),
    }
}

async fn pool() -> TestPool {
    let guard = WORKER_TEST_LOCK.lock().await;
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ('worker_cycle', 'Worker Test', 'http://example', 'ethereum', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE
         SET processed_height = 0, confirmed_height = 0, node_height = 0,
             min_confirmations = 12, enabled = FALSE",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "DELETE FROM transfers WHERE transaction_id IN (
             SELECT id FROM transactions WHERE blockchain_key = 'worker_cycle'
         )",
    )
    .execute(&pool)
    .await
    .ok();
    sqlx::query(
        "DELETE FROM address_transactions WHERE transaction_id IN (
             SELECT id FROM transactions WHERE blockchain_key = 'worker_cycle'
         )",
    )
    .execute(&pool)
    .await
    .ok();
    sqlx::query("DELETE FROM transactions WHERE blockchain_key = 'worker_cycle'")
        .execute(&pool)
        .await
        .ok();
    sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'worker_cycle'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM addresses WHERE blockchain_key = 'worker_cycle'")
        .execute(&pool)
        .await
        .ok();
    sqlx::query("DELETE FROM asset_blockchains WHERE blockchain_key = 'worker_cycle'")
        .execute(&pool)
        .await
        .ok();
    TestPool {
        pool,
        url,
        _guard: guard,
    }
}

#[tokio::test]
async fn test_chain_is_removed_when_pool_drops() {
    let url;
    {
        let pool = pool().await;
        url = std::env::var("DATABASE_URL").unwrap();
        assert!(
            db::get_blockchain(&pool, "worker_cycle")
                .await
                .unwrap()
                .is_some()
        );
    }

    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    assert!(
        db::get_blockchain(&pool, "worker_cycle")
            .await
            .unwrap()
            .is_none(),
        "после теста сеть worker_cycle должна исчезнуть из blockchains"
    );
}

#[tokio::test]
async fn zero_cursor_saves_only_current_tip() {
    let pool = pool().await;
    let client = FakeClient::new(header(110, "tip"));
    client.insert(header(109, "old"));

    let outcome = run_cycle(&pool, "worker_cycle", Arc::new(client))
        .await
        .unwrap();
    assert_eq!(outcome.processed_height, 110);

    let numbers = db::list_block_numbers_from(&pool, "worker_cycle", 0)
        .await
        .unwrap();
    assert!(numbers.contains(&110));
    assert!(!numbers.contains(&109));
}

#[tokio::test]
async fn cycle_reads_at_most_three_new_heights() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_cycle", &header(110, "h110"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_cycle", 110, 0, 110)
        .await
        .unwrap();

    let client = FakeClient::new(header(120, "h120"));
    client.insert(header(110, "h110"));
    for number in 111..=120 {
        client.insert(header(number, &format!("h{number}")));
    }

    run_cycle(&pool, "worker_cycle", Arc::new(client))
        .await
        .unwrap();
    let numbers = db::list_block_numbers_from(&pool, "worker_cycle", 111)
        .await
        .unwrap();
    assert_eq!(numbers.len(), 3);
}

#[tokio::test]
async fn failed_rpc_does_not_block_other_headers() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_cycle", &header(110, "h110"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_cycle", 110, 0, 110)
        .await
        .unwrap();

    let client = FakeClient::new(header(113, "h113"));
    client.insert(header(110, "h110"));
    client.insert(header(111, "h111"));
    client.fail_number(112);
    client.insert(header(113, "h113"));

    let error = match run_cycle(&pool, "worker_cycle", Arc::new(client)).await {
        Ok(_) => panic!("частичный отказ RPC должен вернуть ошибку цикла"),
        Err(error) => error,
    };
    assert!(
        error.to_string().contains("112")
            || error.to_string().contains("часть блоков")
            || error.to_string().contains("RPC"),
        "ошибка должна описывать отказ чтения: {error:#}"
    );
    let numbers = db::list_block_numbers_from(&pool, "worker_cycle", 111)
        .await
        .unwrap();
    assert!(numbers.contains(&111));
    assert!(!numbers.contains(&112));
    assert!(numbers.contains(&113));

    let chain = db::get_blockchain(&pool, "worker_cycle")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(chain.processed_height, 111);
}

#[tokio::test]
async fn zero_cursor_recovers_saved_tip_and_fills_gap() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_cycle", &header(110, "h110"))
        .await
        .unwrap();

    let client = FakeClient::new(header(113, "h113"));
    client.insert(header(110, "h110"));
    for number in 111..=113 {
        client.insert(header(number, &format!("h{number}")));
    }

    run_cycle(&pool, "worker_cycle", Arc::new(client))
        .await
        .unwrap();

    let numbers = db::list_block_numbers_from(&pool, "worker_cycle", 110)
        .await
        .unwrap();
    assert!(numbers.contains(&110));
    assert!(numbers.contains(&111));
    assert!(numbers.contains(&112));
    let chain = db::get_blockchain(&pool, "worker_cycle")
        .await
        .unwrap()
        .unwrap();
    assert!(chain.processed_height >= 110);
}

#[tokio::test]
async fn latest_block_failure_does_not_move_zero_cursor() {
    let pool = pool().await;
    let client = FakeClient::new(header(110, "tip"));
    client.fail_latest();

    let error = run_cycle(&pool, "worker_cycle", Arc::new(client)).await;
    assert!(error.is_err());

    let chain = db::get_blockchain(&pool, "worker_cycle")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(chain.processed_height, 0);
    let numbers = db::list_block_numbers_from(&pool, "worker_cycle", 0)
        .await
        .unwrap();
    assert!(numbers.is_empty());
}

#[tokio::test]
async fn ready_header_is_saved_before_slower_neighbor() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_cycle", &header(110, "h110"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_cycle", 110, 0, 110)
        .await
        .unwrap();

    let client = FakeClient::new(header(113, "h113"));
    client.insert(header(110, "h110"));
    client.insert(header(111, "h111"));
    client.insert(header(112, "h112"));
    client.insert(header(113, "h113"));
    client.delay_number(111, std::time::Duration::from_millis(400));

    let cycle_pool = pool.pool.clone();
    let cycle_client = Arc::new(client);
    let handle =
        tokio::spawn(async move { run_cycle(&cycle_pool, "worker_cycle", cycle_client).await });

    tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    let numbers = db::list_block_numbers_from(&pool, "worker_cycle", 111)
        .await
        .unwrap();
    assert!(
        numbers.contains(&112) || numbers.contains(&113),
        "быстрый блок должен сохраниться, пока сосед ещё читается: {numbers:?}"
    );

    handle.await.unwrap().unwrap();
}

#[tokio::test]
async fn pending_hash_change_rewrites_header() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_cycle", &header(110, "old"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_cycle", 110, 0, 110)
        .await
        .unwrap();

    let client = FakeClient::new(header(110, "new"));
    run_cycle(&pool, "worker_cycle", Arc::new(client))
        .await
        .unwrap();

    let blocks = db::list_recent_blocks(&pool, "worker_cycle", 20)
        .await
        .unwrap();
    assert_eq!(blocks[0].block_hash, "new");
    assert_eq!(blocks[0].confirmation_status, "pending");
}

#[tokio::test]
async fn deep_block_becomes_confirmed() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_cycle", &header(100, "deep"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_cycle", 100, 0, 100)
        .await
        .unwrap();

    let client = Arc::new(FakeClient::new(header(112, "tip")));
    client.insert(header(100, "deep"));
    for number in 101..=112 {
        client.insert(header(number, &format!("h{number}")));
    }

    for _ in 0..5 {
        run_cycle(&pool, "worker_cycle", client.clone())
            .await
            .unwrap();
    }

    let blocks = db::list_recent_blocks(&pool, "worker_cycle", 50)
        .await
        .unwrap();
    let stored = blocks.iter().find(|block| block.number == 100).unwrap();
    assert_eq!(stored.confirmation_status, "confirmed");
}

const WATCH: &str = "0x1111111111111111111111111111111111111111";
const FROM: &str = "0x2222222222222222222222222222222222222222";

async fn seed_watch(pool: &sqlx::PgPool) {
    sqlx::query(
        "INSERT INTO assets (key, name, code, symbol, display_precision)
         VALUES ('worker_cycle_eth', 'ETH', 'ETH', 'ETH', 8)
         ON CONFLICT (key) DO NOTHING",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO asset_blockchains (
             key, asset_key, blockchain_key, is_native, decimals, enabled
         ) VALUES ('eth_worker_cycle', 'worker_cycle_eth', 'worker_cycle', TRUE, 18, TRUE)",
    )
    .execute(pool)
    .await
    .unwrap();
    db::create_address(
        pool,
        "worker_cycle",
        WATCH,
        "deposit",
        "active",
        true,
        None,
        &json!({}),
        None,
    )
    .await
    .unwrap();
}

fn full_with_deposit(number: i64, hash: &str, txid: &str) -> ChainBlockFull {
    ChainBlockFull {
        header: header(number, hash),
        transactions: vec![ChainTx {
            txid: txid.to_string(),
            from: Some(FROM.to_string()),
            to: Some(WATCH.to_string()),
            value: "1000000000000000000".to_string(),
            execution_status: Some("success".to_string()),
            fee_raw: Some("21000".to_string()),
            logs: vec![],
            raw_data: json!({"hash": txid}),
        }],
    }
}

#[tokio::test]
async fn cycle_saves_relevant_transaction_from_full_block() {
    let pool = pool().await;
    seed_watch(&pool).await;
    let client = FakeClient::new(header(110, "tip"));
    client.insert_full(full_with_deposit(110, "tip", "0xdep"));

    run_cycle(&pool, "worker_cycle", Arc::new(client))
        .await
        .unwrap();

    let tx_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transactions WHERE blockchain_key = 'worker_cycle'",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(tx_count, 1);
}

#[tokio::test]
async fn pending_reorg_orphans_old_transaction_and_parses_new_block() {
    let pool = pool().await;
    seed_watch(&pool).await;

    let first = FakeClient::new(header(110, "old"));
    first.insert_full(full_with_deposit(110, "old", "0xold"));
    run_cycle(&pool, "worker_cycle", Arc::new(first))
        .await
        .unwrap();

    let second = FakeClient::new(header(110, "new"));
    second.insert_full(full_with_deposit(110, "new", "0xnew"));
    run_cycle(&pool, "worker_cycle", Arc::new(second))
        .await
        .unwrap();

    let statuses: Vec<(String, String)> = sqlx::query_as(
        "SELECT txid, confirmation_status FROM transactions
         WHERE blockchain_key = 'worker_cycle'
         ORDER BY txid",
    )
    .fetch_all(&*pool)
    .await
    .unwrap();
    assert_eq!(
        statuses,
        vec![
            ("0xnew".to_string(), "pending".to_string()),
            ("0xold".to_string(), "orphaned".to_string()),
        ]
    );
}

#[tokio::test]
async fn confirmed_block_confirms_transaction_and_transfer() {
    let pool = pool().await;
    seed_watch(&pool).await;
    let start = FakeClient::new(header(100, "deep"));
    start.insert_full(full_with_deposit(100, "deep", "0xdeep"));
    run_cycle(&pool, "worker_cycle", Arc::new(start))
        .await
        .unwrap();

    let client = Arc::new(FakeClient::new(header(112, "tip")));
    client.insert_full(full_with_deposit(100, "deep", "0xdeep"));
    for number in 101..=112 {
        client.insert(header(number, &format!("h{number}")));
    }

    for _ in 0..5 {
        run_cycle(&pool, "worker_cycle", client.clone())
            .await
            .unwrap();
    }

    let tx_status: String =
        sqlx::query_scalar("SELECT confirmation_status FROM transactions WHERE txid = '0xdeep'")
            .fetch_one(&*pool)
            .await
            .unwrap();
    let transfer_status: String = sqlx::query_scalar(
        "SELECT t.confirmation_status FROM transfers t
         JOIN transactions tx ON tx.id = t.transaction_id
         WHERE tx.txid = '0xdeep'",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(tx_status, "confirmed");
    assert_eq!(transfer_status, "confirmed");
}

#[tokio::test]
async fn unchanged_pending_block_is_not_fetched_in_full_again() {
    let pool = pool().await;
    let client = Arc::new(FakeClient::new(header(110, "tip")));
    run_cycle(&pool, "worker_cycle", client.clone())
        .await
        .unwrap();

    client.reset_full_block_calls();
    run_cycle(&pool, "worker_cycle", client.clone())
        .await
        .unwrap();

    assert_eq!(
        client.full_block_calls(),
        0,
        "повторный цикл не должен заново читать полный pending-блок с тем же хешем"
    );
}
