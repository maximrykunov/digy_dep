use digy_dep::db::TransferRow;

pub struct TransferView {
    pub blockchain_key: String,
    pub txid: String,
    pub from_address_id: i64,
    pub to_address_id: i64,
    pub from_address: String,
    pub to_address: String,
    pub amount: String,
    pub asset_blockchain_key: String,
    pub confirmation_status: String,
}

impl From<TransferRow> for TransferView {
    fn from(row: TransferRow) -> Self {
        Self {
            blockchain_key: row.blockchain_key,
            txid: row.txid,
            from_address_id: row.from_address_id,
            to_address_id: row.to_address_id,
            from_address: row.from_address,
            to_address: row.to_address,
            amount: row.amount,
            asset_blockchain_key: row.asset_blockchain_key,
            confirmation_status: row.confirmation_status,
        }
    }
}
