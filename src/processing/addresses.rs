use std::collections::HashMap;

use anyhow::Result;
use sqlx::PgConnection;

use crate::chain::normalize_address;
use crate::db;

use super::scan::RelevantTx;

pub async fn resolve_addresses(
    conn: &mut PgConnection,
    blockchain_key: &str,
    adapter: &str,
    transactions: &[RelevantTx],
) -> Result<HashMap<String, i64>> {
    let mut needed = Vec::new();
    for tx in transactions {
        for (address, _) in &tx.roles {
            needed.push(normalize_address(adapter, address));
        }
        for transfer in &tx.transfers {
            needed.push(normalize_address(adapter, &transfer.from));
            needed.push(normalize_address(adapter, &transfer.to));
        }
    }
    needed.sort();
    needed.dedup();

    let mut ids = HashMap::new();
    for address in needed {
        let id =
            db::find_or_create_external_address(conn, blockchain_key, adapter, &address).await?;
        ids.insert(address, id);
    }
    Ok(ids)
}
