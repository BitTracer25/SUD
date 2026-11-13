//! Post-quantum signatures using Falcon-512 (NIST FN-DSA family, FIPS 206).
//!
//! Falcon was chosen over ML-DSA-44 because its public keys and signatures are
//! roughly half the size, which keeps transactions small. Signatures are
//! variable-length (about 650 to 660 bytes), so they are handled as slices.

use pqcrypto_falcon::falcon512;
use pqcrypto_traits::sign::{DetachedSignature, PublicKey, SecretKey};

pub const PUBLIC_KEY_LEN: usize = 897;
pub const SECRET_KEY_LEN: usize = 1281;
/// Upper bound on accepted signature length, used only to reject oversized input early.
pub const MAX_SIGNATURE_LEN: usize = 1024;

#[derive(Clone)]
pub struct KeyPair {
    pub public_key: [u8; PUBLIC_KEY_LEN],
    pub secret_key: [u8; SECRET_KEY_LEN],
}

pub fn generate_keypair() -> KeyPair {
    let (pk, sk) = falcon512::keypair();

    let mut public_key = [0u8; PUBLIC_KEY_LEN];
    public_key.copy_from_slice(pk.as_bytes());
    let mut secret_key = [0u8; SECRET_KEY_LEN];
    secret_key.copy_from_slice(sk.as_bytes());

    KeyPair { public_key, secret_key }
}

pub fn derive_address(public_key: &[u8; PUBLIC_KEY_LEN]) -> [u8; 32] {
    *blake3::hash(public_key).as_bytes()
}

pub fn sign_message(message: &[u8], secret_key_bytes: &[u8; SECRET_KEY_LEN]) -> Vec<u8> {
    let sk = falcon512::SecretKey::from_bytes(secret_key_bytes)
        .expect("Invalid Falcon-512 secret key bytes");
    falcon512::detached_sign(message, &sk).as_bytes().to_vec()
}

pub fn verify_signature(message: &[u8], signature_bytes: &[u8], public_key_bytes: &[u8]) -> bool {
    if public_key_bytes.len() != PUBLIC_KEY_LEN
        || signature_bytes.is_empty()
        || signature_bytes.len() > MAX_SIGNATURE_LEN
    {
        return false;
    }

    let pk = match falcon512::PublicKey::from_bytes(public_key_bytes) {
        Ok(k) => k,
        Err(_) => return false,
    };
    let sig = match falcon512::DetachedSignature::from_bytes(signature_bytes) {
        Ok(s) => s,
        Err(_) => return false,
    };

    falcon512::verify_detached_signature(&sig, message, &pk).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_verifies_with_matching_key() {
        let kp = generate_keypair();
        let sig = sign_message(b"transfer 10 SUD", &kp.secret_key);
        assert!(verify_signature(b"transfer 10 SUD", &sig, &kp.public_key));
    }

    #[test]
    fn tampered_message_is_rejected() {
        let kp = generate_keypair();
        let sig = sign_message(b"transfer 10 SUD", &kp.secret_key);
        assert!(!verify_signature(b"transfer 99 SUD", &sig, &kp.public_key));
    }

    #[test]
    fn signature_from_another_key_is_rejected() {
        let owner = generate_keypair();
        let attacker = generate_keypair();
        let sig = sign_message(b"transfer 10 SUD", &attacker.secret_key);
        assert!(!verify_signature(b"transfer 10 SUD", &sig, &owner.public_key));
    }

    #[test]
    fn malformed_inputs_are_rejected_without_panicking() {
        let kp = generate_keypair();
        assert!(!verify_signature(b"msg", &[], &kp.public_key));
        assert!(!verify_signature(b"msg", &[0u8; 10], &kp.public_key));
        assert!(!verify_signature(b"msg", &vec![0u8; MAX_SIGNATURE_LEN + 1], &kp.public_key));
        assert!(!verify_signature(b"msg", &[0u8; 600], &[0u8; 5]));
    }

    #[test]
    fn key_and_address_sizes_are_as_expected() {
        let kp = generate_keypair();
        assert_eq!(kp.public_key.len(), 897);
        assert_eq!(kp.secret_key.len(), 1281);
        assert_eq!(derive_address(&kp.public_key).len(), 32);
    }
}