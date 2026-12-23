# Stage 3 Workers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Воркеры читают шапки блоков Ethereum и Tron, пишут их в `blocks`, двигают курсор и подтверждают глубокие блоки. Start/Stop управляет воркером сети.

**Architecture:** `cargo run` поднимает axum и супервизор. Супервизор каждые 2 секунды смотрит `blockchains.enabled` и держит отдельный цикл на сеть. Цикл читает tip, сверяет pending-окно, параллельно берёт до 3 новых высот, пишет блоки сразу и двигает `processed_height` только без дыр.

**Tech Stack:** Rust 2024, tokio, sqlx, reqwest, PostgreSQL, существующие `EthClient` / `TronClient`.

**Spec:** `docs/superpowers/specs/2026-12-23-stage-3-workers-design.md`

## Global Constraints

- Клиент возвращает только шапку: номер, хеш, время, `metadata` с `parent_hash` и исходным `timestamp`.
- RPC: сначала `ETH_RPC_URL` / `TRON_RPC_URL`, если пусто — `blockchains.node_url`.
- Если `processed_height = 0`, стартуем с текущего блока сети и не догоняем историю.
- Транзакции в Postgres не пишем.
- Размер батча новых блоков: 3.
- Отдельные строки `orphaned` не храним: при смене хеша перезаписываем шапку и снова ставим `pending`.
- Confirmed-блоки после `min_confirmations` больше не перечитываем.
- Падение RPC не роняет процесс: пауза `poll_interval_secs` и повтор.
- Не коммитить `.env` и ключи GetBlock.
- Коммит делать только если пользователь явно попросил. Перед коммитом добавить файл в `docs/changes/`.
- Тесты воркеров пишут только в сеть `worker_test`, не в `ethereum` и `tron`.

## File map

- Create: `src/worker/logic.rs` — чистые правила курсора, окна и подтверждений.
- Create: `src/worker/cycle.rs` — один проход сети.
- Create: `src/worker/supervisor.rs` — запуск и остановка циклов по `enabled`.
- Create: `src/worker/mod.rs` — сборка модуля и `BATCH_SIZE`.
- Create: `src/worker/fake.rs` — учебный `ChainClient` для тестов.
- Modify: `src/lib.rs` — экспортировать `db` и `worker`.
- Modify: `src/main.rs`, `src/web/*.rs` — брать `db` из `digy_dep`.
- Modify: `src/db.rs` — функции чтения и записи блоков и высот.
- Modify: `templates/blockchains.html` — текст про Start/Stop.
- Modify: `README.md`, `docs/plan.md`.
- Test: `tests/worker_logic.rs`, `tests/worker_store.rs`, `tests/worker_cycle.rs`, `tests/worker_supervisor.rs`.

Сейчас `src/db.rs` подключён только в бинарнике через `mod db`. Библиотечные тесты его не видят. Начиная с Task 2 `db` становится модулем библиотеки.

---

### Task 1: Чистые правила курсора и окна

**Files:**
- Create: `src/worker/logic.rs`
- Create: `src/worker/mod.rs`
- Modify: `src/lib.rs`
- Test: `tests/worker_logic.rs`

**Interfaces:**
- Consumes: ничего из воркеров.
- Produces:
  - `pub const BATCH_SIZE: usize = 3`
  - `pub fn pending_window(node_height: i64, min_confirmations: i32) -> (i64, i64)`
  - `pub fn should_confirm(node_height: i64, number: i64, min_confirmations: i32) -> bool`
  - `pub fn next_missing_heights(processed_height: i64, node_height: i64, existing: &BTreeSet<i64>, limit: usize) -> Vec<i64>`
  - `pub fn contiguous_height(processed_height: i64, existing: &BTreeSet<i64>) -> i64`

- [ ] **Step 1: Write the failing test**

Create `tests/worker_logic.rs`:

