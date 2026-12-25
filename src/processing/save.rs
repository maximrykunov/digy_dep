use std::collections::HashMap;

use anyhow::{Context, Result};
use sqlx::PgConnection;

use crate::chain::{ChainBlockFull, normalize_address};
use crate::db::{self, Blockchain};

use super::scan::RelevantTx;

pub async fn save_relevant(
    conn: &mut PgConnection,
    chain: &Blockchain,
    block_id: i64,
    block: &ChainBlockFull,
    transactions: &[RelevantTx],
    address_ids: &HashMap<String, i64>,
) -> Result<()> {
    let native_asset = db::native_asset_key(conn, &chain.key).await?;

    for tx in transactions {
        let fee_amount = tx
            .fee_raw
            .as_deref()
            .zip(native_asset.as_ref())
            .map(|(raw, _)| raw_fee_amount(raw, chain));
        let transaction_id = db::insert_transaction(
            conn,
            &chain.key,
            block_id,
            &tx.txid,
            block.header.issued_at,
            block.header.number,
            tx.execution_status.as_deref(),
            fee_amount.as_deref(),
            native_asset.as_deref(),
            &tx.raw_data,
        )
        .await?;

        for (address, role) in &tx.roles {
            let normalized = normalize_address(&chain.adapter, address);
            let address_id = *address_ids
                .get(&normalized)
                .with_context(|| format!("нет address_id для {normalized}"))?;
            db::insert_address_transaction(conn, address_id, transaction_id, *role).await?;
        }

        if tx.execution_status.as_deref() == Some("failure") {
            continue;
        }

        for transfer in &tx.transfers {
            let from = normalize_address(&chain.adapter, &transfer.from);
            let to = normalize_address(&chain.adapter, &transfer.to);
            let from_id = *address_ids
                .get(&from)
                .with_context(|| format!("нет from address_id для {from}"))?;
            let to_id = *address_ids
                .get(&to)
                .with_context(|| format!("нет to address_id для {to}"))?;
            db::insert_transfer(
                conn,
                transaction_id,
                from_id,
                to_id,
                &transfer.amount,
                &transfer.asset_blockchain_key,
            )
            .await?;
        }
    }

    Ok(())
}

fn raw_fee_amount(raw: &str, chain: &Blockchain) -> String {
    let decimals = if chain.adapter == "ethereum" { 18 } else { 6 };
    let value = raw.parse::<u128>().unwrap_or(0);
    let scale = 10u128.pow(decimals);
    let whole = value / scale;
    let frac = value % scale;
    if frac == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{frac:0width$}", width = decimals as usize)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}
