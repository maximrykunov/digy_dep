# Админка, роли и разбиение web-модуля

## Overview

Добавлена локальная админка на axum: вход по паролю, роли, меню и формы каталога. После этого web-слой разбит по сущностям, а общие части форм и сохранения вынесены в одно место.

## Blocks

| Block | Зачем |
| --- | --- |
| Админка и каталог | Смотреть и править сети, активы, связки и блоки |
| Пользователи и policy | Разделить права admin, operator и viewer |
| Рефакторинг web | Убрать один большой обработчик и повторяющуюся разметку форм |

## Админка и каталог

### Decisions

- Админка живёт в том же `cargo run`, что и остальное приложение. В Docker по-прежнему только PostgreSQL.
- Start/Stop пока меняет только `blockchains.enabled`.
- Интервал опроса вынесен в колонку `blockchains.poll_interval_secs`.
- Ключи каталога после создания не редактируются. Username пользователя можно менять.
- `asset_blockchains` редактируется отдельно, потому что адрес контракта лежит в связке.

### Changes

- Миграции `20261223150000_add_poll_interval_secs.sql`, `20261223160000_create_admin_users.sql`, `20261223170000_add_admin_user_passwords.sql`.
- Страницы и формы для `blockchains`, `assets`, `asset_blockchains`, `blocks`, `admin_users`.
- Seed сетей пишет `poll_interval_secs`. Пользователи создаются в Rust, чтобы пароль хэшировался argon2.

### How to verify

- `docker compose up -d && cargo run`
- Открыть http://127.0.0.1:8080 и войти как `admin` / `admin`.
- Открыть списки и формы редактирования сетей, активов, связок и пользователей.

## Пользователи и policy

### Decisions

- Сессия хранится в cookie `digy_session` с HMAC.
- `admin` может всё. `operator` смотрит сети, активы и блоки, без правок и без `admin_users`. `viewer` смотрит только блоки.
- Повторный seed не перезаписывает уже заданный пароль.

### Changes

- `src/auth.rs`, `src/policy.rs`.
- Локальные пользователи: `admin` / `admin`, `operator` / `operator`, `viewer` / `viewer`.

### How to verify

- Без входа `/` ведёт на `/login`.
- `operator` получает 403 на `/admin_users` и на Stop сети.
- `viewer` получает 403 на `/blockchains` и открывает `/blocks`.

## Рефакторинг web

### Decisions

- Один модуль на сущность: `blockchains`, `assets`, `blocks`, `users`.
- Общая оболочка формы лежит в `templates/form_page.html`.
- Кнопки управления зависят от конкретного действия, а не от одного флага `can_manage`.
- Список ролей и adapter берётся из одной константы.
- Общий CRUD-фреймворк не вводился: SQL и обработчики остаются отдельными.

### Changes

- `src/web.rs` заменён на `src/web/mod.rs`, `blockchains.rs`, `assets.rs`, `blocks.rs`, `users.rs`.
- Формы наследуют `form_page.html`.

### How to verify

- `cargo build` собирает проект.
- Формы сетей, активов, связок и пользователей открываются с общей шапкой, ссылкой назад и кнопкой «Сохранить».