```rust
use std::collections::BTreeSet;

use digy_dep::worker::logic::{
    contiguous_height, next_missing_heights, pending_window, should_confirm,
};

#[test]
fn pending_window_covers_last_min_confirmations() {
    assert_eq!(pending_window(1000, 12), (989, 1000));
}

#[test]
fn block_confirms_when_depth_reaches_min_confirmations() {
    assert!(should_confirm(1000, 988, 12));
    assert!(!should_confirm(1000, 989, 12));
}

#[test]
fn next_missing_heights_fills_holes_first() {
    let existing = BTreeSet::from([10, 11, 13]);
    assert_eq!(next_missing_heights(11, 20, &existing, 3), vec![12, 14, 15]);
}

#[test]
fn contiguous_height_stops_before_hole() {
    let existing = BTreeSet::from([10, 11, 13]);
    assert_eq!(contiguous_height(11, &existing), 11);
    let filled = BTreeSet::from([10, 11, 12, 13]);
    assert_eq!(contiguous_height(11, &filled), 13);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test worker_logic`

Expected: FAIL with unresolved import `digy_dep::worker`.

- [ ] **Step 3: Write minimal implementation**

`src/lib.rs`:

```rust
pub mod chain;
pub mod worker;
```

`src/worker/mod.rs`:

```rust
pub mod logic;

pub const BATCH_SIZE: usize = 3;
```

`src/worker/logic.rs`:

```rust
use std::collections::BTreeSet;

pub fn pending_window(node_height: i64, min_confirmations: i32) -> (i64, i64) {
    let min_confirmations = i64::from(min_confirmations.max(0));
    let start = (node_height - min_confirmations + 1).max(0);
    (start, node_height)
}

pub fn should_confirm(node_height: i64, number: i64, min_confirmations: i32) -> bool {
    node_height - number >= i64::from(min_confirmations)
}

pub fn next_missing_heights(
    processed_height: i64,
    node_height: i64,
    existing: &BTreeSet<i64>,
    limit: usize,
) -> Vec<i64> {
    ((processed_height + 1)..=node_height)
        .filter(|height| !existing.contains(height))
        .take(limit)
        .collect()
}

pub fn contiguous_height(processed_height: i64, existing: &BTreeSet<i64>) -> i64 {
    let mut height = processed_height;
    while existing.contains(&(height + 1)) {
        height += 1;
    }
    height
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test worker_logic`

Expected: PASS, 4 tests.

- [ ] **Step 5: Commit**

Только если пользователь попросил коммит. Сначала `docs/changes/stage-3-workers.md`.

```bash
git add src/lib.rs src/worker/mod.rs src/worker/logic.rs tests/worker_logic.rs docs/changes/stage-3-workers.md
git commit -m "$(cat <<'EOF'
STAGE-3 Add cursor and confirmation rules for block workers

EOF
)"
```

---

### Task 2: Запись блоков и высот в Postgres

**Files:**
- Modify: `src/lib.rs`
- Modify: `src/main.rs`
- Modify: `src/web/mod.rs`
- Modify: `src/web/blockchains.rs`
- Modify: `src/web/blocks.rs`
- Modify: `src/web/assets.rs`
- Modify: `src/web/users.rs`
- Modify: `src/db.rs`
- Test: `tests/worker_store.rs`

**Interfaces:**
- Consumes: `Blockchain`, `Block`, `ChainBlock`.
- Produces:
  - `pub async fn list_block_numbers_from(pool: &PgPool, blockchain_key: &str, from_number: i64) -> Result<BTreeSet<i64>>`
  - `pub async fn list_pending_blocks_in_window(pool: &PgPool, blockchain_key: &str, from_number: i64, to_number: i64) -> Result<Vec<Block>>`
  - `pub async fn upsert_pending_block(pool: &PgPool, blockchain_key: &str, block: &ChainBlock) -> Result<()>`
  - `pub async fn confirm_blocks_up_to(pool: &PgPool, blockchain_key: &str, max_number: i64) -> Result<()>`
  - `pub async fn update_chain_heights(pool: &PgPool, blockchain_key: &str, processed_height: i64, confirmed_height: i64, node_height: i64) -> Result<()>`
  - `pub async fn max_confirmed_height(pool: &PgPool, blockchain_key: &str) -> Result<i64>`

- [ ] **Step 1: Write the failing test**

Create `tests/worker_store.rs`:

