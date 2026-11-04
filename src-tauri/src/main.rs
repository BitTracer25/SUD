#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tauri::State;
use serde_json::json;
use futures::StreamExt;

use libp2p::gossipsub::Event as GossipEvent;
use libp2p::mdns::Event as MdnsEvent;
use libp2p::request_response::{Event as ReqRespEvent, Message as ReqRespMessage};
use libp2p::swarm::SwarmEvent;

use pqc_wallet::blockchain::Blockchain;
use pqc_wallet::mempool::Mempool;
use pqc_wallet::miner::MinerController;
use pqc_wallet::transaction::{Transaction, TxInput, TxOutput};
use pqc_wallet::crypto::{PUBLIC_KEY_LEN, SECRET_KEY_LEN};
use pqc_wallet::block::Block;
use pqc_wallet::ledger::COINBASE_MATURITY;
use pqc_wallet::network::{AppEvent, NetworkMessage, P2PNode, SyncResponse};

fn get_app_dir() -> std::path::PathBuf {
    let mut path = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    path.push(".sud_chain");
    std::fs::create_dir_all(&path).unwrap();
    path
}

enum P2PCommand {
    Dial(String),
    BroadcastTx(Transaction),
}

struct AppState {
    chain: Arc<Mutex<Blockchain>>,
    mempool: Arc<Mutex<Mempool>>,
    miner_ctrl: MinerController,
    node_address: Mutex<Option<String>>,
    public_key: Mutex<Option<Vec<u8>>>,
    secret_key: Mutex<Option<Vec<u8>>>,
    block_tx: tokio::sync::mpsc::UnboundedSender<Block>,
    p2p_tx: tokio::sync::mpsc::UnboundedSender<P2PCommand>,
    p2p_listen_addr: Arc<Mutex<String>>,
    peer_count: Arc<AtomicUsize>,
    worker_started: AtomicBool,
    miner_address: Arc<Mutex<[u8; 32]>>,
}

#[tauri::command]
fn check_wallet_exists() -> bool {
    get_app_dir().join("wallet.json").exists()
}

#[tauri::command]
fn create_wallet(password: String) -> Result<String, String> {
    let app_dir = get_app_dir();
    let wallet_path = app_dir.join("wallet.json");

    if wallet_path.exists() {
        return Err("Wallet already exists!".to_string());
    }

    let keypair = pqc_wallet::crypto::generate_keypair();
    let address = hex::encode(pqc_wallet::crypto::derive_address(&keypair.public_key));
    let (ciphertext, salt, nonce) = pqc_wallet::keystore::encrypt_secret_key(&password, &keypair.secret_key)?;

    let ks = pqc_wallet::keystore::EncryptedKeystore {
        address: address.clone(),
        public_key: hex::encode(keypair.public_key),
        encrypted_secret_key: hex::encode(ciphertext),
        salt: hex::encode(salt),
        nonce: hex::encode(nonce),
    };

    pqc_wallet::keystore::save_keystore(wallet_path.to_str().unwrap(), &ks)?;
    Ok(address)
}

