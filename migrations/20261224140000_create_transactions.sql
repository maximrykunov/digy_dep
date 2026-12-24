-- Разбор транзакций: несколько строк блока на высоту при reorg,
-- интересные транзакции, роли адресов и переводы.

DROP INDEX IF EXISTS idx_blocks_on_chain_number;

CREATE UNIQUE INDEX idx_blocks_on_chain_number_current
    ON blocks (blockchain_key, number)
    WHERE confirmation_status <> 'orphaned';

CREATE TABLE transactions (
    id BIGSERIAL PRIMARY KEY,
    blockchain_key TEXT NOT NULL REFERENCES blockchains (key),
    block_id BIGINT NOT NULL REFERENCES blocks (id) ON DELETE CASCADE,
    txid TEXT NOT NULL,
    issued_at TIMESTAMPTZ NOT NULL,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    raw_data JSONB NOT NULL DEFAULT '{}'::jsonb,
    confirmation_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    execution_status VARCHAR(32),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    fee_amount NUMERIC(36, 18),
    fee_asset_blockchain_key VARCHAR(64) REFERENCES asset_blockchains (key),
    block_number BIGINT,
    CONSTRAINT chk_transactions_confirmation_status CHECK (
        confirmation_status IN ('pending', 'confirmed', 'orphaned')
    ),
    CONSTRAINT chk_transactions_execution_status CHECK (
        execution_status IS NULL
        OR execution_status IN ('success', 'failure')
    )
);

CREATE UNIQUE INDEX idx_transactions_on_block_txid
    ON transactions (block_id, txid);

CREATE INDEX ix_transactions_txid
    ON transactions (txid);

CREATE TABLE address_transactions (
    id BIGSERIAL PRIMARY KEY,
    address_id BIGINT NOT NULL REFERENCES addresses (id),
    transaction_id BIGINT NOT NULL REFERENCES transactions (id) ON DELETE CASCADE,
    role INTEGER NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_address_transactions_role CHECK (role IN (0, 1, 2, 3))
);

CREATE UNIQUE INDEX index_addr_tx_on_address_transaction_role
    ON address_transactions (address_id, transaction_id, role);

CREATE INDEX idx_addr_tx_on_transaction_role
    ON address_transactions (transaction_id, role);

CREATE TABLE transfers (
    id BIGSERIAL PRIMARY KEY,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    transaction_id BIGINT NOT NULL REFERENCES transactions (id) ON DELETE CASCADE,
    from_address_id BIGINT NOT NULL REFERENCES addresses (id),
    to_address_id BIGINT NOT NULL REFERENCES addresses (id),
    amount NUMERIC(36, 18) NOT NULL,
    asset_blockchain_key VARCHAR(64) NOT NULL REFERENCES asset_blockchains (key),
    confirmation_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    CONSTRAINT chk_transfers_confirmation_status CHECK (
        confirmation_status IN ('pending', 'confirmed', 'orphaned')
    ),
    CONSTRAINT chk_transfers_amount CHECK (amount > 0)
);

CREATE UNIQUE INDEX index_transfers_on_tx_and_addresses_and_asset_blockchain
    ON transfers (transaction_id, from_address_id, to_address_id, asset_blockchain_key);

CREATE INDEX idx_transfers_on_confirmation_status
    ON transfers (confirmation_status);
