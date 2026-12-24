# Admin Visual Restyle Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Перекрасить админку `digy_dep` в визуальный язык Realy Admin, не меняя маршруты, формы и права.

**Architecture:** Стили и Geist лежат в `static/` и отдаются axum без сессии. `layout.html` становится двухколоночной оболочкой с одноуровневым боковым меню. Остальные шаблоны сохраняют текущую разметку и классы.

**Tech Stack:** Rust 2024, axum, askama, локальный CSS, шрифт Geist.

**Spec:** `docs/superpowers/specs/2026-12-24-admin-visual-restyle-design.md`

## Global Constraints

- Только визуал: URL, поля, фильтры, сортировка, Start/Stop и права не меняются.
- React, Tailwind и CDN не добавляются.
- Меню одноуровневое: `blockchains`, `assets`, `blocks`, `transactions`, `transfers`, `addresses`, `admin_users`.
- Крошки, EN/RU и сворачивание сайдбара не делаются.
- Коммит только по явной просьбе пользователя.

## File map

- Create: `static/admin.css`, `static/fonts/geist-latin-wght-normal.woff2`, `static/fonts/geist-cyrillic-wght-normal.woff2`
- Modify: `src/web/mod.rs` — отдача `/static/...` без логина
- Modify: `templates/layout.html`, `templates/login.html`
- Modify: `templates/blockchains.html` — контурные вторичные действия, если класс ещё `secondary`
- Modify: `README.md`, `docs/plan.md`
- Create: `docs/changes/admin-visual-restyle.md`

---

### Task 1: Статика без сессии

**Files:**
- Create: `static/admin.css`, `static/fonts/*`
- Modify: `src/web/mod.rs`

**Interfaces:**
- Produces: `GET /static/admin.css`, `GET /static/fonts/geist-latin-wght-normal.woff2`, `GET /static/fonts/geist-cyrillic-wght-normal.woff2`

- [ ] Положить Geist woff2 в `static/fonts/`
- [ ] Написать `static/admin.css` с токенами из спеки
- [ ] Отдавать эти файлы из `web::router` и пропускать `/static/` в `require_login`
- [ ] Проверка: `curl -I http://127.0.0.1:8080/static/admin.css` без cookie даёт 200

### Task 2: Оболочка и вход

**Files:**
- Modify: `templates/layout.html`, `templates/login.html`

- [ ] Убрать inline-стили, подключить `/static/admin.css`
- [ ] Собрать сайдбар, верхнюю строку пользователя и «Выйти»
- [ ] Сверстать `/login` по центру
- [ ] Проверка: вход `admin` / `admin`, активный пункт меню, выход

### Task 3: Списки, формы, документация

**Files:**
- Modify: шаблоны при необходимости классов, `README.md`, `docs/plan.md`
- Create: `docs/changes/admin-visual-restyle.md`

- [ ] Убедиться, что таблицы, фильтры, пагинация и формы попадают под новые стили
- [ ] Прогнать `cargo test --test blocks_admin --test addresses_admin --test ledger_admin`
- [ ] Проверить в браузере страницы из спеки, включая узкое окно
