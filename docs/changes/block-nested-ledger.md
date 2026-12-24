# Карточка блока и короткий хеш

## Overview

На `/blocks` хеш показывается в 20 символов с `..` посередине. Карточка блока выводит сохранённые транзакции и вложенные переводы.

## Blocks

| Block | Зачем |
| --- | --- |
| Короткий хеш | Укоротить колонку хеша в списке блоков |
| Вложенный ledger | Показать транзакции и переводы на странице блока |

## Короткий хеш

### Decisions

- Если хеш длиннее 20 символов, остаются края и `..` посередине.
- Полный хеш остаётся в `title` ссылки.

### Changes

- `src/lib.rs`, `src/web/blocks.rs`, `templates/blocks.html`
- `tests/blocks_admin.rs`

### How to verify

- `cargo test --test blocks_admin`
- Открыть `/blocks` и проверить длину хеша.

## Вложенный ledger

### Decisions

- Карточка читает транзакции и переводы текущего блока.
- Переводы вложены в свою транзакцию.
- Пустой блок показывает, что сохранённых транзакций нет.

### Changes

- `src/db.rs`, `src/web/blocks.rs`, `templates/block.html`
- `tests/tx_store.rs`

### How to verify

- `cargo test --test tx_store`
- Открыть `/blocks/ethereum/26693802` и `/blocks/ethereum/26693746`.
