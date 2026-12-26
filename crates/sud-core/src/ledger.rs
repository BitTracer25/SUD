use crate::crypto::{self, PUBLIC_KEY_LEN};
use crate::transaction::{OutPoint, Transaction, TxOutput};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Minimum blocks required before a coinbase output can be spent
pub const COINBASE_MATURITY: u64 = 10;

/// Height from which coinbase maturity is enforced (0 = from the first block)
pub const COINBASE_MATURITY_ACTIVATION_HEIGHT: u64 = 0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Utxo {
    pub output: TxOutput,
    pub is_coinbase: bool,
    pub mined_height: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct UtxoLedger {
    pub utxo_pool: HashMap<OutPoint, Utxo>,
}

/// Whether `utxo` can be spent in a block at `height`.
///
/// Coinbase outputs need COINBASE_MATURITY confirmations from the first block onward.
/// Every part of the node that decides spendability should call this function.
pub fn is_spendable(utxo: &Utxo, height: u64) -> bool {
    if !utxo.is_coinbase || height < COINBASE_MATURITY_ACTIVATION_HEIGHT {
        return true;
    }
    height.saturating_sub(utxo.mined_height) >= COINBASE_MATURITY
}

impl UtxoLedger {
    pub fn new() -> Self {
        Self {
            utxo_pool: HashMap::new(),
        }
    }

    /// Creates a genesis output (treated as non-coinbase so it is immediately spendable)
    pub fn create_genesis_output(&mut self, tx_hash: [u8; 32], index: u32, output: TxOutput) {
        let outpoint = OutPoint { tx_hash, index };
        let utxo = Utxo {
            output,
            is_coinbase: false,
            mined_height: 0,
        };
        self.utxo_pool.insert(outpoint, utxo);
    }

    /// Creates a newly mined coinbase reward output locked until (mined_height + COINBASE_MATURITY)
    pub fn create_coinbase_output(
        &mut self,
        tx_hash: [u8; 32],
        index: u32,
        output: TxOutput,
        mined_height: u64,
    ) {
        let outpoint = OutPoint { tx_hash, index };
        let utxo = Utxo {
            output,
            is_coinbase: true,
            mined_height,
        };
        self.utxo_pool.insert(outpoint, utxo);
    }

    pub fn get_balance(&self, address: &[u8; 32]) -> u64 {
        self.utxo_pool
            .values()
            .filter(|u| &u.output.recipient_address == address)
            .map(|u| u.output.amount)
            .sum()
    }

    pub fn get_utxos_for_address(&self, address: &[u8; 32]) -> Vec<(OutPoint, TxOutput)> {
        self.utxo_pool
            .iter()
            .filter(|(_, u)| &u.output.recipient_address == address)
            .map(|(outpoint, u)| (outpoint.clone(), u.output.clone()))
            .collect()
    }

    /// Verifies all inputs, signatures, values, and coinbase maturity, returning fee without modifying state
    pub fn verify_transaction_fee(&self, tx: &Transaction, current_height: u64) -> Result<u64, String> {
        if tx.payload.len() > crate::record::MAX_PAYLOAD_LEN {
            return Err(format!("Payload too large (max {} bytes)", crate::record::MAX_PAYLOAD_LEN));
        }
        let mut total_input_amount: u64 = 0;

        for (input_idx, input) in tx.inputs.iter().enumerate() {
            let outpoint = OutPoint {
                tx_hash: input.prev_tx_hash,
                index: input.output_index,
            };

            let utxo = self
                .utxo_pool
                .get(&outpoint)
                .ok_or_else(|| {
                    format!(
                        "Input #{} references nonexistent or spent UTXO: {}:{}",
                        input_idx,
                        hex::encode(input.prev_tx_hash),
                        input.output_index
                    )
                })?;

            // 1. Coinbase maturity (see `is_spendable`)
            if !is_spendable(utxo, current_height) {
                let confirmations = current_height.saturating_sub(utxo.mined_height);
                return Err(format!(
                    "Immature coinbase output: requires {} confirmations, but currently has {} (mined at #{}, current chain height #{})",
                    COINBASE_MATURITY, confirmations, utxo.mined_height, current_height
                ));
            }

            // 2. Post-quantum Falcon-512 address derivation and signature check
            let pk_bytes: &[u8; PUBLIC_KEY_LEN] = input
                .public_key
                .as_slice()
                .try_into()
                .map_err(|_| format!("Input #{} public key length is invalid for Falcon-512", input_idx))?;

            let derived_addr = crypto::derive_address(pk_bytes);

            if derived_addr != utxo.output.recipient_address {
                return Err(format!("Input #{} public key does not match UTXO owner address!", input_idx));
            }

            if !tx.verify_input(input_idx) {
                return Err(format!("Input #{} signature verification failed!", input_idx));
            }

            total_input_amount = total_input_amount
                .checked_add(utxo.output.amount)
                .ok_or_else(|| "Input amount overflow".to_string())?;
        }

        let mut total_output_amount: u64 = 0;
        for output in &tx.outputs {
            total_output_amount = total_output_amount
                .checked_add(output.amount)
                .ok_or_else(|| "Output amount overflow".to_string())?;
        }

        if total_input_amount < total_output_amount {
            return Err(format!(
                "Inputs ({} SUD) less than outputs ({} SUD)",
                total_input_amount, total_output_amount
            ));
        }

        let fee = total_input_amount - total_output_amount;
        let size = bincode::serialized_size(tx).map_err(|e| e.to_string())? as usize;
        let min = crate::params::min_fee(size);
        if fee < min {
            return Err(format!("Fee too low: {} SUD, minimum {} SUD for {} bytes", fee, min, size));
        }
        Ok(fee)
    }

    /// Validates inputs, enforces coinbase maturity, and mutates UTXO ledger state atomically
    pub fn process_transaction(&mut self, tx: &Transaction, current_height: u64) -> Result<u64, String> {
        let fee = self.verify_transaction_fee(tx, current_height)?;

        // Spend inputs
        for input in &tx.inputs {
            let outpoint = OutPoint {
                tx_hash: input.prev_tx_hash,
                index: input.output_index,
            };
            self.utxo_pool.remove(&outpoint);
        }

        // Add regular newly created transaction outputs
        let tx_hash = tx.calculate_hash();
        for (index, output) in tx.outputs.iter().enumerate() {
            let new_outpoint = OutPoint {
                tx_hash,
                index: index as u32,
            };
            let new_utxo = Utxo {
                output: output.clone(),
                is_coinbase: false,
                mined_height: current_height,
            };
            self.utxo_pool.insert(new_outpoint, new_utxo);
        }

        Ok(fee)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utxo(is_coinbase: bool, mined_height: u64) -> Utxo {
        Utxo {
            output: TxOutput {
                recipient_address: [7u8; 32],
                amount: 50,
            },
            is_coinbase,
            mined_height,
        }
    }

    #[test]
    fn regular_outputs_are_always_spendable() {
        assert!(is_spendable(&utxo(false, 1000), 1000));
        assert!(is_spendable(&utxo(false, 1000), 1001));
    }

    #[test]
    fn coinbase_is_locked_from_the_first_block() {
        let u = utxo(true, 0);
        assert!(!is_spendable(&u, 0));
        assert!(!is_spendable(&u, COINBASE_MATURITY - 1));
        assert!(is_spendable(&u, COINBASE_MATURITY));
    }

    #[test]
    fn coinbase_needs_full_maturity_after_activation_height() {
        let mined = COINBASE_MATURITY_ACTIVATION_HEIGHT + 100;
        let u = utxo(true, mined);
        assert!(!is_spendable(&u, mined));
        assert!(!is_spendable(&u, mined + COINBASE_MATURITY - 1));
        assert!(is_spendable(&u, mined + COINBASE_MATURITY));
    }
}