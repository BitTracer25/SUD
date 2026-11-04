use fips204::ml_dsa_44;
use fips204::traits::{KeyGen, SerDes, Signer, Verifier};

pub const SIGNATURE_LEN: usize = 2420;
pub const PUBLIC_KEY_LEN: usize = 1312;
pub const SECRET_KEY_LEN: usize = 2560;

#[derive(Clone)]
pub struct KeyPair {
    pub public_key: [u8; PUBLIC_KEY_LEN],
    pub secret_key: [u8; SECRET_KEY_LEN],
}

pub fn generate_keypair() -> KeyPair {
    let (pk, sk) = ml_dsa_44::KG::try_keygen().expect("Failed to generate ML-DSA-44 keypair");

    KeyPair {
        public_key: pk.into_bytes(),
        secret_key: sk.into_bytes(),
    }
}

pub fn derive_address(public_key: &[u8; PUBLIC_KEY_LEN]) -> [u8; 32] {
    *blake3::hash(public_key).as_bytes()
}

pub fn sign_message(message: &[u8], secret_key_bytes: &[u8; SECRET_KEY_LEN]) -> Vec<u8> {
    // Dereference secret_key_bytes to pass [u8; 2560] by value
    let sk = ml_dsa_44::PrivateKey::try_from_bytes(*secret_key_bytes)
        .expect("Invalid secret key bytes for ML-DSA-44");

    let sig_bytes = sk.try_sign(message, b"").expect("Failed to sign message");
    sig_bytes.to_vec()
}

pub fn verify_signature(message: &[u8], signature_bytes: &[u8], public_key_bytes: &[u8]) -> bool {
    let pk_arr: &[u8; PUBLIC_KEY_LEN] = match public_key_bytes.try_into() {
        Ok(arr) => arr,
        Err(_) => return false,
    };

    let sig_arr: &[u8; SIGNATURE_LEN] = match signature_bytes.try_into() {
        Ok(arr) => arr,
        Err(_) => return false,
    };

    // Dereference pk_arr to pass [u8; 1312] by value
    let pk = match ml_dsa_44::PublicKey::try_from_bytes(*pk_arr) {
        Ok(k) => k,
        Err(_) => return false,
    };

    pk.verify(message, sig_arr, b"")
}