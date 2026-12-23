# digy_dep

Учебный индексатор депозитов на Rust. Сейчас готов **этап 1**: каркас, PostgreSQL, миграции и seed для Ethereum и Tron.

## Что уже есть

- таблицы `assets`, `blockchains`, `asset_blockchains`, `blocks` по схеме depositary
- seed: ETH, TRX, USDT в сетях Ethereum и Tron
- программа подключается к базе, накатывает миграции, записывает seed и печатает каталог

`asset_blockchains` нужна потому, что адрес контракта в этой схеме лежит не в `assets`, а в связке актива и сети.

Интервал опроса пока хранится в `blockchains.options.poll_interval_secs`. На этапе админки его можно вынести в отдельную колонку.

Для блоков сохранён `confirmation_status` (`pending` / `confirmed` / `orphaned`). Статус разбора `raw` / `processed` из этапа 5 добавим, когда дойдём до глубокого парсинга.

## Запуск

Нужны Rust, Docker и Docker Compose.

```bash
docker compose up -d
cargo run
```

Повторный `cargo run` безопасен: миграции и seed не дублируют данные.

Остановить базу:

```bash
docker compose down
```

Строка подключения лежит в `.env`:

```text
DATABASE_URL=postgres://digy:digy@127.0.0.1:5433/digy_dep
```

Порт `5433` выбран специально, чтобы не пересечься с другим PostgreSQL на `5432`.

## Дальше по плану

1. Каркас и БД — текущий этап
2. Клиенты `EthClient` и `TronClient`
3. Воркеры чтения блоков
4. Админка на axum
5. Разбор транзакций и фильтр по контрактам