#[tauri::command]
fn unlock_wallet(password: String, state: State<AppState>) -> Result<String, String> {
    let wallet_path = get_app_dir().join("wallet.json");
    let wallet_path = wallet_path
        .to_str()
        .ok_or_else(|| "Wallet path is not valid UTF-8".to_string())?
        .to_string();
    let ks = pqc_wallet::keystore::load_keystore(&wallet_path)?;

    // Decode everything from the keystore up front so a damaged file is reported
    // as an error instead of panicking the app.
    let corrupt = |what: &str| format!("Wallet file is damaged ({}). Restore it from a backup.", what);
    let salt: [u8; 16] = hex::decode(&ks.salt)
        .map_err(|_| corrupt("salt"))?
        .try_into()
        .map_err(|_| corrupt("salt length"))?;
    let nonce: [u8; 12] = hex::decode(&ks.nonce)
        .map_err(|_| corrupt("nonce"))?
        .try_into()
        .map_err(|_| corrupt("nonce length"))?;
    let ciphertext = hex::decode(&ks.encrypted_secret_key).map_err(|_| corrupt("secret key"))?;
    let public_key = hex::decode(&ks.public_key).map_err(|_| corrupt("public key"))?;
    let addr_bytes: [u8; 32] = hex::decode(&ks.address)
        .map_err(|_| corrupt("address"))?
        .try_into()
        .map_err(|_| corrupt("address length"))?;

    let secret = pqc_wallet::keystore::decrypt_secret_key(&password, &ciphertext, &salt, &nonce)
        .map_err(|_| "Invalid password".to_string())?;

    *state.secret_key.lock().unwrap() = Some(secret);
    *state.public_key.lock().unwrap() = Some(public_key);
    *state.node_address.lock().unwrap() = Some(ks.address.clone());

    // Point the miner at the unlocked wallet. If a worker is already running,
    // interrupting the current candidate makes the new address take effect right away.
    *state.miner_address.lock().unwrap() = addr_bytes;
    state.miner_ctrl.interrupt();

    // Start the single worker on the first unlock. Later unlocks only change the address.
    if !state.worker_started.swap(true, Ordering::SeqCst) {
        let chain = Arc::clone(&state.chain);
        let mempool = Arc::clone(&state.mempool);
        let miner_address = Arc::clone(&state.miner_address);
        let enabled = Arc::clone(&state.miner_ctrl.enabled);
        let cancel_token = Arc::clone(&state.miner_ctrl.cancel_token);
        let nonces_computed = Arc::clone(&state.miner_ctrl.nonces_computed);
        let blocks_found = Arc::clone(&state.miner_ctrl.blocks_found);
        let block_tx = state.block_tx.clone();

        tauri::async_runtime::spawn(async move {
            pqc_wallet::miner::spawn_miner_worker(
                chain, mempool, miner_address, enabled, cancel_token, nonces_computed, blocks_found, block_tx
            );
        });
    }

    Ok(ks.address)
}

#[tauri::command]
fn get_node_status(state: State<AppState>) -> serde_json::Value {
    let c = state.chain.lock().unwrap();
    let mp = state.mempool.lock().unwrap();
    let current_height = c.chain.len() as u64;

    let address_opt = state.node_address.lock().unwrap().clone();
    let node_address = match address_opt {
        Some(addr) => addr,
        None => return json!({
            "locked": true,
            "height": current_height,
            "difficulty": c.difficulty,
            "is_mining": false
        })
    };

    let mut spendable = 0u64;
    let mut maturing = 0u64;
    let mut maturing_outputs = Vec::new();

    if let Ok(addr_bytes) = hex::decode(&node_address) {
        if addr_bytes.len() == 32 {
            for (_op, u) in &c.ledger.utxo_pool {
                if u.output.recipient_address == addr_bytes.as_slice() {
                    let is_mature = pqc_wallet::ledger::is_spendable(u, current_height);
                    let confs = current_height.saturating_sub(u.mined_height);
                    if is_mature {
                        spendable += u.output.amount;
                    } else {
                        maturing += u.output.amount;
                        maturing_outputs.push(json!({
                            "amount": u.output.amount,
                            "confirmations": confs,
                            "required": COINBASE_MATURITY
                        }));
                    }
                }
            }
        }
    }

    json!({
        "locked": false,
        "height": current_height,
        "difficulty": c.difficulty,
        "tip_hash": hex::encode(c.get_latest_block_hash()),
        "mempool_count": mp.len(),
        "address": node_address,
        "spendable": spendable,
        "maturing": maturing,
        "maturing_outputs": maturing_outputs,
        "is_mining": state.miner_ctrl.is_running(),
        "nonces": state.miner_ctrl.nonces_computed.load(Ordering::Relaxed),
        "blocks_found": state.miner_ctrl.blocks_found.load(Ordering::Relaxed),
        "peer_count": state.peer_count.load(Ordering::Relaxed),
        "p2p_address": state.p2p_listen_addr.lock().unwrap().clone()
    })
}

#[tauri::command]
fn toggle_mining(state: State<AppState>) -> bool {
    let addr_guard = state.node_address.lock().unwrap();
    if addr_guard.is_none() {
        println!("[MINER ERROR] Refused to start: node_address is NONE (wallet is locked)!");
        return false;
    }
    drop(addr_guard);

    if state.miner_ctrl.is_running() {
        println!("[MINER] Stopping background miner...");
        state.miner_ctrl.stop();
        false
    } else {
        println!("[MINER] Starting background miner...");
        state.miner_ctrl.start();
        true
    }
}

