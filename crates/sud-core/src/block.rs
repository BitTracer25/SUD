use crate::transaction::{Transaction, TxInput, TxOutput};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const BLOCK_REWARD: u64 = 50;

/// Rejects a block larger than the network limit.
pub fn check_block_size(block: &Block) -> Result<(), String> {
    let size = bincode::serialized_size(block).map_err(|e| e.to_string())? as usize;
    if size > crate::params::MAX_BLOCK_BYTES {
        return Err(format!("Block too large: {} bytes (max {})", size, crate::params::MAX_BLOCK_BYTES));
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BlockHeader {
    pub prev_block_hash: [u8; 32],
    pub merkle_root: [u8; 32],
    pub timestamp: u64,
    pub difficulty: usize,
    pub nonce: u64,
}

impl BlockHeader {
    pub fn calculate_hash(&self) -> [u8; 32] {
        let serialized = bincode::serialize(self).expect("Failed to serialize block header");
        *blake3::hash(&serialized).as_bytes()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Block {
    pub header: BlockHeader,
    pub transactions: Vec<Transaction>,
}

impl Block {
    pub fn new(
        prev_block_hash: [u8; 32],
        transactions: Vec<Transaction>,
        difficulty: usize,
        miner_address: Option<[u8; 32]>,
        total_fees: u64,
        block_height: u64,
    ) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards")
            .as_secs();

        Self::new_with_timestamp(
            prev_block_hash,
            transactions,
            difficulty,
            timestamp,
            miner_address,
            total_fees,
            block_height,
        )
    }

    pub fn new_with_timestamp(
        prev_block_hash: [u8; 32],
        mut transactions: Vec<Transaction>,
        difficulty: usize,
        timestamp: u64,
        miner_address: Option<[u8; 32]>,
        total_fees: u64,
        block_height: u64,
    ) -> Self {
        if let Some(miner) = miner_address {
            // Embed block height into input to guarantee a unique coinbase tx hash per block (BIP34)
            let mut height_bytes = [0u8; 32];
            height_bytes[..8].copy_from_slice(&block_height.to_le_bytes());

            let coinbase_tx = Transaction {
                inputs: vec![TxInput {
                    prev_tx_hash: height_bytes,
                    output_index: 0xffff_ffff,
                    signature: vec![],
                    public_key: vec![],
                }],
                outputs: vec![TxOutput {
                    recipient_address: miner,
                    amount: BLOCK_REWARD + total_fees,
                }],
                payload: Vec::new(),
            };
            transactions.insert(0, coinbase_tx);
        }

        let merkle_root = Self::calculate_merkle_root(&transactions);
        Self {
            header: BlockHeader {
                prev_block_hash,
                merkle_root,
                timestamp,
                difficulty,
                nonce: 0,
            },
            transactions,
        }
    }

    pub fn calculate_merkle_root(transactions: &[Transaction]) -> [u8; 32] {
        if transactions.is_empty() {
            return [0u8; 32];
        }

        let mut current_layer: Vec<[u8; 32]> = transactions
            .iter()
            .map(|tx| tx.calculate_hash())
            .collect();

        while current_layer.len() > 1 {
            let mut next_layer = Vec::new();
            for chunk in current_layer.chunks(2) {
                if chunk.len() == 2 {
                    let mut combined = Vec::with_capacity(64);
                    combined.extend_from_slice(&chunk[0]);
                    combined.extend_from_slice(&chunk[1]);
                    next_layer.push(*blake3::hash(&combined).as_bytes());
                } else {
                    let mut combined = Vec::with_capacity(64);
                    combined.extend_from_slice(&chunk[0]);
                    combined.extend_from_slice(&chunk[0]);
                    next_layer.push(*blake3::hash(&combined).as_bytes());
                }
            }
            current_layer = next_layer;
        }

        current_layer[0]
    }

    pub fn mine(&mut self) -> [u8; 32] {
        println!("Mining block with difficulty {} zero bytes...", self.header.difficulty);

        loop {
            let hash = self.header.calculate_hash();
            if hash[..self.header.difficulty].iter().all(|&b| b == 0) {
                println!("Block successfully mined! Nonce: {}", self.header.nonce);
                return hash;
            }
            self.header.nonce += 1;
        }
    }

    pub fn mine_chunk(&mut self, chunk_size: u64) -> Option<[u8; 32]> {
        let target_prefix = vec![0u8; self.header.difficulty];

        for _ in 0..chunk_size {
            let hash = self.header.calculate_hash();
            if hash.starts_with(&target_prefix) {
                return Some(hash);
            }
            self.header.nonce = self.header.nonce.wrapping_add(1);
        }

        None
    }

    pub fn verify_pow(&self) -> bool {
        let hash = self.header.calculate_hash();
        let matches_difficulty = hash[..self.header.difficulty].iter().all(|&b| b == 0);
        let matches_merkle = self.header.merkle_root == Self::calculate_merkle_root(&self.transactions);

        matches_difficulty && matches_merkle
    }
}