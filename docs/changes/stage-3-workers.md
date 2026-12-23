# Этап 3: воркеры чтения блоков

## Overview

Воркеры читают шапки Ethereum и Tron, пишут их в `blocks` и двигают курсор сети. Start/Stop включает и выключает воркер. Падение RPC даёт паузу и повтор.

## Blocks

| Block | Зачем |
| --- | --- |
| Цикл сети | Читать tip, pending-окно и до 3 новых блоков |
| Супервизор | Поднимать и гасить воркеры по `enabled` |
| Админка и docs | Показать, что блоки появляются после Start |
| Исправления ревью | Не глотать RPC-ошибки, писать шапки по готовности, не блокировать Stop |
| Очистка тестовых сетей | Убирать `worker_*` из `blockchains` после тестов |

## Цикл сети

### Decisions

- При `processed_height = 0` сохраняется только текущий tip.
- За цикл читаются до 3 отсутствующих высот, дыры закрываются первыми.
- Смена хеша pending-блока перезаписывает шапку.
- После `min_confirmations` блок становится `confirmed`.

### Changes

- `src/worker/*`, функции записи в `src/db.rs`, супервизор в `src/main.rs`.

### How to verify

- `cargo test --test worker_logic --test worker_store --test worker_cycle --test worker_supervisor`
- `cargo run`, открыть `/blocks`, нажать Stop у одной сети.

## Супервизор

### Decisions

- `cargo run` поднимает админку и супервизор в одном процессе. `axum::serve` остаётся главным циклом.
- Супервизор каждые 2 секунды читает `blockchains.enabled` и запускает или останавливает цикл сети.
- Start/Stop в админке по-прежнему только пишет `enabled`. Если сеть уже включена при старте, супервизор сам поднимет воркер.
- Ошибка RPC или базы не останавливает процесс: воркер пишет ошибку, ждёт `poll_interval_secs` и повторяет цикл.

### Changes

- `src/worker/supervisor.rs`, `src/main.rs`

### How to verify

- `cargo test --test worker_supervisor`
- После `cargo run` сети с `enabled = true` начинают писать блоки. Stop гасит только воркер этой сети.

## Админка и docs

### Decisions

- Подсказка на странице сетей говорит, что Start/Stop включает и выключает воркер.
- README и `docs/plan.md` отмечают этап 3 готовым.

### Changes

- `templates/blockchains.html`, `README.md`, `docs/plan.md`

### How to verify

- На `/blockchains` видна новая подсказка про воркер и опрос `enabled` каждые 2 секунды.
- На `/blocks` после `cargo run` появляются свежие шапки включённых сетей.

## Исправления ревью

### Decisions

- Если tip уже сохранён, а `processed_height` остался `0`, курсор восстанавливается по непрерывной цепочке.
- Успешная шапка пишется сразу после ответа RPC.
- Частичный отказ RPC сохраняет удачные блоки, возвращает ошибку цикла и даёт супервизору паузу.
- Stop шлёт сигнал остановки и не ждёт завершения цикла в том же проходе reconcile.

### Changes

- `src/worker/cycle.rs`, `src/worker/supervisor.rs`, `src/worker/fake.rs`, `src/main.rs`
- `tests/worker_cycle.rs`, `tests/worker_supervisor.rs`

### How to verify

- `cargo test --test worker_cycle --test worker_supervisor`
- Частичный отказ RPC возвращает ошибку, быстрый сосед сохраняется раньше медленного, Stop одной сети не блокирует другую.

## Очистка тестовых сетей

### Decisions

- Тесты пишут во временные сети `worker_store`, `worker_cycle`, `worker_supervisor` и `worker_hang`.
- После теста эти строки и их блоки удаляются, чтобы `/blockchains` снова показывал только рабочие сети.
- Ethereum и Tron тесты не удаляют: супервизор только возвращает им `enabled = true`.

### Changes

- `tests/worker_store.rs`, `tests/worker_cycle.rs`, `tests/worker_supervisor.rs`

### How to verify

- `cargo test --test worker_store --test worker_cycle --test worker_supervisor`
- После прогона в `blockchains` остаются `ethereum` и `tron`.
