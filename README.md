# digy_dep

Учебный индексатор депозитов на Rust.

Сейчас готовы:
- этап 1: каркас, PostgreSQL, миграции и seed для Ethereum и Tron
- этап 2: клиенты `EthClient` и `TronClient`
- этап 4: админка на axum

Этап 3 (воркеры) ещё впереди. Поэтому Start/Stop пока только пишет флаг `enabled` в базу, а страница блоков показывает пустой список.

## Что уже есть

- таблицы `assets`, `blockchains`, `asset_blockchains`, `blocks` по схеме depositary
- seed: ETH, TRX, USDT в сетях Ethereum и Tron
- клиенты Ethereum и Tron читают последний блок и блок по номеру
- RPC берётся из `ETH_RPC_URL` / `TRON_RPC_URL`, а если переменная пустая — из `blockchains.node_url`
- админка: меню `blockchains`, `assets`, `blocks`, `admin_users`
- Start/Stop сетей, просмотр последних блоков
- `blockchains`, `assets`, `asset_blockchains` и `admin_users`: список, создание и редактирование
- вход по паролю и policy:
  - `admin` может всё
  - `operator` может смотреть всё, кроме `admin_users`
  - `viewer` может только смотреть блоки

`asset_blockchains` нужна потому, что адрес контракта в этой схеме лежит не в `assets`, а в связке актива и сети.

Интервал опроса хранится в колонке `blockchains.poll_interval_secs`.

Для блоков сохранён `confirmation_status` (`pending` / `confirmed` / `orphaned`). Статус разбора `raw` / `processed` из этапа 5 добавим, когда дойдём до глубокого парсинга.

В Docker работает только PostgreSQL. Rust-приложение запускается локально.

## Запуск

Нужны Rust, Docker и Docker Compose.

```bash
docker compose up -d
cargo run
```

Проверить клиенты сетей:

```bash
cargo test --test chain_clients
```

Админка откроется на [http://127.0.0.1:8080](http://127.0.0.1:8080).

Локальные пользователи:
- `admin` / `admin`
- `operator` / `operator`
- `viewer` / `viewer`

Повторный `cargo run` безопасен: миграции и seed не дублируют данные.

Остановить базу:

```bash
docker compose down
```

Строка подключения лежит в `.env`:

```text
DATABASE_URL=postgres://digy:digy@127.0.0.1:5433/digy_dep
ADMIN_ADDR=127.0.0.1:8080
SESSION_SECRET=digy-dep-dev-session-secret
ETH_RPC_URL=
TRON_RPC_URL=
```

Если `ETH_RPC_URL` или `TRON_RPC_URL` пустые, клиент берёт `node_url` из базы.

Порт `5433` выбран специально, чтобы не пересечься с другим PostgreSQL на `5432`. Порт `8080` выбран потому, что `3000` уже занят.

## Дальше по плану

1. Каркас и БД — готово
2. Клиенты `EthClient` и `TronClient` — готово
3. Воркеры чтения блоков
4. Админка на axum — готово в первой версии
5. Разбор транзакций и фильтр по контрактам