#[tauri::command]
fn send_transaction(to: String, amount: u64, fee: u64, state: State<AppState>) -> Result<String, String> {
    let node_address = state.node_address.lock().unwrap().clone().ok_or("Wallet is locked")?;
    let public_key = state.public_key.lock().unwrap().clone().ok_or("Wallet is locked")?;
    let secret_key = state.secret_key.lock().unwrap().clone().ok_or("Wallet is locked")?;

    let to_bytes = hex::decode(&to).map_err(|_| "Invalid recipient hex".to_string())?;
    let to_array: [u8; 32] = to_bytes.try_into().map_err(|_| "Recipient address must be 32 bytes".to_string())?;
    let self_bytes = hex::decode(&node_address).map_err(|_| "Invalid node address".to_string())?;
    let self_array: [u8; 32] = self_bytes.try_into().map_err(|_| "Node address must be 32 bytes".to_string())?;

    let c = state.chain.lock().unwrap();
    let current_height = c.chain.len() as u64;
    if amount == 0 {
        return Err("Amount must be greater than zero".to_string());
    }
    let target = amount
        .checked_add(fee)
        .ok_or_else(|| "Amount plus fee is too large".to_string())?;
    let mut selected_utxos = Vec::new();
    let mut total_input = 0u64;

    for (op, u) in &c.ledger.utxo_pool {
        if u.output.recipient_address == self_array {
            let is_mature = pqc_wallet::ledger::is_spendable(u, current_height);
            if is_mature {
                selected_utxos.push((op.clone(), u.output.amount));
                total_input += u.output.amount;
                if total_input >= target { break; }
            }
        }
    }

    if total_input < target {
        return Err(format!("Insufficient spendable balance. Have {} SUD, need {} SUD.", total_input, target));
    }

    let mut inputs = Vec::new();
    for (op, _) in selected_utxos {
        inputs.push(TxInput { prev_tx_hash: op.tx_hash, output_index: op.index, signature: Vec::new(), public_key: Vec::new() });
    }

    let mut outputs = vec![TxOutput { recipient_address: to_array, amount }];
    let change = total_input - target;
    if change > 0 {
        outputs.push(TxOutput { recipient_address: self_array, amount: change });
    }

    let mut tx = Transaction { inputs, outputs };
    let sk_array: [u8; SECRET_KEY_LEN] = secret_key.try_into().map_err(|_| "Secret key error".to_string())?;
    let pk_array: [u8; PUBLIC_KEY_LEN] = public_key.try_into().map_err(|_| "Public key error".to_string())?;

    for i in 0..tx.inputs.len() { tx.sign_input(i, &sk_array, &pk_array); }

    let mut mp = state.mempool.lock().unwrap();
    if let Err(e) = mp.add_transaction(tx.clone(), &c.ledger, current_height) {
        return Err(format!("Mempool rejected transaction: {}", e));
    }

    let _ = state.p2p_tx.send(P2PCommand::BroadcastTx(tx.clone()));

    Ok(hex::encode(tx.calculate_hash()))
}

#[tauri::command]
fn get_chain_explorer(state: State<AppState>) -> serde_json::Value {
    let c = state.chain.lock().unwrap();
    let mut blocks = Vec::new();
    for (i, block) in c.chain.iter().rev().take(50).enumerate() {
        let height = c.chain.len().saturating_sub(1).saturating_sub(i);
        blocks.push(json!({
            "height": height,
            "hash": hex::encode(block.header.calculate_hash()),
            "tx_count": block.transactions.len(),
            "difficulty": block.header.difficulty,
            "timestamp": block.header.timestamp
        }));
    }
    json!(blocks)
}

