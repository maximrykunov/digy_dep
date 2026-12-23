# Этап 1: каркас, PostgreSQL и seed

## Overview

Собран стартовый каркас `digy_dep`: Cargo-проект, PostgreSQL в Docker, миграции каталога и seed для Ethereum и Tron. Приложение подключается к базе, накатывает схему, записывает тестовые данные и печатает сети с активами.

## Blocks

| Block | Зачем |
| --- | --- |
| Docker PostgreSQL | Локальная база на порту 5433 |
| Миграции каталога | Таблицы assets, blockchains, asset_blockchains, blocks |
| Seed ETH/Tron | Тестовые сети, нативные монеты и USDT |
| `cargo run` | Подключение, миграции, seed и проверка каталога |

## Docker PostgreSQL

### Decisions

- В Docker пока только база. Rust-приложение запускается локально через `cargo run`.
- Порт хоста `5433`, чтобы не пересечься с другим PostgreSQL на `5432`.
- Учётные данные для локальной разработки лежат в `.env.example`. Файл `.env` в git не попадает.

### Changes

- Добавлены `docker-compose.yml`, `.env.example`, `.gitignore`.

### How to verify

- `docker compose up -d`
- `docker compose exec postgres pg_isready -U digy -d digy_dep`

## Миграции каталога

### Decisions

- Схема близка к depositary: строковые ключи, `jsonb options`, связка `asset_blockchains`.
- Адрес контракта хранится в `asset_blockchains.token_contract_address`.
- Интервал опроса пока лежит в `blockchains.options.poll_interval_secs`.
- У блоков сохранён `confirmation_status`: `pending`, `confirmed`, `orphaned`.
- Добавлен уникальный индекс `(blockchain_key, number)`, чтобы позже воркер не записал один блок дважды.

### Changes

- `migrations/20261223120000_create_catalog.sql`

### How to verify

- После `cargo run` в базе есть таблицы `assets`, `blockchains`, `asset_blockchains`, `blocks`.

## Seed ETH/Tron

### Decisions

- Seed идемпотентный: повторный запуск не дублирует ключи.
- Для Ethereum и Tron заведены нативные активы и USDT с контрактами из depositary.

### Changes

- `seeds/eth_tron.sql`

### How to verify

- В `blockchains` есть `ethereum` и `tron`.
- В `asset_blockchains` есть `eth_ethereum`, `usdt_ethereum`, `trx_tron`, `usdt_tron`.

## cargo run

### Decisions

- Миграции накатывает само приложение через `sqlx::migrate!`.
- Запросы к базе runtime, без compile-time проверки `query!`, чтобы сборка не требовала живую БД.

### Changes

- `src/main.rs`, `Cargo.toml`, `README.md`

### How to verify

- `cargo run` печатает две сети, четыре актива и `Блоков в базе: 0`.
- Повторный `cargo run` даёт тот же каталог без дублей.
