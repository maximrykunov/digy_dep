mod common;

use digy_dep::db;
use serde_json::json;
use tokio::sync::Mutex;

use common::TestPool;

const TEST_CHAIN: &str = "addresses_admin";
static ADDRESSES_TEST_LOCK: Mutex<()> = Mutex::const_new(());

async fn pool() -> TestPool {
    let pool = TestPool::open(TEST_CHAIN, &ADDRESSES_TEST_LOCK).await;
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ('addresses_admin', 'Addresses Admin', 'http://example', 'ethereum', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE
         SET enabled = FALSE",
    )
    .execute(&*pool)
    .await
    .unwrap();
    pool
}

async fn insert_address(
    pool: &sqlx::PgPool,
    address: &str,
    address_type: &str,
    status: &str,
) -> i64 {
    db::create_address(
        pool,
        TEST_CHAIN,
        address,
        address_type,
        status,
        false,
        None,
        &json!({}),
        None,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn first_page_returns_at_most_fifty_and_total_count() {
    let pool = pool().await;
    insert_address(&*pool, "0xaaa", "deposit", "active").await;
    insert_address(&*pool, "0xbbb", "withdraw", "free").await;
    insert_address(&*pool, "0xccc", "service", "archived").await;

    let total = db::count_addresses(&*pool, None, None).await.unwrap();
    let page = db::list_addresses_page(&*pool, None, None, None, None, 50, 0)
        .await
        .unwrap();

    assert!(total >= 3);
    assert!(page.len() <= 50);
    assert_eq!(page.len() as i64, total.min(50));
}

#[tokio::test]
async fn chain_and_type_filters_narrow_list_and_count() {
    let pool = pool().await;
    insert_address(&*pool, "0xaaa", "deposit", "active").await;
    insert_address(&*pool, "0xbbb", "withdraw", "free").await;
    insert_address(&*pool, "0xccc", "deposit", "archived").await;

    let chain_total = db::count_addresses(&*pool, Some(TEST_CHAIN), None)
        .await
        .unwrap();
    let chain_page = db::list_addresses_page(&*pool, Some(TEST_CHAIN), None, None, None, 50, 0)
        .await
        .unwrap();
    assert_eq!(chain_total, 3);
    assert_eq!(chain_page.len(), 3);
    assert!(
        chain_page
            .iter()
            .all(|row| row.blockchain_key == TEST_CHAIN)
    );

    let deposit_total = db::count_addresses(&*pool, Some(TEST_CHAIN), Some("deposit"))
        .await
        .unwrap();
    let deposit_page =
        db::list_addresses_page(&*pool, Some(TEST_CHAIN), Some("deposit"), None, None, 50, 0)
            .await
            .unwrap();
    assert_eq!(deposit_total, 2);
    assert_eq!(deposit_page.len(), 2);
    assert!(deposit_page.iter().all(|row| row.address_type == "deposit"));

    let unknown_total = db::count_addresses(&*pool, Some("missing_chain"), Some("deposit"))
        .await
        .unwrap();
    assert_eq!(unknown_total, 0);
}

#[tokio::test]
async fn addresses_can_be_sorted_by_address() {
    let pool = pool().await;
    insert_address(&*pool, "0xccc", "deposit", "active").await;
    insert_address(&*pool, "0xaaa", "withdraw", "free").await;
    insert_address(&*pool, "0xbbb", "service", "archived").await;

    let asc = db::list_addresses_page(
        &*pool,
        Some(TEST_CHAIN),
        None,
        Some("address"),
        Some("asc"),
        50,
        0,
    )
    .await
    .unwrap();
    let desc = db::list_addresses_page(
        &*pool,
        Some(TEST_CHAIN),
        None,
        Some("address"),
        Some("desc"),
        50,
        0,
    )
    .await
    .unwrap();

    assert_eq!(
        asc.iter()
            .map(|row| row.address.as_str())
            .collect::<Vec<_>>(),
        vec!["0xaaa", "0xbbb", "0xccc"]
    );
    assert_eq!(
        desc.iter()
            .map(|row| row.address.as_str())
            .collect::<Vec<_>>(),
        vec!["0xccc", "0xbbb", "0xaaa"]
    );
}

#[tokio::test]
async fn create_and_get_address() {
    let pool = pool().await;
    let id = db::create_address(
        &*pool,
        TEST_CHAIN,
        "0xabc",
        "deposit",
        "active",
        true,
        Some("hot wallet"),
        &json!({"label": "main"}),
        Some(7),
    )
    .await
    .unwrap();

    let row = db::get_address(&*pool, id)
        .await
        .unwrap()
        .expect("created address");
    assert_eq!(row.blockchain_key, TEST_CHAIN);
    assert_eq!(row.address, "0xabc");
    assert_eq!(row.address_type, "deposit");
    assert_eq!(row.status, "active");
    assert!(row.blockchain_processing_enabled);
    assert_eq!(row.comment.as_deref(), Some("hot wallet"));
    assert_eq!(row.metadata["label"], "main");
    assert_eq!(row.cluster_id, Some(7));
}

#[tokio::test]
async fn get_address_missing_returns_none() {
    let pool = pool().await;
    let row = db::get_address(&*pool, 9_000_000_001).await.unwrap();
    assert!(row.is_none());
}

#[tokio::test]
async fn update_keeps_encrypted_secrets() {
    let pool = pool().await;
    let id = insert_address(&*pool, "0xsec", "deposit", "active").await;
    sqlx::query("UPDATE addresses SET encrypted_secrets = $2 WHERE id = $1")
        .bind(id)
        .bind(json!({"cipher": "keep-me"}))
        .execute(&*pool)
        .await
        .unwrap();

    let updated = db::update_address(
        &*pool,
        id,
        TEST_CHAIN,
        "0xsec",
        "withdraw",
        "archived",
        true,
        Some("moved"),
        &json!({"label": "cold"}),
        None,
    )
    .await
    .unwrap();
    assert!(updated);

    let row = db::get_address(&*pool, id).await.unwrap().expect("updated");
    assert_eq!(row.address_type, "withdraw");
    assert_eq!(row.status, "archived");
    assert_eq!(row.comment.as_deref(), Some("moved"));

    let secrets: Option<serde_json::Value> =
        sqlx::query_scalar("SELECT encrypted_secrets FROM addresses WHERE id = $1")
            .bind(id)
            .fetch_one(&*pool)
            .await
            .unwrap();
    assert_eq!(secrets, Some(json!({"cipher": "keep-me"})));
}

#[tokio::test]
async fn duplicate_chain_address_is_unique_violation() {
    let pool = pool().await;
    insert_address(&*pool, "0xdub", "deposit", "active").await;
    let error = db::create_address(
        &*pool,
        TEST_CHAIN,
        "0xdub",
        "withdraw",
        "free",
        false,
        None,
        &json!({}),
        None,
    )
    .await
    .expect_err("duplicate");

    let unique = error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<sqlx::Error>())
        .any(|db_error| {
            db_error
                .as_database_error()
                .and_then(|database| database.code())
                .as_deref()
                == Some("23505")
        });
    assert!(unique);
}
