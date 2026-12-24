use std::collections::HashMap;
use std::time::Duration;

use digy_dep::db;
use digy_dep::worker::supervisor::{WorkerHandle, reconcile_workers};
use sqlx::postgres::PgPoolOptions;
use tokio::sync::Mutex;

static WORKER_TEST_LOCK: Mutex<()> = Mutex::const_new(());

const TEST_CHAIN: &str = "worker_supervisor";

struct RestoreProductionChains {
    url: String,
}

impl Drop for RestoreProductionChains {
    fn drop(&mut self) {
        restore_production_chains(&self.url);
    }
}

fn restore_production_chains(url: &str) {
    let url = url.to_string();
    let _ = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime for chain restore");
        runtime.block_on(async move {
            let pool = PgPoolOptions::new()
                .max_connections(1)
                .connect(&url)
                .await
                .expect("connect for chain restore");
            db::set_blockchain_enabled(&pool, "ethereum", true)
                .await
                .expect("restore ethereum enabled");
            db::set_blockchain_enabled(&pool, "tron", true)
                .await
                .expect("restore tron enabled");
            for key in [TEST_CHAIN, "worker_hang", "worker_test"] {
                let _ = sqlx::query("DELETE FROM blocks WHERE blockchain_key = $1")
                    .bind(key)
                    .execute(&pool)
                    .await;
                let _ = sqlx::query("DELETE FROM blockchains WHERE key = $1")
                    .bind(key)
                    .execute(&pool)
                    .await;
            }
        });
    })
    .join();
}

#[tokio::test]
async fn reconcile_starts_and_stops_worker_test_chain() {
    let _guard = WORKER_TEST_LOCK.lock().await;
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    let _restore = RestoreProductionChains { url: url.clone() };

    db::set_blockchain_enabled(&pool, "ethereum", false)
        .await
        .unwrap();
    db::set_blockchain_enabled(&pool, "tron", false)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ($1, 'Worker Supervisor', 'http://127.0.0.1:1', 'unknown', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE SET enabled = FALSE, adapter = 'unknown', node_url = 'http://127.0.0.1:1'",
    )
    .bind(TEST_CHAIN)
    .execute(&pool)
    .await
    .unwrap();

    let mut workers: HashMap<String, WorkerHandle> = HashMap::new();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    assert!(!workers.contains_key(TEST_CHAIN));

    db::set_blockchain_enabled(&pool, TEST_CHAIN, true)
        .await
        .unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    assert!(workers.contains_key(TEST_CHAIN));

    db::set_blockchain_enabled(&pool, TEST_CHAIN, false)
        .await
        .unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        reconcile_workers(&pool, &mut workers).await.unwrap();
        if !workers.contains_key(TEST_CHAIN) {
            break;
        }
        if tokio::time::Instant::now() > deadline {
            panic!("worker_supervisor handle остался после Stop");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!workers.contains_key(TEST_CHAIN));

    db::set_blockchain_enabled(&pool, "ethereum", true)
        .await
        .unwrap();
    db::set_blockchain_enabled(&pool, "tron", true)
        .await
        .unwrap();

    drop(_restore);
    assert!(
        db::get_blockchain(&pool, TEST_CHAIN)
            .await
            .unwrap()
            .is_none(),
        "после теста сеть worker_supervisor должна исчезнуть из blockchains"
    );
}

