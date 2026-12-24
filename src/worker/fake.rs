use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Result, bail};

use crate::chain::{ChainBlock, ChainBlockFull, ChainClient};

#[derive(Clone)]
pub struct FakeClient {
    latest: Arc<Mutex<ChainBlock>>,
    blocks: Arc<Mutex<BTreeMap<i64, ChainBlock>>>,
    full_blocks: Arc<Mutex<BTreeMap<i64, ChainBlockFull>>>,
    fail: Arc<Mutex<BTreeSet<i64>>>,
    delay: Arc<Mutex<BTreeMap<i64, Duration>>>,
    fail_latest: Arc<Mutex<bool>>,
    full_block_calls: Arc<Mutex<usize>>,
}

impl FakeClient {
    pub fn new(latest: ChainBlock) -> Self {
        let mut blocks = BTreeMap::new();
        blocks.insert(latest.number, latest.clone());
        Self {
            latest: Arc::new(Mutex::new(latest)),
            blocks: Arc::new(Mutex::new(blocks)),
            full_blocks: Arc::new(Mutex::new(BTreeMap::new())),
            fail: Arc::new(Mutex::new(BTreeSet::new())),
            delay: Arc::new(Mutex::new(BTreeMap::new())),
            fail_latest: Arc::new(Mutex::new(false)),
            full_block_calls: Arc::new(Mutex::new(0)),
        }
    }

    pub fn fail_latest(&self) {
        *self.fail_latest.lock().unwrap() = true;
    }

    pub fn insert(&self, block: ChainBlock) {
        self.blocks.lock().unwrap().insert(block.number, block);
    }

    pub fn insert_full(&self, block: ChainBlockFull) {
        self.insert(block.header.clone());
        self.full_blocks
            .lock()
            .unwrap()
            .insert(block.header.number, block);
    }

    pub fn fail_number(&self, number: i64) {
        self.fail.lock().unwrap().insert(number);
    }

    pub fn delay_number(&self, number: i64, delay: Duration) {
        self.delay.lock().unwrap().insert(number, delay);
    }

    pub fn set_latest(&self, block: ChainBlock) {
        self.insert(block.clone());
        *self.latest.lock().unwrap() = block;
    }

    pub fn full_block_calls(&self) -> usize {
        *self.full_block_calls.lock().unwrap()
    }

    pub fn reset_full_block_calls(&self) {
        *self.full_block_calls.lock().unwrap() = 0;
    }
}

impl ChainClient for FakeClient {
    async fn latest_block(&self) -> Result<ChainBlock> {
        if *self.fail_latest.lock().unwrap() {
            bail!("учебный RPC отказ для tip");
        }
        Ok(self.latest.lock().unwrap().clone())
    }

    async fn block_by_number(&self, number: i64) -> Result<ChainBlock> {
        let delay = self.delay.lock().unwrap().get(&number).copied();
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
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

    async fn full_block_by_number(&self, number: i64) -> Result<ChainBlockFull> {
        *self.full_block_calls.lock().unwrap() += 1;
        let full = self.full_blocks.lock().unwrap().get(&number).cloned();
        if let Some(full) = full {
            let delay = self.delay.lock().unwrap().get(&number).copied();
            if let Some(delay) = delay {
                tokio::time::sleep(delay).await;
            }
            if self.fail.lock().unwrap().contains(&number) {
                bail!("учебный RPC отказ для блока {number}");
            }
            return Ok(full);
        }

        let header = self.block_by_number(number).await?;
        Ok(ChainBlockFull {
            header,
            transactions: Vec::new(),
        })
    }
}
