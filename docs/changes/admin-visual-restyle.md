# Визуальное обновление админки

## Overview

Админка получила оболочку в духе Realy Admin: белый фон, Geist, боковое одноуровневое меню, компактные таблицы и формы. Маршруты, фильтры, права и данные не менялись.

## Blocks

| Block | Зачем |
| --- | --- |
| Статика | Отдавать CSS и шрифт без сессии, в том числе на странице входа |
| Оболочка | Заменить верхнее меню боковой панелью и общей таблицей стилей |

## Статика

### Decisions

- Стили и Geist лежат в репозитории, без CDN.
- `/static/...` открыт без логина, иначе `/login` останется без оформления.

### Changes

- `static/admin.css`
- `static/fonts/geist-latin-wght-normal.woff2`, `geist-latin-ext-wght-normal.woff2`, `geist-cyrillic-wght-normal.woff2`
- `src/web/mod.rs`

### How to verify

- Без cookie открыть `/static/admin.css` и файл шрифта: ответ 200.
- Открыть `/login` и убедиться, что страница в новом стиле.

## Оболочка

### Decisions

- Меню одноуровневое, пункты те же, права те же.
- Крошки, EN/RU и сворачивание сайдбара не добавлялись.
- Кнопки Start остаются основными, Stop / Изменить / Блоки — контурные через класс `secondary`.

### Changes

- `templates/layout.html`, `templates/login.html`
- `README.md`, `docs/plan.md`

### How to verify

- Войти как `admin` / `admin`, пройти `/blockchains`, `/blocks`, форму сети и карточку блока.
- Выйти и снова открыть `/login`.
- `cargo test --test blocks_admin --test addresses_admin --test ledger_admin`
