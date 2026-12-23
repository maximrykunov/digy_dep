use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use chrono::{TimeZone, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ChainBlock, ChainClient, metadata};

const RPC_TIMEOUT: Duration = Duration::from_secs(30);

pub struct EthClient {
    rpc_url: String,
    http: reqwest::Client,
}

impl EthClient {
    pub fn new(rpc_url: impl Into<String>) -> Self {
        Self {
            rpc_url: rpc_url.into(),
            http: reqwest::Client::builder()
                .timeout(RPC_TIMEOUT)
                .build()
                .expect("HTTP client for Ethereum RPC"),
        }
    }

    async fn rpc(&self, method: &str, params: Value) -> Result<Value> {
        let response = self
            .http
            .post(&self.rpc_url)
            .json(&json!({
                "jsonrpc": "2.0",
                "method": method,
                "params": params,
                "id": 1
            }))
            .send()
            .await
            .with_context(|| format!("не удалось вызвать {method}"))?
            .error_for_status()
            .with_context(|| format!("RPC вернул ошибку HTTP для {method}"))?;

        let body: JsonRpcResponse = response
            .json()
            .await
            .with_context(|| format!("не удалось разобрать ответ {method}"))?;

        if let Some(error) = body.error {
            return Err(anyhow!("RPC {method}: {}", error.message));
        }

        body.result
            .ok_or_else(|| anyhow!("RPC {method} вернул пустой result"))
    }
}

impl ChainClient for EthClient {
    async fn latest_block(&self) -> Result<ChainBlock> {
        self.fetch_block(json!("latest")).await
    }

    async fn block_by_number(&self, number: i64) -> Result<ChainBlock> {
        self.fetch_block(json!(format!("0x{number:x}"))).await
    }
}

impl EthClient {
    async fn fetch_block(&self, block_id: Value) -> Result<ChainBlock> {
        let result = self
            .rpc("eth_getBlockByNumber", json!([block_id, false]))
            .await?;
        let block: EthBlock =
            serde_json::from_value(result).context("не удалось разобрать блок Ethereum")?;

        let number = parse_hex_i64(&block.number)?;
        let timestamp = parse_hex_i64(&block.timestamp)?;
        let issued_at = Utc
            .timestamp_opt(timestamp, 0)
            .single()
            .ok_or_else(|| anyhow!("некорректный timestamp блока Ethereum"))?;

        Ok(ChainBlock {
            number,
            hash: block.hash,
            issued_at,
            metadata: metadata(block.parent_hash, timestamp),
        })
    }
}

#[derive(Deserialize)]
struct JsonRpcResponse {
    result: Option<Value>,
    error: Option<JsonRpcError>,
}

#[derive(Deserialize)]
struct JsonRpcError {
    message: String,
}

#[derive(Deserialize)]
struct EthBlock {
    number: String,
    hash: String,
    #[serde(rename = "parentHash")]
    parent_hash: String,
    timestamp: String,
}

fn parse_hex_i64(value: &str) -> Result<i64> {
    let hex = value.strip_prefix("0x").unwrap_or(value);
    i64::from_str_radix(hex, 16).with_context(|| format!("некорректное hex-число {value}"))
}
