//! Local HTTP API for the explorer and the desktop apps.
//!
//! Read-only endpoints are open to anyone who can reach the node.
//! Endpoints that change state (submitting transactions, starting and stopping
//! mining) require the control token, which the node writes to `<db>/api_token`
//! on first start. Send it as `Authorization: Bearer <token>`.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Html,
    routing::{get, post},
};
use pqc_wallet::blockchain::{Blockchain, TARGET_BLOCK_TIME_SECS};
use pqc_wallet::ledger::is_spendable;
use pqc_wallet::mempool::Mempool;
use pqc_wallet::miner::MinerController;
use pqc_wallet::transaction::Transaction;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use tokio::sync::mpsc::UnboundedSender;

#[derive(Clone)]
pub struct ApiState {
    pub chain: Arc<Mutex<Blockchain>>,
    pub mempool: Arc<Mutex<Mempool>>,
    pub miner: Arc<MinerController>,
    pub tx_sender: UnboundedSender<Transaction>,
    pub dial_tx: UnboundedSender<String>,
    pub reward_address: Arc<Mutex<[u8; 32]>>,
    pub token: Arc<String>,
    pub peer_count: Arc<AtomicUsize>,
    pub peers: Arc<std::sync::Mutex<Vec<String>>>,
}

type ApiError = (StatusCode, Json<Value>);
type ApiResult = Result<Json<Value>, ApiError>;

fn api_error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (status, Json(json!({ "error": message.into() })))
}

fn millis(secs: u64) -> u64 {
    secs * 1000
}

/// Creates the control token on first start, or reuses the saved one.
pub fn load_or_create_token(db_path: &str) -> std::io::Result<String> {
    let path = std::path::Path::new(db_path).join("api_token");
    if let Ok(saved) = std::fs::read_to_string(&path) {
        let saved = saved.trim().to_string();
        if saved.len() == 64 {
            return Ok(saved);
        }
    }
    std::fs::create_dir_all(db_path)?;
    let token = hex::encode(rand::random::<[u8; 32]>());
    std::fs::write(&path, &token)?;
    Ok(token)
}

pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/", get(explorer_page))
        .route("/api/status", get(status))
        .route("/api/blocks", get(blocks))
        .route("/api/block/{id}", get(block))
        .route("/api/txs", get(txs))
        .route("/api/tx/{hash}", get(tx))
        .route("/api/mempool", get(mempool))
        .route("/api/address/{addr}", get(address))
        .route("/api/utxos/{addr}", get(utxos))
        .route("/api/records", get(recent_records))
        .route("/api/records/{hash}", get(records_for_hash))
        .route("/api/peers", get(list_peers).post(add_peer))
        .route("/api/mining/reward", post(set_reward))
        .route("/api/tx", post(submit_tx))
        .route("/api/mining/start", post(mining_start))
        .route("/api/mining/stop", post(mining_stop))
        .with_state(state)
}

/// Serves the API and the explorer on `bind` (127.0.0.1 unless the node was started with --api-bind).
pub async fn serve(state: ApiState, bind: String, port: u16) -> std::io::Result<()> {
    let addr = format!("{}:{}", bind, port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("[API] Listening on http://{} (control endpoints need the token)", addr);
    axum::serve(listener, router(state)).await
}

async fn explorer_page() -> Html<&'static str> {
    Html(include_str!("../../../web/explorer/index.html"))
}

// ---------- JSON builders (shapes match explorer/API.md) ----------

fn block_summary(c: &Blockchain, index: usize) -> Value {
    let b = &c.chain[index];
    json!({
        "height": index,
        "hash": hex::encode(b.header.calculate_hash()),
        "txCount": b.transactions.len(),
        "timestamp": millis(b.header.timestamp),
        "sizeBytes": bincode::serialized_size(b).unwrap_or(0),
        "difficulty": b.header.difficulty,
    })
}

/// Address derived from a signing public key, or an empty string if the key has the wrong length.
fn input_address(public_key: &[u8]) -> String {
    match <[u8; 897]>::try_from(public_key) {
        Ok(key) => hex::encode(pqc_wallet::crypto::derive_address(&key)),
        Err(_) => String::new(),
    }
}

