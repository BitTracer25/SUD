//! Records: a SHA-256 fingerprint of a file plus a short label, stored on the chain.
//! The file itself never goes on the chain. Anyone can hash a file and look up its record.

use sha2::{Digest, Sha256};

/// Magic bytes that mark a transaction payload as a record.
pub const RECORD_MAGIC: &[u8] = b"SUDREC";
/// Largest payload a transaction may carry.
pub const MAX_PAYLOAD_LEN: usize = 160;
/// Longest label, in bytes, that fits in a record.
pub const MAX_LABEL_LEN: usize = MAX_PAYLOAD_LEN - RECORD_MAGIC.len() - 32;

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// Builds the payload for a record: magic, file hash, label.
pub fn record_payload(file_hash: &[u8; 32], label: &str) -> Result<Vec<u8>, String> {
    if label.len() > MAX_LABEL_LEN {
        return Err(format!("Label is too long (max {} bytes).", MAX_LABEL_LEN));
    }
    let mut out = Vec::with_capacity(RECORD_MAGIC.len() + 32 + label.len());
    out.extend_from_slice(RECORD_MAGIC);
    out.extend_from_slice(file_hash);
    out.extend_from_slice(label.as_bytes());
    Ok(out)
}

/// Reads a record payload. Returns the file hash and the label, or None if it is not a record.
pub fn parse_record(payload: &[u8]) -> Option<([u8; 32], String)> {
    let rest = payload.strip_prefix(RECORD_MAGIC)?;
    if rest.len() < 32 {
        return None;
    }
    let hash: [u8; 32] = rest[..32].try_into().ok()?;
    let label = String::from_utf8(rest[32..].to_vec()).ok()?;
    Some((hash, label))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_round_trips() {
        let hash = sha256(b"contract.pdf contents");
        let payload = record_payload(&hash, "Contract v2").unwrap();
        assert!(payload.len() <= MAX_PAYLOAD_LEN);
        assert_eq!(parse_record(&payload), Some((hash, "Contract v2".to_string())));
    }

    #[test]
    fn other_payloads_are_not_records() {
        assert_eq!(parse_record(b"hello"), None);
        assert_eq!(parse_record(&[]), None);
    }

    #[test]
    fn long_labels_are_refused() {
        let hash = sha256(b"x");
        assert!(record_payload(&hash, &"a".repeat(MAX_LABEL_LEN + 1)).is_err());
        assert!(record_payload(&hash, &"a".repeat(MAX_LABEL_LEN)).is_ok());
    }

    #[test]
    fn a_signed_record_cannot_be_changed() {
        use crate::crypto;
        use crate::transaction::{Transaction, TxInput, TxOutput};
        let kp = crypto::generate_keypair();
        let me = crypto::derive_address(&kp.public_key);
        let file = sha256(b"contract");
        let mut tx = Transaction {
            inputs: vec![TxInput { prev_tx_hash: [9u8; 32], output_index: 0, signature: vec![], public_key: vec![] }],
            outputs: vec![TxOutput { recipient_address: me, amount: 45 }],
            payload: record_payload(&file, "Contract v1").unwrap(),
        };
        tx.sign_input(0, &kp.secret_key, &kp.public_key);
        assert!(tx.verify_input(0));
        // Changing the label after signing must break the signature.
        tx.payload = record_payload(&file, "Contract v2").unwrap();
        assert!(!tx.verify_input(0));
    }
}