```rust
use chrono::{TimeZone, Utc};
use digy_dep::chain::ChainBlock;
use digy_dep::db;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;

async fn pool() -> sqlx::PgPool {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ('worker_test', 'Worker Test', 'http://example', 'ethereum', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE
         SET processed_height = 0, confirmed_height = 0, node_height = 0, enabled = FALSE",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'worker_test'")
        .execute(&pool)
        .await
        .unwrap();
    pool
}

fn header(number: i64, hash: &str) -> ChainBlock {
    ChainBlock {
        number,
        hash: hash.to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
        metadata: json!({"parent_hash": "0xparent", "timestamp": 1_700_000_000}),
    }
}

#[tokio::test]
async fn upsert_rewrites_pending_header_when_hash_changes() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_test", &header(100, "hash-a"))
        .await
        .unwrap();
    db::upsert_pending_block(&pool, "worker_test", &header(100, "hash-b"))
        .await
        .unwrap();

    let blocks = db::list_recent_blocks(&pool, "worker_test", 20).await.unwrap();
    assert_eq!(blocks[0].block_hash, "hash-b");
    assert_eq!(blocks[0].confirmation_status, "pending");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `docker compose up -d && cargo test --test worker_store`

Expected: FAIL with unresolved `digy_dep::db` or missing `upsert_pending_block`.

- [ ] **Step 3: Write minimal implementation**

`src/lib.rs`:

```rust
pub mod chain;
pub mod db;
pub mod worker;
```

В `src/main.rs` уберите `mod db;` и добавьте `use digy_dep::db;`.

Во всех `src/web/*.rs` замените `use crate::db` на `use digy_dep::db`.

Добавьте в конец `src/db.rs`:

```rust
use std::collections::BTreeSet;

use crate::chain::ChainBlock;

pub async fn list_block_numbers_from(
    pool: &PgPool,
    blockchain_key: &str,
    from_number: i64,
) -> Result<BTreeSet<i64>> {
    let numbers = sqlx::query_scalar::<_, i64>(
        "SELECT number FROM blocks
         WHERE blockchain_key = $1 AND number >= $2
         ORDER BY number",
    )
    .bind(blockchain_key)
    .bind(from_number)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать номера блоков")?;
    Ok(numbers.into_iter().collect())
}

pub async fn list_pending_blocks_in_window(
    pool: &PgPool,
    blockchain_key: &str,
    from_number: i64,
    to_number: i64,
) -> Result<Vec<Block>> {
    sqlx::query_as::<_, Block>(
        "SELECT blockchain_key, number, block_hash, issued_at, confirmation_status
         FROM blocks
         WHERE blockchain_key = $1
           AND confirmation_status = 'pending'
           AND number BETWEEN $2 AND $3
         ORDER BY number",
    )
    .bind(blockchain_key)
    .bind(from_number)
    .bind(to_number)
    .fetch_all(pool)
    .await
    .context("не удалось прочитать pending-блоки")
}

pub async fn upsert_pending_block(
    pool: &PgPool,
    blockchain_key: &str,
    block: &ChainBlock,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO blocks (
             blockchain_key, block_hash, number, issued_at, confirmation_status, metadata
         ) VALUES ($1, $2, $3, $4, 'pending', $5)
         ON CONFLICT (blockchain_key, number) DO UPDATE
         SET block_hash = EXCLUDED.block_hash,
             issued_at = EXCLUDED.issued_at,
             metadata = EXCLUDED.metadata,
             confirmation_status = 'pending',
             updated_at = now()
         WHERE blocks.block_hash IS DISTINCT FROM EXCLUDED.block_hash",
    )
    .bind(blockchain_key)
    .bind(&block.hash)
    .bind(block.number)
    .bind(block.issued_at)
    .bind(&block.metadata)
    .execute(pool)
    .await
    .context("не удалось сохранить блок")?;
    Ok(())
}

pub async fn confirm_blocks_up_to(
    pool: &PgPool,
    blockchain_key: &str,
    max_number: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE blocks
         SET confirmation_status = 'confirmed', updated_at = now()
         WHERE blockchain_key = $1
           AND confirmation_status = 'pending'
           AND number <= $2",
    )
    .bind(blockchain_key)
    .bind(max_number)
    .execute(pool)
    .await
    .context("не удалось подтвердить блоки")?;
    Ok(())
}

pub async fn max_confirmed_height(pool: &PgPool, blockchain_key: &str) -> Result<i64> {
    let height = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT MAX(number) FROM blocks
         WHERE blockchain_key = $1 AND confirmation_status = 'confirmed'",
    )
    .bind(blockchain_key)
    .fetch_one(pool)
    .await
    .context("не удалось прочитать confirmed_height")?;
    Ok(height.unwrap_or(0))
}

pub async fn update_chain_heights(
    pool: &PgPool,
    blockchain_key: &str,
    processed_height: i64,
    confirmed_height: i64,
    node_height: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE blockchains
         SET processed_height = $2,
             confirmed_height = $3,
             node_height = $4,
             updated_at = now()
         WHERE key = $1",
    )
    .bind(blockchain_key)
    .bind(processed_height)
    .bind(confirmed_height)
    .bind(node_height)
    .execute(pool)
    .await
    .context("не удалось обновить высоты сети")?;
    Ok(())
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test worker_store --test worker_logic && cargo check`

Expected: PASS and the admin binary still compiles.

- [ ] **Step 5: Commit**

Только по просьбе пользователя, с `docs/changes/stage-3-workers.md`.

---

### Task 3: Один цикл сети на учебном клиенте

**Files:**
- Create: `src/worker/fake.rs`
- Create: `src/worker/cycle.rs`
- Modify: `src/worker/mod.rs`
- Test: `tests/worker_cycle.rs`

**Interfaces:**
- Consumes: `ChainClient`, функции Task 1 и Task 2, `BATCH_SIZE`.
- Produces:
  - `pub struct FakeClient`
  - `pub struct CycleOutcome { pub processed_height: i64, pub node_height: i64, pub caught_up: bool }`
  - `pub async fn run_cycle<C>(pool: &PgPool, blockchain_key: &str, client: Arc<C>) -> Result<CycleOutcome> where C: ChainClient + Send + Sync + 'static`

- [ ] **Step 1: Write the failing test**

Create `tests/worker_cycle.rs`:

```rust
use std::sync::Arc;

use chrono::{TimeZone, Utc};
use digy_dep::chain::ChainBlock;
use digy_dep::db;
use digy_dep::worker::cycle::run_cycle;
use digy_dep::worker::fake::FakeClient;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;

fn header(number: i64, hash: &str) -> ChainBlock {
    ChainBlock {
        number,
        hash: hash.to_string(),
        issued_at: Utc.timestamp_opt(1_700_000_000 + number, 0).unwrap(),
        metadata: json!({"parent_hash": format!("p{number}"), "timestamp": number}),
    }
}

async fn pool() -> sqlx::PgPool {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ('worker_test', 'Worker Test', 'http://example', 'ethereum', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE
         SET processed_height = 0, confirmed_height = 0, node_height = 0,
             min_confirmations = 12, enabled = FALSE",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM blocks WHERE blockchain_key = 'worker_test'")
        .execute(&pool)
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn zero_cursor_saves_only_current_tip() {
    let pool = pool().await;
    let client = FakeClient::new(header(110, "tip"));
    client.insert(header(109, "old"));

    let outcome = run_cycle(&pool, "worker_test", Arc::new(client)).await.unwrap();
    assert_eq!(outcome.processed_height, 110);

    let numbers = db::list_block_numbers_from(&pool, "worker_test", 0).await.unwrap();
    assert!(numbers.contains(&110));
    assert!(!numbers.contains(&109));
}

#[tokio::test]
async fn cycle_reads_at_most_three_new_heights() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_test", &header(110, "h110"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_test", 110, 0, 110)
        .await
        .unwrap();

    let client = FakeClient::new(header(120, "h120"));
    for number in 111..=120 {
        client.insert(header(number, &format!("h{number}")));
    }

    run_cycle(&pool, "worker_test", Arc::new(client)).await.unwrap();
    let numbers = db::list_block_numbers_from(&pool, "worker_test", 111)
        .await
        .unwrap();
    assert_eq!(numbers.len(), 3);
}

#[tokio::test]
async fn failed_rpc_does_not_block_other_headers() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_test", &header(110, "h110"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_test", 110, 0, 110)
        .await
        .unwrap();

    let client = FakeClient::new(header(113, "h113"));
    client.insert(header(111, "h111"));
    client.fail_number(112);
    client.insert(header(113, "h113"));

    run_cycle(&pool, "worker_test", Arc::new(client)).await.unwrap();
    let numbers = db::list_block_numbers_from(&pool, "worker_test", 111)
        .await
        .unwrap();
    assert!(numbers.contains(&111));
    assert!(!numbers.contains(&112));
    assert!(numbers.contains(&113));

    let chain = db::get_blockchain(&pool, "worker_test").await.unwrap().unwrap();
    assert_eq!(chain.processed_height, 111);
}

#[tokio::test]
async fn pending_hash_change_rewrites_header() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_test", &header(110, "old"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_test", 110, 0, 110)
        .await
        .unwrap();

    let client = FakeClient::new(header(110, "new"));
    run_cycle(&pool, "worker_test", Arc::new(client)).await.unwrap();

    let blocks = db::list_recent_blocks(&pool, "worker_test", 20).await.unwrap();
    assert_eq!(blocks[0].block_hash, "new");
    assert_eq!(blocks[0].confirmation_status, "pending");
}

#[tokio::test]
async fn deep_block_becomes_confirmed() {
    let pool = pool().await;
    db::upsert_pending_block(&pool, "worker_test", &header(100, "deep"))
        .await
        .unwrap();
    db::update_chain_heights(&pool, "worker_test", 100, 0, 100)
        .await
        .unwrap();

    let client = FakeClient::new(header(112, "tip"));
    for number in 101..=112 {
        client.insert(header(number, &format!("h{number}")));
    }

    for _ in 0..5 {
        run_cycle(&pool, "worker_test", Arc::new(client.clone())).await.unwrap();
    }

    let blocks = db::list_recent_blocks(&pool, "worker_test", 50).await.unwrap();
    let stored = blocks.iter().find(|block| block.number == 100).unwrap();
    assert_eq!(stored.confirmation_status, "confirmed");
}
```

`FakeClient` должен быть `Clone`, чтобы тест подтверждения мог передать клиент в несколько циклов. Либо создайте один `Arc<FakeClient>` до цикла.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test worker_cycle`

Expected: FAIL with unresolved `run_cycle` / `FakeClient`.

- [ ] **Step 3: Write minimal implementation**

`src/worker/mod.rs`:

```rust
pub mod cycle;
pub mod fake;
pub mod logic;

pub const BATCH_SIZE: usize = 3;
```

`src/worker/fake.rs`:

```rust
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use anyhow::{Result, bail};

use crate::chain::{ChainBlock, ChainClient};

#[derive(Clone)]
pub struct FakeClient {
    latest: Arc<Mutex<ChainBlock>>,
    blocks: Arc<Mutex<BTreeMap<i64, ChainBlock>>>,
    fail: Arc<Mutex<BTreeSet<i64>>>,
}

impl FakeClient {
    pub fn new(latest: ChainBlock) -> Self {
        let mut blocks = BTreeMap::new();
        blocks.insert(latest.number, latest.clone());
        Self {
            latest: Arc::new(Mutex::new(latest)),
            blocks: Arc::new(Mutex::new(blocks)),
            fail: Arc::new(Mutex::new(BTreeSet::new())),
        }
    }

    pub fn insert(&self, block: ChainBlock) {
        self.blocks.lock().unwrap().insert(block.number, block);
    }

    pub fn fail_number(&self, number: i64) {
        self.fail.lock().unwrap().insert(number);
    }
}

impl ChainClient for FakeClient {
    async fn latest_block(&self) -> Result<ChainBlock> {
        Ok(self.latest.lock().unwrap().clone())
    }

    async fn block_by_number(&self, number: i64) -> Result<ChainBlock> {
        if self.fail.lock().unwrap().contains(&number) {
            bail!("учебный RPC отказ для блока {number}");
        }
        self.blocks
            .lock()
            .unwrap()
            .get(&number)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("нет учебного блока {number}"))
    }
}
```

`src/worker/cycle.rs`:

```rust
use std::sync::Arc;

use anyhow::{Context, Result};
use sqlx::PgPool;

use crate::chain::{ChainBlock, ChainClient};
use crate::db::{self, Blockchain};

use super::logic::{contiguous_height, next_missing_heights, pending_window};
use super::BATCH_SIZE;

pub struct CycleOutcome {
    pub processed_height: i64,
    pub node_height: i64,
    pub caught_up: bool,
}

pub async fn run_cycle<C>(
    pool: &PgPool,
    blockchain_key: &str,
    client: Arc<C>,
) -> Result<CycleOutcome>
where
    C: ChainClient + Send + Sync + 'static,
{
    let chain = db::get_blockchain(pool, blockchain_key)
        .await?
        .context("сеть не найдена")?;
    let tip = client.latest_block().await?;
    let node_height = tip.number;

    if chain.processed_height == 0 {
        db::upsert_pending_block(pool, &chain.key, &tip).await?;
        confirm_and_store(pool, &chain, node_height, node_height).await?;
        return Ok(CycleOutcome {
            processed_height: node_height,
            node_height,
            caught_up: true,
        });
    }

    let (from, to) = pending_window(node_height, chain.min_confirmations);
    let pending = db::list_pending_blocks_in_window(pool, &chain.key, from, to).await?;
    let pending_numbers: Vec<i64> = pending.into_iter().map(|block| block.number).collect();
    for result in fetch_headers(client.clone(), pending_numbers).await {
        if let Ok(header) = result {
            db::upsert_pending_block(pool, &chain.key, &header).await?;
        }
    }

    let existing = db::list_block_numbers_from(pool, &chain.key, chain.processed_height + 1).await?;
    let missing = next_missing_heights(
        chain.processed_height,
        node_height,
        &existing,
        BATCH_SIZE,
    );
    for result in fetch_headers(client.clone(), missing).await {
        if let Ok(header) = result {
            db::upsert_pending_block(pool, &chain.key, &header).await?;
        }
    }

    let stored = db::list_block_numbers_from(pool, &chain.key, chain.processed_height + 1).await?;
    let processed_height = contiguous_height(chain.processed_height, &stored);
    confirm_and_store(pool, &chain, processed_height, node_height).await?;

    Ok(CycleOutcome {
        processed_height,
        node_height,
        caught_up: processed_height >= node_height,
    })
}

async fn fetch_headers<C>(client: Arc<C>, numbers: Vec<i64>) -> Vec<Result<ChainBlock>>
where
    C: ChainClient + Send + Sync + 'static,
{
    let mut joins = Vec::new();
    for number in numbers {
        let client = client.clone();
        joins.push(tokio::spawn(async move { client.block_by_number(number).await }));
    }

    let mut out = Vec::new();
    for join in joins {
        match join.await {
            Ok(result) => out.push(result),
            Err(error) => out.push(Err(anyhow::anyhow!(error))),
        }
    }
    out
}

async fn confirm_and_store(
    pool: &PgPool,
    chain: &Blockchain,
    processed_height: i64,
    node_height: i64,
) -> Result<()> {
    let confirm_upto = node_height - i64::from(chain.min_confirmations);
    if confirm_upto >= 0 {
        db::confirm_blocks_up_to(pool, &chain.key, confirm_upto).await?;
    }
    let confirmed_height = db::max_confirmed_height(pool, &chain.key).await?;
    db::update_chain_heights(
        pool,
        &chain.key,
        processed_height,
        confirmed_height,
        node_height,
    )
    .await
}
```

В тесте `deep_block_becomes_confirmed` создайте `let client = Arc::new(FakeClient::new(...));` и передавайте `client.clone()`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test worker_cycle --test worker_store --test worker_logic`

Expected: PASS.

- [ ] **Step 5: Commit**

Только по просьбе пользователя.

---

### Task 4: Супервизор и цикл с паузой

**Files:**
- Create: `src/worker/supervisor.rs`
- Modify: `src/worker/mod.rs`
- Test: `tests/worker_supervisor.rs`

**Interfaces:**
- Consumes: `run_cycle`, `db::list_blockchains`, `rpc_url_for_chain`, `EthClient`, `TronClient`.
- Produces:
  - `pub struct WorkerHandle { pub stop: watch::Sender<bool>, pub join: JoinHandle<()> }`
  - `pub async fn reconcile_workers(pool: &PgPool, workers: &mut HashMap<String, WorkerHandle>) -> Result<()>`
  - `pub async fn run_supervisor(pool: PgPool)`

- [ ] **Step 1: Write the failing test**

Create `tests/worker_supervisor.rs`:

```rust
use std::collections::HashMap;

use digy_dep::db;
use digy_dep::worker::supervisor::{reconcile_workers, WorkerHandle};
use sqlx::postgres::PgPoolOptions;

#[tokio::test]
async fn reconcile_starts_and_stops_worker_test_chain() {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    db::set_blockchain_enabled(&pool, "ethereum", false).await.unwrap();
    db::set_blockchain_enabled(&pool, "tron", false).await.unwrap();
    sqlx::query(
        "INSERT INTO blockchains (
             key, name, node_url, adapter, min_confirmations, enabled, poll_interval_secs
         ) VALUES ('worker_test', 'Worker Test', 'http://127.0.0.1:1', 'ethereum', 12, FALSE, 12)
         ON CONFLICT (key) DO UPDATE SET enabled = FALSE, node_url = 'http://127.0.0.1:1'",
    )
    .execute(&pool)
    .await
    .unwrap();

    let mut workers: HashMap<String, WorkerHandle> = HashMap::new();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    assert!(!workers.contains_key("worker_test"));

    db::set_blockchain_enabled(&pool, "worker_test", true).await.unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    assert!(workers.contains_key("worker_test"));

    db::set_blockchain_enabled(&pool, "worker_test", false).await.unwrap();
    reconcile_workers(&pool, &mut workers).await.unwrap();
    assert!(!workers.contains_key("worker_test"));

    db::set_blockchain_enabled(&pool, "ethereum", true).await.unwrap();
    db::set_blockchain_enabled(&pool, "tron", true).await.unwrap();
}
```

`worker_test` смотрит на `http://127.0.0.1:1`, поэтому цикл может писать ошибку RPC. Тест проверяет только появление и исчезновение handle.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test worker_supervisor`

Expected: FAIL with unresolved `reconcile_workers`.

- [ ] **Step 3: Write minimal implementation**

`src/worker/mod.rs`:

```rust
pub mod cycle;
pub mod fake;
pub mod logic;
pub mod supervisor;

pub const BATCH_SIZE: usize = 3;
```

`src/worker/supervisor.rs`:

```rust
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use sqlx::PgPool;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::chain::{EthClient, TronClient, rpc_url_for_chain};
use crate::db::{self, Blockchain};

use super::cycle::{run_cycle, CycleOutcome};

pub struct WorkerHandle {
    pub stop: watch::Sender<bool>,
    pub join: JoinHandle<()>,
}

pub async fn reconcile_workers(
    pool: &PgPool,
    workers: &mut HashMap<String, WorkerHandle>,
) -> Result<()> {
    let chains = db::list_blockchains(pool).await?;
    let enabled: HashMap<_, _> = chains
        .iter()
        .filter(|chain| chain.enabled)
        .map(|chain| (chain.key.clone(), chain.clone()))
        .collect();

    let running: Vec<String> = workers.keys().cloned().collect();
    for key in running {
        if !enabled.contains_key(&key) {
            if let Some(handle) = workers.remove(&key) {
                let _ = handle.stop.send(true);
            }
        }
    }

    for chain in enabled.into_values() {
        if workers.contains_key(&chain.key) {
            continue;
        }
        let (stop, rx) = watch::channel(false);
        let join = tokio::spawn(run_chain_loop(pool.clone(), chain.clone(), rx));
        workers.insert(chain.key, WorkerHandle { stop, join });
    }

    Ok(())
}

pub async fn run_supervisor(pool: PgPool) {
    let mut workers = HashMap::new();
    loop {
        if let Err(error) = reconcile_workers(&pool, &mut workers).await {
            eprintln!("supervisor: {error:#}");
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn run_chain_loop(pool: PgPool, chain: Blockchain, mut stop: watch::Receiver<bool>) {
    loop {
        if *stop.borrow() {
            break;
        }

        let fresh = match db::get_blockchain(&pool, &chain.key).await {
            Ok(Some(fresh)) if fresh.enabled => fresh,
            Ok(_) => break,
            Err(error) => {
                eprintln!("{}: {error:#}", chain.key);
                sleep_or_stop(&mut stop, chain.poll_interval_secs).await;
                continue;
            }
        };

        match run_one(&pool, &fresh).await {
            Ok(outcome) if outcome.caught_up => {
                sleep_or_stop(&mut stop, fresh.poll_interval_secs).await;
            }
            Ok(_) => {}
            Err(error) => {
                eprintln!("{}: {error:#}", fresh.key);
                sleep_or_stop(&mut stop, fresh.poll_interval_secs).await;
            }
        }
    }
}

async fn run_one(pool: &PgPool, chain: &Blockchain) -> Result<CycleOutcome> {
    let rpc_url = rpc_url_for_chain(&chain.adapter, &chain.node_url)?;
    match chain.adapter.as_str() {
        "ethereum" => run_cycle(pool, &chain.key, Arc::new(EthClient::new(rpc_url))).await,
        "tron" => run_cycle(pool, &chain.key, Arc::new(TronClient::new(rpc_url))).await,
        other => anyhow::bail!("неизвестный adapter {other}"),
    }
}

async fn sleep_or_stop(stop: &mut watch::Receiver<bool>, secs: i32) {
    tokio::select! {
        _ = tokio::time::sleep(Duration::from_secs(secs.max(1) as u64)) => {}
        _ = stop.changed() => {}
    }
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test worker_supervisor --test worker_cycle`

Expected: PASS. Тест возвращает `ethereum` и `tron` в `enabled = true`.

- [ ] **Step 5: Commit**

Только по просьбе пользователя.

---

### Task 5: Подключить супервизор к `cargo run` и обновить тексты

**Files:**
- Modify: `src/main.rs`
- Modify: `templates/blockchains.html`
- Modify: `README.md`
- Modify: `docs/plan.md`
- Create: `docs/changes/stage-3-workers.md`

**Interfaces:**
- Consumes: `digy_dep::worker::supervisor::run_supervisor`.
- Produces: процесс, в котором админка и воркеры живут вместе.

- [ ] **Step 1: Write the failing check**

Run: `rg "run_supervisor" src/main.rs`

Expected: no matches.

- [ ] **Step 2: Wire supervisor next to admin**

В `src/main.rs` после seed:

```rust
let worker_pool = pool.clone();
tokio::spawn(async move {
    digy_dep::worker::supervisor::run_supervisor(worker_pool).await;
});

let app = web::router(pool, session_secret);
```

`axum::serve` остаётся главным циклом процесса.

- [ ] **Step 3: Update admin hint and docs**

В `templates/blockchains.html` замените абзац про флаг на:

```html
<p class="muted">Start/Stop включает и выключает воркер сети. Супервизор читает флаг <code>enabled</code> каждые 2 секунды.</p>
```

В `README.md` отметьте этап 3 готовым и уберите фразу, что страница блоков пустая.

В `docs/plan.md` перенесите этап 3 в «Что уже готово» и запишите правила из спеки.

`docs/changes/stage-3-workers.md`:

```markdown
# Этап 3: воркеры чтения блоков

## Overview

Воркеры читают шапки Ethereum и Tron, пишут их в `blocks` и двигают курсор сети. Start/Stop включает и выключает воркер. Падение RPC даёт паузу и повтор.

## Blocks

| Block | Зачем |
| --- | --- |
| Цикл сети | Читать tip, pending-окно и до 3 новых блоков |
| Супервизор | Поднимать и гасить воркеры по `enabled` |
| Админка и docs | Показать, что блоки появляются после Start |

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
```

- [ ] **Step 4: Verify**

Run:

```bash
cargo test --test worker_logic --test worker_store --test worker_cycle --test worker_supervisor
cargo test --test chain_clients
```

Expected: тесты воркеров PASS. `chain_clients` требует живые RPC URL.

Ручная проверка:

```bash
docker compose up -d
cargo run
```

Открыть http://127.0.0.1:8080, войти `admin` / `admin`. На `/blocks` появляются свежие шапки. Stop у одной сети останавливает новые блоки только этой сети.

- [ ] **Step 5: Commit**

Только по просьбе пользователя.

---

## Self-review

Spec coverage:

- супервизор и `enabled` — Task 4 и 5
- старт с текущего блока при нуле — Task 3
- батч 3 и параллельное чтение — Task 3 `fetch_headers`
- независимая запись и курсор без дыр — Task 1 и 3
- pending-окно и перезапись хеша — Task 2 и 3
- confirmed по `min_confirmations` — Task 1, 2, 3
- пауза при ошибке RPC — Task 4
- админка и docs — Task 5

Типы согласованы: `run_cycle(pool, blockchain_key, Arc<C>)`, `BATCH_SIZE = 3`, окно `(i64, i64)`, тестовая сеть `worker_test`.
