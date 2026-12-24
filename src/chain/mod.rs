mod address;
mod eth;
mod tron;

use anyhow::{Result, bail};
use chrono::{DateTime, Utc};
use serde_json::Value;

pub use address::normalize_address;
pub use eth::{EthClient, parse_eth_full_block};
pub use tron::{TronClient, parse_tron_full_block};

#[derive(Debug, Clone)]
pub struct ChainBlock {
    pub number: i64,
    pub hash: String,
    pub issued_at: DateTime<Utc>,
    pub metadata: Value,
}

#[derive(Debug, Clone)]
pub struct ChainLog {
    pub contract: String,
    pub topics: Vec<String>,
    pub data: String,
}

#[derive(Debug, Clone)]
pub struct ChainTx {
    pub txid: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub value: String,
    pub execution_status: Option<String>,
    pub fee_raw: Option<String>,
    pub logs: Vec<ChainLog>,
    pub raw_data: Value,
}

#[derive(Debug, Clone)]
pub struct ChainBlockFull {
    pub header: ChainBlock,
    pub transactions: Vec<ChainTx>,
}

pub trait ChainClient {
    fn latest_block(&self) -> impl std::future::Future<Output = Result<ChainBlock>> + Send;
    fn block_by_number(
        &self,
        number: i64,
    ) -> impl std::future::Future<Output = Result<ChainBlock>> + Send;
    fn full_block_by_number(
        &self,
        number: i64,
    ) -> impl std::future::Future<Output = Result<ChainBlockFull>> + Send;
}

pub fn resolve_rpc_url(env_url: Option<&str>, db_node_url: &str) -> Result<String> {
    if let Some(url) = env_url.map(str::trim).filter(|url| !url.is_empty()) {
        return Ok(url.to_string());
    }

    let db_node_url = db_node_url.trim();
    if db_node_url.is_empty() {
        bail!("нет RPC URL: задайте переменную окружения или node_url в базе");
    }

    Ok(db_node_url.to_string())
}

pub fn env_rpc_url(adapter: &str) -> Option<String> {
    let key = match adapter {
        "ethereum" => "ETH_RPC_URL",
        "tron" => "TRON_RPC_URL",
        _ => return None,
    };

    std::env::var(key).ok()
}

pub fn rpc_url_for_chain(adapter: &str, db_node_url: &str) -> Result<String> {
    resolve_rpc_url(env_rpc_url(adapter).as_deref(), db_node_url)
}

pub(crate) fn metadata(parent_hash: impl Into<String>, timestamp: i64) -> Value {
    serde_json::json!({
        "parent_hash": parent_hash.into(),
        "timestamp": timestamp,
    })
}
