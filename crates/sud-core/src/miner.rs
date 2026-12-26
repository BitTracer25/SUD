use crate::block::Block;
use crate::blockchain::Blockchain;
use crate::mempool::Mempool;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Clone)]
pub struct MinerController {
    pub enabled: Arc<AtomicBool>,
    pub cancel_token: Arc<AtomicU64>,
    pub nonces_computed: Arc<AtomicU64>,
    pub blocks_found: Arc<AtomicU64>,
}

impl MinerController {
    pub fn new() -> (Self, Arc<AtomicBool>, Arc<AtomicU64>, Arc<AtomicU64>, Arc<AtomicU64>) {
        let enabled = Arc::new(AtomicBool::new(false));
        let cancel_token = Arc::new(AtomicU64::new(0));
        let nonces_computed = Arc::new(AtomicU64::new(0));
        let blocks_found = Arc::new(AtomicU64::new(0));

        (
            Self {
                enabled: Arc::clone(&enabled),
                cancel_token: Arc::clone(&cancel_token),
                nonces_computed: Arc::clone(&nonces_computed),
                blocks_found: Arc::clone(&blocks_found),
            },
            enabled,
            cancel_token,
            nonces_computed,
            blocks_found,
        )
    }

    pub fn start(&self) {
        self.enabled.store(true, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        self.enabled.store(false, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    pub fn interrupt(&self) {
        self.cancel_token.fetch_add(1, Ordering::SeqCst);
    }
}

pub fn spawn_miner_worker(
    chain: Arc<Mutex<Blockchain>>,
    mempool: Arc<Mutex<Mempool>>,
    miner_address: Arc<Mutex<[u8; 32]>>,
    enabled: Arc<AtomicBool>,
    cancel_token: Arc<AtomicU64>,
    nonces_computed: Arc<AtomicU64>,
    blocks_found: Arc<AtomicU64>,
    block_sender: UnboundedSender<Block>,
) {
    tokio::task::spawn_blocking(move || {
        let chunk_size: u64 = 5_000;
        let throttle_sleep = Duration::from_millis(15);

        loop {
            // Idle if miner is paused
            if !enabled.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }

            // Snapshot chain tip and build candidate block
            let start_token = cancel_token.load(Ordering::Relaxed);
            let candidate_opt = {
                let c = chain.lock().unwrap();
                let mp = mempool.lock().unwrap();

                let prev_hash = c.get_latest_block_hash();
                let difficulty = c.calculate_next_difficulty();
                let current_height = c.chain.len() as u64;

                let mut valid_txs = Vec::new();
                let mut total_fees: u64 = 0;
                let mut block_bytes: usize = 1024; // room for the header and the coinbase

                for entry in &mp.entries {
                    if block_bytes + entry.size_bytes > crate::params::MAX_BLOCK_BYTES {
                        break;
                    }
                    if let Ok(fee) = c.ledger.verify_transaction_fee(&entry.tx, current_height) {
                        total_fees += fee;
                        block_bytes += entry.size_bytes;
                        valid_txs.push(entry.tx.clone());
                    }
                }

                // Read the address at block-build time so a wallet change takes effect on the next block
                let address = *miner_address.lock().unwrap();

                // Construct candidate block directly credited to this node's wallet
                Some(Block::new(
                    prev_hash,
                    valid_txs,
                    difficulty,
                    Some(address),
                    total_fees,
                    current_height,
                ))
            };

            let mut block = match candidate_opt {
                Some(b) => b,
                None => continue,
            };

            // Proof-of-Work loop in micro-chunks
            loop {
                // Abort if turned off or chain tip advanced
                if !enabled.load(Ordering::Relaxed) || cancel_token.load(Ordering::Relaxed) != start_token {
                    break;
                }

                // Record the hashing output for the UI
                nonces_computed.fetch_add(chunk_size, Ordering::Relaxed);

                // Attempt to solve chunk
                if let Some(mined_hash) = block.mine_chunk(chunk_size) {
                    println!("\n[MINER] ✨ Successfully mined block in background! Hash: {}", hex::encode(mined_hash));
                    blocks_found.fetch_add(1, Ordering::Relaxed);
                    let _ = block_sender.send(block);
                    break;
                }

                // Brief yield to keep CPU cool and responsive
                std::thread::sleep(throttle_sleep);
            }
        }
    });
}