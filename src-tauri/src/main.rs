//! SUD Chain desktop wallet.
//!
//! The desktop app does not run a blockchain node. It talks to the node's local
//! HTTP API (default http://127.0.0.1:8080), like a wallet talks to bitcoind.
//! Wallet keys stay in %USERPROFILE%\.sud_chain\wallet.json, and transactions are
//! signed here before they are sent to the node.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use pqc_wallet::crypto::{self, KeyPair};
use pqc_wallet::keystore;
use pqc_wallet::transaction::{Transaction, TxInput, TxOutput};
use serde_json::{Value, json};
use tauri::State;

const DEFAULT_API_URL: &str = "http://127.0.0.1:8080";
const NODE_RPC_PORT: u16 = 9000;
const NODE_API_PORT: u16 = 8080;

struct AppState {
    /// Keys of the unlocked wallet, if any.
    wallet: Mutex<Option<KeyPair>>,
}

// ---------- paths and node connection ----------

fn app_dir() -> PathBuf {
    let base = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let dir = base.join(".sud_chain");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn wallet_path() -> String {
    app_dir().join("wallet.json").to_string_lossy().to_string()
}

/// Folder where the node keeps its chain, its node wallet and its API token.
fn node_dir() -> PathBuf {
    app_dir().join("node")
}

/// HTTP client with time limits. A node that closes or stops answering fails the call
/// after a few seconds instead of blocking the app.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_global(Some(Duration::from_secs(5)))
            .build();
        ureq::Agent::new_with_config(config)
    })
}

/// Settings file: node address and an optional API token for a node that is not on this PC.
fn config_path() -> PathBuf {
    app_dir().join("config.json")
}

fn load_config() -> Value {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or_else(|| json!({}))
}

fn api_url() -> String {
    load_config()["apiUrl"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .or_else(|| std::env::var("SUD_API_URL").ok())
        .unwrap_or_else(|| DEFAULT_API_URL.to_string())
}

fn api_token() -> Result<String, String> {
    let saved = load_config()["apiToken"].as_str().unwrap_or("").trim().to_string();
    if !saved.is_empty() {
        return Ok(saved);
    }
    std::fs::read_to_string(node_dir().join("api_token"))
        .map(|t| t.trim().to_string())
        .map_err(|_| "No API token. Start the local node, or enter the node's token in Settings.".to_string())
}

fn http_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(401) => "The node on port 8080 rejected the API token. Another node may be running. Stop all nodes and start the one for %USERPROFILE%\\.sud_chain\\node.".to_string(),
        ureq::Error::StatusCode(code) => format!("Node returned HTTP {}", code),
        other => format!("Cannot reach the node at {}: {}", api_url(), other),
    }
}

fn api_get(path: &str) -> Result<Value, String> {
    let url = format!("{}/api{}", api_url(), path);
    let mut resp = agent().get(&url).call().map_err(http_error)?;
    resp.body_mut()
        .read_json::<Value>()
        .map_err(|e| format!("Unexpected answer from the node: {}", e))
}

fn api_post(path: &str, body: Option<Value>) -> Result<Value, String> {
    let url = format!("{}/api{}", api_url(), path);
    let auth = format!("Bearer {}", api_token()?);
    let request = agent().post(&url).header("Authorization", auth.as_str());
    let mut resp = match body {
        Some(b) => request
            .header("Content-Type", "application/json")
            .send(b.to_string())
            .map_err(http_error)?,
        None => request.send_empty().map_err(http_error)?,
    };
    resp.body_mut()
        .read_json::<Value>()
        .map_err(|e| format!("Unexpected answer from the node: {}", e))
}

fn unlocked_keys(state: &State<AppState>) -> Result<KeyPair, String> {
    state
        .wallet
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Unlock your wallet first.".to_string())
}

fn address_hex(keys: &KeyPair) -> String {
    hex::encode(crypto::derive_address(&keys.public_key))
}

// ---------- wallet commands ----------

