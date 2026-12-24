use std::collections::HashSet;

use chrono::{TimeZone, Utc};
use digy_dep::chain::{ChainBlock, ChainBlockFull, ChainLog, ChainTx};
use digy_dep::processing::scan::{ScanAsset, scan_block};
use serde_json::json;

const WATCH: &str = "0x1111111111111111111111111111111111111111";
const FROM: &str = "0x2222222222222222222222222222222222222222";
const OTHER: &str = "0x3333333333333333333333333333333333333333";
const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
const TRANSFER_TOPIC: &str = "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";

fn header() -> ChainBlock {
    ChainBlock {
        number: 10,
        hash: "h10".to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
        metadata: json!({"parent_hash": "p", "timestamp": 1_700_000_000}),
    }
}

fn assets() -> Vec<ScanAsset> {
    vec![
        ScanAsset {
            key: "eth_tx_scan".to_string(),
            is_native: true,
            token_contract_address: None,
            decimals: 18,
            enabled: true,
        },
        ScanAsset {
            key: "usdt_tx_scan".to_string(),
            is_native: false,
            token_contract_address: Some(USDT.to_string()),
            decimals: 6,
            enabled: true,
        },
    ]
}

fn topic_address(address: &str) -> String {
    format!(
        "0x000000000000000000000000{}",
        address.trim_start_matches("0x")
    )
}

fn native_tx(txid: &str, from: &str, to: &str, value: &str, status: &str) -> ChainTx {
    ChainTx {
        txid: txid.to_string(),
        from: Some(from.to_string()),
        to: Some(to.to_string()),
        value: value.to_string(),
        execution_status: Some(status.to_string()),
        fee_raw: Some("21000".to_string()),
        logs: vec![],
        raw_data: json!({"hash": txid}),
    }
}

#[test]
fn native_transfer_to_watched_address_is_relevant() {
    let watched = HashSet::from([WATCH.to_string()]);
    let block = ChainBlockFull {
        header: header(),
        transactions: vec![native_tx(
            "0xnative",
            FROM,
            WATCH,
            "1000000000000000000",
            "success",
        )],
    };

    let found = scan_block(&block, &watched, &assets());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].txid, "0xnative");
    assert_eq!(found[0].transfers.len(), 1);
    assert_eq!(found[0].transfers[0].asset_blockchain_key, "eth_tx_scan");
    assert_eq!(found[0].transfers[0].amount.to_string(), "1");
}

#[test]
fn token_transfer_log_to_watched_address_is_relevant() {
    let watched = HashSet::from([WATCH.to_string()]);
    let block = ChainBlockFull {
        header: header(),
        transactions: vec![ChainTx {
            txid: "0xtoken".to_string(),
            from: Some(FROM.to_string()),
            to: Some(USDT.to_string()),
            value: "0".to_string(),
            execution_status: Some("success".to_string()),
            fee_raw: Some("50000".to_string()),
            logs: vec![ChainLog {
                contract: USDT.to_string(),
                topics: vec![
                    TRANSFER_TOPIC.to_string(),
                    topic_address(FROM),
                    topic_address(WATCH),
                ],
                data: "0x0f4240".to_string(),
            }],
            raw_data: json!({"hash": "0xtoken"}),
        }],
    };

    let found = scan_block(&block, &watched, &assets());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].transfers.len(), 1);
    assert_eq!(found[0].transfers[0].asset_blockchain_key, "usdt_tx_scan");
    assert_eq!(found[0].transfers[0].to, WATCH);
    assert_eq!(found[0].transfers[0].amount.to_string(), "1");
}

#[test]
fn unrelated_transaction_is_skipped() {
    let watched = HashSet::from([WATCH.to_string()]);
    let block = ChainBlockFull {
        header: header(),
        transactions: vec![native_tx("0xother", FROM, OTHER, "1", "success")],
    };

    assert!(scan_block(&block, &watched, &assets()).is_empty());
}

#[test]
fn disabled_processing_address_is_not_watched() {
    let watched = HashSet::new();
    let block = ChainBlockFull {
        header: header(),
        transactions: vec![native_tx("0xnative", FROM, WATCH, "1", "success")],
    };

    assert!(scan_block(&block, &watched, &assets()).is_empty());
}

#[test]
fn beacon_withdrawal_to_watched_address_is_relevant() {
    let watched = HashSet::from([WATCH.to_string()]);
    let block = ChainBlockFull {
        header: header(),
        transactions: vec![ChainTx {
            txid: "withdrawal:1".to_string(),
            from: Some("0x0000000000000000000000000000000000000000".to_string()),
            to: Some(WATCH.to_string()),
            value: "10849442000000000".to_string(),
            execution_status: Some("success".to_string()),
            fee_raw: None,
            logs: vec![],
            raw_data: json!({"withdrawal": {"index": "0x1"}}),
        }],
    };

    let found = scan_block(&block, &watched, &assets());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].txid, "withdrawal:1");
    assert_eq!(found[0].transfers.len(), 1);
    assert_eq!(found[0].transfers[0].to, WATCH);
    assert_eq!(found[0].transfers[0].amount, "0.010849442");
}

#[test]
fn failed_transaction_is_kept_without_requiring_transfer_save() {
    let watched = HashSet::from([WATCH.to_string()]);
    let block = ChainBlockFull {
        header: header(),
        transactions: vec![native_tx("0xfail", FROM, WATCH, "1", "failure")],
    };

    let found = scan_block(&block, &watched, &assets());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].execution_status.as_deref(), Some("failure"));
}
