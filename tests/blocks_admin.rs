use std::ops::Deref;

use chrono::{TimeZone, Utc};
use digy_dep::chain::ChainBlock;
use digy_dep::db;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::{Mutex, MutexGuard};

const TEST_CHAIN: &str = "blocks_admin";
static BLOCKS_TEST_LOCK: Mutex<()> = Mutex::const_new(());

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
                .expect("runtime for blocks_admin cleanup");
            runtime.block_on(async move {
                let pool = PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .expect("connect for blocks_admin cleanup");
                sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'blocks_admin'")
                    .execute(&pool)
                    .await
                    .expect("delete blocks_admin blocks");
                sqlx::query("DELETE FROM blockchains WHERE key = 'blocks_admin'")
                    .execute(&pool)
                    .await
                    .expect("delete blocks_admin chain");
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
    let guard = BLOCKS_TEST_LOCK.lock().await;
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ('blocks_admin', 'Blocks Admin', 'http://example', 'ethereum', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE
         SET processed_height = 0, confirmed_height = 0, node_height = 0, enabled = FALSE",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'blocks_admin'")
        .execute(&pool)
        .await
        .unwrap();

    db::upsert_pending_block(&pool, TEST_CHAIN, &header(10, "h10"))
        .await
        .unwrap();
    db::upsert_pending_block(&pool, TEST_CHAIN, &header(11, "h11"))
        .await
        .unwrap();
    db::upsert_pending_block(&pool, TEST_CHAIN, &header(12, "h12"))
        .await
        .unwrap();
    db::confirm_blocks_up_to(&pool, TEST_CHAIN, 10)
        .await
        .unwrap();

    TestPool {
        pool,
        url,
        _guard: guard,
    }
}

#[tokio::test]
async fn first_page_returns_at_most_fifty_and_total_count() {
    let pool = pool().await;
    let total = db::count_blocks(&pool, None, None).await.unwrap();
    let page = db::list_blocks_page(&pool, None, None, None, None, 50, 0)
        .await
        .unwrap();

    assert!(total >= 3);
    assert!(page.len() <= 50);
    assert_eq!(page.len() as i64, total.min(50));
}

#[tokio::test]
async fn chain_and_status_filters_narrow_list_and_count() {
    let pool = pool().await;

    let chain_total = db::count_blocks(&pool, Some(TEST_CHAIN), None)
        .await
        .unwrap();
    let chain_page = db::list_blocks_page(&pool, Some(TEST_CHAIN), None, None, None, 50, 0)
        .await
        .unwrap();
    assert_eq!(chain_total, 3);
    assert_eq!(chain_page.len(), 3);
    assert!(
        chain_page
            .iter()
            .all(|block| block.blockchain_key == TEST_CHAIN)
    );

    let confirmed_total = db::count_blocks(&pool, Some(TEST_CHAIN), Some("confirmed"))
        .await
        .unwrap();
    let confirmed_page = db::list_blocks_page(
        &pool,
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
    assert_eq!(confirmed_page[0].number, 10);
    assert_eq!(confirmed_page[0].confirmation_status, "confirmed");

    let unknown_total = db::count_blocks(&pool, Some("missing_chain"), Some("pending"))
        .await
        .unwrap();
    assert_eq!(unknown_total, 0);
}

#[tokio::test]
async fn get_block_returns_header_and_metadata() {
    let pool = pool().await;
    let block = db::get_block(&pool, TEST_CHAIN, 11)
        .await
        .unwrap()
        .expect("block 11");

    assert_eq!(block.blockchain_key, TEST_CHAIN);
    assert_eq!(block.number, 11);
    assert_eq!(block.block_hash, "h11");
    assert_eq!(block.confirmation_status, "pending");
    assert_eq!(block.metadata["parent_hash"], "p11");
    assert_eq!(block.metadata["timestamp"], 11);
}

#[tokio::test]
async fn get_block_missing_returns_none() {
    let pool = pool().await;
    let block = db::get_block(&pool, TEST_CHAIN, 99).await.unwrap();
    assert!(block.is_none());
}

#[tokio::test]
async fn blocks_can_be_sorted_by_number() {
    let pool = pool().await;
    let asc = db::list_blocks_page(
        &pool,
        Some(TEST_CHAIN),
        None,
        Some("number"),
        Some("asc"),
        50,
        0,
    )
    .await
    .unwrap();
    let desc = db::list_blocks_page(
        &pool,
        Some(TEST_CHAIN),
        None,
        Some("number"),
        Some("desc"),
        50,
        0,
    )
    .await
    .unwrap();

    assert_eq!(
        asc.iter().map(|block| block.number).collect::<Vec<_>>(),
        vec![10, 11, 12]
    );
    assert_eq!(
        desc.iter().map(|block| block.number).collect::<Vec<_>>(),
        vec![12, 11, 10]
    );
}

#[test]
fn hash_is_shortened_to_twenty_chars_with_middle_dots() {
    let hash = "0x856e18558f98ac55bcf7a220a00a7d7eb4614a0d904adcbd2868394b51d1684e";
    let short = digy_dep::shorten_middle(hash, 20);
    assert_eq!(short.chars().count(), 20);
    assert!(short.contains(".."));
    assert!(hash.starts_with(short.split("..").next().unwrap()));
    assert!(hash.ends_with(short.split("..").nth(1).unwrap()));
    assert_eq!(digy_dep::shorten_middle("h11", 20), "h11");
}
