use crate::transaction::{OutPoint, Transaction, TxOutput};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub enum RpcRequest {
    GetBalance { address: [u8; 32] },
    GetChainStatus,
    GetUTXOs { address: [u8; 32] },
    SubmitTransaction { tx: Transaction },
}

#[derive(Serialize, Deserialize, Debug)]
pub enum RpcResponse {
    Balance { address: [u8; 32], balance: u64 },
    ChainStatus { blocks_count: usize, difficulty: usize, tip_hash: [u8; 32] },
    UTXOs { utxos: Vec<(OutPoint, TxOutput)> },
    TransactionSubmitted { tx_hash: [u8; 32] },
    Error(String),
}