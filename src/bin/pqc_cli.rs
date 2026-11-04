use fips204::ml_dsa_44;
use fips204::traits::{KeyGen, SerDes, Signer};
use pqc_wallet::crypto::{PUBLIC_KEY_LEN, SECRET_KEY_LEN};
use pqc_wallet::keystore::{
    decrypt_secret_key, encrypt_secret_key, load_keystore, save_keystore, EncryptedKeystore,
    NONCE_LEN, SALT_LEN,
};
use pqc_wallet::rpc::{RpcRequest, RpcResponse};
use pqc_wallet::transaction::{Transaction, TxInput, TxOutput};
use std::env;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const WALLET_FILE: &str = "wallet.json";

async fn send_rpc_request(server_addr: &str, req: &RpcRequest) -> Result<RpcResponse, Box<dyn std::error::Error>> {
    let mut stream = TcpStream::connect(server_addr).await.map_err(|_| {
        format!("Cannot connect to node daemon at {}. Is the node running?", server_addr)
    })?;

    let encoded = bincode::serialize(req)?;
    stream.write_all(&encoded).await?;

    let mut buf = vec![0u8; 65536];
    let n = stream.read(&mut buf).await?;
    let res: RpcResponse = bincode::deserialize(&buf[..n])?;
    Ok(res)
}

