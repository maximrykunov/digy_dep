use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use sqlx::PgPool;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::chain::{EthClient, TronClient, rpc_url_for_chain};
use crate::db::{self, Blockchain};

use super::cycle::{CycleOutcome, run_cycle};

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
    for key in &running {
        if !enabled.contains_key(key) {
            if let Some(handle) = workers.get(key) {
                let _ = handle.stop.send(true);
            }
        }
    }

    for key in running {
        let finished = workers
            .get(&key)
            .map(|handle| handle.join.is_finished())
            .unwrap_or(false);
        if finished {
            if let Some(handle) = workers.remove(&key) {
                if let Err(error) = handle.join.await {
                    eprintln!("{key}: worker task failed: {error}");
                }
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

        if *stop.borrow() {
            break;
        }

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
