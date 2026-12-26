use pqc_wallet::{block, blockchain, crypto, keystore, ledger, mempool, miner, network, rpc, transaction};
mod api;
use api::ApiState;
use std::sync::atomic::{AtomicUsize, Ordering};

use blockchain::Blockchain;
use crypto::KeyPair;
use futures::StreamExt;
use libp2p::gossipsub::Event as GossipEvent;
use libp2p::mdns::Event as MdnsEvent;
use libp2p::request_response::{Event as ReqRespEvent, Message as ReqRespMessage};
use libp2p::swarm::SwarmEvent;
use libp2p::PeerId;
use mempool::Mempool;
use network::{AppEvent, NetworkMessage, P2PNode, SyncResponse};
use rpc::{RpcRequest, RpcResponse};
use std::collections::HashSet;
use std::env;
use std::io::Write;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use transaction::{Transaction, TxInput, TxOutput};

struct WalletAccount {
    #[allow(dead_code)]
    name: String,
    keypair: KeyPair,
    address: [u8; 32],
}

fn apply_block_to_state(chain: &mut blockchain::Blockchain, block: block::Block) -> Result<(), String> {
    block::check_block_size(&block)?;
    let block_height = chain.chain.len() as u64;

    // 1. Process regular transactions (skipping index 0 which is coinbase)
    for tx in block.transactions.iter().skip(1) {
        chain.ledger.process_transaction(tx, block_height)?;
    }

    // 2. Register coinbase output with maturation tag
    if !block.transactions.is_empty() {
        let cb_tx = &block.transactions[0];
        let cb_hash = cb_tx.calculate_hash();
        for (out_idx, out) in cb_tx.outputs.iter().enumerate() {
            chain.ledger.create_coinbase_output(cb_hash, out_idx as u32, out.clone(), block_height);
        }
    }

    chain.store.write_block(&block).map_err(|e| e.to_string())?;
    chain.chain.push(block);
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("========================================================");
    println!("       POST-QUANTUM BLOCKCHAIN DECENTRALIZED NODE       ");
    println!("       NIST Falcon-512 Lattice Cryptography + BLAKE3   ");
    println!("========================================================\n");

    let args: Vec<String> = env::args().collect();
    let db_path = if args.len() > 1 {
        &args[1]
    } else {
        "blockchain_data"
    };

    let rpc_port = if args.len() > 2 {
        args[2].clone()
    } else {
        "9000".to_string()
    };

    let api_port: u16 = args.get(3).and_then(|p| p.parse().ok()).unwrap_or(8080);
    // Localhost by default. Pass "--api-bind 0.0.0.0" (after the three positional arguments) for LAN access.
    let api_bind: String = args
        .iter()
        .position(|a| a == "--api-bind")
        .and_then(|i| args.get(i + 1).cloned())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let api_token = api::load_or_create_token(db_path)?;
    println!("[API] Control token saved to {}/api_token", db_path);

    let genesis_address = pqc_wallet::blockchain::genesis_address();

    let wallet_path = format!("{}/wallet.key", db_path);
    let local_keys = keystore::open_or_create_node_wallet(&wallet_path)?;

    let local_addr = crypto::derive_address(&local_keys.public_key);
    let my_wallet = WalletAccount {
        name: "MyNodeWallet".to_string(),
        keypair: local_keys,
        address: local_addr,
    };


    let difficulty = 2;
    let chain = Arc::new(Mutex::new(Blockchain::new(difficulty, pqc_wallet::blockchain::genesis_transactions(), db_path)));
    let mempool = Arc::new(Mutex::new(Mempool::new()));

    let mut p2p = P2PNode::new().await?;
    let mut synced_peers: HashSet<PeerId> = HashSet::new();

    println!("Node Local Wallet: {}", hex::encode(my_wallet.address));
    println!("Genesis Address:   {}", hex::encode(genesis_address));

    // Spawn Background TCP RPC Server for pqc_cli
    let rpc_chain = Arc::clone(&chain);
    let rpc_mempool = Arc::clone(&mempool);
    let rpc_bind_addr = format!("127.0.0.1:{}", rpc_port);

    let (rpc_tx_sender, mut rpc_tx_receiver) = tokio::sync::mpsc::unbounded_channel::<Transaction>();
    let api_tx_sender = rpc_tx_sender.clone();
    let (api_dial_tx, mut api_dial_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let peer_count = Arc::new(AtomicUsize::new(0));
    let peer_list = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));

    tokio::spawn(async move {
        if let Ok(listener) = TcpListener::bind(&rpc_bind_addr).await {
            println!("[RPC] Stand-alone client RPC active on {}", rpc_bind_addr);
            loop {
                if let Ok((mut socket, _)) = listener.accept().await {
                    let chain_ref = Arc::clone(&rpc_chain);
                    let mempool_ref = Arc::clone(&rpc_mempool);
                    let tx_sender = rpc_tx_sender.clone();

                    tokio::spawn(async move {
                        let mut buf = vec![0u8; 65536];
                        if let Ok(n) = socket.read(&mut buf).await {
                            if n > 0 {
                                if let Ok(req) = bincode::deserialize::<RpcRequest>(&buf[..n]) {
                                    let res = match req {
                                        RpcRequest::GetBalance { address } => {
                                            let c = chain_ref.lock().unwrap();
                                            let bal = c.ledger.get_balance(&address);
                                            RpcResponse::Balance { address, balance: bal }
                                        }
                                        RpcRequest::GetChainStatus => {
                                            let c = chain_ref.lock().unwrap();
                                            RpcResponse::ChainStatus {
                                                blocks_count: c.chain.len(),
                                                difficulty: c.difficulty,
                                                tip_hash: c.get_latest_block_hash(),
                                            }
                                        }
                                        RpcRequest::GetUTXOs { address } => {
                                            let c = chain_ref.lock().unwrap();
                                            let utxos = c.ledger.get_utxos_for_address(&address);
                                            RpcResponse::UTXOs { utxos }
                                        }
                                        RpcRequest::SubmitTransaction { tx } => {
                                            let c = chain_ref.lock().unwrap();
                                            let mut mp = mempool_ref.lock().unwrap();
                                            let height = c.chain.len() as u64;
                                            match mp.add_transaction(tx.clone(), &c.ledger, height) {
                                                Ok(_) => {
                                                    let tx_hash = tx.calculate_hash();
                                                    let _ = tx_sender.send(tx);
                                                    RpcResponse::TransactionSubmitted { tx_hash }
                                                }
                                                Err(e) => RpcResponse::Error(e),
                                            }
                                        }
                                    };
                                    if let Ok(encoded) = bincode::serialize(&res) {
                                        let _ = socket.write_all(&encoded).await;
                                    }
                                }
                            }
                        }
                    });
                }
            }
        }
    });

    let stdin = tokio::io::stdin();
    let mut reader = BufReader::new(stdin).lines();
    let mut stdin_open = true;

    println!("\n--------------------------------------------------------");
    println!("COMMANDS: [1] balances | [2] send | [3] mempool | [4] mine once | [m] toggle auto-miner | [5] chain | [6] inspect block | [7] dial | [8] exit");
    print!("> ");
    std::io::stdout().flush().unwrap();

    let (miner_ctrl, miner_enabled, miner_cancel_token, nonces_computed, blocks_found) = miner::MinerController::new();
    let miner_ctrl = Arc::new(miner_ctrl);

    // Start the HTTP API (explorer and desktop apps). It shares the chain, mempool and miner.
    // Mining reward address: the node's own wallet by default, changeable through the API.
    let reward_address = Arc::new(Mutex::new(my_wallet.address));
    let api_state = ApiState {
        chain: Arc::clone(&chain),
        mempool: Arc::clone(&mempool),
        miner: Arc::clone(&miner_ctrl),
        tx_sender: api_tx_sender,
        dial_tx: api_dial_tx,
        reward_address: Arc::clone(&reward_address),
        token: Arc::new(api_token.clone()),
        peer_count: Arc::clone(&peer_count),
        peers: Arc::clone(&peer_list),
    };
    tokio::spawn(async move {
        if let Err(e) = api::serve(api_state, api_bind, api_port).await {
            println!("[API] Server stopped: {}", e);
        }
    });
    let (block_sender, mut block_receiver) = tokio::sync::mpsc::unbounded_channel::<block::Block>();

    miner::spawn_miner_worker(
        Arc::clone(&chain),
        Arc::clone(&mempool),
        Arc::clone(&reward_address),
        miner_enabled,
        Arc::clone(&miner_cancel_token),
        nonces_computed,
        blocks_found,
        block_sender,
    );

    loop {
        // Keep the peer count current for the API's status endpoint.
        peer_count.store(p2p.swarm.connected_peers().count(), Ordering::Relaxed);
        *peer_list.lock().unwrap() = p2p.swarm.connected_peers().map(|p| p.to_string()).collect();

        tokio::select! {
            line_result = reader.next_line(), if stdin_open => {
                let text = match line_result {
                    Ok(Some(l)) => l,
                    _ => {
                        // No console input (background start). Keep the node running.
                        stdin_open = false;
                        println!("[NODE] Command input closed. The node keeps running in the background.");
                        continue;
                    }
                };

                match text.trim() {
                    "1" => {
                        let c = chain.lock().unwrap();
                        let current_height = c.chain.len() as u64;

                        let mut mature_balance = 0u64;
                        let mut immature_balance = 0u64;
                        let mut my_utxo_count = 0;

                        println!("\n=== BALANCES & UTXO BREAKDOWN ===");
                        println!("Chain Tip Height: #{}", current_height);
                        println!("Genesis Address:  {} SUD", c.ledger.get_balance(&genesis_address));
                        println!("My Wallet:        {}", hex::encode(my_wallet.address));

                        for (op, u) in &c.ledger.utxo_pool {
                            if u.output.recipient_address == my_wallet.address {
                                my_utxo_count += 1;
                                let is_mature = ledger::is_spendable(u, current_height);

                                if is_mature {
                                    mature_balance += u.output.amount;
                                    println!(
                                        "  [MATURE]   TX: {}..#{} | Amount: {} SUD | Mined at #{}",
                                        hex::encode(&op.tx_hash[..4]),
                                        op.index,
                                        u.output.amount,
                                        u.mined_height
                                    );
                                } else {
                                    immature_balance += u.output.amount;
                                    let confs = current_height.saturating_sub(u.mined_height);
                                    println!(
                                        "  [LOCK-{}c] TX: {}..#{} | Amount: {} SUD | Mined at #{} (Needs {} more blocks)",
                                        confs,
                                        hex::encode(&op.tx_hash[..4]),
                                        op.index,
                                        u.output.amount,
                                        u.mined_height,
                                        ledger::COINBASE_MATURITY.saturating_sub(confs)
                                    );
                                }
                            }
                        }

                        println!("--------------------------------------------------------");
                        println!("Spendable (Mature):  {} SUD", mature_balance);
                        println!("Maturing (Locked):   {} SUD", immature_balance);
                        println!("Total Node Balance:  {} SUD across {} UTXO(s)", mature_balance + immature_balance, my_utxo_count);
                    }
                    "2" => {
                        println!("\n=== SEND TRANSACTION ===");
                        print!("Enter recipient 64-char hex address: ");
                        std::io::stdout().flush().unwrap();

                        let mut recipient_input = String::new();
                        std::io::stdin().read_line(&mut recipient_input).unwrap();
                        let recipient_bytes = match hex::decode(recipient_input.trim()) {
                            Ok(bytes) if bytes.len() == 32 => {
                                let mut arr = [0u8; 32];
                                arr.copy_from_slice(&bytes);
                                arr
                            }
                            _ => {
                                println!("Invalid 32-byte hex address!");
                                continue;
                            }
                        };

                        let tx_opt = {
                            let c = chain.lock().unwrap();
                            let current_height = c.chain.len() as u64;

                            let utxo_entry = c.ledger.utxo_pool.iter().find(|(_, u)| {
                                if u.output.recipient_address != my_wallet.address {
                                    return false;
                                }
                                ledger::is_spendable(u, current_height)
                            });

                            match utxo_entry {
                                Some((op, u)) => {
                                    let amount = 10;
                                    let fee = 5;
                                    let change = u.output.amount.saturating_sub(amount + fee);

                                    let mut outputs = vec![TxOutput {
                                        recipient_address: recipient_bytes,
                                        amount,
                                    }];
                                    if change > 0 {
                                        outputs.push(TxOutput {
                                            recipient_address: my_wallet.address,
                                            amount: change,
                                        });
                                    }

                                    let mut tx = Transaction {
                                        inputs: vec![TxInput {
                                            prev_tx_hash: op.tx_hash,
                                            output_index: op.index,
                                            signature: vec![],
                                            public_key: vec![],
                                        }],
                                        outputs,
                                            payload: Vec::new(),
                                    };

                                    tx.sign_input(0, &my_wallet.keypair.secret_key, &my_wallet.keypair.public_key);
                                    Some(tx)
                                }
                                None => {
                                    println!("No mature UTXOs available! All coinbase rewards are still maturing.");
                                    None
                                }
                            }
                        };

                        if let Some(tx) = tx_opt {
                            {
                                let c = chain.lock().unwrap();
                                let mut mp = mempool.lock().unwrap();
                                let height = c.chain.len() as u64;
                                match mp.add_transaction(tx.clone(), &c.ledger, height) {
                                    Ok(fee) => println!("[MEMPOOL] Added locally! Miner fee: {} SUD", fee),
                                    Err(e) => println!("[MEMPOOL] Rejected: {}", e),
                                }
                            }

                            if let Err(e) = p2p.broadcast_transaction(&tx) {
                                println!("[P2P] Broadcast warning: {}", e);
                            } else {
                                println!("[P2P] Transaction gossiped to network!");
                            }
                        }
                    }
                    "3" => {
                        let mp = mempool.lock().unwrap();
                        println!("\n=== CURRENT MEMPOOL (Prioritized by Fee Rate) ===");
                        println!("Pending transactions: {}", mp.len());
                        for (i, entry) in mp.entries.iter().enumerate() {
                            println!(
                                "  #{}: Hash {} | Fee: {} SUD | Size: {} B | Rate: {:.6} SUD/B",
                                i + 1,
                                hex::encode(entry.tx.calculate_hash()),
                                entry.fee,
                                entry.size_bytes,
                                entry.fee_per_byte
                            );
                        }
                    }
                    "4" => {
                        println!("\n=== MINING NEW BLOCK ===");
                        let pending_txs = {
                            let mut mp = mempool.lock().unwrap();
                            if mp.is_empty() {
                                println!("Mempool is empty! Mining empty block to test chain advancement...");
                                Vec::new()
                            } else {
                                mp.drain_transactions()
                            }
                        };

                        let mut c = chain.lock().unwrap();
                        match c.add_block(pending_txs, my_wallet.address) {
                            Ok(_) => {
                                let latest_block = c.chain.last().unwrap().clone();
                                println!("Mined Block! Hash: {}", hex::encode(latest_block.header.calculate_hash()));
                                if let Err(e) = p2p.broadcast_block(&latest_block) {
                                    println!("[P2P] Block gossip warning: {}", e);
                                } else {
                                    println!("[P2P] Block gossiped to network!");
                                }
                            }
                            Err(e) => println!("Mining error: {}", e),
                        }
                    }
                    "m" => {
                        if miner_ctrl.is_running() {
                            miner_ctrl.stop();
                            println!("\n[MINER] Background miner STOPPED.");
                        } else {
                            miner_ctrl.start();
                            println!("\n[MINER] Background miner STARTED (low-power throttled mode).");
                        }
                    }
                    "5" => {
                        let c = chain.lock().unwrap();
                        println!("\n=== BLOCKCHAIN EXPLORER ===");
                        println!("Total blocks: {}", c.chain.len());
                        println!("Current Mining Difficulty: {}", c.difficulty);
                        for (i, block) in c.chain.iter().enumerate() {
                            println!("Block #{}: Hash {} (Diff: {})", i, hex::encode(block.header.calculate_hash()), block.header.difficulty);
                        }
                    }
                    "6" => {
                        println!("\n=== INSPECT BLOCK TRANSACTIONS & SIGNATURES ===");
                        print!("Enter block height/index to inspect (e.g., 761): ");
                        std::io::stdout().flush().unwrap();

                        let mut height_str = String::new();
                        std::io::stdin().read_line(&mut height_str).unwrap();

                        if let Ok(target_height) = height_str.trim().parse::<usize>() {
                            let c = chain.lock().unwrap();
                            if target_height >= c.chain.len() {
                                println!("Error: Block #{} does not exist yet (chain height: #{}).", target_height, c.chain.len());
                                continue;
                            }

                            let block = &c.chain[target_height];
                            println!("\n========================================================");
                            println!("BLOCK #{} DETAILS", target_height);
                            println!("Block Hash:       {}", hex::encode(block.header.calculate_hash()));
                            println!("Merkle Root:      {}", hex::encode(block.header.merkle_root));
                            println!("Nonce:            {}", block.header.nonce);
                            println!("Difficulty:       {}", block.header.difficulty);
                            println!("Timestamp:        {}", block.header.timestamp);
                            println!("Total TX Count:   {}", block.transactions.len());
                            println!("========================================================");

                            for (tx_idx, tx) in block.transactions.iter().enumerate() {
                                let tx_hash = tx.calculate_hash();
                                let is_coinbase = tx_idx == 0;

                                println!("\n--- TRANSACTION #{} {}---", tx_idx, if is_coinbase { "(COINBASE REWARD) " } else { "(SPEND TRANSFER) " });
                                println!("TX Hash: {}", hex::encode(tx_hash));

                                println!("Inputs (Count: {}):", tx.inputs.len());
                                for (in_idx, input) in tx.inputs.iter().enumerate() {
                                    println!("  [Input #{}]", in_idx);
                                    println!("    OutPoint:    {}:{}", hex::encode(input.prev_tx_hash), input.output_index);

                                    if is_coinbase {
                                        let height_embedded = u64::from_le_bytes(input.prev_tx_hash[..8].try_into().unwrap());
                                        println!("    Coinbase Tag: Embedded Block Height #{}", height_embedded);
                                    } else {
                                        println!("    Public Key:  ({} bytes) [Lattice Falcon-512 PK]", input.public_key.len());
                                        println!("                 Prefix: {}...{}",
                                            hex::encode(&input.public_key[..16]),
                                            hex::encode(&input.public_key[input.public_key.len() - 16..])
                                        );
                                        let derived_addr = blake3::hash(&input.public_key);
                                        println!("    Signer Addr: {}", hex::encode(derived_addr.as_bytes()));

                                        println!("    Signature:   ({} bytes) [Falcon-512 Signature]", input.signature.len());
                                        println!("                 Raw Signature (first 64 bytes):");
                                        println!("                 {}", hex::encode(&input.signature[..64]));
                                        println!("                 Raw Signature (last 64 bytes):");
                                        println!("                 {}", hex::encode(&input.signature[input.signature.len() - 64..]));
                                    }
                                }

                                println!("Outputs (Count: {}):", tx.outputs.len());
                                for (out_idx, out) in tx.outputs.iter().enumerate() {
                                    println!("  [Output #{}]", out_idx);
                                    println!("    Recipient:   {}", hex::encode(out.recipient_address));
                                    println!("    Amount:      {} SUD", out.amount);
                                }
                            }
                        } else {
                            println!("Invalid block height integer!");
                        }
                    }
                    s if s.starts_with("7") => {
                        let parts: Vec<&str> = s.split_whitespace().collect();
                        let target_addr = if parts.len() > 1 {
                            parts[1].to_string()
                        } else {
                            print!("\nEnter peer multiaddr to dial (e.g. /ip4/127.0.0.1/tcp/...): ");
                            std::io::stdout().flush().unwrap();
                            let mut input = String::new();
                            std::io::stdin().read_line(&mut input).unwrap();
                            input.trim().to_string()
                        };

                        match target_addr.parse::<libp2p::Multiaddr>() {
                            Ok(addr) => {
                                match p2p.swarm.dial(addr.clone()) {
                                    Ok(_) => println!("[P2P] Dialing peer at {}...", addr),
                                    Err(e) => println!("[P2P] Dial failed: {}", e),
                                }
                            }
                            Err(e) => println!("[P2P] Invalid multiaddr: {}", e),
                        }
                    }
                    "8" | "exit" | "q" => {
                        println!("\n[SHUTDOWN] Stopping background miner, flushing disk store, and exiting cleanly...");
                        miner_ctrl.stop();
                        std::process::exit(0);
                    }
                    _ => println!("Options: 1=balances, 2=send, 3=mempool, 4=mine, 5=chain, 6=exit"),
                }
                print!("\n> ");
                std::io::stdout().flush().unwrap();
            }

            Some(addr_text) = api_dial_rx.recv() => {
                match addr_text.parse::<libp2p::Multiaddr>() {
                    Ok(addr) => match p2p.swarm.dial(addr.clone()) {
                        Ok(_) => println!("[API] Dialing peer at {}", addr),
                        Err(e) => println!("[API] Dial failed: {}", e),
                    },
                    Err(e) => println!("[API] Invalid multiaddr: {}", e),
                }
            }
            Some(rpc_tx) = rpc_tx_receiver.recv() => {
                println!("\n[RPC] Received transaction from CLI client! Gossiping to P2P network...");
                if let Err(e) = p2p.broadcast_transaction(&rpc_tx) {
                    println!("[P2P] Broadcast warning: {}", e);
                } else {
                    println!("[P2P] CLI transaction gossiped to network!");
                }
                print!("> ");
                std::io::stdout().flush().unwrap();
            }

            Some(mined_block) = block_receiver.recv() => {
                let mut c = chain.lock().unwrap();
                let current_tip = c.get_latest_block_hash();

                if mined_block.header.prev_block_hash == current_tip {
                    let b_hash = mined_block.header.calculate_hash();

                    {
                        let mut mp = mempool.lock().unwrap();
                        for tx in mined_block.transactions.iter().skip(1) {
                            let tx_hash = tx.calculate_hash();
                            mp.remove_transaction(&tx_hash);
                        }
                    }

                    match apply_block_to_state(&mut c, mined_block.clone()) {
                        Ok(_) => {
                            println!("\n[MINER] Block #{} persisted, ledger credited, and confirmed! ({})", c.chain.len() - 1, hex::encode(b_hash));
                            if let Err(e) = p2p.broadcast_block(&mined_block) {
                                println!("[P2P] Block gossip warning: {}", e);
                            } else {
                                println!("[P2P] Block gossiped to network!");
                            }
                        }
                        Err(e) => {
                            println!("\n[MINER] Failed to apply mined block to ledger state: {}", e);
                        }
                    }
                }
                print!("> ");
                std::io::stdout().flush().unwrap();
            }

            event = p2p.swarm.select_next_some() => {
                match event {
                    SwarmEvent::NewListenAddr { address, .. } => {
                        println!("\n[P2P] Node listening on: {}", address);
                        print!("> ");
                        std::io::stdout().flush().unwrap();
                    }
                    SwarmEvent::Behaviour(AppEvent::Mdns(MdnsEvent::Discovered(list))) => {
                        for (peer_id, addr) in list {
                            p2p.swarm.behaviour_mut().gossipsub.add_explicit_peer(&peer_id);
                            let _ = p2p.swarm.dial(addr);
                        }
                    }
                    SwarmEvent::ConnectionEstablished { peer_id, .. } => {
                        if !synced_peers.contains(&peer_id) {
                            synced_peers.insert(peer_id);
                            println!("\n[P2P] Established connection to peer {}", peer_id);
                            let current_len = { chain.lock().unwrap().chain.len() };
                            p2p.send_sync_request(&peer_id, current_len);
                            println!("[IBD] Sent sync request to {} starting at index {}", peer_id, current_len);
                            print!("> ");
                            std::io::stdout().flush().unwrap();
                        }
                    }
                    SwarmEvent::Behaviour(AppEvent::RequestResponse(ReqRespEvent::Message { message, .. })) => {
                        match message {
                            ReqRespMessage::Request { request, channel, .. } => {
                                let c = chain.lock().unwrap();
                                let blocks = c.get_blocks_from(request.from_block_index);
                                println!("\n[IBD] Peer requested blocks from index {}. Serving {} blocks...", request.from_block_index, blocks.len());
                                let response = SyncResponse { blocks };
                                let _ = p2p.swarm.behaviour_mut().req_resp.send_response(channel, response);
                                print!("> ");
                                std::io::stdout().flush().unwrap();
                            }
                            ReqRespMessage::Response { response, .. } => {
                                println!("\n[IBD] Received response with {} blocks from peer!", response.blocks.len());
                                if !response.blocks.is_empty() {
                                    let mut c = chain.lock().unwrap();
                                    let mut mp = mempool.lock().unwrap();
                                    let current_tip = c.get_latest_block_hash();

                                    if response.blocks[0].header.prev_block_hash == current_tip {
                                        for block in response.blocks {
                                            if block.verify_pow() && block.header.prev_block_hash == c.get_latest_block_hash() {
                                                if let Err(e) = apply_block_to_state(&mut c, block) {
                                                    println!("[IBD] Failed to apply block: {}", e);
                                                }
                                            }
                                        }
                                        println!("[IBD] Chain caught up to tip! Total blocks: {}", c.chain.len());
                                        miner_ctrl.interrupt();
                                    } else {
                                        if response.blocks[0].header.prev_block_hash != [0u8; 32] && c.find_common_ancestor(&response.blocks).is_none() {
                                            println!("[IBD] Fork detected (unlinked blocks)! Requesting peer chain from Genesis to find common ancestor...");
                                            let target_peer = p2p.swarm.connected_peers().next().copied();
                                            if let Some(peer_id) = target_peer {
                                                p2p.send_sync_request(&peer_id, 0);
                                            }
                                        } else {
                                            let candidate_chain = response.blocks;
                                            match c.try_reorganize(candidate_chain) {
                                                Ok(orphaned) => {
                                                    let height = c.chain.len() as u64;
                                                    for tx in orphaned {
                                                        let _ = mp.add_transaction(tx, &c.ledger, height);
                                                    }
                                                    miner_ctrl.interrupt();
                                                }
                                                Err(e) => println!("[REORG] Reorganization check: {}", e),
                                            }
                                        }
                                    }
                                    print!("> ");
                                    std::io::stdout().flush().unwrap();
                                }
                            }
                        }
                    }
                    SwarmEvent::Behaviour(AppEvent::Gossipsub(GossipEvent::Message { message, .. })) => {
                        match bincode::deserialize::<NetworkMessage>(&message.data) {
                            Ok(NetworkMessage::NewTransaction(tx)) => {
                                let c = chain.lock().unwrap();
                                let mut mp = mempool.lock().unwrap();
                                let height = c.chain.len() as u64;
                                match mp.add_transaction(tx, &c.ledger, height) {
                                    Ok(_) => {
                                        println!("\n[P2P GOSSIP] Valid transaction received and accepted into mempool!");
                                    }
                                    Err(err) => {
                                        println!("\n[P2P GOSSIP] Received transaction rejected by ledger: {}", err);
                                    }
                                }
                                print!("> ");
                                std::io::stdout().flush().unwrap();
                            }
                            Ok(NetworkMessage::NewBlock(block)) => {
                                let mut c = chain.lock().unwrap();
                                let incoming_hash = block.header.calculate_hash();
                                let current_tip = c.get_latest_block_hash();

                                if block.header.prev_block_hash == current_tip && block.verify_pow() {
                                    if let Ok(_) = apply_block_to_state(&mut c, block) {
                                        println!("\n[P2P GOSSIP] Accepted new mined block {} from peer!", hex::encode(incoming_hash));
                                        miner_ctrl.interrupt();
                                    }
                                } else if block.verify_pow() {
                                    println!("[P2P] Fork detected via Gossipsub! Requesting full chain sync from peer...");
                                    if let Some(source_peer) = message.source {
                                        p2p.send_sync_request(&source_peer, 0);
                                    }
                                }
                                print!("> ");
                                std::io::stdout().flush().unwrap();
                            }
                            Err(e) => {
                                println!("\n[P2P GOSSIP] Failed to decode incoming message: {}", e);
                                print!("> ");
                                std::io::stdout().flush().unwrap();
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            _ = tokio::signal::ctrl_c() => {
                println!("\n[SHUTDOWN] Received Ctrl+C. Exiting cleanly...");
                miner_ctrl.stop();
                std::process::exit(0);
            }
        }
    }
}
