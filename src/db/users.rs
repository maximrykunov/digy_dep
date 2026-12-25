use anyhow::{Context, Result};
use sqlx::{FromRow, PgPool};

#[derive(Debug, Clone, FromRow)]
pub struct AdminUser {
    pub id: i64,
    pub email: String,
    pub username: String,
    pub role: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, FromRow)]
pub struct AdminUserAuth {
    pub id: i64,
    pub username: String,
    pub role: String,
    pub enabled: bool,
    pub password_hash: String,
}

pub async fn list_admin_users(pool: &PgPool) -> Result<Vec<AdminUser>> {
    sqlx::query_as::<_, AdminUser>(
        "SELECT id, email, username, role, enabled
         FROM admin_users
         ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .context("не удалось прочитать пользователей админки")
}

pub async fn get_admin_user(pool: &PgPool, id: i64) -> Result<Option<AdminUser>> {
    sqlx::query_as::<_, AdminUser>(
        "SELECT id, email, username, role, enabled
         FROM admin_users
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать пользователя админки")
}

pub async fn find_admin_user_by_username(
    pool: &PgPool,
    username: &str,
) -> Result<Option<AdminUserAuth>> {
    sqlx::query_as::<_, AdminUserAuth>(
        "SELECT id, username, role, enabled, password_hash
         FROM admin_users
         WHERE username = $1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await
    .context("не удалось найти пользователя админки")
}

pub async fn get_admin_user_auth(pool: &PgPool, id: i64) -> Result<Option<AdminUserAuth>> {
    sqlx::query_as::<_, AdminUserAuth>(
        "SELECT id, username, role, enabled, password_hash
         FROM admin_users
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .context("не удалось прочитать пользователя админки")
}

pub async fn create_admin_user(
    pool: &PgPool,
    email: &str,
    username: &str,
    role: &str,
    enabled: bool,
    password_hash: &str,
) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO admin_users (email, username, role, enabled, password_hash)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(email)
    .bind(username)
    .bind(role)
    .bind(enabled)
    .bind(password_hash)
    .fetch_one(pool)
    .await
    .context("не удалось создать пользователя админки")
}

pub async fn update_admin_user(
    pool: &PgPool,
    id: i64,
    email: &str,
    username: &str,
    role: &str,
    enabled: bool,
    password_hash: Option<&str>,
) -> Result<bool> {
    let result = if let Some(password_hash) = password_hash {
        sqlx::query(
            "UPDATE admin_users
             SET email = $2, username = $3, role = $4, enabled = $5, password_hash = $6, updated_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(email)
        .bind(username)
        .bind(role)
        .bind(enabled)
        .bind(password_hash)
        .execute(pool)
        .await
    } else {
        sqlx::query(
            "UPDATE admin_users
             SET email = $2, username = $3, role = $4, enabled = $5, updated_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(email)
        .bind(username)
        .bind(role)
        .bind(enabled)
        .execute(pool)
        .await
    }
    .context("не удалось сохранить пользователя админки")?;

    Ok(result.rows_affected() > 0)
}

pub async fn upsert_seed_admin_user(
    pool: &PgPool,
    email: &str,
    username: &str,
    role: &str,
    password_hash: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO admin_users (email, username, role, enabled, password_hash)
         VALUES ($1, $2, $3, TRUE, $4)
         ON CONFLICT (username) DO UPDATE
         SET password_hash = CASE
             WHEN admin_users.password_hash = '' THEN EXCLUDED.password_hash
             ELSE admin_users.password_hash
         END",
    )
    .bind(email)
    .bind(username)
    .bind(role)
    .bind(password_hash)
    .execute(pool)
    .await
    .context("не удалось записать seed-пользователя")?;
    Ok(())
}
