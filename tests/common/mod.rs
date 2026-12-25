use std::ops::Deref;

use sqlx::postgres::PgPoolOptions;
use tokio::sync::{Mutex, MutexGuard};

pub struct TestPool {
    pub pool: sqlx::PgPool,
    pub url: String,
    chain: &'static str,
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
        let chain = self.chain;
        let _ = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime for test cleanup");
            runtime.block_on(async move {
                let pool = PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .expect("connect for test cleanup");
                cleanup_chain(&pool, chain).await;
            });
        })
        .join();
    }
}

impl TestPool {
    pub async fn open(chain: &'static str, lock: &'static Mutex<()>) -> Self {
        let guard = lock.lock().await;
        dotenvy::dotenv().ok();
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
        let pool = PgPoolOptions::new().connect(&url).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        cleanup_chain(&pool, chain).await;
        Self {
            pool,
            url,
            chain,
            _guard: guard,
        }
    }
}

pub async fn cleanup_chain(pool: &sqlx::PgPool, chain: &str) {
    let _ = sqlx::query(
        "DELETE FROM transfers WHERE transaction_id IN (
             SELECT id FROM transactions WHERE blockchain_key = $1
         )",
    )
    .bind(chain)
    .execute(pool)
    .await;
    let _ = sqlx::query(
        "DELETE FROM address_transactions WHERE transaction_id IN (
             SELECT id FROM transactions WHERE blockchain_key = $1
         )",
    )
    .bind(chain)
    .execute(pool)
    .await;
    let _ = sqlx::query("DELETE FROM transactions WHERE blockchain_key = $1")
        .bind(chain)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM blocks WHERE blockchain_key = $1")
        .bind(chain)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM addresses WHERE blockchain_key = $1")
        .bind(chain)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM asset_blockchains WHERE blockchain_key = $1")
        .bind(chain)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM blockchains WHERE key = $1")
        .bind(chain)
        .execute(pool)
        .await;
}