fn tx_json(t: &Transaction, block_index: usize, block_time: u64, index: usize, confirmations: usize) -> Value {
    json!({
        "hash": hex::encode(t.calculate_hash()),
        "block": block_index,
        "index": index,
        "coinbase": t.inputs.is_empty(),
        "inputs": t.inputs.iter().map(|i| json!({
            "prev": hex::encode(i.prev_tx_hash),
            "index": i.output_index,
            "publicKeyBytes": i.public_key.len(),
            "signatureBytes": i.signature.len(),
            // Address of the key that signed this input (empty if the key is malformed).
            "from": input_address(&i.public_key),
        })).collect::<Vec<_>>(),
        "outputs": t.outputs.iter().map(|o| json!({
            "to": hex::encode(o.recipient_address),
            "amount": o.amount,
        })).collect::<Vec<_>>(),
        // The chain does not store fees after a block is confirmed, so the fee is unknown here.
        "fee": Value::Null,
        "sizeBytes": bincode::serialized_size(t).unwrap_or(0),
        "timestamp": millis(block_time),
        "confirmations": confirmations,
    })
}

/// Newest-first list of transactions, optionally stopping after `limit` items.
fn recent_txs(c: &Blockchain, limit: usize) -> Vec<Value> {
    let tip = c.chain.len();
    let mut out = Vec::new();
    for index in (0..tip).rev() {
        let block = &c.chain[index];
        for (i, t) in block.transactions.iter().enumerate() {
            if out.len() >= limit {
                return out;
            }
            out.push(tx_json(t, index, block.header.timestamp, i, tip - index));
        }
    }
    out
}

// ---------- read-only endpoints ----------

async fn status(State(s): State<ApiState>) -> Json<Value> {
    // Lock order everywhere: chain first, then mempool.
    let c = s.chain.lock().unwrap();
    let m = s.mempool.lock().unwrap();
    let tip = c.chain.len().saturating_sub(1);
    Json(json!({
        "height": tip,
        "tipHash": hex::encode(c.get_latest_block_hash()),
        "difficulty": c.difficulty,
        "mempoolCount": m.len(),
        "peerCount": s.peer_count.load(Ordering::Relaxed),
        "lastBlockTime": c.chain.last().map(|b| millis(b.header.timestamp)),
        "targetSeconds": TARGET_BLOCK_TIME_SECS,
        "isMining": s.miner.is_running(),
        "nonces": s.miner.nonces_computed.load(Ordering::Relaxed),
        "blocksFound": s.miner.blocks_found.load(Ordering::Relaxed),
    }))
}

#[derive(Deserialize)]
struct BlocksQuery {
    to: Option<usize>,
    limit: Option<usize>,
}

async fn blocks(State(s): State<ApiState>, Query(q): Query<BlocksQuery>) -> Json<Value> {
    let c = s.chain.lock().unwrap();
    let tip = c.chain.len().saturating_sub(1);
    let start = q.to.unwrap_or(tip).min(tip);
    let limit = q.limit.unwrap_or(20).min(100);
    let list: Vec<Value> = (0..=start).rev().take(limit).map(|i| block_summary(&c, i)).collect();
    Json(Value::Array(list))
}

async fn block(State(s): State<ApiState>, Path(id): Path<String>) -> ApiResult {
    let c = s.chain.lock().unwrap();
    let index = if let Ok(h) = id.parse::<usize>() {
        if h < c.chain.len() { Some(h) } else { None }
    } else {
        (0..c.chain.len()).find(|&i| hex::encode(c.chain[i].header.calculate_hash()) == id)
    };
    let index = index.ok_or_else(|| api_error(StatusCode::NOT_FOUND, "block not found"))?;

    let b = &c.chain[index];
    let tip = c.chain.len() - 1;
    let mut detail = block_summary(&c, index);
    let extra = json!({
        "prevHash": hex::encode(b.header.prev_block_hash),
        "merkleRoot": hex::encode(b.header.merkle_root),
        "nonce": b.header.nonce,
        "confirmations": tip - index + 1,
        "txs": b.transactions.iter().enumerate()
            .map(|(i, t)| tx_json(t, index, b.header.timestamp, i, tip - index + 1))
            .collect::<Vec<_>>(),
    });
    if let (Value::Object(base), Value::Object(more)) = (&mut detail, extra) {
        base.extend(more);
    }
    Ok(Json(detail))
}

#[derive(Deserialize)]
struct LimitQuery {
    limit: Option<usize>,
}