#[tauri::command]
fn check_wallet_exists() -> bool {
    Path::new(&wallet_path()).exists()
}

#[tauri::command]
fn create_wallet(password: String) -> Result<(), String> {
    if check_wallet_exists() {
        return Err("A wallet already exists.".to_string());
    }
    let keys = crypto::generate_keypair();
    keystore::save_keypair(&wallet_path(), &password, &keys)
}

#[tauri::command]
async fn unlock_wallet(password: String, state: State<'_, AppState>) -> Result<String, String> {
    let keys = keystore::open_keypair(&wallet_path(), &password)?;
    let addr = address_hex(&keys);
    *state.wallet.lock().unwrap() = Some(keys);
    // Send mining rewards to this wallet. The node may not be running yet, so this is optional.
    let _ = api_post("/mining/reward", Some(json!({ "address": addr })));
    Ok(addr)
}

#[tauri::command]
async fn get_wallet_transactions(state: State<'_, AppState>) -> Result<Value, String> {
    let me = address_hex(&unlocked_keys(&state)?);
    let answer = api_get(&format!("/address/{}", me))?;
    let mut rows = Vec::new();
    for tx in answer["txs"].as_array().cloned().unwrap_or_default() {
        let coinbase = tx["coinbase"].as_bool().unwrap_or(false);
        let outgoing = tx["inputs"]
            .as_array()
            .map(|ins| ins.iter().any(|i| i["from"].as_str() == Some(me.as_str())))
            .unwrap_or(false);
        let (kind, amount) = if coinbase {
            ("Coinbase Reward", tx["received"].as_u64().unwrap_or(0))
        } else if outgoing {
            // Amount sent to other addresses (change back to us is not counted).
            let sent: u64 = tx["outputs"]
                .as_array()
                .map(|outs| {
                    outs.iter()
                        .filter(|o| o["to"].as_str() != Some(me.as_str()))
                        .filter_map(|o| o["amount"].as_u64())
                        .sum()
                })
                .unwrap_or(0);
            ("Outgoing", sent)
        } else {
            ("Incoming", tx["received"].as_u64().unwrap_or(0))
        };
        rows.push(json!({
            "type": kind,
            "block_height": tx["block"],
            "tx_hash": tx["hash"],
            "amount": amount,
        }));
    }
    Ok(Value::Array(rows))
}

#[tauri::command]
async fn send_transaction(to: String, amount: u64, fee: u64, state: State<'_, AppState>) -> Result<String, String> {
    let keys = unlocked_keys(&state)?;
    let me = address_hex(&keys);

    let recipient: [u8; 32] = hex::decode(&to)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| "Recipient must be a 64-character hex address.".to_string())?;
    if amount == 0 {
        return Err("Amount must be greater than zero.".to_string());
    }
    let target = amount
        .checked_add(fee)
        .ok_or_else(|| "Amount plus fee is too large.".to_string())?;

    // Pick spendable coins from the node until they cover amount + fee.
    let utxos = api_get(&format!("/utxos/{}", me))?;
    let mut inputs = Vec::new();
    let mut total = 0u64;
    for u in utxos.as_array().cloned().unwrap_or_default() {
        if total >= target {
            break;
        }
        if !u["spendable"].as_bool().unwrap_or(false) {
            continue;
        }
        let prev: [u8; 32] = hex::decode(u["txHash"].as_str().unwrap_or(""))
            .ok()
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .ok_or_else(|| "Node sent an invalid coin reference.".to_string())?;
        let index = u["index"].as_u64().unwrap_or(0) as u32;
        total += u["amount"].as_u64().unwrap_or(0);
        inputs.push(TxInput { prev_tx_hash: prev, output_index: index, signature: vec![], public_key: vec![] });
    }
    if total < target {
        return Err(format!("Not enough spendable SUD: need {} including fee, have {}.", target, total));
    }

    let mut outputs = vec![TxOutput { recipient_address: recipient, amount }];
    let change = total - target;
    if change > 0 {
        outputs.push(TxOutput { recipient_address: crypto::derive_address(&keys.public_key), amount: change });
    }

    // Sign every input locally. The secret key never leaves this app.
    let mut tx = Transaction { inputs, outputs, payload: Vec::new() };
    for i in 0..tx.inputs.len() {
        tx.sign_input(i, &keys.secret_key, &keys.public_key);
    }
    let bytes = bincode::serialize(&tx).map_err(|e| e.to_string())?;
    let answer = api_post("/tx", Some(json!({ "tx": hex::encode(bytes) })))?;
    Ok(answer["txHash"].as_str().unwrap_or_default().to_string())
}

