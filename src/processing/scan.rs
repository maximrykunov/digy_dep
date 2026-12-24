use std::collections::HashSet;

use crate::chain::{ChainBlockFull, ChainLog, ChainTx, normalize_address};

pub const ROLE_FROM: i32 = 0;
pub const ROLE_TO: i32 = 1;
pub const ROLE_CONTRACT: i32 = 2;

const TRANSFER_TOPIC: &str = "ddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";

#[derive(Debug, Clone)]
pub struct ScanAsset {
    pub key: String,
    pub is_native: bool,
    pub token_contract_address: Option<String>,
    pub decimals: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct RelevantTransfer {
    pub from: String,
    pub to: String,
    pub amount: String,
    pub asset_blockchain_key: String,
    pub contract: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RelevantTx {
    pub txid: String,
    pub execution_status: Option<String>,
    pub fee_raw: Option<String>,
    pub raw_data: serde_json::Value,
    pub transfers: Vec<RelevantTransfer>,
    pub roles: Vec<(String, i32)>,
}

pub fn scan_block(
    block: &ChainBlockFull,
    watched: &HashSet<String>,
    assets: &[ScanAsset],
) -> Vec<RelevantTx> {
    block
        .transactions
        .iter()
        .filter_map(|tx| scan_tx(tx, watched, assets))
        .collect()
}

fn scan_tx(tx: &ChainTx, watched: &HashSet<String>, assets: &[ScanAsset]) -> Option<RelevantTx> {
    let mut transfers = Vec::new();
    let mut roles = Vec::new();

    if let Some(native) = assets.iter().find(|asset| asset.enabled && asset.is_native) {
        if let (Some(from), Some(to)) = (&tx.from, &tx.to) {
            if is_positive(&tx.value) {
                transfers.push(RelevantTransfer {
                    from: from.clone(),
                    to: to.clone(),
                    amount: raw_to_amount(&tx.value, native.decimals),
                    asset_blockchain_key: native.key.clone(),
                    contract: None,
                });
                roles.push((from.clone(), ROLE_FROM));
                roles.push((to.clone(), ROLE_TO));
            }
        }
    }

    for log in &tx.logs {
        if let Some(transfer) = token_transfer(log, assets) {
            roles.push((transfer.from.clone(), ROLE_FROM));
            roles.push((transfer.to.clone(), ROLE_TO));
            if let Some(contract) = &transfer.contract {
                roles.push((contract.clone(), ROLE_CONTRACT));
            }
            transfers.push(transfer);
        }
    }

    let interesting = transfers
        .iter()
        .any(|transfer| watched.contains(&transfer.from) || watched.contains(&transfer.to));

    if !interesting {
        return None;
    }

    if tx.execution_status.as_deref() == Some("failure") {
        transfers.clear();
    }

    Some(RelevantTx {
        txid: tx.txid.clone(),
        execution_status: tx.execution_status.clone(),
        fee_raw: tx.fee_raw.clone(),
        raw_data: tx.raw_data.clone(),
        transfers,
        roles,
    })
}

fn token_transfer(log: &ChainLog, assets: &[ScanAsset]) -> Option<RelevantTransfer> {
    let asset = assets.iter().find(|asset| {
        asset.enabled
            && asset
                .token_contract_address
                .as_ref()
                .is_some_and(|contract| contract == &log.contract)
    })?;

    let topic0 = log
        .topics
        .first()?
        .trim_start_matches("0x")
        .to_ascii_lowercase();
    if topic0 != TRANSFER_TOPIC || log.topics.len() < 3 {
        return None;
    }

    let adapter = if log.contract.starts_with('T') {
        "tron"
    } else {
        "ethereum"
    };
    let from = topic_to_address(adapter, &log.topics[1]);
    let to = topic_to_address(adapter, &log.topics[2]);
    let raw = parse_log_amount(&log.data)?;
    if !is_positive(&raw) {
        return None;
    }

    Some(RelevantTransfer {
        from,
        to,
        amount: raw_to_amount(&raw, asset.decimals),
        asset_blockchain_key: asset.key.clone(),
        contract: Some(log.contract.clone()),
    })
}

fn topic_to_address(adapter: &str, topic: &str) -> String {
    let hex = topic.trim_start_matches("0x");
    let tail = if hex.len() >= 40 {
        &hex[hex.len() - 40..]
    } else {
        hex
    };
    if adapter == "ethereum" {
        normalize_address("ethereum", &format!("0x{tail}"))
    } else {
        normalize_address("tron", tail)
    }
}

fn parse_log_amount(data: &str) -> Option<String> {
    let hex = data.trim_start_matches("0x");
    if hex.is_empty() {
        return Some("0".to_string());
    }
    u128::from_str_radix(hex, 16)
        .ok()
        .map(|value| value.to_string())
}

fn is_positive(raw: &str) -> bool {
    raw.parse::<u128>().ok().is_some_and(|value| value > 0)
}

fn raw_to_amount(raw: &str, decimals: i32) -> String {
    let value = raw.parse::<u128>().unwrap_or(0);
    let decimals = decimals.max(0) as u32;
    if decimals == 0 {
        return value.to_string();
    }
    let scale = 10u128.pow(decimals);
    let whole = value / scale;
    let frac = value % scale;
    if frac == 0 {
        whole.to_string()
    } else {
        let mut frac_str = format!("{frac:0width$}", width = decimals as usize);
        while frac_str.ends_with('0') {
            frac_str.pop();
        }
        format!("{whole}.{frac_str}")
    }
}
