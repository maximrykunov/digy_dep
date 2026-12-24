use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use chrono::{TimeZone, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ChainBlock, ChainBlockFull, ChainClient, ChainLog, ChainTx, metadata, normalize_address,
};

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
        let mut delay = Duration::from_millis(400);
        for attempt in 1..=5 {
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
                .with_context(|| format!("не удалось вызвать {method}"))?;

            if response.status().as_u16() == 429 && attempt < 5 {
                tokio::time::sleep(delay).await;
                delay *= 2;
                continue;
            }

            let response = response
                .error_for_status()
                .with_context(|| format!("RPC вернул ошибку HTTP для {method}"))?;

            let body: JsonRpcResponse = response
                .json()
                .await
                .with_context(|| format!("не удалось разобрать ответ {method}"))?;

            if let Some(error) = body.error {
                return Err(anyhow!("RPC {method}: {}", error.message));
            }

            return body
                .result
                .ok_or_else(|| anyhow!("RPC {method} вернул пустой result"));
        }

        Err(anyhow!("RPC {method}: слишком много запросов"))
    }
}

impl ChainClient for EthClient {
    async fn latest_block(&self) -> Result<ChainBlock> {
        self.fetch_block(json!("latest")).await
    }

    async fn block_by_number(&self, number: i64) -> Result<ChainBlock> {
        self.fetch_block(json!(format!("0x{number:x}"))).await
    }

    async fn full_block_by_number(&self, number: i64) -> Result<ChainBlockFull> {
        let block = self
            .rpc(
                "eth_getBlockByNumber",
                json!([format!("0x{number:x}"), true]),
            )
            .await?;
        let receipts = self
            .rpc("eth_getBlockReceipts", json!([format!("0x{number:x}")]))
            .await?;
        let receipts = receipts.as_array().cloned().ok_or_else(|| {
            anyhow!("RPC eth_getBlockReceipts вернул не массив для блока {number}")
        })?;
        parse_eth_full_block(block, receipts)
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

pub fn parse_eth_full_block(block: Value, receipts: Vec<Value>) -> Result<ChainBlockFull> {
    let header_src: EthBlock =
        serde_json::from_value(block.clone()).context("не удалось разобрать блок Ethereum")?;
    let number = parse_hex_i64(&header_src.number)?;
    let timestamp = parse_hex_i64(&header_src.timestamp)?;
    let issued_at = Utc
        .timestamp_opt(timestamp, 0)
        .single()
        .ok_or_else(|| anyhow!("некорректный timestamp блока Ethereum"))?;

    let header = ChainBlock {
        number,
        hash: header_src.hash,
        issued_at,
        metadata: metadata(header_src.parent_hash, timestamp),
    };

    let receipt_by_hash: std::collections::HashMap<String, Value> = receipts
        .into_iter()
        .filter_map(|receipt| {
            let hash = receipt
                .get("transactionHash")
                .and_then(Value::as_str)?
                .to_ascii_lowercase();
            Some((hash, receipt))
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
            .get("hash")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("в транзакции Ethereum нет hash"))?
            .to_string();
        let receipt = receipt_by_hash.get(&txid.to_ascii_lowercase());
        let status = receipt
            .and_then(|value| value.get("status"))
            .and_then(Value::as_str)
            .map(|status| {
                if status == "0x1" || status == "1" {
                    "success".to_string()
                } else {
                    "failure".to_string()
                }
            });
        let fee_raw = receipt.and_then(eth_fee_raw);
        let logs = receipt
            .and_then(|value| value.get("logs"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(parse_eth_log)
            .collect::<Result<Vec<_>>>()?;

        transactions.push(ChainTx {
            txid: txid.clone(),
            from: tx
                .get("from")
                .and_then(Value::as_str)
                .map(|value| normalize_address("ethereum", value)),
            to: tx
                .get("to")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(|value| normalize_address("ethereum", value)),
            value: parse_hex_u128(tx.get("value").and_then(Value::as_str).unwrap_or("0x0"))?
                .to_string(),
            execution_status: status,
            fee_raw,
            logs,
            raw_data: json!({ "transaction": tx, "receipt": receipt }),
        });
    }

    for withdrawal in block
        .get("withdrawals")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        transactions.push(withdrawal_tx(withdrawal)?);
    }

    Ok(ChainBlockFull {
        header,
        transactions,
    })
}

fn withdrawal_tx(withdrawal: Value) -> Result<ChainTx> {
    let index = parse_hex_u128(
        withdrawal
            .get("index")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("в withdrawal Ethereum нет index"))?,
    )?;
    let address = withdrawal
        .get("address")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("в withdrawal Ethereum нет address"))?;
    let amount_gwei = parse_hex_u128(
        withdrawal
            .get("amount")
            .and_then(Value::as_str)
            .unwrap_or("0x0"),
    )?;
    let amount_wei = amount_gwei
        .checked_mul(1_000_000_000)
        .ok_or_else(|| anyhow!("слишком большая сумма withdrawal"))?;

    Ok(ChainTx {
        txid: format!("withdrawal:{index}"),
        from: Some("0x0000000000000000000000000000000000000000".to_string()),
        to: Some(normalize_address("ethereum", address)),
        value: amount_wei.to_string(),
        execution_status: Some("success".to_string()),
        fee_raw: None,
        logs: Vec::new(),
        raw_data: json!({ "withdrawal": withdrawal }),
    })
}

fn parse_eth_log(log: Value) -> Result<ChainLog> {
    let contract = log
        .get("address")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("в логе Ethereum нет address"))?;
    let topics = log
        .get("topics")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|topic| topic.as_str().map(str::to_string))
        .collect();
    let data = log
        .get("data")
        .and_then(Value::as_str)
        .unwrap_or("0x")
        .to_string();
    Ok(ChainLog {
        contract: normalize_address("ethereum", contract),
        topics,
        data,
    })
}

fn eth_fee_raw(receipt: &Value) -> Option<String> {
    let gas_used = parse_hex_u128(receipt.get("gasUsed")?.as_str()?).ok()?;
    let gas_price = parse_hex_u128(
        receipt
            .get("effectiveGasPrice")
            .or_else(|| receipt.get("gasPrice"))?
            .as_str()?,
    )
    .ok()?;
    Some((gas_used * gas_price).to_string())
}

fn parse_hex_u128(value: &str) -> Result<u128> {
    let hex = value.strip_prefix("0x").unwrap_or(value);
    if hex.is_empty() {
        return Ok(0);
    }
    u128::from_str_radix(hex, 16).with_context(|| format!("некорректное hex-число {value}"))
}
