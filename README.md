# SUD Chain

SUD Chain is a proof-of-work blockchain with post-quantum signatures. It has:

- a **node** that syncs with peers, mines blocks, and serves an HTTP API and a public-facing explorer,
- a **desktop wallet** that connects to any node, signs transactions on your PC, and can record file fingerprints on the chain,
- a **command-line wallet** for the terminal,
- a **web explorer** served by the node, with a Verify page for checking files.

> **Status: test network.** The chain has not been audited, and the transaction format still changes between versions. Don't put real value on it.

---

## Features

- **Falcon-512 signatures** (NIST FN-DSA family): 897-byte public keys, signatures of about 650 to 660 bytes.
- **BLAKE3** for block and transaction hashes, and wallet addresses.
- **Proof of work** with difficulty adjustment, and chain reorganisation to the heaviest chain.
- **UTXO ledger** with coinbase maturity: mining rewards are spendable after 10 confirmations.
- **Mempool** with fee-rate ordering and replace-by-fee.
- **libp2p networking**: Gossipsub for transactions and blocks, block sync, Kademlia, and mDNS discovery on the local network.
- **Records**: store a file's SHA-256 fingerprint and a short label on the chain. The file never leaves your computer.
- **Encrypted wallets**: Argon2id key derivation and AES-256-GCM encryption.
- **Fee and size limits**: a minimum fee of 0.002 SUD per byte, blocks up to 1 MB, and peer messages up to 2 MB.
- **Replay protection**: signed data includes the network ID, so transactions for one network are invalid on another.

---

## Repository layout

```
Cargo.toml              Workspace (no code of its own)
Cargo.lock              Pinned dependency versions, for reproducible builds
LICENSE                 Apache License 2.0
crates/
  sud-core/             Chain rules, Falcon-512, ledger, mempool, miner, P2P, storage, records
  sud-node/             The node: P2P, mining, HTTP API, serves the explorer     (binary: pqc_wallet)
  sud-cli/              Command-line wallet                                       (binary: pqc_cli)
src-tauri/              Desktop wallet (Tauri app)
ui/index.html           Desktop wallet interface
web/explorer/index.html Web explorer, served by the node
scripts/
  prepare-node.ps1      Builds the node and copies it into the desktop app
  build-installer.ps1   Builds the node and creates the Windows installer
  node-autostart.ps1    Starts the node at Windows sign-in (optional)
```

---

## Requirements

- Rust **1.90** or newer (`rustup`).
- Windows 10 or 11 for the desktop app and scripts. Tauri needs WebView2, which current Windows installs include.
- Tauri CLI for desktop builds: `cargo install tauri-cli --version "^2"`.

---

## Quick start (Windows)

### 1. Start a node

From the project folder:

```powershell
cargo run -p sud-node --bin pqc_wallet -- "$env:USERPROFILE\.sud_chain\node" 9000 8080
```

Arguments: the data folder, the command-line port (9000, local only), and the API port (8080). The API listens on `127.0.0.1` by default. To reach it from other devices on your network, add `--api-bind 0.0.0.0` at the end of the command.

On first start the node creates an encrypted wallet and asks you to choose a password of at least 8 characters. On later starts it asks for that password. In `cmd.exe`, use `"%USERPROFILE%\.sud_chain\node"` instead.

Wait for:
```
[API] Listening on http://127.0.0.1:8080 (control endpoints need the token)
```

### 2. Open the explorer

Open `http://localhost:8080/` in a browser.

For a phone on the same Wi-Fi, start the node with `--api-bind 0.0.0.0` at the end of the command, then open `http://<your-PC-address>:8080/` (for example `http://192.168.0.102:8080/`). Allow the node through the Windows firewall on **private** networks only.

The explorer has these tabs: **Overview**, **Blocks**, **Transactions**, **Node** (live status, peers, and a connect box), **Verify** (check a file), and **Mempool**.

### 3. Start the desktop wallet

In a second window:

```powershell
.\scripts\prepare-node.ps1
cd src-tauri
cargo tauri dev
```

`prepare-node.ps1` only has to be run before the first build and after node changes. The desktop app connects to `http://127.0.0.1:8080` by default. If the node isn't running, the app shows **Node offline**.

To use a different node, open the **Node** tab, enter its address and, for a node on another PC, its API token, and press **Save connection**.

---

## Desktop wallet

- **Wallet:** unlock with your password. Your keys are stored encrypted in `%USERPROFILE%\.sud_chain\wallet.json`.
- **Send:** choose a recipient and amount. The transaction is signed on your PC, and only the signed transaction is sent to the node. The fee must be at least 0.002 SUD per byte, which is about 4 SUD for a typical transfer.
- **Mining:** **Start mining** on the Mining tab. Rewards go to the desktop wallet. The Blocks view shows the chain, with the block being mined at the end.
- **Timestamp a file:** choose a file and a short label. The app computes the file's SHA-256 locally and records it on the chain for 5 SUD in fees.
- **Start node:** starts the bundled node in its own window, if the node program is next to the app.

