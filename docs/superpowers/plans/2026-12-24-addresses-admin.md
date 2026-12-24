# Addresses Admin Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Добавить таблицу `addresses` и админку: список с фильтрами `address_type` и `blockchain_key`, создание и редактирование.

**Architecture:** Миграция создаёт `addresses` рядом с каталогом. `db` читает страницу, счётчик и одну строку, пишет создание и обновление без секретов. HTML как у `/blocks` и форм assets. Права как у assets.

**Tech Stack:** Rust 2024, axum, askama, sqlx, PostgreSQL, uuid.

**Spec:** `docs/superpowers/specs/2026-12-24-addresses-admin-design.md`

## Global Constraints

- Колонка типа: `address_type`, значения `deposit`, `withdraw`, `external`, `service`.
- Статус: `free`, `active`, `archived`.
- На странице 50 адресов, сортировка `id DESC`.
- Пустой фильтр значит все значения.
- Форма не показывает и не пишет `encrypted_secrets`, `external_wallet_id`, `external_address_id`.
- Обновление не затирает эти три колонки.
- `admin` правит, `operator` смотрит, `viewer` не видит.
- Тесты пишут в сеть `addresses_admin` и удаляют её после себя.
- Коммит только по явной просьбе пользователя.

## File map

- Create: `migrations/20261224120000_create_addresses.sql`
- Modify: `Cargo.toml` — sqlx feature `uuid`, crate `uuid`
- Modify: `src/db.rs` — модель и запросы адресов
- Create: `src/web/addresses.rs`
- Modify: `src/web/mod.rs`, `src/policy.rs`, `templates/layout.html`
- Create: `templates/addresses.html`, `templates/address_form.html`
- Modify: `README.md`, `docs/plan.md`
- Test: `tests/addresses_admin.rs`

---

### Task 1: Таблица и чтение/запись адресов

**Files:**
- Create: `migrations/20261224120000_create_addresses.sql`
- Modify: `Cargo.toml`, `src/db.rs`
- Test: `tests/addresses_admin.rs`

**Interfaces:**
- Produces:
  - `pub struct Address { id, blockchain_key, address, address_type, status, blockchain_processing_enabled, comment, metadata, cluster_id }`
  - `count_addresses(pool, blockchain_key: Option<&str>, address_type: Option<&str>) -> Result<i64>`
  - `list_addresses_page(pool, blockchain_key, address_type, limit, offset) -> Result<Vec<Address>>`
  - `get_address(pool, id) -> Result<Option<Address>>`
  - `create_address(...) -> Result<i64>`
  - `update_address(...) -> Result<bool>`

- [ ] **Step 1: Write the failing test**

Create `tests/addresses_admin.rs` with chain `addresses_admin`, cleanup in `Drop`. Tests: page/count, filters, create/get, update keeps `encrypted_secrets`, unique pair.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test addresses_admin`
Expected: FAIL because functions are missing.

- [ ] **Step 3: Write migration and db functions**

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test addresses_admin`
Expected: PASS

---

### Task 2: Список, формы и права

**Files:**
- Create: `src/web/addresses.rs`, `templates/addresses.html`, `templates/address_form.html`
- Modify: `src/web/mod.rs`, `src/policy.rs`, `templates/layout.html`, `README.md`, `docs/plan.md`

**Interfaces:**
- Consumes: функции Task 1, `list_blockchains`
- Produces: `GET /addresses`, `GET/POST /addresses/new`, `GET /addresses/{id}/edit`, `POST /addresses/{id}`

- [ ] **Step 1: Policy and routes**
- [ ] **Step 2: Templates**
- [ ] **Step 3: Verify compile and DB tests**

Run: `cargo test --test addresses_admin && cargo check`

- [ ] **Step 4: Browser check**

Open `/addresses`, filters, create, edit. Viewer gets 403 or no menu.
