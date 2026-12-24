use chrono::{TimeZone, Utc};
use digy_dep::chain::{
    ChainBlock, ChainClient, normalize_address, parse_eth_full_block, parse_tron_full_block,
};
use digy_dep::worker::fake::FakeClient;
use serde_json::json;

#[test]
fn ethereum_address_is_lowercased() {
    assert_eq!(
        normalize_address("ethereum", "0xAbCDEF0000000000000000000000000000000001"),
        "0xabcdef0000000000000000000000000000000001"
    );
}

#[test]
fn tron_hex_address_becomes_base58() {
    let base58 = normalize_address("tron", "41a614f803b6fd780986a42c78ec9c7f77e6ded13c");
    assert_eq!(base58, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
}

#[test]
fn eth_full_block_reads_native_transfer_and_receipt() {
    let block = json!({
        "number": "0xa",
        "hash": "0xblock",
        "parentHash": "0xparent",
        "timestamp": "0x64",
        "transactions": [{
            "hash": "0xtx",
            "from": "0xAAA0000000000000000000000000000000000001",
            "to": "0xBBB0000000000000000000000000000000000002",
            "value": "0xde0b6b3a7640000"
        }]
    });
    let receipts = vec![json!({
        "transactionHash": "0xtx",
        "status": "0x1",
        "gasUsed": "0x5208",
        "effectiveGasPrice": "0x1",
        "logs": []
    })];

    let full = parse_eth_full_block(block, receipts).unwrap();
    assert_eq!(full.header.number, 10);
    assert_eq!(full.transactions.len(), 1);
    assert_eq!(
        full.transactions[0].from.as_deref(),
        Some("0xaaa0000000000000000000000000000000000001")
    );
    assert_eq!(full.transactions[0].value, "1000000000000000000");
    assert_eq!(
        full.transactions[0].execution_status.as_deref(),
        Some("success")
    );
}

#[test]
fn eth_full_block_reads_beacon_withdrawal() {
    let block = json!({
        "number": "0xa",
        "hash": "0xblock",
        "parentHash": "0xparent",
        "timestamp": "0x64",
        "transactions": [],
        "withdrawals": [{
            "index": "0x9361a12",
            "validatorIndex": "0x200cc4",
            "address": "0xB9D7934878B5FB9610B3fE8A5e441e8fad7E293f",
            "amount": "0xa58ca2"
        }]
    });

    let full = parse_eth_full_block(block, vec![]).unwrap();
    assert_eq!(full.transactions.len(), 1);
    assert_eq!(full.transactions[0].txid, "withdrawal:154540562");
    assert_eq!(
        full.transactions[0].to.as_deref(),
        Some("0xb9d7934878b5fb9610b3fe8a5e441e8fad7e293f")
    );
    assert_eq!(full.transactions[0].value, "10849442000000000");
    assert_eq!(
        full.transactions[0].execution_status.as_deref(),
        Some("success")
    );
}

#[test]
fn tron_full_block_reads_native_transfer() {
    let block = json!({
        "blockID": "abc",
        "block_header": {
            "raw_data": {
                "number": 11,
                "timestamp": 1_700_000_000_000i64,
                "parentHash": "parent"
            }
        },
        "transactions": [{
            "txID": "tx1",
            "ret": [{"contractRet": "SUCCESS"}],
            "raw_data": {
                "contract": [{
                    "type": "TransferContract",
                    "parameter": {
                        "value": {
                            "owner_address": "41a614f803b6fd780986a42c78ec9c7f77e6ded13c",
                            "to_address": "41a614f803b6fd780986a42c78ec9c7f77e6ded13c",
                            "amount": 1_000_000
                        }
                    }
                }]
            }
        }]
    });
    let infos = vec![json!({
        "id": "tx1",
        "fee": 1000,
        "receipt": {"result": "SUCCESS"},
        "log": []
    })];

    let full = parse_tron_full_block(block, infos).unwrap();
    assert_eq!(full.header.number, 11);
    assert_eq!(full.transactions[0].txid, "tx1");
    assert_eq!(
        full.transactions[0].from.as_deref(),
        Some("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")
    );
    assert_eq!(full.transactions[0].value, "1000000");
}

#[tokio::test]
async fn fake_client_returns_full_block_from_header() {
    let header = ChainBlock {
        number: 5,
        hash: "h5".to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
        metadata: json!({"parent_hash": "p", "timestamp": 1}),
    };
    let client = FakeClient::new(header);
    let full = client.full_block_by_number(5).await.unwrap();
    assert_eq!(full.header.hash, "h5");
    assert!(full.transactions.is_empty());
}