async fn txs(State(s): State<ApiState>, Query(q): Query<LimitQuery>) -> Json<Value> {
    let c = s.chain.lock().unwrap();
    Json(Value::Array(recent_txs(&c, q.limit.unwrap_or(25).min(200))))
}

async fn tx(State(s): State<ApiState>, Path(hash): Path<String>) -> ApiResult {
    let c = s.chain.lock().unwrap();
    let tip = c.chain.len();
    for index in (0..tip).rev() {
        let block = &c.chain[index];
        for (i, t) in block.transactions.iter().enumerate() {
            if hex::encode(t.calculate_hash()) == hash {
                return Ok(Json(tx_json(t, index, block.header.timestamp, i, tip - index)));
            }
        }
    }
    Err(api_error(StatusCode::NOT_FOUND, "transaction not found"))
}

async fn mempool(State(s): State<ApiState>) -> Json<Value> {
    let m = s.mempool.lock().unwrap();
    let list: Vec<Value> = m
        .entries
        .iter()
        .map(|e| json!({
            "hash": hex::encode(e.tx.calculate_hash()),
            "fee": e.fee,
            // Explorer shows fee rate per KB.
            "feeRate": e.fee_per_byte * 1000.0,
            "sizeBytes": e.size_bytes,
            // The mempool does not record arrival time yet.
            "receivedAt": Value::Null,
        }))
        .collect();
    Json(Value::Array(list))
}

async fn address(State(s): State<ApiState>, Path(addr): Path<String>) -> ApiResult {
    let bytes = hex::decode(&addr)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "address must be 64 hex characters"))?;

    let c = s.chain.lock().unwrap();
    let height = c.chain.len() as u64;
    let mut spendable = 0u64;
    let mut maturing = 0u64;
    for utxo in c.ledger.utxo_pool.values() {
        if utxo.output.recipient_address == bytes {
            if is_spendable(utxo, height) {
                spendable += utxo.output.amount;
            } else {
                maturing += utxo.output.amount;
            }
        }
    }

    let tip = c.chain.len();
    let mut txs_out = Vec::new();
    'scan: for index in (0..tip).rev() {
        let block = &c.chain[index];
        for (i, t) in block.transactions.iter().enumerate() {
            let received: u64 = t.outputs.iter().filter(|o| o.recipient_address == bytes).map(|o| o.amount).sum();
            if received > 0 {
                let mut v = tx_json(t, index, block.header.timestamp, i, tip - index);
                v["received"] = json!(received);
                txs_out.push(v);
                if txs_out.len() >= 50 {
                    break 'scan;
                }
            }
        }
    }

    Ok(Json(json!({
        "address": addr,
        "spendable": spendable,
        "maturing": maturing,
        "txs": txs_out,
    })))
}

// ---------- control endpoints (token required) ----------

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn require_token(headers: &HeaderMap, token: &str) -> Result<(), ApiError> {
    let presented = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if constant_time_eq(presented.as_bytes(), token.as_bytes()) {
        Ok(())
    } else {
        Err(api_error(StatusCode::UNAUTHORIZED, "missing or wrong API token"))
    }
}

#[derive(Deserialize)]
struct SubmitBody {
    /// Hex-encoded bincode of a signed Transaction, as produced by the wallet.
    tx: String,
}

async fn submit_tx(State(s): State<ApiState>, headers: HeaderMap, Json(body): Json<SubmitBody>) -> ApiResult {
    require_token(&headers, &s.token)?;

    let bytes = hex::decode(&body.tx)
        .map_err(|_| api_error(StatusCode::BAD_REQUEST, "tx must be hex-encoded"))?;
    let tx: Transaction = bincode::deserialize(&bytes)
        .map_err(|_| api_error(StatusCode::BAD_REQUEST, "tx is not a valid transaction"))?;
    let hash = tx.calculate_hash();

    {
        // Lock order: chain first, then mempool.
        let c = s.chain.lock().unwrap();
        let mut m = s.mempool.lock().unwrap();
        let height = c.chain.len() as u64;
        m.add_transaction(tx.clone(), &c.ledger, height)
            .map_err(|e| api_error(StatusCode::BAD_REQUEST, e))?;
    }
    // Hand the transaction to the main loop, which relays it to peers.
    let _ = s.tx_sender.send(tx);

    Ok(Json(json!({ "txHash": hex::encode(hash) })))
}

