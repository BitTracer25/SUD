# SUD-CHAIN: Post-Quantum Blockchain Node

[![Rust](https://img.shields.io/badge/Rust-1.90+-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2-blue.svg)](https://tauri.app/)
[![Crypto](https://img.shields.io/badge/Crypto-Falcon--512-success.svg)](https://csrc.nist.gov/pubs/fips/204/final)
[![Network](https://img.shields.io/badge/Network-libp2p-purple.svg)](https://libp2p.io/)

SUD-CHAIN is a Proof-of-Work blockchain written in Rust. Transactions are signed with the NIST-family lattice-based signature scheme Falcon-512 (FN-DSA) instead of ECDSA, so signatures are not vulnerable to Shor's algorithm. Nodes talk to each other over libp2p.

The project ships in two forms:

- **Desktop app** (`src-tauri/`): a Tauri GUI with a wallet, miner, chain explorer, and peer connection panel.
- **Headless node and CLI** (`src/`): a node daemon with a local RPC port, plus `pqc_cli` for managing a wallet from the terminal.

---

## Features

* **Post-quantum signatures:** Falcon-512 keys (897-byte public, 1281-byte secret) and signatures of about 650 to 660 bytes.
* **Proof-of-Work consensus:** Nakamoto-style longest-chain rule with chain-work comparison, fork detection, and reorganization (`try_reorganize`). Orphaned transactions go back to the mempool.
* **Difficulty adjustment:** Recalculated every 5 blocks against a 10-second target block time.
* **UTXO ledger:** Bitcoin-style inputs and outputs. Coinbase rewards (50 SUD per block) are spendable only after 10 confirmations, enforced from height 540 onward.
* **Mempool:** Fee-rate prioritization, replace-by-fee (RBF) with a minimum fee-rate bump, and a 5,000-transaction cap that evicts the lowest fee-rate transactions.
* **libp2p networking:** Gossipsub for transactions and blocks, a custom request-response sync protocol for block download, Kademlia DHT for peer routing, and mDNS for local discovery.
* **Encrypted wallet:** Secret keys are encrypted with AES-256-GCM. The encryption key is derived from your password with Argon2id.

---

## Cryptography

| Purpose | Algorithm | Notes |
|---|---|---|
| Transaction signatures | Falcon-512 (FN-DSA) | Via the `pqcrypto-falcon` crate |
| Addresses | BLAKE3 hash of the public key | 32 bytes, hex-encoded |
| Merkle roots, hashing | BLAKE3 | Via the `blake3` crate |
| Keystore key derivation | Argon2id | Crate default parameters |
| Keystore encryption | AES-256-GCM | 16-byte salt, 12-byte nonce |

Each wallet address is the BLAKE3 hash of its Falcon-512 public key. Each input in a transaction carries its own signature and public key.

---

## Networking

* **Gossipsub topics:** `quantum-txs` (new transactions) and `quantum-blocks` (newly mined blocks).
* **Sync protocol:** `/quantum-sync/1.0.0`. When a node connects to a peer, it requests blocks from its current height. It also requests a full chain from genesis when it sees a fork.
* **Discovery:** mDNS finds peers on the local network. Kademlia handles routing, and you can add peers manually by multiaddress.
* **Transport:** TCP with Noise encryption and Yamux multiplexing.

---

## Requirements

* **Rust 1.90 or newer.** The desktop crate sets `rust-version = "1.90"` and the project uses Rust edition 2024.
* **Tauri system dependencies** for the desktop app:
  * Linux: WebKit2GTK and the other packages listed in the [Tauri prerequisites](https://tauri.app/start/prerequisites/)
  * Windows: Microsoft C++ Build Tools and WebView2
  * macOS: Xcode Command Line Tools
* **Tauri CLI** for building the desktop app: `cargo install tauri-cli --version "^2"`

No Node.js or npm is required. The UI is a single static HTML file in `ui/`.

---

## Getting Started

### Clone the repository

```bash
git clone https://github.com/BitTracer25/SYD.git
cd SYD
```

### Run the desktop app

```bash
cd src-tauri
cargo tauri dev
```

On first launch, create a wallet and set a password. The wallet is saved to `~/.sud_chain/wallet.json` (`%USERPROFILE%\.sud_chain\` on Windows). Unlock the wallet to start mining or sending transactions.

### Build a release

```bash
cd src-tauri
cargo tauri build
```

The installer or binary is written to `src-tauri/target/release/bundle/` (installers) and `src-tauri/target/release/` (the executable).

### Run the headless node

```bash
cargo run --bin pqc_wallet -- [db_path] [rpc_port]
```

* `db_path` defaults to `blockchain_data`. The node stores its chain database there, and its encrypted wallet in `wallet.key`.
* On first run the node creates an encrypted wallet and asks you to choose a password (at least 8 characters). On later runs it asks for that password.
* For unattended runs, set `SUD_WALLET_PASSWORD` in the environment instead of typing it. Anyone who can read the environment of the process can then read the password, so use this with care.
* An older unencrypted `wallet.key` is detected and migrated to encrypted storage on first start.
* `rpc_port` defaults to `9000`. The node listens for CLI requests on `127.0.0.1` at this port.

### Use the CLI wallet

```bash
cargo run --bin pqc_cli -- keygen                          # create an encrypted wallet.json
cargo run --bin pqc_cli -- address                         # show your address
cargo run --bin pqc_cli -- balance [hex_addr] [port]       # check a balance
cargo run --bin pqc_cli -- status [port]                   # node height and difficulty
cargo run --bin pqc_cli -- send <recipient> <amount> <fee> [port]
```

The CLI needs a running node on the RPC port. The `send` command signs the transaction locally and submits it through RPC.

---

## Testing on a Local Network

1. Start the desktop app on machine A and create a wallet.
2. Start the desktop app on machine B on the same LAN.
3. The two nodes should find each other through mDNS if multicast traffic is allowed. Check the peer count in the Node tab.
4. If mDNS is blocked, copy the *P2P Listen Address* from the Node tab on A (for example `/ip4/192.168.1.5/tcp/51234/p2p/12D3...`) and paste it into *Manual Peer Connect* on B.
5. Start mining on A. B receives the blocks over Gossipsub, verifies their proof-of-work, and updates its ledger.

---

## Project Structure

```text
SYD/
├── Cargo.toml              # Core crate "pqc_wallet" (library + node + CLI binaries)
├── src/
│   ├── lib.rs              # Module declarations
│   ├── main.rs             # Headless node daemon (P2P loop, RPC server)
│   ├── bin/pqc_cli.rs      # Command-line wallet client
│   ├── block.rs            # Block header, Merkle root, mining, PoW check
│   ├── blockchain.rs       # Chain state, difficulty adjustment, reorg logic
│   ├── crypto.rs           # Falcon-512 keygen/sign/verify, BLAKE3 addresses
│   ├── keystore.rs         # Argon2id + AES-256-GCM wallet encryption
│   ├── ledger.rs           # UTXO set, signature checks, coinbase maturity
│   ├── mempool.rs          # Pending transactions, fee priority, RBF
│   ├── miner.rs            # Background PoW worker
│   ├── network.rs          # libp2p swarm: Gossipsub, mDNS, Kademlia, sync
│   ├── rpc.rs              # RPC request/response types
│   ├── storage.rs          # sled-backed block storage
│   └── transaction.rs      # Inputs, outputs, signing data
├── src-tauri/
│   ├── Cargo.toml          # Tauri app crate "app" (depends on pqc_wallet)
│   ├── tauri.conf.json     # Window and bundle configuration
│   └── src/main.rs         # Tauri commands and the P2P event loop for the GUI
└── ui/
    └── index.html          # Desktop UI: Wallet, Miner, Explorer, Node tabs
```

---

## Security Notes

* **Back up `wallet.json` and your password.** Anyone with both can spend your funds. There is no recovery if you lose either one.
* The headless node's `wallet.key` is encrypted with Argon2id and AES-256-GCM, the same scheme as `wallet.json`. A forgotten password cannot be recovered.
* This is an experimental project. Test on a private network before using it with real value.

---

## License

No license file is included in this repository yet. Until one is added, all rights are reserved by the author.