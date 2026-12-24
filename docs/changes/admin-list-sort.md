# Сортировка списков с фильтрами

## Overview

На страницах `/blocks`, `/addresses`, `/transactions` и `/transfers` колонки таблицы сортируются по клику на заголовок. Фильтры, счётчик и пагинация сохраняют выбранный порядок.

## Blocks

| Block | Зачем |
| --- | --- |
| Запросы списка | Читать страницу в выбранном порядке |
| Заголовки таблиц | Переключать колонку и направление |

## Запросы списка

### Decisions

- Параметры `sort` и `dir` приходят из query string.
- Неизвестная колонка возвращает порядок по умолчанию.
- SQL берёт только заранее заданные выражения `ORDER BY`.

### Changes

- `src/db.rs`
- `tests/blocks_admin.rs`, `tests/addresses_admin.rs`, `tests/ledger_admin.rs`

### How to verify

- `cargo test --test blocks_admin --test addresses_admin --test ledger_admin`

## Заголовки таблиц

### Decisions

- Первый клик ставит естественный порядок колонки, повторный клик меняет направление.
- Ссылки заголовков и пагинации сохраняют фильтры.
- Кнопка «Показать» не сбрасывает сортировку.

### Changes

- `src/web/sort.rs`, `src/web/blocks.rs`, `src/web/addresses.rs`, `src/web/transactions.rs`, `src/web/transfers.rs`
- `templates/blocks.html`, `templates/addresses.html`, `templates/transactions.html`, `templates/transfers.html`, `templates/layout.html`

### How to verify

- Открыть каждую из четырёх страниц, кликнуть заголовок, проверить стрелку и порядок строк.
- Применить фильтр, снова отсортировать и убедиться, что фильтр остался.
