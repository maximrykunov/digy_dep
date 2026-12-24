# Разбор транзакций блока

## Overview

Воркер сети читает полный блок, отбирает транзакции адресов с `blockchain_processing_enabled` и сохраняет `transactions`, `address_transactions` и `transfers`.

## Blocks

| Block | Зачем |
| --- | --- |
| Схема и orphan | Хранить транзакции и историю reorg на одной высоте |
| Клиенты полного блока | Читать транзакции, receipts и логи Ethereum/Tron |
| Сканер и запись | Оставить watched-адреса, создать external и сохранить переводы |
| Цикл сети | Разбирать блок в том же проходе, подтверждать связи |

## Схема и orphan

### Decisions

- На высоте может быть несколько строк `blocks`: текущая и `orphaned`.
- Пишем только интересные транзакции.
- `transfer_request_id` не добавляем.

### Changes

- `migrations/20261224140000_create_transactions.sql`
- `src/db.rs`

### How to verify

- `cargo test --test tx_store --test worker_store`

## Клиенты полного блока

### Decisions

- Шапка по-прежнему читается отдельно.
- Ethereum берёт receipts, Tron — `gettransactioninfobyid`.
- Адреса нормализуются: Ethereum в нижний регистр, Tron в base58.

### Changes

- `src/chain/mod.rs`, `src/chain/eth.rs`, `src/chain/tron.rs`, `src/chain/address.rs`
- `src/worker/fake.rs`
- `tests/tx_clients.rs`, `tests/chain_clients.rs`

### How to verify

- `cargo test --test tx_clients`
- `cargo test --test chain_clients`

## Сканер и запись

### Decisions

- Смотрим только `blockchain_processing_enabled`.
- Натив и включённые токены.
- Failed-транзакция без перевода.

### Changes

- `src/processing/`
- `tests/tx_scan.rs`, `tests/tx_store.rs`

### How to verify

- `cargo test --test tx_scan --test tx_store`

## Цикл сети

### Decisions

- Разбор в том же цикле, что и шапки.
- Reorg pending помечает старые строки `orphaned`.
- Подтверждение блока подтверждает транзакции и переводы.

### Changes

- `src/worker/cycle.rs`
- `tests/worker_cycle.rs`
- `docs/plan.md`, `README.md`

### How to verify

- `cargo test --test worker_cycle`
