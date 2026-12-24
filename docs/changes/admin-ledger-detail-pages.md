# Карточки транзакции и адреса в админке

## Overview

В админке появились страницы просмотра транзакции и адреса. С карточки блока, списков и карточек можно перейти к связанной транзакции или адресу. На карточке транзакции `raw_data` показывается с отступами.

## Blocks

| Block | Зачем |
| --- | --- |
| Карточка транзакции | Открыть сохранённую транзакцию, её переводы и тело |
| Карточка адреса | Открыть адрес и 50 последних переводов |
| Ссылки | Переходить между блоком, транзакцией, переводом и адресом |

## Карточка транзакции

### Decisions

- URL: `/transactions/{chain}/{txid}`. Если txid встречался после reorg, берётся не-orphaned строка.
- Страницу видят `admin`, `operator` и `viewer`.
- `raw_data` выводится через `serde_json::to_string_pretty`.

### Changes

- `src/db.rs`, `src/web/transactions.rs`, `templates/transaction.html`
- `templates/transactions.html`, `templates/block.html`
- `static/admin.css`
- `tests/ledger_admin.rs`

### How to verify

- Открыть `/transactions` и карточку блока, перейти по txid.
- На карточке проверить поля, переводы и pretty `raw_data`.
- `cargo test --test ledger_admin`

## Карточка адреса

### Decisions

- URL: `/addresses/{id}`. Страницу видят `admin` и `operator`; `viewer` получает «Недостаточно прав».
- Показываются 50 последних переводов, где адрес отправитель или получатель. `orphaned` скрыты.
- Для `admin` на карточке есть кнопка «Изменить».

### Changes

- `src/db.rs`, `src/web/addresses.rs`, `templates/address.html`
- `templates/addresses.html`
- `tests/ledger_admin.rs`

### How to verify

- Открыть `/addresses`, перейти по адресу.
- На карточке проверить поля и ссылки txid на транзакцию.
- Открыть несуществующий id: «Объект не найден».
- `cargo test --test ledger_admin --test addresses_admin`

## Ссылки

### Decisions

- В строках списков сеть больше не является ссылкой фильтра.
- Адреса «Откуда» и «Куда» ведут на `/addresses/{id}` в `/transfers`, на карточке транзакции и на карточке блока.

### Changes

- `templates/blocks.html`, `templates/transactions.html`, `templates/addresses.html`, `templates/transfers.html`
- `templates/block.html`, `templates/transaction.html`
- `src/web/blocks.rs`, `src/web/transfers.rs`, `src/web/transactions.rs`

### How to verify

- На `/blocks`, `/transactions`, `/addresses` и `/transfers` сеть в строке — обычный текст.
- С `/transfers` открыть адрес и транзакцию.
- С карточки транзакции и блока открыть адрес.
