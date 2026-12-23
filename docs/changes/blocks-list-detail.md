# Список блоков: страницы, фильтры и карточка

## Overview

`/blocks` показывает шапки по 50 штук, фильтрует по сети и статусу и пишет число найденных блоков. У блока появилась страница просмотра.

## Blocks

| Block | Зачем |
| --- | --- |
| Чтение страницы | Отдавать список, счётчик и одну шапку из Postgres |
| Список и карточка | Фильтры, пагинация и `/blocks/{сеть}/{номер}` |

## Чтение страницы

### Decisions

- Страница, `COUNT(*)` и карточка читаются отдельными запросами.
- Пустой фильтр сети или статуса значит все значения.
- Карточка читает `metadata` вместе с шапкой.

### Changes

- `src/db.rs`
- `tests/blocks_admin.rs`

### How to verify

- `cargo test --test blocks_admin`

## Список и карточка

### Decisions

- `/blocks` принимает `chain`, `status` и `page`.
- Номер и хеш ведут на `/blocks/{сеть}/{номер}`.
- Кнопка «Блоки» у сети ведёт на `/blocks?chain=...`.
- Старый `/blockchains/{сеть}/blocks` удалён без редиректа.

### Changes

- `src/web/blocks.rs`
- `templates/blocks.html`, `templates/block.html`, `templates/blockchains.html`, `templates/layout.html`

### How to verify

- Открыть `/blocks`, применить фильтры, перейти на страницу 2, открыть карточку.
- На `/blockchains` кнопка «Блоки» открывает отфильтрованный список.
