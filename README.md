# digy_dep

Учебный индексатор депозитов на Rust.

Сейчас готовы:
- этап 1: каркас, PostgreSQL, миграции и seed для Ethereum и Tron
- этап 2: клиенты `EthClient` и `TronClient`
- этап 3: воркеры чтения блоков
- этап 4: админка на axum
- этап 5: разбор транзакций и переводов

Start/Stop включает и выключает воркер сети. После `cargo run` супервизор сам поднимает сети с `enabled = true`, и на странице блоков появляются свежие шапки.

## Что уже есть

- таблицы `assets`, `blockchains`, `asset_blockchains`, `blocks`, `addresses`, `transactions`, `address_transactions`, `transfers` по схеме depositary
- seed: ETH, TRX, USDT в сетях Ethereum и Tron
- клиенты Ethereum и Tron читают последний блок и блок по номеру
- RPC берётся из `ETH_RPC_URL` / `TRON_RPC_URL`, а если переменная пустая — из `blockchains.node_url`
- воркеры читают полные блоки пакетно: Ethereum через `eth_getBlockReceipts`, Tron через `gettransactioninfobyblocknum`; pending-окно сверяется по шапке, полный блок читается снова только при смене хеша
- супервизор каждые 2 секунды смотрит `blockchains.enabled` и поднимает или гасит воркер сети
- админка: боковое меню `blockchains`, `assets`, `blocks`, `transactions`, `transfers`, `addresses`, `admin_users`; стили и шрифт Geist лежат в `static/`
- Start/Stop сетей, просмотр последних блоков
- `blockchains`, `assets`, `asset_blockchains`, `addresses` и `admin_users`: список, создание и редактирование
- `/addresses` фильтрует список по `address_type` и `blockchain_key`
- `/transactions` и `/transfers` — только просмотр, фильтры сети и статуса, `Найдено: N`
- на `/blocks`, `/addresses`, `/transactions` и `/transfers` заголовки таблицы сортируют список и сохраняют фильтры
- на `/blocks` хеш сокращается до 20 символов с `..` посередине, в колонке `Транзакции | Трансферы` стоят счётчики вида `10 | 20`; карточка блока показывает транзакции и вложенные переводы
- вход по паролю и policy:
  - `admin` может всё
  - `operator` может смотреть всё, кроме `admin_users`
  - `viewer` может смотреть блоки, транзакции и переводы

`asset_blockchains` нужна потому, что адрес контракта в этой схеме лежит не в `assets`, а в связке актива и сети.

Интервал опроса хранится в колонке `blockchains.poll_interval_secs`.

Для блоков, транзакций и переводов сохранён `confirmation_status` (`pending` / `confirmed` / `orphaned`). Интересная транзакция — та, где участвует адрес с `blockchain_processing_enabled`. Beacon withdrawal Ethereum тоже считается нативным зачислением.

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

Проверить воркеры и разбор транзакций без живой ноды:

```bash
cargo test --test worker_logic --test worker_store --test worker_cycle --test worker_supervisor --test tx_scan --test tx_store --test tx_clients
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

Подробные договорённости лежат в [`docs/plan.md`](docs/plan.md).

1. Каркас и БД — готово
2. Клиенты `EthClient` и `TronClient` — готово
3. Воркеры чтения блоков — готово
4. Админка на axum — готово в первой версии
5. Разбор транзакций и фильтр по watched-адресам — готово
