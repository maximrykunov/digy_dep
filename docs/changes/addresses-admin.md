# Адреса: таблица, фильтры и формы

## Overview

Появилась таблица `addresses` и раздел админки: список с фильтрами по `address_type` и `blockchain_key`, создание и редактирование адреса.

## Blocks

| Block | Зачем |
| --- | --- |
| Таблица и запросы | Хранить адреса и отдавать страницу, счётчик, создание и правку |
| Админка | Список с фильтрами, формы и права как у assets |

## Таблица и запросы

### Decisions

- Схема близка к depositary, колонка типа называется `address_type`.
- FK только на `blockchains`: таблиц `clusters` и внешних кошельков в проекте нет.
- `encrypted_secrets`, `external_wallet_id` и `external_address_id` хранятся, но форма их не пишет.
- Обновление эти три колонки не трогает.

### Changes

- `migrations/20261224120000_create_addresses.sql`
- `src/db.rs`
- `tests/addresses_admin.rs`
- `Cargo.toml`, `Cargo.lock`

### How to verify

- `cargo test --test addresses_admin`

## Админка

### Decisions

- `/addresses` принимает `blockchain_key`, `address_type` и `page`, на странице 50 адресов.
- `admin` смотрит и правит, `operator` только смотрит, `viewer` раздел не видит.
- Пустой фильтр значит все значения.

### Changes

- `src/web/addresses.rs`, `src/web/mod.rs`, `src/policy.rs`
- `templates/addresses.html`, `templates/address_form.html`, `templates/layout.html`
- `README.md`, `docs/plan.md`

### How to verify

- Открыть `/addresses`, применить фильтры сети и типа, создать адрес, изменить его.
- Под `operator` список открывается без кнопок правки. Под `viewer` пункта меню нет.
