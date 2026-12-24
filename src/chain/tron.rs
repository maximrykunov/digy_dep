use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use chrono::{TimeZone, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ChainBlock, ChainBlockFull, ChainClient, ChainLog, ChainTx, metadata, normalize_address,
};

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
        let value = self.post_value(method, body).await?;
        let block: TronBlock = serde_json::from_value(value)
            .with_context(|| format!("не удалось разобрать ответ {method}"))?;

        if block.block_id.is_none() || block.block_header.is_none() {
            return Err(anyhow!("Tron {method} вернул пустой блок"));
        }

        Ok(block)
    }

    async fn post_value(&self, method: &str, body: serde_json::Value) -> Result<Value> {
        let mut delay = Duration::from_millis(400);
        for attempt in 1..=5 {
            let response = self
                .http
                .post(self.wallet_url(method))
                .json(&body)
                .send()
                .await
                .with_context(|| format!("не удалось вызвать {method}"))?;

            if response.status().as_u16() == 429 && attempt < 5 {
                tokio::time::sleep(delay).await;
                delay *= 2;
                continue;
            }

            let response = response
                .error_for_status()
                .with_context(|| format!("Tron вернул ошибку HTTP для {method}"))?;

            return response
                .json()
                .await
                .with_context(|| format!("не удалось разобрать ответ {method}"));
        }

        Err(anyhow!("Tron {method}: слишком много запросов"))
    }
}

impl ChainClient for TronClient {
    async fn latest_block(&self) -> Result<ChainBlock> {
        self.post("getnowblock", json!({}))
            .await?
            .into_chain_block()
    }

    async fn block_by_number(&self, number: i64) -> Result<ChainBlock> {
        self.post(
            "getblock",
            json!({ "id_or_num": number.to_string(), "detail": false }),
        )
        .await?
        .into_chain_block()
    }

    async fn full_block_by_number(&self, number: i64) -> Result<ChainBlockFull> {
        let block = self
            .post_value("getblockbynum", json!({ "num": number }))
            .await?;
        let infos = self
            .post_value("gettransactioninfobyblocknum", json!({ "num": number }))
            .await?;
        let infos = infos.as_array().cloned().ok_or_else(|| {
            anyhow!("Tron gettransactioninfobyblocknum вернул не массив для блока {number}")
        })?;
        parse_tron_full_block(block, infos)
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

pub fn parse_tron_full_block(block: Value, infos: Vec<Value>) -> Result<ChainBlockFull> {
    let parsed: TronBlock =
        serde_json::from_value(block.clone()).context("не удалось разобрать блок Tron")?;
    let header = parsed.into_chain_block()?;

    let info_by_id: std::collections::HashMap<String, Value> = infos
        .into_iter()
        .filter_map(|info| {
            let id = info.get("id").and_then(Value::as_str)?.to_string();
            Some((id, info))
        })
        .collect();

    let mut transactions = Vec::new();
    for tx in block
        .get("transactions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let txid = tx
            .get("txID")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("в транзакции Tron нет txID"))?
            .to_string();
        let info = info_by_id.get(&txid);
        let contract = tx
            .pointer("/raw_data/contract/0")
            .cloned()
            .unwrap_or(Value::Null);
        let contract_type = contract.get("type").and_then(Value::as_str).unwrap_or("");
        let value_obj = contract
            .pointer("/parameter/value")
            .cloned()
            .unwrap_or(Value::Null);

        let (from, to, amount) = if contract_type == "TransferContract" {
            (
                value_obj
                    .get("owner_address")
                    .and_then(Value::as_str)
                    .map(|value| normalize_address("tron", value)),
                value_obj
                    .get("to_address")
                    .and_then(Value::as_str)
                    .map(|value| normalize_address("tron", value)),
                value_obj
                    .get("amount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    .to_string(),
            )
        } else {
            (
                value_obj
                    .get("owner_address")
                    .and_then(Value::as_str)
                    .map(|value| normalize_address("tron", value)),
                value_obj
                    .get("contract_address")
                    .or_else(|| value_obj.get("to_address"))
                    .and_then(Value::as_str)
                    .map(|value| normalize_address("tron", value)),
                "0".to_string(),
            )
        };

        let status = tx
            .pointer("/ret/0/contractRet")
            .and_then(Value::as_str)
            .or_else(|| {
                info.and_then(|value| value.pointer("/receipt/result"))
                    .and_then(Value::as_str)
            })
            .map(|value| {
                if value.eq_ignore_ascii_case("SUCCESS") {
                    "success".to_string()
                } else {
                    "failure".to_string()
                }
            });

        let logs = info
            .and_then(|value| value.get("log"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(parse_tron_log)
            .collect::<Result<Vec<_>>>()?;

        transactions.push(ChainTx {
            txid: txid.clone(),
            from,
            to,
            value: amount,
            execution_status: status,
            fee_raw: info
                .and_then(|value| value.get("fee"))
                .and_then(Value::as_u64)
                .map(|fee| fee.to_string()),
            logs,
            raw_data: json!({ "transaction": tx, "info": info }),
        });
    }

    Ok(ChainBlockFull {
        header,
        transactions,
    })
}

fn parse_tron_log(log: Value) -> Result<ChainLog> {
    let contract = log
        .get("address")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("в логе Tron нет address"))?;
    let topics = log
        .get("topics")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|topic| {
            topic.as_str().map(|value| {
                if value.starts_with("0x") {
                    value.to_string()
                } else {
                    format!("0x{value}")
                }
            })
        })
        .collect();
    let data = log
        .get("data")
        .and_then(Value::as_str)
        .map(|value| {
            if value.starts_with("0x") {
                value.to_string()
            } else {
                format!("0x{value}")
            }
        })
        .unwrap_or_else(|| "0x".to_string());

    Ok(ChainLog {
        contract: normalize_address("tron", contract),
        topics,
        data,
    })
}