---

## Command-line wallet

```powershell
cargo run -p sud-cli --bin pqc_cli -- keygen
cargo run -p sud-cli --bin pqc_cli -- address
cargo run -p sud-cli --bin pqc_cli -- balance [address] [port]
cargo run -p sud-cli --bin pqc_cli -- status [port]
cargo run -p sud-cli --bin pqc_cli -- send <recipient> <amount> <fee> [port]
```

The CLI talks to the node's command-line port (9000 by default). It needs a running node.

---

## Node API

All responses are JSON. Amounts are whole SUD. Times are Unix milliseconds.

**Read-only (no token):**

| Endpoint | Returns |
|---|---|
| `GET /api/status` | Height, difficulty, tip hash, mempool count, peer count, mining state, nonce and blocks-found counters |
| `GET /api/blocks?to=H&limit=N` | Block summaries, newest first |
| `GET /api/block/{height or hash}` | A block with its transactions |
| `GET /api/txs?limit=N` | Recent transactions |
| `GET /api/tx/{hash}` | One transaction |
| `GET /api/mempool` | Pending transactions |
| `GET /api/address/{address}` | Spendable and maturing balances, with history |
| `GET /api/utxos/{address}` | Coins an address can spend (used by wallets) |
| `GET /api/peers` | Connected peer IDs |
| `GET /api/records` | Recent records |
| `GET /api/records/{sha256}` | Records for one file fingerprint |

**Control (token required):**

| Endpoint | Does |
|---|---|
| `POST /api/tx` | Submit a signed transaction (hex-encoded) |
| `POST /api/mining/start` and `/stop` | Start or stop mining |
| `POST /api/mining/reward` | Set the address that receives mining rewards |
| `POST /api/peers` | Connect to a peer multiaddress |

Send the token as `Authorization: Bearer <token>`. The node creates the token on first start and stores it in its data folder as `api_token`.

---

## Data folders

| Location | Contents |
|---|---|
| `%USERPROFILE%\.sud_chain\node\` | Desktop-managed node: chain database, node wallet (`wallet.key`), `api_token`, and `node.pass` if autostart is set up |
| `%USERPROFILE%\.sud_chain\wallet.json` | Desktop wallet keys (encrypted) |
| `%USERPROFILE%\.sud_chain\config.json` | Node address, and any saved API token for a remote node |

Back up `wallet.json` and `wallet.key`, and your passwords. Losing them means losing access to those funds.

---

## Upgrading between versions

The transaction format and genesis block have changed during development. Chain data from older versions won't load. On each machine:

1. Stop the node and the desktop app.
2. Delete the chain data: `blockchain_data` (or the `node` folder you use), and the desktop's old `blockchain_data`.
3. Keep your wallet files (`wallet.json`, `wallet.key`).
4. Start the node again.

---

## Autostart (optional)

Start the node hidden at Windows sign-in:

```powershell
.\scripts\prepare-node.ps1
.\scripts\node-autostart.ps1 -Install       # asks for the node password once
.\scripts\node-autostart.ps1 -Uninstall     # removes the task and the saved password
```

The password is stored encrypted with Windows DPAPI in `%USERPROFILE%\.sud_chain\node\node.pass`. DPAPI ties it to your Windows account on this PC, so the file is useless if copied elsewhere. At sign-in, the launcher decrypts it in memory and passes it to the node. Autostart does not restart the node if it crashes later.

To check that the password is encrypted, the file should start with `01000000d08c9ddf`:

```powershell
(Get-Content "$env:USERPROFILE\.sud_chain\node\node.pass" -TotalCount 1).Substring(0, 16)
```

---

## Installer

```powershell
.\scripts\build-installer.ps1
```

This builds the node, bundles it with the desktop app, and creates an NSIS installer in the `target\release\bundle\nsis\` folder.

---

## Tests and reproducible builds

```powershell
cargo test -p pqc_wallet --lib
cargo build -p sud-node -p sud-cli --locked
```

The core library has 20 tests covering signatures, keystores, maturity, records, and the fee and network parameters. `--locked` makes the build fail if `Cargo.lock` is out of date, so every machine builds with the same dependency versions.

---

## Security notes

- **The API listens on `127.0.0.1` by default.** Only use `--api-bind 0.0.0.0` on networks you trust. Read-only data is then visible to anyone who can reach the port. Control endpoints always need the token.
- **Only expose the API on networks you trust.** Don't forward it to the internet until it has HTTPS and rate limiting.
- **Records are public.** Anyone can read a record's label. Don't put private information in labels.
- **Saved tokens are stored in plain text** in `config.json`.
- **The autostart password is protected by DPAPI.** Anything running as your Windows account can still decrypt it, so keep malware off your PC.
- **No independent security audit yet.** Falcon-512 is used through the `pqcrypto-falcon` crate, which wraps a reference implementation.

Report security issues privately to the maintainer rather than in a public issue.

---

## License

Apache License 2.0. See the `LICENSE` file.