#[tauri::command]
fn dial_peer(peer_addr: String, state: State<AppState>) -> Result<(), String> {
    state.p2p_tx.send(P2PCommand::Dial(peer_addr)).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_wallet_transactions(state: State<AppState>) -> serde_json::Value {
    let node_address = match state.node_address.lock().unwrap().clone() {
        Some(addr) => addr,
        None => return json!([]),
    };

    let self_bytes = match hex::decode(&node_address) {
        Ok(bytes) if bytes.len() == 32 => {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&bytes);
            arr
        }
        _ => return json!([]),
    };

    let c = state.chain.lock().unwrap();
    let mut tx_history = Vec::new();

    for (block_idx, block) in c.chain.iter().enumerate() {
        for (tx_idx, tx) in block.transactions.iter().enumerate() {
            let tx_hash = hex::encode(tx.calculate_hash());
            let is_coinbase = tx_idx == 0;

            let mut is_sender = false;
            let mut is_recipient = false;
            let mut total_amount = 0u64;

            for out in &tx.outputs {
                if out.recipient_address == self_bytes {
                    is_recipient = true;
                    total_amount = out.amount;
                }
            }

            if !is_coinbase {
                for input in &tx.inputs {
                    if let Some(utxo) = c.ledger.utxo_pool.get(&pqc_wallet::transaction::OutPoint {
                        tx_hash: input.prev_tx_hash,
                        index: input.output_index,
                    }) {
                        if utxo.output.recipient_address == self_bytes {
                            is_sender = true;
                        }
                    }
                }
            }

            if is_sender || is_recipient {
                tx_history.push(json!({
                    "tx_hash": tx_hash,
                    "block_height": block_idx,
                    "type": if is_coinbase { "Coinbase Reward" } else if is_sender && is_recipient { "Self Transfer" } else if is_sender { "Outgoing" } else { "Incoming" },
                    "amount": total_amount,
                    "timestamp": block.header.timestamp
                }));
            }
        }
    }

    tx_history.reverse();
    json!(tx_history)
}

#[tauri::command]
fn get_block_details(height: usize, state: State<AppState>) -> Result<serde_json::Value, String> {
    let c = state.chain.lock().unwrap();
    if height >= c.chain.len() {
        return Err("Block not found".to_string());
    }

    let block = &c.chain[height];
    let block_hash = hex::encode(block.header.calculate_hash());

    let mut txs = Vec::new();
    for (tx_idx, tx) in block.transactions.iter().enumerate() {
        let is_coinbase = tx_idx == 0;
        let tx_hash = hex::encode(tx.calculate_hash());

        let mut inputs = Vec::new();
        for input in &tx.inputs {
            inputs.push(json!({
                "prev_tx_hash": hex::encode(input.prev_tx_hash),
                "output_index": input.output_index,
                "public_key": hex::encode(&input.public_key),
                "signature": hex::encode(&input.signature)
            }));
        }

        let mut outputs = Vec::new();
        for out in &tx.outputs {
            outputs.push(json!({
                "recipient": hex::encode(out.recipient_address),
                "amount": out.amount
            }));
        }

        txs.push(json!({
            "tx_hash": tx_hash,
            "is_coinbase": is_coinbase,
            "inputs": inputs,
            "outputs": outputs
        }));
    }

    Ok(json!({
        "height": height,
        "hash": block_hash,
        "merkle_root": hex::encode(block.header.merkle_root),
        "nonce": block.header.nonce,
        "difficulty": block.header.difficulty,
        "timestamp": block.header.timestamp,
        "transactions": txs
    }))
}

