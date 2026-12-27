import { useState } from 'react';

const CRATES = [
  { tag: 'RING 01 // FALCON-512', path: 'crates/sud-core/src/crypto.rs', desc: 'Falcon-512 post-quantum signatures (897 B PK, ~655 B sig) and BLAKE3 hashing.', url: 'https://github.com/BitTracer25/SUD/blob/main/crates/sud-core/src/crypto.rs' },
  { tag: 'RING 02 // BLAKE3', path: 'crates/sud-core/src/miner.rs', desc: 'Proof-of-work mining, difficulty adjustment, and BLAKE3 block hashing.', url: 'https://github.com/BitTracer25/SUD/blob/main/crates/sud-core/src/miner.rs' },
  { tag: 'RING 03 // UTXO', path: 'crates/sud-core/src/ledger.rs', desc: 'UTXO ledger enforcing 10-block maturity, fee-rate ordering, and RBF.', url: 'https://github.com/BitTracer25/SUD/blob/main/crates/sud-core/src/ledger.rs' },
  { tag: 'RING 04 // LIBP2P', path: 'crates/sud-node/', desc: 'Gossipsub, Kademlia DHT, mDNS local discovery, and HTTP RPC on port 8080.', url: 'https://github.com/BitTracer25/SUD/tree/main/crates/sud-node' },
  { tag: 'RING 05 // TAURI', path: 'src-tauri/', desc: 'Desktop wallet with local signing and Argon2id + AES-256-GCM keystore.', url: 'https://github.com/BitTracer25/SUD/tree/main/src-tauri' },
];

export default function GithubPage() {
  const [idx, setIdx] = useState(0);
  const [copied, setCopied] = useState<string | null>(null);

  const copy = async (id: string, text: string) => {
    await navigator.clipboard.writeText(text);
    setCopied(id);
    setTimeout(() => setCopied(null), 1400);
  };

  return (
    <div className="page-in">
      <div className="eyebrow">07 // GITHUB // MECHANICAL CRYPTEX</div>
      <h1>Inspect the <span className="hollow">Rust</span> workspace.</h1>

      <div className="split-2">
        <div className="list-col">
          {CRATES.map((c, i) => (
            <button key={c.path} type="button" className={`list-btn ${idx === i ? 'active' : ''}`} onClick={() => setIdx(i)}>
              {c.tag}
            </button>
          ))}
        </div>
        <div className="detail-col">
          <div className="eyebrow">{CRATES[idx].tag}</div>
          <strong className="mono" style={{ color: 'var(--ink-hi)' }}>{CRATES[idx].path}</strong>
          <p>{CRATES[idx].desc}</p>
          <a className="cli-btn" href={CRATES[idx].url} target="_blank" rel="noopener noreferrer">Open on GitHub →</a>
        </div>
      </div>

      <div className="actions">
        <button type="button" className="cli-btn" onClick={() => copy('clone', 'git clone https://github.com/BitTracer25/SUD.git')}>
          {copied === 'clone' ? '[ COPIED ]' : 'git clone https://github.com/BitTracer25/SUD.git'}
        </button>
        <button type="button" className="cli-btn" onClick={() => copy('test', 'cargo test -p pqc_wallet --lib')}>
          {copied === 'test' ? '[ COPIED ]' : 'cargo test -p pqc_wallet --lib'}
        </button>
      </div>
    </div>
  );
}
