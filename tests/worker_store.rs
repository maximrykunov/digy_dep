use std::ops::Deref;

use chrono::{TimeZone, Utc};
use digy_dep::chain::ChainBlock;
use digy_dep::db;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;

struct TestPool {
    pool: sqlx::PgPool,
    url: String,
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
                .expect("runtime for worker_store cleanup");
            runtime.block_on(async move {
                let pool = PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .expect("connect for worker_store cleanup");
                sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'worker_store'")
                    .execute(&pool)
                    .await
                    .expect("delete worker_store blocks");
                sqlx::query("DELETE FROM blockchains WHERE key = 'worker_store'")
                    .execute(&pool)
                    .await
                    .expect("delete worker_store chain");
            });
        })
        .join();
    }
}

async fn pool() -> TestPool {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ('worker_store', 'Worker Test', 'http://example', 'ethereum', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE
         SET processed_height = 0, confirmed_height = 0, node_height = 0, enabled = FALSE",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'worker_store'")
        .execute(&pool)
        .await
        .unwrap();
    TestPool { pool, url }
}

fn header(number: i64, hash: &str) -> ChainBlock {
    ChainBlock {
        number,
        hash: hash.to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
        metadata: json!({"parent_hash": "0xparent", "timestamp": 1_700_000_000}),
    }
}

#[tokio::test]
async fn upsert_rewrites_pending_header_when_hash_changes() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_store", &header(100, "hash-a"))
        .await
        .unwrap();
    db::upsert_pending_block(&pool, "worker_store", &header(100, "hash-b"))
        .await
        .unwrap();

    let blocks = db::list_recent_blocks(&pool, "worker_store", 20)
        .await
        .unwrap();
    assert_eq!(blocks[0].block_hash, "hash-b");
    assert_eq!(blocks[0].confirmation_status, "pending");

    drop(pool);
    let url = std::env::var("DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    assert!(
        db::get_blockchain(&pool, "worker_store")
            .await
            .unwrap()
            .is_none(),
        "после теста сеть worker_store должна исчезнуть из blockchains"
    );
}