fn sign_transaction(
    tx: &mut Transaction,
    selected_count: usize,
    sk_bytes: &[u8; SECRET_KEY_LEN],
    pk_bytes: &[u8; PUBLIC_KEY_LEN],
) {
    let sk = ml_dsa_44::PrivateKey::try_from_bytes(*sk_bytes).expect("Invalid secret key");
    for i in 0..selected_count {
        let signing_data = tx.get_signing_data(i);
        let sig = sk.try_sign(&signing_data, b"").expect("Signing failed");
        tx.inputs[i].signature = sig.to_vec();
        tx.inputs[i].public_key = pk_bytes.to_vec();
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        println!("========================================================");
        println!("       PQC-CLI: STAND-ALONE QUANTUM WALLET CLIENT       ");
        println!("========================================================");
        println!("Usage:");
        println!("  cargo run --bin pqc_cli -- keygen                  (Create encrypted wallet.json)");
        println!("  cargo run --bin pqc_cli -- address                 (View wallet address)");
        println!("  cargo run --bin pqc_cli -- balance [hex_addr] [port] (Check balance)");
        println!("  cargo run --bin pqc_cli -- status [rpc_port]       (Check node height & difficulty)");
        println!("  cargo run --bin pqc_cli -- send <recipient> <amount> <fee> [port]");
        return Ok(());
    }

    let command = args[1].as_str();

    match command {
        "keygen" => {
            println!("--- CREATE ENCRYPTED POST-QUANTUM KEYSTORE ---");
            let password = rpassword::prompt_password("Enter new wallet password: ")?;
            let confirm = rpassword::prompt_password("Confirm wallet password: ")?;

            if password != confirm {
                println!("Error: Passwords do not match!");
                return Ok(());
            }

            if password.len() < 6 {
                println!("Error: Password must be at least 6 characters.");
                return Ok(());
            }

            println!("Deriving ML-DSA-44 post-quantum keypair and Argon2id hash...");
            let (pk, sk) = ml_dsa_44::KG::try_keygen().expect("Failed to generate keypair");
            let pk_bytes: [u8; PUBLIC_KEY_LEN] = pk.into_bytes();
            let sk_bytes: [u8; SECRET_KEY_LEN] = sk.into_bytes();
            let address = *blake3::hash(&pk_bytes).as_bytes();

            let (ciphertext, salt, nonce) = encrypt_secret_key(&password, &sk_bytes)?;

            let keystore = EncryptedKeystore {
                address: hex::encode(address),
                public_key: hex::encode(pk_bytes),
                encrypted_secret_key: hex::encode(ciphertext),
                salt: hex::encode(salt),
                nonce: hex::encode(nonce),
            };

            save_keystore(WALLET_FILE, &keystore)?;
            println!("\nWallet successfully created and saved to '{}'!", WALLET_FILE);
            println!("Your Address: {}", keystore.address);
        }

        "address" => {
            let ks = load_keystore(WALLET_FILE)?;
            println!("Wallet Address: {}", ks.address);
        }

        "status" => {
            let port = args.get(2).map(|s| s.as_str()).unwrap_or("9000");
            let server_addr = format!("127.0.0.1:{}", port);
            let req = RpcRequest::GetChainStatus;

            match send_rpc_request(&server_addr, &req).await? {
                RpcResponse::ChainStatus { blocks_count, difficulty, tip_hash } => {
                    println!("=== NODE STATUS ===");
                    println!("Block Height:       {}", blocks_count);
                    println!("Mining Difficulty:  {} zero bytes", difficulty);
                    println!("Chain Tip Hash:     {}", hex::encode(tip_hash));
                }
                RpcResponse::Error(err) => println!("Node error: {}", err),
                _ => println!("Unexpected response from node."),
            }
        }

        "balance" => {
            let (target_addr_hex, port) = if args.len() >= 3 && args[2].len() == 64 {
                (args[2].clone(), args.get(3).map(|s| s.as_str()).unwrap_or("9000"))
            } else {
                let ks = load_keystore(WALLET_FILE)?;
                (ks.address, args.get(2).map(|s| s.as_str()).unwrap_or("9000"))
            };

            let server_addr = format!("127.0.0.1:{}", port);
            let address_bytes = match hex::decode(&target_addr_hex) {
                Ok(bytes) if bytes.len() == 32 => {
                    let mut arr = [0u8; 32];
                    arr.copy_from_slice(&bytes);
                    arr
                }
                _ => {
                    println!("Error: Invalid 32-byte address.");
                    return Ok(());
                }
            };

            let req = RpcRequest::GetBalance { address: address_bytes };
            match send_rpc_request(&server_addr, &req).await? {
                RpcResponse::Balance { address, balance } => {
                    println!("=== ADDRESS BALANCE ===");
                    println!("Address: {}", hex::encode(address));
                    println!("Balance: {} SUD", balance);
                }
                RpcResponse::Error(err) => println!("Node error: {}", err),
                _ => println!("Unexpected response from node."),
            }
        }

        "send" => {
            if args.len() < 5 {
                println!("Usage: cargo run --bin pqc_cli -- send <recipient_hex> <amount> <fee> [port]");
                return Ok(());
            }

            let recipient_raw = hex::decode(&args[2]).expect("Invalid recipient hex address");
            let amount: u64 = args[3].parse().expect("Amount must be a positive integer");
            let fee: u64 = args[4].parse().expect("Fee must be a positive integer");
            let port = args.get(5).map(|s| s.as_str()).unwrap_or("9000");

            if recipient_raw.len() != 32 {
                println!("Error: Recipient address must be 32 bytes (64 hex characters).");
                return Ok(());
            }

            let mut recipient_bytes = [0u8; 32];
            recipient_bytes.copy_from_slice(&recipient_raw);

            // 1. Load keystore and prompt for password
            let ks = load_keystore(WALLET_FILE)?;
            let password = rpassword::prompt_password("Enter wallet password: ")?;

            let salt_bytes = hex::decode(&ks.salt)?;
            let nonce_bytes = hex::decode(&ks.nonce)?;
            let ciphertext = hex::decode(&ks.encrypted_secret_key)?;

            let mut salt = [0u8; SALT_LEN];
            salt.copy_from_slice(&salt_bytes);

            let mut nonce = [0u8; NONCE_LEN];
            nonce.copy_from_slice(&nonce_bytes);

            let sk_vec = match decrypt_secret_key(&password, &ciphertext, &salt, &nonce) {
                Ok(bytes) => bytes,
                Err(err) => {
                    println!("{}", err);
                    return Ok(());
                }
            };

            let mut sk_bytes = [0u8; SECRET_KEY_LEN];
            sk_bytes.copy_from_slice(&sk_vec);

            let pk_vec = hex::decode(&ks.public_key)?;
            let mut pk_bytes = [0u8; PUBLIC_KEY_LEN];
            pk_bytes.copy_from_slice(&pk_vec);

            let sender_address = match hex::decode(&ks.address) {
                Ok(b) => {
                    let mut arr = [0u8; 32];
                    arr.copy_from_slice(&b);
                    arr
                }
                _ => return Ok(()),
            };

            let server_addr = format!("127.0.0.1:{}", port);

            // 2. Fetch spendable UTXOs from node via RPC
            let req = RpcRequest::GetUTXOs { address: sender_address };
            let utxos = match send_rpc_request(&server_addr, &req).await? {
                RpcResponse::UTXOs { utxos } => utxos,
                RpcResponse::Error(err) => {
                    println!("Node error: {}", err);
                    return Ok(());
                }
                _ => {
                    println!("Failed to retrieve UTXOs from node.");
                    return Ok(());
                }
            };

            let required = amount + fee;
            let mut accumulated = 0u64;
            let mut selected_inputs = Vec::new();

            for (outpoint, output) in utxos {
                selected_inputs.push((outpoint, output.amount));
                accumulated += output.amount;
                if accumulated >= required {
                    break;
                }
            }

            if accumulated < required {
                println!("Insufficient funds! Available: {} SUD, Required: {} SUD", accumulated, required);
                return Ok(());
            }

            let change = accumulated - required;
            let mut outputs = vec![TxOutput {
                recipient_address: recipient_bytes,
                amount,
            }];

            if change > 0 {
                outputs.push(TxOutput {
                    recipient_address: sender_address,
                    amount: change,
                });
            }

            let mut inputs = Vec::new();
            for (outpoint, _) in &selected_inputs {
                inputs.push(TxInput {
                    prev_tx_hash: outpoint.tx_hash,
                    output_index: outpoint.index,
                    signature: vec![],
                    public_key: vec![],
                });
            }

            let mut tx = Transaction { inputs, outputs };

            // 3. Sign inputs with unlocked ML-DSA-44 key
            sign_transaction(&mut tx, selected_inputs.len(), &sk_bytes, &pk_bytes);

            // 4. Submit transaction via RPC
            let submit_req = RpcRequest::SubmitTransaction { tx };
            match send_rpc_request(&server_addr, &submit_req).await? {
                RpcResponse::TransactionSubmitted { tx_hash } => {
                    println!("=== TRANSACTION BROADCAST SUCCESSFUL ===");
                    println!("Transaction Hash: {}", hex::encode(tx_hash));
                    println!("Sent:             {} SUD", amount);
                    println!("Fee:              {} SUD", fee);
                    println!("Change:           {} SUD back to sender", change);
                }
                RpcResponse::Error(err) => {
                    println!("Transaction rejected by node: {}", err);
                }
                _ => println!("Unexpected response from node."),
            }
        }
        _ => println!("Unknown command. Run without args to view usage."),
    }

    Ok(())
}