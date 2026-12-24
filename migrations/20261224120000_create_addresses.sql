-- Адреса кошельков. Схема близка к depositary, колонка типа называется address_type.
-- FK только на blockchains: таблиц clusters и внешних кошельков в этом проекте нет.

CREATE TABLE addresses (
    id BIGSERIAL PRIMARY KEY,
    blockchain_key TEXT NOT NULL REFERENCES blockchains (key),
    address TEXT NOT NULL,
    blockchain_processing_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    comment TEXT,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    encrypted_secrets JSONB,
    address_type VARCHAR(32) NOT NULL DEFAULT 'deposit',
    status VARCHAR(32) NOT NULL DEFAULT 'active',
    external_wallet_id BIGINT,
    external_address_id UUID,
    cluster_id BIGINT,
    CONSTRAINT chk_addresses_status CHECK (
        status IN ('free', 'active', 'archived')
    ),
    CONSTRAINT chk_addresses_address_type CHECK (
        address_type IN ('deposit', 'withdraw', 'external', 'service')
    )
);

CREATE UNIQUE INDEX idx_addresses_on_chain_address
    ON addresses (blockchain_key, address);

CREATE INDEX ix_addresses_blockchain_key
    ON addresses (blockchain_key);

CREATE INDEX idx_addresses_external_wallet_id
    ON addresses (external_wallet_id);

CREATE INDEX idx_addresses_external_address_id
    ON addresses (external_address_id);

CREATE INDEX ix_addresses_cluster_id
    ON addresses (cluster_id)
    WHERE cluster_id IS NOT NULL;