// ---------- node commands ----------

#[tauri::command]
async fn get_node_status(state: State<'_, AppState>) -> Result<Value, String> {
    let s = api_get("/status")?;
    let mut out = json!({
        "height": s["height"],
        "difficulty": s["difficulty"],
        "is_mining": s["isMining"],
        "peer_count": s["peerCount"],
        "mempool_count": s["mempoolCount"],
        "tip_hash": s["tipHash"],
        "p2p_address": api_url(),
        "nonces": s["nonces"],
        "blocks_found": s["blocksFound"],
        "maturing_outputs": [],
    });
    let keys = state.wallet.lock().unwrap().clone();
    match keys {
        Some(k) => {
            let addr = address_hex(&k);
            let bal = api_get(&format!("/address/{}", addr))?;
            out["locked"] = json!(false);
            out["address"] = json!(addr);
            out["spendable"] = bal["spendable"].clone();
            out["maturing"] = bal["maturing"].clone();
        }
        None => {
            out["locked"] = json!(true);
            out["address"] = json!("");
            out["spendable"] = json!(0);
            out["maturing"] = json!(0);
        }
    }
    Ok(out)
}

#[tauri::command]
async fn toggle_mining(state: State<'_, AppState>) -> Result<bool, String> {
    let keys = unlocked_keys(&state)?;
    let running = api_get("/status")?["isMining"].as_bool().unwrap_or(false);
    if running {
        api_post("/mining/stop", None)?;
    } else {
        // Make sure the rewards go to this wallet before mining starts.
        api_post("/mining/reward", Some(json!({ "address": address_hex(&keys) })))?;
        api_post("/mining/start", None)?;
    }
    Ok(!running)
}

#[tauri::command]
async fn dial_peer(peer_addr: String) -> Result<String, String> {
    api_post("/peers", Some(json!({ "addr": peer_addr })))?;
    Ok("Connection request sent.".to_string())
}

#[tauri::command]
fn get_settings() -> Value {
    let cfg = load_config();
    json!({
        "apiUrl": api_url(),
        "tokenSaved": !cfg["apiToken"].as_str().unwrap_or("").is_empty(),
    })
}

#[tauri::command]
fn save_settings(api_url: String, api_token: String) -> Result<(), String> {
    let url = api_url.trim().trim_end_matches('/').to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Node address must start with http:// or https://".to_string());
    }
    let mut cfg = load_config();
    cfg["apiUrl"] = json!(url);
    let token = api_token.trim();
    if !token.is_empty() {
        cfg["apiToken"] = json!(token); // empty means: keep the saved token
    }
    let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    std::fs::write(config_path(), text).map_err(|e| e.to_string())
}

const RECORD_FEE: u64 = 5;

