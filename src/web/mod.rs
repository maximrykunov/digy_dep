mod addresses;
mod assets;
mod blockchains;
mod blocks;
mod error;
mod files;
mod helpers;
mod list;
mod session;
mod sort;
mod transactions;
mod transfers;
mod users;
mod views;

use axum::Router;
use axum::middleware;
use axum::routing::{get, post};
use sqlx::PgPool;

pub use error::AppError;
pub use helpers::{FormMeta, checked, finish_save, found, render, require, require_key};
pub(super) use helpers::is_unique_violation;
pub use session::AuthUser;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub session_secret: String,
}

pub fn router(pool: PgPool, session_secret: String) -> Router {
    let state = AppState {
        pool,
        session_secret,
    };

    Router::new()
        .route("/static/admin.css", get(files::admin_css))
        .route(
            "/static/fonts/geist-latin-wght-normal.woff2",
            get(files::font_latin),
        )
        .route(
            "/static/fonts/geist-latin-ext-wght-normal.woff2",
            get(files::font_latin_ext),
        )
        .route(
            "/static/fonts/geist-cyrillic-wght-normal.woff2",
            get(files::font_cyrillic),
        )
        .route("/login", get(session::login_form).post(session::login))
        .route("/logout", post(session::logout))
        .route("/", get(session::home))
        .merge(blockchains::routes())
        .merge(assets::routes())
        .merge(blocks::routes())
        .merge(addresses::routes())
        .merge(transactions::routes())
        .merge(transfers::routes())
        .merge(users::routes())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            session::require_login,
        ))
        .with_state(state)
}
