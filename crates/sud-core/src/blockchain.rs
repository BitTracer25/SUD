use crate::block::Block;
use crate::ledger::UtxoLedger;
use crate::storage::ChainStore;
use crate::transaction::Transaction;

pub const DIFFICULTY_ADJUSTMENT_INTERVAL: usize = 5;
pub const TARGET_BLOCK_TIME_SECS: u64 = 10;

pub struct Blockchain {
    pub chain: Vec<Block>,
    pub difficulty: usize,
    pub ledger: UtxoLedger,
    pub store: ChainStore,
}

impl Blockchain {
    pub fn new(difficulty: usize, genesis_txs: Vec<Transaction>, db_path: &str) -> Self {
        let store = ChainStore::open(db_path);
        let mut ledger = UtxoLedger::new();

        let existing_chain = store.load_chain().expect("Failed to read disk store");

        if !existing_chain.is_empty() {
            println!("\n[STORAGE] Found existing blockchain on disk! Restoring {} blocks...", existing_chain.len());

            for (block_idx, block) in existing_chain.iter().enumerate() {
                let height = block_idx as u64;
                for (tx_idx, tx) in block.transactions.iter().enumerate() {
                    if block_idx == 0 || tx_idx == 0 {
                        let tx_hash = tx.calculate_hash();
                        for (out_idx, out) in tx.outputs.iter().enumerate() {
                            if block_idx == 0 {
                                ledger.create_genesis_output(tx_hash, out_idx as u32, out.clone());
                            } else {
                                ledger.create_coinbase_output(tx_hash, out_idx as u32, out.clone(), height);
                            }
                        }
                    } else {
                        ledger.process_transaction(tx, height).expect("Historical block corrupted state!");
                    }
                }
            }

            let current_diff = existing_chain.last().map(|b| b.header.difficulty).unwrap_or(difficulty);
            println!("[STORAGE] Chain and ledger state restored successfully. Current difficulty: {}\n", current_diff);

            return Self {
                chain: existing_chain,
                difficulty: current_diff,
                ledger,
                store,
            };
        }

        println!("\n[STORAGE] Initializing new Genesis block...");
        for tx in &genesis_txs {
            let tx_hash = tx.calculate_hash();
            for (index, output) in tx.outputs.iter().enumerate() {
                ledger.create_genesis_output(tx_hash, index as u32, output.clone());
            }
        }

        let genesis_prev_hash = [0u8; 32];
        let mut genesis_block = Block::new_with_timestamp(
            genesis_prev_hash,
            genesis_txs,
            difficulty,
            0,
            None,
            0,
            0,
        );

        println!("--- MINING GENESIS BLOCK ---");
        let genesis_hash = genesis_block.mine();
        println!("Genesis Block Mined! Hash: {}\n", hex::encode(genesis_hash));

        store.write_block(&genesis_block).expect("Failed to persist genesis block");

        Self {
            chain: vec![genesis_block],
            difficulty,
            ledger,
            store,
        }
    }

    pub fn get_latest_block_hash(&self) -> [u8; 32] {
        self.chain
            .last()
            .expect("Chain must have at least genesis block")
            .header
            .calculate_hash()
    }

    /// Calculate total cumulative Proof-of-Work: sum(2^(8 * difficulty))
    pub fn calculate_chain_work(chain: &[Block]) -> u128 {
        chain.iter().fold(0u128, |acc, b| {
            let shift = (8 * b.header.difficulty).min(127);
            acc.saturating_add(1u128 << shift)
        })
    }

    pub fn get_cumulative_work(&self) -> u128 {
        Self::calculate_chain_work(&self.chain)
    }

    pub fn calculate_next_difficulty(&self) -> usize {
        let chain_len = self.chain.len();

        if chain_len == 0 || chain_len % DIFFICULTY_ADJUSTMENT_INTERVAL != 0 {
            return self.difficulty;
        }

        let first_block_in_window = &self.chain[chain_len - DIFFICULTY_ADJUSTMENT_INTERVAL];
        let latest_block = &self.chain[chain_len - 1];

        let actual_time_taken = latest_block.header.timestamp.saturating_sub(first_block_in_window.header.timestamp);
        let expected_time = (DIFFICULTY_ADJUSTMENT_INTERVAL as u64) * TARGET_BLOCK_TIME_SECS;

        println!("\n=== DIFFICULTY RETARGETING ===");
        println!("Last {} blocks took: {}s (Target: {}s)", DIFFICULTY_ADJUSTMENT_INTERVAL, actual_time_taken, expected_time);

        let mut new_difficulty = self.difficulty;

        if actual_time_taken < expected_time / 2 {
            new_difficulty += 1;
            println!("--> Mining was too fast! Increasing difficulty: {} -> {}", self.difficulty, new_difficulty);
        } else if actual_time_taken > expected_time * 2 && self.difficulty > 1 {
            new_difficulty -= 1;
            println!("--> Mining was too slow! Decreasing difficulty: {} -> {}", self.difficulty, new_difficulty);
        } else {
            println!("--> Mining pace is on target. Difficulty stays at: {}", self.difficulty);
        }

        new_difficulty
    }

