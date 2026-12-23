# Blocks List And Detail Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `/blocks` показывает шапки по 50 штук, фильтрует по сети и статусу, пишет число найденных блоков и открывает карточку `/blocks/{chain}/{number}`.

**Architecture:** HTML остаётся серверным. Query `chain`, `status`, `page` читает axum. Postgres отдаёт страницу через `LIMIT/OFFSET` и `COUNT(*)`. Карточка читает одну строку вместе с `metadata`. Маршрут `/blockchains/{key}/blocks` удаляется.

**Tech Stack:** Rust 2024, axum, askama, sqlx, PostgreSQL.

**Spec:** `docs/superpowers/specs/2026-12-23-blocks-list-detail-design.md`

## Global Constraints

- На странице 50 блоков.
- Сортировка списка: `issued_at DESC`, затем `number DESC`.
- Пустой `chain` или `status` значит все значения.
- Неизвестная сеть или статус дают пустой список и `Найдено: 0`.
- `page` меньше 1 или не число открывает первую страницу.
- `page` больше последней открывает последнюю страницу.
- Транзакции не показываем.
- Доступ как у текущего `/blocks`: право `ViewBlocks`.
- Старый `/blockchains/{key}/blocks` удаляется без редиректа.
- Тесты пишут только в сеть `blocks_admin`, не в `ethereum` и `tron`, и удаляют её после себя.
- Не коммитить `.env` и ключи GetBlock.
- Коммит только по явной просьбе пользователя.

## File map

- Modify: `src/db.rs` — `BlockDetail`, `count_blocks`, `list_blocks_page`, `get_block`.
- Modify: `src/web/blocks.rs` — список с фильтрами, карточка, удалить `for_chain`.
- Modify: `templates/blocks.html` — форма, счётчик, пагинация, ссылки на карточку.
- Create: `templates/block.html` — карточка блока.
- Modify: `templates/blockchains.html` — кнопка «Блоки» на `/blocks?chain=...`.
- Modify: `templates/layout.html` — стили формы фильтров, если понадобятся.
- Test: `tests/blocks_admin.rs`.

---

### Task 1: Чтение страницы, счётчика и карточки

**Files:**
- Modify: `src/db.rs`
- Test: `tests/blocks_admin.rs`

**Interfaces:**
- Produces:
  - `pub struct BlockDetail { blockchain_key, number, block_hash, issued_at, confirmation_status, metadata }`
  - `pub async fn count_blocks(pool, chain: Option<&str>, status: Option<&str>) -> Result<i64>`
  - `pub async fn list_blocks_page(pool, chain: Option<&str>, status: Option<&str>, limit: i64, offset: i64) -> Result<Vec<Block>>`
  - `pub async fn get_block(pool, blockchain_key: &str, number: i64) -> Result<Option<BlockDetail>>`

- [ ] **Step 1: Write the failing test**

Create `tests/blocks_admin.rs` with a fixture chain `blocks_admin`, 3 blocks, cleanup in `Drop`. Tests:

```rust
#[tokio::test]
async fn first_page_returns_at_most_fifty_and_total_count() { ... }

#[tokio::test]
async fn chain_and_status_filters_narrow_list_and_count() { ... }

#[tokio::test]
async fn get_block_returns_header_and_metadata() { ... }

#[tokio::test]
async fn get_block_missing_returns_none() { ... }
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test blocks_admin`
Expected: FAIL because `count_blocks` / `list_blocks_page` / `get_block` are missing.

- [ ] **Step 3: Write minimal implementation**

Add the three queries and `BlockDetail` in `src/db.rs`. Empty `Option` means no extra `WHERE`. Page query uses the same filters, `ORDER BY issued_at DESC, number DESC`, `LIMIT`, `OFFSET`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test blocks_admin`
Expected: PASS

---

### Task 2: Страница списка и карточка

**Files:**
- Modify: `src/web/blocks.rs`
- Modify: `templates/blocks.html`
- Create: `templates/block.html`
- Modify: `templates/blockchains.html`
- Modify: `templates/layout.html`

**Interfaces:**
- Consumes: `count_blocks`, `list_blocks_page`, `get_block`, `list_blockchains`
- Produces: `GET /blocks`, `GET /blocks/{chain}/{number}`

- [ ] **Step 1: Replace list handler and add detail handler**

`index` reads `Query`, normalizes page, loads chains, count, page of 50. `show` loads `get_block` and returns 404 via `found`. Remove `for_chain` and route `/blockchains/{key}/blocks`.

- [ ] **Step 2: Update templates**

`blocks.html`: GET form, `Найдено: N`, table links to `/blocks/{chain}/{number}` and `/blocks?chain=...`, prev/next.
`block.html`: header fields and metadata.
`blockchains.html`: `href="/blocks?chain={{ chain.key }}"`.

- [ ] **Step 3: Verify compile and DB tests**

Run: `cargo test --test blocks_admin && cargo check`
Expected: PASS / success

- [ ] **Step 4: Browser check**

Open `http://127.0.0.1:8080/blocks`, apply filters, go to page 2 if there are more than 50 blocks, open a card, use «Блоки» on `/blockchains`. Confirm `/blockchains/ethereum/blocks` is gone.

---

## Self-review

- Spec list, card, old URL removal, DB reads, empty filters, and checks each have a task.
- No TBD placeholders.
- Function names in Task 2 match Task 1.
