//! Network parameters that every node must agree on.

/// Identifies this network. Signed data includes it, so a transaction signed for one
/// network cannot be replayed on another.
pub const NETWORK_ID: &[u8] = b"SUD-CHAIN-TESTNET-1";

/// Transaction format version. Included in signed data.
pub const TX_VERSION: u8 = 1;

/// Minimum fee in thousandths of a SUD per byte. 2 means 0.002 SUD per byte.
pub const MIN_FEE_MILLI_PER_BYTE: u64 = 2;

/// Largest block, in bytes. About 590 typical transfers.
pub const MAX_BLOCK_BYTES: usize = 1_000_000;

/// Largest peer-to-peer message. Must be bigger than a full block plus framing.
pub const MAX_MESSAGE_BYTES: usize = 2_000_000;

/// Minimum fee, in whole SUD, for a transaction of `size` bytes (rounded up).
pub fn min_fee(size: usize) -> u64 {
    (size as u64 * MIN_FEE_MILLI_PER_BYTE + 999) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typical_transfer_needs_four_sud() {
        assert_eq!(min_fee(1700), 4); // 1.7 KB x 0.002 = 3.4, rounded up
    }

    #[test]
    fn fee_scales_with_size() {
        assert!(min_fee(8000) > min_fee(1700));
        assert_eq!(min_fee(0), 0);
    }
}
