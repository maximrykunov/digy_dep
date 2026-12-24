mod auth;
mod policy;
mod web;

use anyhow::{Context, Result};
use digy_dep::db;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL")
        .context("нет DATABASE_URL: скопируйте .env.example в .env")?;
    let admin_addr = std::env::var("ADMIN_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let session_secret = std::env::var("SESSION_SECRET")
        .unwrap_or_else(|_| "digy-dep-dev-session-secret".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(16)
        .connect(&database_url)
        .await
        .context("не удалось подключиться к PostgreSQL")?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("не удалось накатить миграции")?;

    seed(&pool).await?;

    let worker_pool = pool.clone();
    tokio::spawn(async move {
        digy_dep::worker::supervisor::run_supervisor(worker_pool).await;
    });

    let app = web::router(pool, session_secret);
    let listener = tokio::net::TcpListener::bind(&admin_addr)
        .await
        .with_context(|| format!("не удалось занять адрес {admin_addr}"))?;

    println!("Админка: http://{admin_addr}");
    axum::serve(listener, app)
        .await
        .context("сервер админки остановился")?;

    Ok(())
}

async fn seed(pool: &PgPool) -> Result<()> {
    let sql = include_str!("../seeds/eth_tron.sql");
    sqlx::raw_sql(sql)
        .execute(pool)
        .await
        .context("не удалось записать seed-данные")?;

    seed_admin_user(pool, "admin@digy.local", "admin", "admin", "admin").await?;
    seed_admin_user(
        pool,
        "operator@digy.local",
        "operator",
        "operator",
        "operator",
    )
    .await?;
    seed_admin_user(pool, "viewer@digy.local", "viewer", "viewer", "viewer").await?;
    Ok(())
}

async fn seed_admin_user(
    pool: &PgPool,
    email: &str,
    username: &str,
    role: &str,
    password: &str,
) -> Result<()> {
    let password_hash = auth::hash_password(password)?;
    db::upsert_seed_admin_user(pool, email, username, role, &password_hash).await
}