async fn mining_start(State(s): State<ApiState>, headers: HeaderMap) -> ApiResult {
    require_token(&headers, &s.token)?;
    s.miner.start();
    Ok(Json(json!({ "isMining": s.miner.is_running() })))
}

async fn mining_stop(State(s): State<ApiState>, headers: HeaderMap) -> ApiResult {
    require_token(&headers, &s.token)?;
    s.miner.stop();
    Ok(Json(json!({ "isMining": s.miner.is_running() })))
}

async fn utxos(State(s): State<ApiState>, Path(addr): Path<String>) -> ApiResult {
    let bytes = hex::decode(&addr)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "address must be 64 hex characters"))?;
    let c = s.chain.lock().unwrap();
    let height = c.chain.len() as u64;
    let mut list = Vec::new();
    for (op, utxo) in c.ledger.utxo_pool.iter() {
        if utxo.output.recipient_address == bytes {
            list.push(json!({
                "txHash": hex::encode(op.tx_hash),
                "index": op.index,
                "amount": utxo.output.amount,
                "coinbase": utxo.is_coinbase,
                "spendable": is_spendable(utxo, height),
            }));
        }
    }
    // Largest first, so the wallet can use as few inputs as possible.
    list.sort_by(|x, y| y["amount"].as_u64().cmp(&x["amount"].as_u64()));
    Ok(Json(Value::Array(list)))
}

#[derive(Deserialize)]
struct PeerBody {
    /// Multiaddress such as /ip4/192.168.0.20/tcp/51234
    addr: String,
}

async fn add_peer(State(s): State<ApiState>, headers: HeaderMap, Json(body): Json<PeerBody>) -> ApiResult {
    require_token(&headers, &s.token)?;
    s.dial_tx
        .send(body.addr.clone())
        .map_err(|_| api_error(StatusCode::SERVICE_UNAVAILABLE, "node is shutting down"))?;
    Ok(Json(json!({ "queued": body.addr })))
}

#[derive(Deserialize)]
struct RewardBody {
    /// 64-hex address that receives mining rewards.
    address: String,
}

async fn set_reward(State(s): State<ApiState>, headers: HeaderMap, Json(body): Json<RewardBody>) -> ApiResult {
    require_token(&headers, &s.token)?;
    let bytes = hex::decode(&body.address)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "address must be 64 hex characters"))?;
    *s.reward_address.lock().unwrap() = bytes;
    Ok(Json(json!({ "rewardAddress": body.address })))
}

/// Connected peers, read-only (their peer IDs).
async fn list_peers(State(s): State<ApiState>) -> Json<Value> {
    let list = s.peers.lock().unwrap().clone();
    Json(json!(list))
}

// ---------- records (file fingerprints stored on the chain) ----------

/// All record transactions, newest first, optionally only those for one file hash.
fn collect_records(c: &Blockchain, wanted: Option<[u8; 32]>, limit: usize) -> Vec<Value> {
    let tip = c.chain.len();
    let mut out = Vec::new();
    for index in (0..tip).rev() {
        let block = &c.chain[index];
        for t in block.transactions.iter() {
            let Some((hash, label)) = pqc_wallet::record::parse_record(&t.payload) else { continue };
            if wanted.is_some_and(|w| w != hash) {
                continue;
            }
            out.push(json!({
                "fileHash": hex::encode(hash),
                "label": label,
                "txHash": hex::encode(t.calculate_hash()),
                "block": index,
                "timestamp": millis(block.header.timestamp),
                "confirmations": tip - index,
            }));
            if out.len() >= limit {
                return out;
            }
        }
    }
    out
}

async fn recent_records(State(s): State<ApiState>, Query(q): Query<LimitQuery>) -> Json<Value> {
    let c = s.chain.lock().unwrap();
    Json(Value::Array(collect_records(&c, None, q.limit.unwrap_or(50).min(200))))
}

async fn records_for_hash(State(s): State<ApiState>, Path(hash): Path<String>) -> ApiResult {
    let bytes: [u8; 32] = hex::decode(&hash)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "file hash must be 64 hex characters (SHA-256)"))?;
    let c = s.chain.lock().unwrap();
    Ok(Json(Value::Array(collect_records(&c, Some(bytes), 100))))
}
