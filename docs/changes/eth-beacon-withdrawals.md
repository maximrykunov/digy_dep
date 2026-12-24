# Ethereum beacon withdrawal

## Overview

Ворке Ethereum читает `withdrawals` блока и записывает нативное зачисление на адрес получателя. Раньше такие блоки обрабатывались без транзакций и переводов.

## Blocks

| Block | Зачем |
| --- | --- |
| Разбор withdrawal | Превратить beacon withdrawal в нативное зачисление |
| Повторный разбор блока | Записать уже пропущенный блок 26693746 |

## Разбор withdrawal

### Decisions

- Сумма withdrawal приходит в Gwei и переводится в wei.
- `txid` имеет вид `withdrawal:{index}`.
- Отправитель — нулевой адрес, получатель — адрес withdrawal.

### Changes

- `src/chain/eth.rs`
- `tests/tx_clients.rs`, `tests/tx_scan.rs`

### How to verify

- `cargo test --test tx_clients --test tx_scan --test tx_store`

## Повторный разбор блока

### Decisions

- Уже подтверждённый блок воркер сам не перечитывает, поэтому пропущенный блок разбирается отдельно.

### Changes

- Блок Ethereum 26693746 разобран повторно уже новым кодом.

### How to verify

- На `/transactions` и `/transfers` появляются 9 записей блока 26693746 для адреса `0xb9d7934878b5fb9610b3fe8a5e441e8fad7e293f`.
