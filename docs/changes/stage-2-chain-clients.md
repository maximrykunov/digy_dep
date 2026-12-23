# Этап 2: клиенты Ethereum и Tron

## Overview

Добавлены свои HTTP-клиенты `EthClient` и `TronClient` под общий трейт `ChainClient`. Клиенты читают последний блок и блок по номеру, возвращают только шапку без транзакций. RPC берётся из `.env`, а если переменная пустая — из `blockchains.node_url`.

## Blocks

| Block | Зачем |
| --- | --- |
| `ChainClient` | Один интерфейс для Ethereum и Tron |
| RPC из env | Ключи GetBlock не попадают в git и в базу |
| Интеграционные тесты | Проверить живое чтение блока |

## ChainClient

### Decisions

- Клиенты написаны на `reqwest`, без внешних SDK.
- В ответе только номер, хеш, время и `metadata` с `parent_hash` и исходным timestamp.
- Транзакции не сохраняются: Ethereum запрашивает блок без тел транзакций, Tron отбрасывает список при разборе JSON.
- Админка клиентов пока не вызывает. Запись блоков и курсор `processed_height` остаются этапу 3.

### Changes

- `src/lib.rs`, `src/chain/mod.rs`, `src/chain/eth.rs`, `src/chain/tron.rs`
- зависимость `reqwest`

### How to verify

- `cargo test --test chain_clients`
- Тесты читают последний блок и блок номер 1 у Ethereum и Tron.

## RPC из env

### Decisions

- Сначала `ETH_RPC_URL` или `TRON_RPC_URL`.
- Если переменная пустая, используется `blockchains.node_url`.
- Реальные ключи лежат только в локальном `.env`.

### Changes

- `.env.example`, `README.md`

### How to verify

- В `.env.example` есть пустые `ETH_RPC_URL` и `TRON_RPC_URL`.
- Тест проверяет, что непустой env-адрес важнее адреса из базы.
