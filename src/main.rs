use anyhow::{Context, Result};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};

#[tokio::main]
async fn main() -> Result<()> {
    // Берём DATABASE_URL из .env, если файл есть.
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL")
        .context("нет DATABASE_URL: скопируйте .env.example в .env")?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .context("не удалось подключиться к PostgreSQL")?;

    // sqlx сам накатывает SQL-файлы из папки migrations/.
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("не удалось накатить миграции")?;

    seed(&pool).await?;
    print_catalog(&pool).await?;

    Ok(())
}

async fn seed(pool: &PgPool) -> Result<()> {
    let sql = include_str!("../seeds/eth_tron.sql");
    sqlx::raw_sql(sql)
        .execute(pool)
        .await
        .context("не удалось записать seed-данные")?;
    Ok(())
}

async fn print_catalog(pool: &PgPool) -> Result<()> {
    println!("Сети:");
    let chains = sqlx::query(
        "SELECT key, name, adapter, node_url, enabled
         FROM blockchains
         ORDER BY key",
    )
    .fetch_all(pool)
    .await?;

    for row in chains {
        let key: String = row.try_get("key")?;
        let name: String = row.try_get("name")?;
        let adapter: String = row.try_get("adapter")?;
        let node_url: String = row.try_get("node_url")?;
        let enabled: bool = row.try_get("enabled")?;
        println!("  {key}: {name} [{adapter}] enabled={enabled} rpc={node_url}");
    }

    println!("Активы:");
    let assets = sqlx::query(
        "SELECT ab.key, ab.blockchain_key, a.symbol, ab.is_native, ab.token_contract_address, ab.decimals
         FROM asset_blockchains ab
         JOIN assets a ON a.key = ab.asset_key
         ORDER BY ab.blockchain_key, ab.is_native DESC, a.symbol",
    )
    .fetch_all(pool)
    .await?;

    for row in assets {
        let key: String = row.try_get("key")?;
        let chain: String = row.try_get("blockchain_key")?;
        let symbol: String = row.try_get("symbol")?;
        let is_native: bool = row.try_get("is_native")?;
        let contract: Option<String> = row.try_get("token_contract_address")?;
        let decimals: i32 = row.try_get("decimals")?;
        let kind = if is_native { "native" } else { "token" };
        let contract = contract.unwrap_or_else(|| "-".to_string());
        println!("  {key}: {symbol} on {chain} ({kind}, decimals={decimals}, contract={contract})");
    }

    let blocks_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM blocks")
        .fetch_one(pool)
        .await?;
    println!("Блоков в базе: {blocks_count}");

    Ok(())
}
