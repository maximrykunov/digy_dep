# Админка: транзакции и переводы

## Overview

Появились страницы `/transactions` и `/transfers`. Их видят `admin`, `operator` и `viewer`. Правок нет: только список, фильтры и `Найдено: N`.

## Blocks

| Block | Зачем |
| --- | --- |
| Запросы списка | Считать и читать страницу с фильтрами сети и статуса |
| Страницы админки | Показать транзакции и переводы всем ролям |

## Запросы списка

### Decisions

- Фильтры как у блоков: `chain` и `status`.
- Пустой статус скрывает `orphaned`.
- На странице 50 строк.

### Changes

- `src/db.rs`
- `tests/ledger_admin.rs`

### How to verify

- `cargo test --test ledger_admin`

## Страницы админки

### Decisions

- Просмотр доступен всем трём ролям.
- Кнопок создания и правки нет.

### Changes

- `src/web/transactions.rs`, `src/web/transfers.rs`, `src/web/mod.rs`
- `src/policy.rs`, `templates/layout.html`
- `templates/transactions.html`, `templates/transfers.html`
- `README.md`, `docs/plan.md`

### How to verify

- Войти как `admin`, `operator` и `viewer`, открыть `/transactions` и `/transfers`.
- Применить фильтры сети и статуса, проверить `Найдено: N`.
