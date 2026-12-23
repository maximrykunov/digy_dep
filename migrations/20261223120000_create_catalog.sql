-- Каталог сетей, активов и блоков.
-- Схема близка к depositary: ключи-строки, jsonb options, связка asset_blockchains.

CREATE TABLE assets (
    key TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    code TEXT NOT NULL,
    symbol TEXT NOT NULL,
    display_precision INTEGER NOT NULL DEFAULT 2,
    options JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE blockchains (
    key TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    node_url TEXT NOT NULL,
    adapter TEXT NOT NULL,
    processed_height BIGINT NOT NULL DEFAULT 0,
    confirmed_height BIGINT NOT NULL DEFAULT 0,
    node_height BIGINT NOT NULL DEFAULT 0,
    min_confirmations INTEGER NOT NULL DEFAULT 6,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    options JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_blockchains_heights CHECK (
        processed_height >= 0
        AND confirmed_height >= 0
        AND node_height >= 0
        AND min_confirmations >= 0
    )
);

CREATE TABLE asset_blockchains (
    key TEXT PRIMARY KEY,
    asset_key TEXT NOT NULL REFERENCES assets (key),
    blockchain_key TEXT NOT NULL REFERENCES blockchains (key),
    is_native BOOLEAN NOT NULL DEFAULT FALSE,
    token_contract_address TEXT,
    token_standard TEXT,
    decimals INTEGER NOT NULL DEFAULT 6,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    options JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX idx_asset_blockchains_on_asset_blockchain
    ON asset_blockchains (asset_key, blockchain_key);

CREATE UNIQUE INDEX idx_asset_blockchains_on_blockchain_contract
    ON asset_blockchains (blockchain_key, token_contract_address)
    WHERE token_contract_address IS NOT NULL;

CREATE UNIQUE INDEX idx_asset_blockchains_on_blockchain_native
    ON asset_blockchains (blockchain_key)
    WHERE is_native = TRUE;

CREATE TABLE blocks (
    id BIGSERIAL PRIMARY KEY,
    blockchain_key TEXT NOT NULL REFERENCES blockchains (key),
    block_hash TEXT NOT NULL,
    number BIGINT NOT NULL,
    issued_at TIMESTAMPTZ NOT NULL,
    confirmation_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    has_relevant_transactions BOOLEAN NOT NULL DEFAULT FALSE,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_blocks_confirmation_status CHECK (
        confirmation_status IN ('pending', 'confirmed', 'orphaned')
    ),
    CONSTRAINT chk_blocks_number CHECK (number >= 0)
);

CREATE INDEX idx_blocks_on_blockchain_number
    ON blocks (blockchain_key, number DESC);

CREATE UNIQUE INDEX idx_blocks_on_chain_hash
    ON blocks (blockchain_key, block_hash);

-- Один номер блока на сеть: воркер этапа 3 не должен сохранить его дважды.
CREATE UNIQUE INDEX idx_blocks_on_chain_number
    ON blocks (blockchain_key, number);