/// Stores a file's SHA-256 and a label on the chain. The file itself never leaves this PC.
#[tauri::command]
async fn create_record(file_hash: String, label: String, state: State<'_, AppState>) -> Result<String, String> {
    let keys = unlocked_keys(&state)?;
    let me = address_hex(&keys);
    let hash: [u8; 32] = hex::decode(&file_hash)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| "File hash must be 64 hex characters.".to_string())?;
    let payload = pqc_wallet::record::record_payload(&hash, label.trim())?;

    let utxos = api_get(&format!("/utxos/{}", me))?;
    let mut inputs = Vec::new();
    let mut total = 0u64;
    for u in utxos.as_array().cloned().unwrap_or_default() {
        if total > RECORD_FEE {
            break;
        }
        if !u["spendable"].as_bool().unwrap_or(false) {
            continue;
        }
        let prev: [u8; 32] = hex::decode(u["txHash"].as_str().unwrap_or(""))
            .ok()
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .ok_or_else(|| "Node sent an invalid coin reference.".to_string())?;
        total += u["amount"].as_u64().unwrap_or(0);
        inputs.push(TxInput {
            prev_tx_hash: prev,
            output_index: u["index"].as_u64().unwrap_or(0) as u32,
            signature: vec![],
            public_key: vec![],
        });
    }
    if total <= RECORD_FEE {
        return Err(format!("Not enough spendable SUD: a record costs {} SUD in fees.", RECORD_FEE));
    }

    // Everything except the fee goes back to this wallet.
    let outputs = vec![TxOutput {
        recipient_address: crypto::derive_address(&keys.public_key),
        amount: total - RECORD_FEE,
    }];
    let mut tx = Transaction { inputs, outputs, payload };
    for i in 0..tx.inputs.len() {
        tx.sign_input(i, &keys.secret_key, &keys.public_key);
    }
    let bytes = bincode::serialize(&tx).map_err(|e| e.to_string())?;
    let answer = api_post("/tx", Some(json!({ "tx": hex::encode(bytes) })))?;
    Ok(answer["txHash"].as_str().unwrap_or_default().to_string())
}

/// Starts the node in its own console window, where it asks for its password.
#[tauri::command]
fn start_node() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().unwrap_or(Path::new("."));
    let node = ["pqc_wallet.exe", "pqc_wallet"]
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.exists())
        .ok_or_else(|| "Node program not found next to the app. Build it with: cargo build -p sud-node --release".to_string())?;

    std::fs::create_dir_all(node_dir()).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(&node);
    cmd.arg(node_dir())
        .arg(NODE_RPC_PORT.to_string())
        .arg(NODE_API_PORT.to_string());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_CONSOLE: the node gets its own window for its password prompt.
        cmd.creation_flags(0x0000_0010);
    }
    cmd.spawn().map_err(|e| format!("Could not start the node: {}", e))?;
    Ok("Node started in its own window. Enter the node password there.".to_string())
}

// ---------- app entry ----------

fn main() {
    tauri::Builder::default()
        .manage(AppState { wallet: Mutex::new(None) })
        .setup(|app| {
            // Use the SUD logo for the main window's title bar and taskbar.
            use tauri::Manager;
            if let Some(window) = app.get_webview_window("main") {
                window.set_icon(tauri::include_image!("icons/icon.png"))?;
            }

            // Closing the window hides it instead of quitting, so the node keeps
            // syncing and mining in the background.
            if let Some(window) = app.get_webview_window("main") {
                let hide_target = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = hide_target.hide();
                    }
                });
            }

            // System tray: left-click toggles the window, the menu has Show and Quit.
            let show_item = tauri::menu::MenuItem::with_id(app, "show", "Show SUD Chain", true, None::<&str>)?;
            let quit_item = tauri::menu::MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let tray_menu = tauri::menu::Menu::with_items(app, &[&show_item, &quit_item])?;
            let tray_icon = tauri::include_image!("icons/icon.png");

            tauri::tray::TrayIconBuilder::with_id("sud-tray")
                .icon(tray_icon)
                .tooltip("SUD Chain (node running)")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            if w.is_visible().unwrap_or(false) {
                                let _ = w.hide();
                            } else {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })

        .invoke_handler(tauri::generate_handler![
            check_wallet_exists,
            create_wallet,
            unlock_wallet,
            get_wallet_transactions,
            send_transaction,
            get_node_status,
            toggle_mining,
            dial_peer,
            start_node,
            get_settings,
            create_record,
            save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SUD Chain");
}
