#![allow(dead_code)]
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::Argon2;
use crate::crypto::{self, KeyPair, PUBLIC_KEY_LEN, SECRET_KEY_LEN};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;

#[derive(Serialize, Deserialize, Debug)]
pub struct EncryptedKeystore {
    pub address: String,
    pub public_key: String,
    pub encrypted_secret_key: String,
    pub salt: String,
    pub nonce: String,
}

pub fn derive_aes_key(password: &str, salt: &[u8; SALT_LEN]) -> Result<[u8; 32], String> {
    let mut key = [0u8; 32];
    let argon2 = Argon2::default();
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| format!("Argon2 derivation failed: {}", e))?;
    Ok(key)
}

pub fn encrypt_secret_key(
    password: &str,
    secret_key: &[u8],
) -> Result<(Vec<u8>, [u8; SALT_LEN], [u8; NONCE_LEN]), String> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];

    // rand::fill directly populates slices using the cryptographically secure thread RNG
    rand::fill(&mut salt);
    rand::fill(&mut nonce_bytes);

    let key = derive_aes_key(password, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;

    let nonce = Nonce::from(nonce_bytes);

    let ciphertext = cipher
        .encrypt(&nonce, secret_key)
        .map_err(|e| format!("AES encryption failed: {}", e))?;

    Ok((ciphertext, salt, nonce_bytes))
}

pub fn decrypt_secret_key(
    password: &str,
    ciphertext: &[u8],
    salt: &[u8; SALT_LEN],
    nonce_bytes: &[u8; NONCE_LEN],
) -> Result<Vec<u8>, String> {
    let key = derive_aes_key(password, salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;

    let nonce = Nonce::from(*nonce_bytes);

    let plaintext = cipher
        .decrypt(&nonce, ciphertext)
        .map_err(|_| "Decryption failed: Incorrect password or corrupted keystore!".to_string())?;

    Ok(plaintext)
}

pub fn save_keystore(path: &str, keystore: &EncryptedKeystore) -> Result<(), String> {
    let serialized = serde_json::to_string_pretty(keystore).map_err(|e| e.to_string())?;
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    file.write_all(serialized.as_bytes()).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_keystore(path: &str) -> Result<EncryptedKeystore, String> {
    if !Path::new(path).exists() {
        return Err(format!("Keystore file '{}' not found. Run 'pqc_cli keygen' first.", path));
    }
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut contents = String::new();
    file.read_to_string(&mut contents).map_err(|e| e.to_string())?;
    let keystore: EncryptedKeystore = serde_json::from_str(&contents).map_err(|e| e.to_string())?;
    Ok(keystore)
}

/// Minimum length for a new node wallet password.
pub const MIN_PASSWORD_LEN: usize = 8;

/// Environment variable that supplies the node wallet password without a prompt.
pub const PASSWORD_ENV_VAR: &str = "SUD_WALLET_PASSWORD";

fn damaged(what: &str) -> String {
    format!("Wallet file is damaged ({}). Restore it from a backup.", what)
}

/// Encrypts `keypair` with `password` and writes it to `path`.
/// The file is written to a temporary name first, so a crash cannot leave a half-written wallet.
pub fn save_keypair(path: &str, password: &str, keypair: &KeyPair) -> Result<(), String> {
    if password.len() < MIN_PASSWORD_LEN {
        return Err(format!("Password must be at least {} characters", MIN_PASSWORD_LEN));
    }
    let (ciphertext, salt, nonce) = encrypt_secret_key(password, &keypair.secret_key)?;
    let ks = EncryptedKeystore {
        address: hex::encode(crypto::derive_address(&keypair.public_key)),
        public_key: hex::encode(keypair.public_key),
        encrypted_secret_key: hex::encode(ciphertext),
        salt: hex::encode(salt),
        nonce: hex::encode(nonce),
    };
    if let Some(parent) = std::path::Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let tmp_path = format!("{}.tmp", path);
    save_keystore(&tmp_path, &ks)?;
    std::fs::rename(&tmp_path, path).map_err(|e| e.to_string())
}

/// Decrypts the keystore at `path`. Fails on a wrong password or a damaged file.
pub fn open_keypair(path: &str, password: &str) -> Result<KeyPair, String> {
    let ks = load_keystore(path)?;

    let salt: [u8; SALT_LEN] = hex::decode(&ks.salt)
        .map_err(|_| damaged("salt"))?
        .try_into()
        .map_err(|_| damaged("salt length"))?;
    let nonce: [u8; NONCE_LEN] = hex::decode(&ks.nonce)
        .map_err(|_| damaged("nonce"))?
        .try_into()
        .map_err(|_| damaged("nonce length"))?;
    let ciphertext = hex::decode(&ks.encrypted_secret_key).map_err(|_| damaged("secret key"))?;
    let public_key: [u8; PUBLIC_KEY_LEN] = hex::decode(&ks.public_key)
        .map_err(|_| damaged("public key"))?
        .try_into()
        .map_err(|_| damaged("public key length"))?;

    let secret = decrypt_secret_key(password, &ciphertext, &salt, &nonce)?;
    let secret_key: [u8; SECRET_KEY_LEN] = secret
        .try_into()
        .map_err(|_| damaged("secret key length"))?;

    // The stored address must match the public key, otherwise the file was altered.
    if hex::encode(crypto::derive_address(&public_key)) != ks.address {
        return Err(damaged("address does not match public key"));
    }

    Ok(KeyPair { public_key, secret_key })
}

/// True if `path` holds the old format: raw secret key followed by public key, no encryption.
pub fn is_legacy_raw_keyfile(path: &str) -> Result<bool, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let looks_like_json = serde_json::from_slice::<EncryptedKeystore>(&bytes).is_ok();
    Ok(!looks_like_json && bytes.len() == SECRET_KEY_LEN + PUBLIC_KEY_LEN)
}

fn read_legacy_keypair(path: &str) -> Result<KeyPair, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut secret_key = [0u8; SECRET_KEY_LEN];
    let mut public_key = [0u8; PUBLIC_KEY_LEN];
    secret_key.copy_from_slice(&bytes[..SECRET_KEY_LEN]);
    public_key.copy_from_slice(&bytes[SECRET_KEY_LEN..]);
    Ok(KeyPair { public_key, secret_key })
}

