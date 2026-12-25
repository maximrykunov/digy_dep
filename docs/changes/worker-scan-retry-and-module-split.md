# Повтор разбора блоков и разбиение модулей

## Overview

Воркер снова читает pending-шапки. Блок, у которого шапка сохранена, а разбор не закончен, разбирается на следующем цикле. Запись ledger идёт одной транзакцией. `db.rs` и `web/mod.rs` разбиты по зонам ответственности.

## Blocks

| Block | Зачем |
| --- | --- |
| Шапка блока без счётчиков | Вернуть воркеру чтение pending-блоков |
| Повтор разбора | Дочитать блок, если шапка уже есть, а разбор оборвался |
| Транзакция ledger | Не оставлять частично сохранённый блок после ошибки записи |
| Разбиение db и web | Убрать циклы модулей и повторяющийся код списков и тестов |

## Шапка блока без счётчиков

### Decisions

- Счётчики транзакций и переводов остаются только у списка `/blocks`.
- Запросы воркера и короткие списки шапок читают `Block` без этих колонок.

### Changes

- `src/db/ledger.rs`, `src/web/blocks.rs`

### How to verify

- `cargo test --test worker_cycle --test worker_store --test blocks_admin --test tx_store`

## Повтор разбора

### Decisions

- У блока есть флаг `transactions_scanned`. Он ставится в конце успешного разбора, даже если интересных транзакций нет.
- Pending с тем же хешем и уже завершённым разбором повторно не читается целиком.
- Если шапка сохранена, а флаг ещё ложный, следующий цикл снова читает полный блок.

### Changes

- `migrations/20261225120000_mark_blocks_scanned.sql`
- `src/worker/cycle.rs`, `src/db/ingest.rs`
- `tests/worker_cycle.rs`

### How to verify

- `cargo test --test worker_cycle`
- Сохранить шапку без разбора и убедиться, что следующий цикл пишет транзакцию.

## Транзакция ledger

### Decisions

- Адреса, транзакции, роли, переводы и отметка разбора пишутся в одной транзакции.
- Подтверждение блоков, транзакций и переводов тоже идёт одной транзакцией.

### Changes

- `src/processing/mod.rs`, `src/processing/save.rs`, `src/processing/addresses.rs`
- `src/db/ingest.rs`
- `tests/tx_store.rs`

### How to verify

- `cargo test --test tx_store --test worker_cycle`

## Разбиение db и web

### Decisions

- `db` больше не зависит от типов сканера: база отдаёт строки активов, processing сам собирает `ScanAsset`.
- Пагинация списков и `TransferView` общие для страниц блоков, транзакций, переводов и адреса.
- Интеграционные тесты используют общий `TestPool` и одну очистку тестовой сети.

### Changes

- `src/db/`: `catalog.rs`, `users.rs`, `ledger.rs`, `ingest.rs`, `order.rs`
- `src/web/`: `error.rs`, `helpers.rs`, `session.rs`, `files.rs`, `list.rs`, `views.rs`
- `tests/common/mod.rs`

### How to verify

- `cargo test`
- Открыть `/blocks`, `/transactions`, `/transfers` и карточку адреса.
