use crate::crypto::{self, PUBLIC_KEY_LEN, SECRET_KEY_LEN};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct OutPoint {
    pub tx_hash: [u8; 32],
    pub index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TxInput {
    pub prev_tx_hash: [u8; 32],
    pub output_index: u32,
    pub signature: Vec<u8>,
    pub public_key: Vec<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TxOutput {
    pub recipient_address: [u8; 32],
    pub amount: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Transaction {
    pub inputs: Vec<TxInput>,
    pub outputs: Vec<TxOutput>,
    /// Optional data stored with the transaction (for example a record). Signed with it.
    pub payload: Vec<u8>,
}

impl Transaction {
    pub fn calculate_hash(&self) -> [u8; 32] {
        let serialized = bincode::serialize(self).expect("Failed to serialize transaction");
        *blake3::hash(&serialized).as_bytes()
    }

    pub fn get_signing_data(&self, input_index: usize) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(crate::params::NETWORK_ID);
        data.push(crate::params::TX_VERSION);
        data.extend_from_slice(&self.inputs[input_index].prev_tx_hash);
        data.extend_from_slice(&self.inputs[input_index].output_index.to_le_bytes());
        for output in &self.outputs {
            data.extend_from_slice(&output.recipient_address);
            data.extend_from_slice(&output.amount.to_le_bytes());
        }
        data.extend_from_slice(&(self.payload.len() as u32).to_le_bytes());
        data.extend_from_slice(&self.payload);
        data
    }

    pub fn sign_input(
        &mut self,
        input_index: usize,
        secret_key_bytes: &[u8; SECRET_KEY_LEN],
        public_key_bytes: &[u8; PUBLIC_KEY_LEN],
    ) {
        let signing_data = self.get_signing_data(input_index);
        let sig = crypto::sign_message(&signing_data, secret_key_bytes);

        self.inputs[input_index].signature = sig;
        self.inputs[input_index].public_key = public_key_bytes.to_vec();
    }

    pub fn verify_input(&self, input_index: usize) -> bool {
        let input = &self.inputs[input_index];
        if input.signature.is_empty() || input.public_key.is_empty() {
            return false;
        }

        let signing_data = self.get_signing_data(input_index);
        crypto::verify_signature(&signing_data, &input.signature, &input.public_key)
    }
}