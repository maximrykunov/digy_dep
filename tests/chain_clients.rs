use digy_dep::chain::{ChainClient, EthClient, TronClient, resolve_rpc_url};

fn rpc_url(var: &str) -> String {
    dotenvy::dotenv().ok();
    std::env::var(var).unwrap_or_else(|_| panic!("нет {var}: положите RPC URL в .env"))
}

fn assert_header_without_transactions(block: &digy_dep::chain::ChainBlock) {
    assert!(block.number >= 0);
    assert!(!block.hash.is_empty());
    assert!(
        block
            .metadata
            .get("parent_hash")
            .and_then(|value| value.as_str())
            .is_some()
    );
    assert!(block.metadata.get("timestamp").is_some());
    assert!(block.metadata.get("transactions").is_none());
}

#[test]
fn env_rpc_url_wins_over_database_url() {
    let url = resolve_rpc_url(Some("https://env.example/rpc"), "https://db.example/rpc").unwrap();
    assert_eq!(url, "https://env.example/rpc");
}

#[test]
fn empty_env_rpc_url_falls_back_to_database_url() {
    let url = resolve_rpc_url(Some("  "), "https://db.example/rpc").unwrap();
    assert_eq!(url, "https://db.example/rpc");
}

#[test]
fn missing_env_rpc_url_falls_back_to_database_url() {
    let url = resolve_rpc_url(None, "https://db.example/rpc").unwrap();
    assert_eq!(url, "https://db.example/rpc");
}

#[tokio::test]
async fn eth_client_reads_latest_block() {
    let client = EthClient::new(rpc_url("ETH_RPC_URL"));
    let block = client.latest_block().await.unwrap();

    assert!(block.number > 0);
    assert_header_without_transactions(&block);
}

#[tokio::test]
async fn eth_client_reads_block_by_number() {
    let client = EthClient::new(rpc_url("ETH_RPC_URL"));
    let block = client.block_by_number(1).await.unwrap();

    assert_eq!(block.number, 1);
    assert_eq!(
        block.hash,
        "0x88e96d4537bea4d9c05d12549907b32561d3bf31f45aae734cdc119f13406cb6"
    );
    assert_header_without_transactions(&block);
}

#[tokio::test]
async fn tron_client_reads_latest_block() {
    let client = TronClient::new(rpc_url("TRON_RPC_URL"));
    let block = client.latest_block().await.unwrap();

    assert!(block.number > 0);
    assert_header_without_transactions(&block);
}

#[tokio::test]
async fn tron_client_reads_block_by_number() {
    let client = TronClient::new(rpc_url("TRON_RPC_URL"));
    let block = client.block_by_number(1).await.unwrap();

    assert_eq!(block.number, 1);
    assert_eq!(
        block.hash,
        "00000000000000010ff5414c5cfbe9eae982e8cef7eb2399a39118e1206c8247"
    );
    assert_header_without_transactions(&block);
}

#[tokio::test]
async fn eth_client_reads_full_block_by_number() {
    let client = EthClient::new(rpc_url("ETH_RPC_URL"));
    let header = client.block_by_number(1).await.unwrap();
    let full = client.full_block_by_number(1).await.unwrap();

    assert_eq!(full.header.number, 1);
    assert_eq!(full.header.hash, header.hash);
}

#[tokio::test]
async fn tron_client_reads_full_block_by_number() {
    let client = TronClient::new(rpc_url("TRON_RPC_URL"));
    let header = client.block_by_number(1).await.unwrap();
    let full = client.full_block_by_number(1).await.unwrap();

    assert_eq!(full.header.number, 1);
    assert_eq!(full.header.hash, header.hash);
}

#[tokio::test]
async fn tron_client_reads_full_tip_in_batch() {
    let client = TronClient::new(rpc_url("TRON_RPC_URL"));
    let header = client.latest_block().await.unwrap();
    let started = std::time::Instant::now();
    let full = client.full_block_by_number(header.number).await.unwrap();

    assert_eq!(full.header.number, header.number);
    assert_eq!(full.header.hash, header.hash);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(15),
        "полный tip Tron должен читаться пакетно, а не по одной транзакции"
    );
}