    pub fn get_blocks_from(&self, starting_index: usize) -> Vec<Block> {
        if starting_index < self.chain.len() {
            self.chain[starting_index..].to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn add_block(&mut self, transactions: Vec<Transaction>, miner_address: [u8; 32]) -> Result<[u8; 32], String> {
        let current_height = self.chain.len() as u64;
        let mut total_fees: u64 = 0;

        for (i, tx) in transactions.iter().enumerate() {
            match self.ledger.process_transaction(tx, current_height) {
                Ok(fee) => total_fees += fee,
                Err(err) => {
                    return Err(format!("Block rejected: Transaction #{} invalid: {}", i, err));
                }
            }
        }

        self.difficulty = self.calculate_next_difficulty();

        let prev_hash = self.get_latest_block_hash();
        let mut block = Block::new(
            prev_hash,
            transactions,
            self.difficulty,
            Some(miner_address),
            total_fees,
            current_height,
        );

        let coinbase_tx = &block.transactions[0];
        let coinbase_hash = coinbase_tx.calculate_hash();
        for (out_idx, out) in coinbase_tx.outputs.iter().enumerate() {
            self.ledger.create_coinbase_output(coinbase_hash, out_idx as u32, out.clone(), current_height);
        }

        println!("Mining Block #{} with difficulty {}...", self.chain.len(), self.difficulty);
        let block_hash = block.mine();

        self.store.write_block(&block).map_err(|e| e.to_string())?;

        println!("Block #{} persisted to disk! Hash: {}", self.chain.len(), hex::encode(block_hash));
        println!("Miner credited 50 SUD reward + {} SUD fees!\n", total_fees);

        self.chain.push(block);
        Ok(block_hash)
    }

    /// Finds the index of the last block shared between both chains
    pub fn find_common_ancestor(&self, other_chain: &[Block]) -> Option<usize> {
        let min_len = self.chain.len().min(other_chain.len());
        let mut last_common_idx = None;

        for i in 0..min_len {
            if self.chain[i].header.calculate_hash() == other_chain[i].header.calculate_hash() {
                last_common_idx = Some(i);
            } else {
                break;
            }
        }
        last_common_idx
    }

    /// Reorganizes local state to adopt a heavier valid chain
    pub fn try_reorganize(&mut self, candidate_chain: Vec<Block>) -> Result<Vec<Transaction>, String> {
        for block in &candidate_chain {
            crate::block::check_block_size(block)?;
        }
        let current_work = self.get_cumulative_work();
        let candidate_work = Self::calculate_chain_work(&candidate_chain);

        if candidate_work <= current_work {
            return Err("Candidate chain does not have greater cumulative work".to_string());
        }

        let common_idx = match self.find_common_ancestor(&candidate_chain) {
            Some(idx) => idx,
            None => return Err("Chains do not share a common genesis ancestor!".to_string()),
        };

        println!("\n=== CHAIN REORGANIZATION INITIATED ===");
        println!("Current Work:   {}", current_work);
        println!("Candidate Work: {}", candidate_work);
        println!("Common Ancestor Block Height: #{}", common_idx);
        println!(
            "Rolling back {} blocks and replaying {} blocks...",
            self.chain.len() - (common_idx + 1),
            candidate_chain.len() - (common_idx + 1)
        );

        let mut new_ledger = UtxoLedger::new();
        for (b_idx, block) in candidate_chain.iter().enumerate() {
            let height = b_idx as u64;
            if !block.verify_pow() {
                return Err(format!("Reorg aborted: Candidate block #{} has invalid PoW!", b_idx));
            }
            if b_idx > 0 && block.header.prev_block_hash != candidate_chain[b_idx - 1].header.calculate_hash() {
                return Err(format!("Reorg aborted: Candidate block #{} broken hash link!", b_idx));
            }

            for (tx_idx, tx) in block.transactions.iter().enumerate() {
                if b_idx == 0 || tx_idx == 0 {
                    let cb_hash = tx.calculate_hash();
                    for (out_idx, out) in tx.outputs.iter().enumerate() {
                        if b_idx == 0 {
                            new_ledger.create_genesis_output(cb_hash, out_idx as u32, out.clone());
                        } else {
                            new_ledger.create_coinbase_output(cb_hash, out_idx as u32, out.clone(), height);
                        }
                    }
                } else {
                    if let Err(e) = new_ledger.process_transaction(tx, height) {
                        return Err(format!("Reorg aborted: Transaction execution failed in candidate block #{}: {}", b_idx, e));
                    }
                }
            }
        }

        let mut orphaned_txs = Vec::new();
        for b in &self.chain[(common_idx + 1)..] {
            for tx in b.transactions.iter().skip(1) {
                orphaned_txs.push(tx.clone());
            }
        }

        self.store.rewrite_chain(&candidate_chain).map_err(|e| e.to_string())?;
        self.chain = candidate_chain;
        self.ledger = new_ledger;
        self.difficulty = self.chain.last().unwrap().header.difficulty;

        println!("=== REORGANIZATION COMPLETE ===");
        println!("New Chain Height:   {}", self.chain.len());
        println!("New Chain Tip Hash: {}", hex::encode(self.get_latest_block_hash()));
        println!("Returned {} orphaned transactions to mempool.\n", orphaned_txs.len());

        Ok(orphaned_txs)
    }
}


/// Shared genesis address: the genesis block pays this address.
pub fn genesis_address() -> [u8; 32] {
    *blake3::hash(b"QUANTUM_GENESIS_SHARED_ADDRESS").as_bytes()
}

/// Transactions in the genesis block. Every node and app must use exactly this list,
/// otherwise they build different genesis blocks and end up on different chains.
pub fn genesis_transactions() -> Vec<crate::transaction::Transaction> {
    use crate::transaction::{Transaction, TxOutput};
    vec![Transaction {
        inputs: vec![],
        outputs: vec![TxOutput { recipient_address: genesis_address(), amount: 100 }],
            payload: Vec::new(),
    }]
}
