# Адреса: таблица, список с фильтрами и формы

## Цель

В каталоге появляется таблица `addresses`. В админке есть список с фильтрами по `address_type` и `blockchain_key`, создание и редактирование адреса.

## Данные

Новая миграция создаёт `addresses`:

- `id BIGSERIAL PRIMARY KEY`
- `blockchain_key TEXT NOT NULL` с FK на `blockchains.key`
- `address TEXT NOT NULL`
- `blockchain_processing_enabled BOOLEAN NOT NULL DEFAULT FALSE`
- `comment TEXT`
- `metadata JSONB NOT NULL DEFAULT '{}'::jsonb`
- `encrypted_secrets JSONB`
- `address_type VARCHAR(32) NOT NULL DEFAULT 'deposit'`
- `status VARCHAR(32) NOT NULL DEFAULT 'active'`
- `external_wallet_id BIGINT`
- `external_address_id UUID`
- `cluster_id BIGINT`
- `created_at`, `updated_at`

Колонка типа называется `address_type`, не `type`.

Ограничения:

- уникальная пара `(blockchain_key, address)`;
- `address_type` только `deposit`, `withdraw`, `external`, `service`;
- `status` только `free`, `active`, `archived`.

Индексы: `(blockchain_key, address)`, `blockchain_key`, `external_wallet_id`, `external_address_id`, частичный `cluster_id`. GIN/`pg_trgm` не добавляем. FK на `clusters` нет.

Seed адресов нет.

В Rust поле тоже `address_type`. `external_address_id` читается как UUID: у sqlx включается feature `uuid`.

## Список

`GET /addresses` читает query:

- `address_type` — пусто значит все типы;
- `blockchain_key` — пусто значит все сети;
- `page` — с 1.

На странице 50 адресов. Сортировка: `id DESC`.

Над таблицей GET-форма: сеть, тип, «Показать». Сети берутся из `blockchains`. Рядом `Найдено: N`.

Под таблицей «Назад» и «Вперёд» сохраняют фильтры.

В строке: id, сеть, адрес, тип, статус, обработка включена, комментарий.

Неизвестный тип или сеть дают пустой список и `Найдено: 0`. Кривой `page` ведёт себя как у `/blocks`.

## Формы

`admin` видит «Добавить» и «Изменить».

`GET/POST /addresses/new`, `GET /addresses/{id}/edit`, `POST /addresses/{id}`.

Поля формы: сеть, адрес, `address_type`, `status`, `blockchain_processing_enabled`, комментарий, `metadata` как JSON, `cluster_id`.

`encrypted_secrets`, `external_wallet_id` и `external_address_id` в форме нет. Создание пишет их как `NULL`. Обновление эти колонки не трогает.

Проверка: сеть и адрес обязательны, тип и статус из списков, `metadata` — JSON-объект, пара сеть+адрес уникальна. Пустой `metadata` сохраняется как `{}`. Пустой `cluster_id` сохраняется как `NULL`.

Нет адреса — 404.

## Права

Как у assets:

- `admin` смотрит и правит;
- `operator` только смотрит;
- `viewer` раздел не видит.

Пункт меню `addresses`.

## Проверка

Тесты БД:

- страница без фильтров и счётчик;
- фильтры `blockchain_key` и `address_type` сужают список и счётчик;
- создание и чтение адреса;
- обновление не затирает `encrypted_secrets`;
- повтор пары сеть+адрес даёт unique violation.

Ручная проверка: список, фильтры, создание, правка, отказ `viewer`.
