use crate::ledger::UtxoLedger;
use crate::transaction::Transaction;
use std::collections::HashSet;

pub const MAX_MEMPOOL_SIZE: usize = 5000;
pub const MIN_RELAY_FEE_PER_BYTE: f64 = 0.0001; // Minimum fee-rate bump required for RBF

#[derive(Clone, Debug)]
pub struct MempoolEntry {
    pub tx: Transaction,
    pub fee: u64,
    pub size_bytes: usize,
    pub fee_per_byte: f64,
}

impl MempoolEntry {
    pub fn new(tx: Transaction, fee: u64) -> Self {
        let size_bytes = bincode::serialize(&tx).map(|b| b.len()).unwrap_or(2500);
        let fee_per_byte = fee as f64 / size_bytes.max(1) as f64;
        Self {
            tx,
            fee,
            size_bytes,
            fee_per_byte,
        }
    }
}

pub struct Mempool {
    pub entries: Vec<MempoolEntry>,
}

impl Mempool {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Add a transaction with Replace-By-Fee (RBF), maturity checks, and capacity eviction
    pub fn add_transaction(
        &mut self,
        tx: Transaction,
        ledger: &UtxoLedger,
        current_height: u64,
    ) -> Result<u64, String> {
        let tx_hash = tx.calculate_hash();

        // 1. Prevent duplicate transactions
        if self.entries.iter().any(|e| e.tx.calculate_hash() == tx_hash) {
            return Err("Transaction already exists in mempool".to_string());
        }

        // 2. Validate transaction against UTXO ledger with prospective block height
        let fee = ledger.verify_transaction_fee(&tx, current_height + 1)?;
        let entry = MempoolEntry::new(tx.clone(), fee);

        // 3. Collect input OutPoints of incoming transaction
        let incoming_inputs: HashSet<([u8; 32], u32)> = tx
            .inputs
            .iter()
            .map(|i| (i.prev_tx_hash, i.output_index))
            .collect();

        // 4. Check for conflicting inputs (RBF candidate check)
        let conflicting_indices: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, existing)| {
                existing.tx.inputs.iter().any(|i| {
                    incoming_inputs.contains(&(i.prev_tx_hash, i.output_index))
                })
            })
            .map(|(idx, _)| idx)
            .collect();

        if !conflicting_indices.is_empty() {
            let mut total_old_fee = 0u64;
            let mut max_old_fee_per_byte = 0.0f64;

            for &idx in &conflicting_indices {
                let old = &self.entries[idx];
                total_old_fee += old.fee;
                if old.fee_per_byte > max_old_fee_per_byte {
                    max_old_fee_per_byte = old.fee_per_byte;
                }
            }

            // RBF Rule: New transaction must have a strictly higher fee rate
            if entry.fee_per_byte <= max_old_fee_per_byte + MIN_RELAY_FEE_PER_BYTE {
                return Err(format!(
                    "RBF rejected: Replacement fee rate ({:.6} SUD/byte) not higher than existing ({:.6} SUD/byte)",
                    entry.fee_per_byte, max_old_fee_per_byte
                ));
            }

            // Absolute fee must exceed conflicting transactions
            if entry.fee <= total_old_fee {
                return Err(format!(
                    "RBF rejected: Replacement fee ({} SUD) must exceed total fee of conflicting transactions ({} SUD)",
                    entry.fee, total_old_fee
                ));
            }

            // Remove conflicting transactions in reverse order to preserve indices
            for &idx in conflicting_indices.iter().rev() {
                let removed = self.entries.remove(idx);
                println!(
                    "[MEMPOOL] RBF: Evicted conflicting transaction {}",
                    hex::encode(removed.tx.calculate_hash())
                );
            }
        }

        // 5. Enforce Mempool Capacity: evict lowest fee-rate transaction if full
        if self.entries.len() >= MAX_MEMPOOL_SIZE {
            if let Some(lowest_idx) = self
                .entries
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.fee_per_byte.partial_cmp(&b.fee_per_byte).unwrap())
                .map(|(idx, _)| idx)
            {
                if self.entries[lowest_idx].fee_per_byte >= entry.fee_per_byte {
                    return Err("Mempool is full and incoming transaction fee rate is too low".to_string());
                }
                let evicted = self.entries.remove(lowest_idx);
                println!(
                    "[MEMPOOL] Pool full: Evicted lowest fee transaction {}",
                    hex::encode(evicted.tx.calculate_hash())
                );
            }
        }

        // 6. Insert new entry and sort descending by fee rate
        self.entries.push(entry);
        self.entries
            .sort_by(|a, b| b.fee_per_byte.partial_cmp(&a.fee_per_byte).unwrap());

        Ok(fee)
    }

    /// Drains transactions ordered by highest fee rate for block inclusion
    pub fn drain_transactions(&mut self) -> Vec<Transaction> {
        self.entries.drain(..).map(|e| e.tx).collect()
    }

    /// Read-only snapshot of pending transactions
    pub fn get_pending_transactions(&self) -> Vec<Transaction> {
        self.entries.iter().map(|e| e.tx.clone()).collect()
    }

    pub fn remove_transaction(&mut self, tx_hash: &[u8; 32]) {
        self.entries.retain(|e| &e.tx.calculate_hash() != tx_hash);
    }
}