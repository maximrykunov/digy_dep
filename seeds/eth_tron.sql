-- Тестовые данные для Ethereum и Tron.
-- Повторный запуск безопасен: уже существующие ключи не перезаписываются.

INSERT INTO blockchains (
    key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs, options
) VALUES
    (
        'ethereum',
        'Ethereum',
        'https://ethereum.publicnode.com',
        'ethereum',
        12,
        TRUE,
        12,
        '{"poll_interval_secs": 12}'::jsonb
    ),
    (
        'tron',
        'Tron',
        'https://api.trongrid.io',
        'tron',
        19,
        TRUE,
        3,
        '{"poll_interval_secs": 3}'::jsonb
    )
ON CONFLICT (key) DO NOTHING;

INSERT INTO assets (
    key, name, code, symbol, display_precision
) VALUES
    ('eth', 'Ethereum', 'ETH', 'ETH', 8),
    ('trx', 'Tron', 'TRX', 'TRX', 6),
    ('usdt', 'Tether', 'USDT', 'USDT', 2)
ON CONFLICT (key) DO NOTHING;

INSERT INTO asset_blockchains (
    key,
    asset_key,
    blockchain_key,
    is_native,
    token_contract_address,
    token_standard,
    decimals,
    enabled
) VALUES
    ('eth_ethereum', 'eth', 'ethereum', TRUE, NULL, NULL, 18, TRUE),
    (
        'usdt_ethereum',
        'usdt',
        'ethereum',
        FALSE,
        '0xdac17f958d2ee523a2206206994597c13d831ec7',
        'ERC20',
        6,
        TRUE
    ),
    ('trx_tron', 'trx', 'tron', TRUE, NULL, NULL, 6, TRUE),
    (
        'usdt_tron',
        'usdt',
        'tron',
        FALSE,
        'TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t',
        'TRC20',
        6,
        TRUE
    )
ON CONFLICT (key) DO NOTHING;

-- Пользователи админки создаются в Rust: пароль нужно захэшировать.