#[tokio::test]
async fn stop_does_not_block_reconcile_of_other_chain() {
    let _guard = WORKER_TEST_LOCK.lock().await;
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    let _restore = RestoreProductionChains { url: url.clone() };
    let previous_eth_rpc = std::env::var("ETH_RPC_URL").ok();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let hang_addr = listener.local_addr().unwrap();
    let hang_server = tokio::spawn(async move {
        loop {
            let Ok((_socket, _)) = listener.accept().await else {
                break;
            };
            std::future::pending::<()>().await;
        }
    });
    unsafe {
        std::env::set_var("ETH_RPC_URL", format!("http://{hang_addr}"));
    }

    const HANG_CHAIN: &str = "worker_hang";
    db::set_blockchain_enabled(&pool, "ethereum", false)
        .await
        .unwrap();
    db::set_blockchain_enabled(&pool, "tron", false)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES
             ($1, 'Worker Hang', $2, 'ethereum', 12, FALSE, 12),
             ($3, 'Worker Supervisor', 'http://127.0.0.1:1', 'unknown', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE
         SET enabled = FALSE, adapter = EXCLUDED.adapter, node_url = EXCLUDED.node_url",
    )
    .bind(HANG_CHAIN)
    .bind(format!("http://{hang_addr}"))
    .bind(TEST_CHAIN)
    .execute(&pool)
    .await
    .unwrap();

    let mut workers: HashMap<String, WorkerHandle> = HashMap::new();
    db::set_blockchain_enabled(&pool, HANG_CHAIN, true)
        .await
        .unwrap();
    db::set_blockchain_enabled(&pool, TEST_CHAIN, true)
        .await
        .unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    assert!(workers.contains_key(HANG_CHAIN));
    assert!(workers.contains_key(TEST_CHAIN));

    tokio::time::sleep(Duration::from_millis(300)).await;
    db::set_blockchain_enabled(&pool, HANG_CHAIN, false)
        .await
        .unwrap();

    tokio::time::timeout(
        Duration::from_secs(2),
        reconcile_workers(&pool, &mut workers),
    )
    .await
    .expect("Stop одной сети не должен блокировать reconcile")
    .unwrap();
    assert!(
        workers.contains_key(TEST_CHAIN),
        "воркер другой сети должен остаться запущенным"
    );
    assert!(
        !workers
            .get(TEST_CHAIN)
            .expect("handle другой сети")
            .join
            .is_finished(),
        "воркер другой сети не должен завершиться из-за Stop соседней"
    );

    db::set_blockchain_enabled(&pool, TEST_CHAIN, false)
        .await
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        reconcile_workers(&pool, &mut workers).await.unwrap();
        if workers.is_empty() {
            break;
        }
        if tokio::time::Instant::now() > deadline {
            for handle in workers.values() {
                handle.join.abort();
            }
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    hang_server.abort();
    unsafe {
        match previous_eth_rpc {
            Some(value) => std::env::set_var("ETH_RPC_URL", value),
            None => std::env::remove_var("ETH_RPC_URL"),
        }
    }
    db::set_blockchain_enabled(&pool, "ethereum", true)
        .await
        .unwrap();
    db::set_blockchain_enabled(&pool, "tron", true)
        .await
        .unwrap();
}

#[tokio::test]
async fn reconcile_restarts_finished_worker_after_disable_then_enable() {
    let _guard = WORKER_TEST_LOCK.lock().await;
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    let _restore = RestoreProductionChains { url: url.clone() };

    db::set_blockchain_enabled(&pool, "ethereum", false)
        .await
        .unwrap();
    db::set_blockchain_enabled(&pool, "tron", false)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ($1, 'Worker Supervisor', 'http://127.0.0.1:1', 'unknown', 12, FALSE, 1)
         ON CONFLICT (key) DO UPDATE SET enabled = FALSE, adapter = 'unknown', node_url = 'http://127.0.0.1:1', poll_interval_secs = 1",
    )
    .bind(TEST_CHAIN)
    .execute(&pool)
    .await
    .unwrap();

    let mut workers: HashMap<String, WorkerHandle> = HashMap::new();
    db::set_blockchain_enabled(&pool, TEST_CHAIN, true)
        .await
        .unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    assert!(workers.contains_key(TEST_CHAIN));

    db::set_blockchain_enabled(&pool, TEST_CHAIN, false)
        .await
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        if workers
            .get(TEST_CHAIN)
            .expect("handle remains until reconcile")
            .join
            .is_finished()
        {
            break;
        }
        if tokio::time::Instant::now() > deadline {
            panic!("worker_supervisor loop did not exit after disable");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    db::set_blockchain_enabled(&pool, TEST_CHAIN, true)
        .await
        .unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    let handle = workers
        .get(TEST_CHAIN)
        .expect("live worker after re-enable");
    assert!(
        !handle.join.is_finished(),
        "reconcile must start a live worker after the previous loop exited"
    );

    db::set_blockchain_enabled(&pool, TEST_CHAIN, false)
        .await
        .unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    db::set_blockchain_enabled(&pool, "ethereum", true)
        .await
        .unwrap();
    db::set_blockchain_enabled(&pool, "tron", true)
        .await
        .unwrap();
}
