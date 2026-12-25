fn sort_dir(dir: Option<&str>, default: &'static str) -> &'static str {
    match dir {
        Some("asc") => "ASC",
        Some("desc") => "DESC",
        _ => default,
    }
}

pub(crate) fn blocks_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("chain") => format!("blockchain_key {dir}, number DESC"),
        Some("number") => format!("number {dir}, blockchain_key ASC"),
        Some("hash") => format!("block_hash {dir}, number DESC"),
        Some("time") => format!("issued_at {dir}, number DESC"),
        Some("status") => format!("confirmation_status {dir}, number DESC"),
        _ => "issued_at DESC, number DESC".to_string(),
    }
}

pub(crate) fn transactions_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("chain") => format!("blockchain_key {dir}, id DESC"),
        Some("txid") => format!("txid {dir}, id DESC"),
        Some("block") => format!("block_number {dir} NULLS LAST, id DESC"),
        Some("time") => format!("issued_at {dir}, id DESC"),
        Some("status") => format!("confirmation_status {dir}, id DESC"),
        Some("execution") => format!("execution_status {dir} NULLS LAST, id DESC"),
        _ => "issued_at DESC, id DESC".to_string(),
    }
}

pub(crate) fn transfers_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("chain") => format!("tx.blockchain_key {dir}, t.id DESC"),
        Some("txid") => format!("tx.txid {dir}, t.id DESC"),
        Some("from") => format!("fa.address {dir}, t.id DESC"),
        Some("to") => format!("ta.address {dir}, t.id DESC"),
        Some("amount") => format!("t.amount {dir}, t.id DESC"),
        Some("asset") => format!("t.asset_blockchain_key {dir}, t.id DESC"),
        Some("status") => format!("t.confirmation_status {dir}, t.id DESC"),
        _ => "t.id DESC".to_string(),
    }
}

pub(crate) fn addresses_order(sort: Option<&str>, dir: Option<&str>) -> String {
    let dir = sort_dir(dir, "DESC");
    match sort {
        Some("id") => format!("id {dir}"),
        Some("chain") => format!("blockchain_key {dir}, id DESC"),
        Some("address") => format!("address {dir}, id DESC"),
        Some("type") => format!("address_type {dir}, id DESC"),
        Some("status") => format!("status {dir}, id DESC"),
        Some("processing") => format!("blockchain_processing_enabled {dir}, id DESC"),
        Some("comment") => format!("comment {dir} NULLS LAST, id DESC"),
        _ => "id DESC".to_string(),
    }
}
