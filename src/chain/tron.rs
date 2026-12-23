use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use chrono::{TimeZone, Utc};
use serde::Deserialize;
use serde_json::json;

use super::{ChainBlock, ChainClient, metadata};

const RPC_TIMEOUT: Duration = Duration::from_secs(30);

pub struct TronClient {
    rpc_url: String,
    http: reqwest::Client,
}

impl TronClient {
    pub fn new(rpc_url: impl Into<String>) -> Self {
        Self {
            rpc_url: rpc_url.into(),
            http: reqwest::Client::builder()
                .timeout(RPC_TIMEOUT)
                .build()
                .expect("HTTP client for Tron RPC"),
        }
    }

    fn wallet_url(&self, method: &str) -> String {
        format!("{}/wallet/{method}", self.rpc_url.trim_end_matches('/'))
    }

    async fn post(&self, method: &str, body: serde_json::Value) -> Result<TronBlock> {
        let response = self
            .http
            .post(self.wallet_url(method))
            .json(&body)
            .send()
            .await
            .with_context(|| format!("не удалось вызвать {method}"))?
            .error_for_status()
            .with_context(|| format!("Tron вернул ошибку HTTP для {method}"))?;

        let block: TronBlock = response
            .json()
            .await
            .with_context(|| format!("не удалось разобрать ответ {method}"))?;

        if block.block_id.is_none() || block.block_header.is_none() {
            return Err(anyhow!("Tron {method} вернул пустой блок"));
        }

        Ok(block)
    }
}

impl ChainClient for TronClient {
    async fn latest_block(&self) -> Result<ChainBlock> {
        self.post("getnowblock", json!({}))
            .await?
            .into_chain_block()
    }

    async fn block_by_number(&self, number: i64) -> Result<ChainBlock> {
        self.post("getblockbynum", json!({ "num": number }))
            .await?
            .into_chain_block()
    }
}

#[derive(Deserialize)]
struct TronBlock {
    #[serde(rename = "blockID")]
    block_id: Option<String>,
    block_header: Option<TronBlockHeader>,
}

#[derive(Deserialize)]
struct TronBlockHeader {
    raw_data: TronBlockRaw,
}

#[derive(Deserialize)]
struct TronBlockRaw {
    number: Option<i64>,
    timestamp: i64,
    #[serde(rename = "parentHash")]
    parent_hash: String,
}

impl TronBlock {
    fn into_chain_block(self) -> Result<ChainBlock> {
        let hash = self
            .block_id
            .ok_or_else(|| anyhow!("в блоке Tron нет blockID"))?;
        let raw = self
            .block_header
            .ok_or_else(|| anyhow!("в блоке Tron нет block_header"))?
            .raw_data;
        let timestamp_secs = raw.timestamp / 1000;
        let issued_at = Utc
            .timestamp_opt(timestamp_secs, 0)
            .single()
            .ok_or_else(|| anyhow!("некорректный timestamp блока Tron"))?;

        Ok(ChainBlock {
            number: raw.number.unwrap_or(0),
            hash,
            issued_at,
            metadata: metadata(raw.parent_hash, raw.timestamp),
        })
    }
}