fn main() {
    let app_dir = get_app_dir();
    let db_path = app_dir.join("blockchain_data").to_str().unwrap().to_string();

    let difficulty = 2;
    let chain = Arc::new(Mutex::new(Blockchain::new(difficulty, Vec::new(), &db_path)));
    let mempool = Arc::new(Mutex::new(Mempool::new()));

    let (miner_ctrl, _, _, _, _) = MinerController::new();
    let (block_tx, mut block_rx) = tokio::sync::mpsc::unbounded_channel();
    let (p2p_tx, mut p2p_rx) = tokio::sync::mpsc::unbounded_channel::<P2PCommand>();

    let p2p_listen_addr = Arc::new(Mutex::new("Starting P2P...".to_string()));
    let peer_count = Arc::new(AtomicUsize::new(0));

    let app_state = AppState {
        chain: Arc::clone(&chain),
        mempool: Arc::clone(&mempool),
        miner_ctrl,
        node_address: Mutex::new(None),
        public_key: Mutex::new(None),
        secret_key: Mutex::new(None),
        block_tx,
        p2p_tx,
        p2p_listen_addr: Arc::clone(&p2p_listen_addr),
        peer_count: Arc::clone(&peer_count),
        worker_started: AtomicBool::new(false),
        miner_address: Arc::new(Mutex::new([0u8; 32])),
    };

    let setup_cancel = Arc::clone(&app_state.miner_ctrl.cancel_token);
    let setup_chain = Arc::clone(&chain);
    let setup_mempool = Arc::clone(&mempool);
    let setup_p2p_addr = Arc::clone(&p2p_listen_addr);
    let setup_peer_count = Arc::clone(&peer_count);

    tauri::Builder::default()
        .setup(move |app| {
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

            tauri::async_runtime::spawn(async move {
                let mut p2p = match P2PNode::new().await {
                    Ok(node) => node,
                    Err(e) => { println!("P2P Init Error: {}", e); return; }
                };
                let mut synced_peers = std::collections::HashSet::new();

                loop {
                    tokio::select! {
                        Some(block) = block_rx.recv() => {
                            let mut c = setup_chain.lock().unwrap();
                            let mut mp = setup_mempool.lock().unwrap();

                            if block.header.prev_block_hash != c.get_latest_block_hash() {
                                println!("[MINER] Discarded stale block mined on an old tip");
                                continue;
                            }

                            let block_height = c.chain.len() as u64;

                            for tx in block.transactions.iter().skip(1) {
                                let tx_hash = tx.calculate_hash();
                                mp.remove_transaction(&tx_hash);
                                let _ = c.ledger.process_transaction(tx, block_height);
                            }
                            if !block.transactions.is_empty() {
                                let cb_tx = &block.transactions[0];
                                let cb_hash = cb_tx.calculate_hash();
                                for (out_idx, out) in cb_tx.outputs.iter().enumerate() {
                                    c.ledger.create_coinbase_output(cb_hash, out_idx as u32, out.clone(), block_height);
                                }
                            }
                            let _ = c.store.write_block(&block);

                            let _ = p2p.broadcast_block(&block);
                            c.chain.push(block);
                            setup_cancel.fetch_add(1, Ordering::SeqCst);

                            println!("[P2P] Block #{} gossiped to network!", block_height);
                        },

                        Some(cmd) = p2p_rx.recv() => {
                            match cmd {
                                P2PCommand::Dial(addr_str) => {
                                    if let Ok(addr) = addr_str.parse::<libp2p::Multiaddr>() {
                                        let _ = p2p.swarm.dial(addr);
                                    }
                                },
                                P2PCommand::BroadcastTx(tx) => {
                                    let _ = p2p.broadcast_transaction(&tx);
                                }
                            }
                        },

                        event = p2p.swarm.select_next_some() => {
                            match event {
                                SwarmEvent::NewListenAddr { address, .. } => {
                                    *setup_p2p_addr.lock().unwrap() = address.to_string();
                                }
                                SwarmEvent::ConnectionEstablished { peer_id, .. } => {
                                    if !synced_peers.contains(&peer_id) {
                                        synced_peers.insert(peer_id);
                                        setup_peer_count.store(synced_peers.len(), Ordering::Relaxed);

                                        let current_len = setup_chain.lock().unwrap().chain.len();
                                        p2p.send_sync_request(&peer_id, current_len);
                                        println!("[IBD] Sent request-response sync request to {} starting at index {}", peer_id, current_len);
                                    }
                                }
                                SwarmEvent::ConnectionClosed { peer_id, .. } => {
                                    synced_peers.remove(&peer_id);
                                    setup_peer_count.store(synced_peers.len(), Ordering::Relaxed);
                                }
                                SwarmEvent::Behaviour(AppEvent::Mdns(MdnsEvent::Discovered(list))) => {
                                    for (peer_id, addr) in list {
                                        p2p.swarm.behaviour_mut().gossipsub.add_explicit_peer(&peer_id);
                                        let _ = p2p.swarm.dial(addr);
                                    }
                                }
                                SwarmEvent::Behaviour(AppEvent::RequestResponse(ReqRespEvent::Message { message, .. })) => {
                                    match message {
                                        ReqRespMessage::Request { request, channel, .. } => {
                                            let c = setup_chain.lock().unwrap();
                                            let blocks = c.get_blocks_from(request.from_block_index);
                                            println!("[IBD] Peer requested blocks from index {}. Serving {} blocks...", request.from_block_index, blocks.len());
                                            let response = SyncResponse { blocks };
                                            let _ = p2p.swarm.behaviour_mut().req_resp.send_response(channel, response);
                                        }
                                        ReqRespMessage::Response { response, .. } => {
                                            println!("[IBD] Received response with {} blocks from peer!", response.blocks.len());
                                            if !response.blocks.is_empty() {
                                                let mut c = setup_chain.lock().unwrap();
                                                let mut mp = setup_mempool.lock().unwrap();
                                                let current_tip = c.get_latest_block_hash();

                                                if response.blocks[0].header.prev_block_hash == current_tip {
                                                    for block in response.blocks {
                                                        if block.verify_pow() && block.header.prev_block_hash == c.get_latest_block_hash() {
                                                            let block_height = c.chain.len() as u64;
                                                            for tx in block.transactions.iter().skip(1) {
                                                                mp.remove_transaction(&tx.calculate_hash());
                                                                let _ = c.ledger.process_transaction(tx, block_height);
                                                            }
                                                            if !block.transactions.is_empty() {
                                                                let cb_tx = &block.transactions[0];
                                                                let cb_hash = cb_tx.calculate_hash();
                                                                for (out_idx, out) in cb_tx.outputs.iter().enumerate() {
                                                                    c.ledger.create_coinbase_output(cb_hash, out_idx as u32, out.clone(), block_height);
                                                                }
                                                            }
                                                            let _ = c.store.write_block(&block);
                                                            c.chain.push(block);
                                                            setup_cancel.fetch_add(1, Ordering::SeqCst);
                                                            println!("[IBD] Synced Historical Block #{}!", block_height);
                                                        }
                                                    }
                                                } else {
                                                    if response.blocks[0].header.prev_block_hash != [0u8; 32] && c.find_common_ancestor(&response.blocks).is_none() {
                                                        println!("[IBD] Fork detected (unlinked blocks)! Requesting peer chain from Genesis...");
                                                        // Fix: get target peer and let the iterator borrow drop immediately
                                                        let target_peer = p2p.swarm.connected_peers().next().copied();
                                                        if let Some(peer_id) = target_peer {
                                                            p2p.send_sync_request(&peer_id, 0);
                                                        }
                                                    } else {
                                                        match c.try_reorganize(response.blocks) {
                                                            Ok(orphaned) => {
                                                                setup_cancel.fetch_add(1, Ordering::SeqCst);
                                                                let height = c.chain.len() as u64;
                                                                for tx in orphaned {
                                                                    let _ = mp.add_transaction(tx, &c.ledger, height);
                                                                }
                                                                println!("[REORG] Successfully reorganized to peer's longer chain!");
                                                            }
                                                            Err(e) => println!("[REORG] Reorganization check rejected: {}", e),
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                SwarmEvent::Behaviour(AppEvent::Gossipsub(GossipEvent::Message { message, .. })) => {
                                    match bincode::deserialize::<NetworkMessage>(&message.data) {
                                        Ok(NetworkMessage::NewTransaction(tx)) => {
                                            let c = setup_chain.lock().unwrap();
                                            let mut mp = setup_mempool.lock().unwrap();
                                            let _ = mp.add_transaction(tx, &c.ledger, c.chain.len() as u64);
                                        },
                                        Ok(NetworkMessage::NewBlock(block)) => {
                                            let mut c = setup_chain.lock().unwrap();
                                            let mut mp = setup_mempool.lock().unwrap();

                                            if block.header.prev_block_hash == c.get_latest_block_hash() && block.verify_pow() {
                                                let block_height = c.chain.len() as u64;
                                                for tx in block.transactions.iter().skip(1) {
                                                    mp.remove_transaction(&tx.calculate_hash());
                                                    let _ = c.ledger.process_transaction(tx, block_height);
                                                }
                                                if !block.transactions.is_empty() {
                                                    let cb_tx = &block.transactions[0];
                                                    let cb_hash = cb_tx.calculate_hash();
                                                    for (out_idx, out) in cb_tx.outputs.iter().enumerate() {
                                                        c.ledger.create_coinbase_output(cb_hash, out_idx as u32, out.clone(), block_height);
                                                    }
                                                }
                                                let _ = c.store.write_block(&block);
                                                c.chain.push(block);
                                                setup_cancel.fetch_add(1, Ordering::SeqCst);
                                                println!("[P2P] Appended New Network Block #{}", block_height);
                                            } else if block.verify_pow() {
                                                println!("[P2P] Fork detected via Gossipsub! Requesting full chain sync from peer...");
                                                if let Some(source_peer) = message.source {
                                                    p2p.send_sync_request(&source_peer, 0);
                                                }
                                            }
                                        },
                                        _ => {}
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            });
            Ok(())
        })
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_node_status,
            toggle_mining,
            send_transaction,
            check_wallet_exists,
            unlock_wallet,
            create_wallet,
            get_chain_explorer,
            dial_peer,
            get_wallet_transactions,
            get_block_details,
        ])
        .run(tauri::generate_context!())
        .expect("Error while running PQC-Chain Desktop");
}