/// Gets the password from the environment, or prompts once in the terminal.
/// Environment variable naming a file that holds the node password (used by autostart).
pub const PASSWORD_FILE_ENV_VAR: &str = "SUD_WALLET_PASSWORD_FILE";

fn read_password() -> Result<String, String> {
    if let Ok(pw) = std::env::var(PASSWORD_ENV_VAR) {
        return Ok(pw);
    }
    if let Ok(path) = std::env::var(PASSWORD_FILE_ENV_VAR) {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("Cannot read password file {}: {}", path, e))?;
        return Ok(text.trim_end_matches(['\r', '\n']).to_string());
    }
    rpassword::prompt_password("Wallet password: ").map_err(|e| e.to_string())
}

/// Gets a new password from the environment, or prompts twice in the terminal.
fn read_new_password() -> Result<String, String> {
    if let Ok(pw) = std::env::var(PASSWORD_ENV_VAR) {
        return Ok(pw);
    }
    if let Ok(path) = std::env::var(PASSWORD_FILE_ENV_VAR) {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("Cannot read password file {}: {}", path, e))?;
        return Ok(text.trim_end_matches(['\r', '\n']).to_string());
    }
    let first = rpassword::prompt_password("Choose a wallet password: ").map_err(|e| e.to_string())?;
    let second = rpassword::prompt_password("Confirm wallet password: ").map_err(|e| e.to_string())?;
    if first != second {
        return Err("Passwords do not match".to_string());
    }
    Ok(first)
}

/// Opens the node wallet at `path`, creating or migrating it when needed.
///
/// - No file: generates a new wallet and saves it encrypted.
/// - Old plaintext file: asks for a password, encrypts the keys, and replaces the file.
/// - Encrypted file: asks for the password and decrypts it.
pub fn open_or_create_node_wallet(path: &str) -> Result<KeyPair, String> {
    if !std::path::Path::new(path).exists() {
        println!("[WALLET] No wallet found. Creating an encrypted wallet at {}", path);
        let password = read_new_password()?;
        let keypair = crypto::generate_keypair();
        save_keypair(path, &password, &keypair)?;
        return Ok(keypair);
    }

    if is_legacy_raw_keyfile(path)? {
        println!("[WALLET] Found an unencrypted wallet.key from an older version. Set a password to encrypt it.");
        let password = read_new_password()?;
        let keypair = read_legacy_keypair(path)?;
        save_keypair(path, &password, &keypair)?;
        println!("[WALLET] Wallet migrated to encrypted storage.");
        return Ok(keypair);
    }

    let password = read_password()?;
    let keypair = open_keypair(path, &password)?;
    println!("[WALLET] Unlocked wallet at {}", path);
    Ok(keypair)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!("sud_keystore_{}_{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("wallet.key").to_str().unwrap().to_string()
    }

    #[test]
    fn keypair_round_trips_with_correct_password() {
        let path = temp_path("roundtrip");
        let kp = crypto::generate_keypair();
        save_keypair(&path, "correct horse", &kp).unwrap();

        let opened = open_keypair(&path, "correct horse").unwrap();
        assert_eq!(opened.public_key, kp.public_key);
        assert_eq!(opened.secret_key, kp.secret_key);
    }

    #[test]
    fn wrong_password_is_rejected() {
        let path = temp_path("wrongpw");
        let kp = crypto::generate_keypair();
        save_keypair(&path, "correct horse", &kp).unwrap();
        assert!(open_keypair(&path, "battery staple").is_err());
    }

    #[test]
    fn short_passwords_are_refused() {
        let path = temp_path("shortpw");
        let kp = crypto::generate_keypair();
        assert!(save_keypair(&path, "short", &kp).is_err());
    }

    #[test]
    fn saved_file_does_not_contain_the_raw_secret_key() {
        let path = temp_path("noplain");
        let kp = crypto::generate_keypair();
        save_keypair(&path, "correct horse", &kp).unwrap();
        let on_disk = std::fs::read(&path).unwrap();
        // The first 32 secret-key bytes are `rho`, which is also the start of the public key
        // and is stored on purpose. Bytes 32..64 (the signing seed K) occur only in the secret key.
        let needle = hex::encode(&kp.secret_key[32..64]);
        assert!(!String::from_utf8_lossy(&on_disk).contains(&needle));
    }

    #[test]
    fn legacy_raw_file_is_detected() {
        let path = temp_path("legacy");
        let kp = crypto::generate_keypair();
        let mut raw = Vec::new();
        raw.extend_from_slice(&kp.secret_key);
        raw.extend_from_slice(&kp.public_key);
        std::fs::write(&path, &raw).unwrap();
        assert!(is_legacy_raw_keyfile(&path).unwrap());
        assert_eq!(read_legacy_keypair(&path).unwrap().secret_key, kp.secret_key);
    }

    #[test]
    fn encrypted_file_is_not_mistaken_for_legacy() {
        let path = temp_path("notlegacy");
        save_keypair(&path, "correct horse", &crypto::generate_keypair()).unwrap();
        assert!(!is_legacy_raw_keyfile(&path).unwrap());
    }
}
