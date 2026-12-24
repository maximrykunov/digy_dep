# Пакетное чтение блоков без шторма RPC

## Overview

Воркеры больше не вызывают receipt/info на каждую транзакцию. Pending-окно сверяется по шапке, полный блок читается снова только если хеш изменился. HTTP 429 повторяется с паузой.

## Blocks

| Block | Зачем |
| --- | --- |
| Пакетные клиенты | Убрать сотни запросов на один блок |
| Pending без полного чтения | Не перечитывать неизменённые блоки каждый цикл |
| Повтор 429 | Пережить краткий лимит GetBlock |

## Пакетные клиенты

### Decisions

- Ethereum: `eth_getBlockByNumber` и один `eth_getBlockReceipts`.
- Tron: `getblockbynum` и один `gettransactioninfobyblocknum`.
- Шапка Tron читается через `getblock` с `detail: false`.

### Changes

- `src/chain/eth.rs`, `src/chain/tron.rs`
- `tests/chain_clients.rs`

### How to verify

- `cargo test --test chain_clients --test tx_clients`

## Pending без полного чтения

### Decisions

- Совпавший хеш pending-блока не вызывает `full_block_by_number`.
- Смена хеша по-прежнему перечитывает полный блок и помечает старые строки `orphaned`.

### Changes

- `src/worker/cycle.rs`, `src/worker/fake.rs`
- `tests/worker_cycle.rs`

### How to verify

- `cargo test --test worker_cycle`

## Повтор 429

### Decisions

- До пяти попыток с паузой 400 мс и удвоением.

### Changes

- `src/chain/eth.rs`, `src/chain/tron.rs`

### How to verify

- Перезапустить `cargo run` и смотреть логи воркеров: ошибок `429` на `gettransactioninfobyid` быть не должно.
