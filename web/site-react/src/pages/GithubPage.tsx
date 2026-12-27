import { useState } from 'react';

const RINGS = [
  { tag: 'RING 01 // FALCON-512', title: 'crates/sud-core/src/crypto.rs', desc: 'Falcon-512 post-quantum signatures (897 B pubkey, ~655 B signature) and BLAKE3 hashing helpers.', url: 'https://github.com/BitTracer25/SUD/blob/main/crates/sud-core/src/crypto.rs' },
  { tag: 'RING 02 // BLAKE3', title: 'crates/sud-core/src/miner.rs', desc: 'Proof-of-work mining, difficulty adjustment, and BLAKE3 block hashing.', url: 'https://github.com/BitTracer25/SUD/blob/main/crates/sud-core/src/miner.rs' },
  { tag: 'RING 03 // UTXO', title: 'crates/sud-core/src/ledger.rs', desc: 'UTXO ledger enforcing 10-block coinbase maturity, fee-rate mempool ordering, and RBF.', url: 'https://github.com/BitTracer25/SUD/blob/main/crates/sud-core/src/ledger.rs' },
  { tag: 'RING 04 // LIBP2P', title: 'crates/sud-node/', desc: 'Gossipsub, Kademlia DHT, mDNS local discovery, and Bearer-token HTTP RPC on port 8080.', url: 'https://github.com/BitTracer25/SUD/tree/main/crates/sud-node' },
  { tag: 'RING 05 // TAURI', title: 'src-tauri/', desc: 'Desktop wallet with local signing, Argon2id + AES-256-GCM keystore, and 5 SUD file proofs.', url: 'https://github.com/BitTracer25/SUD/tree/main/src-tauri' },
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
    <div className="void-ui">
      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>SOURCE // APACHE-2.0 // RUST 1.90+</div>
          <h1>Inspect every line of the <span className="hollow">post-quantum</span> stack.</h1>
          <a className="mono" href="https://github.com/BitTracer25/SUD" target="_blank" rel="noopener noreferrer" style={{ color: 'var(--ember)', borderBottom: '1px solid var(--ember)', paddingBottom: 4 }}>Open Repository on GitHub →</a>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>02 // CIPHER RING ALIGNMENT</div>
          <h2>Align the <span className="hollow">Cryptex</span> rings.</h2>
          <div className="tree-grid" style={{ maxWidth: 860, width: '100%', textAlign: 'left' }}>
            <div className="tree-list" style={{ pointerEvents: 'auto' }}>
              {RINGS.map((r, i) => (
                <button key={r.title} type="button" className={`tree-btn ${idx === i ? 'active' : ''}`} onClick={() => setIdx(i)}>
                  {r.tag}
                </button>
              ))}
            </div>
            <div className="crate-detail" style={{ pointerEvents: 'auto' }}>
              <div className="eyebrow" style={{ marginBottom: 0 }}>{RINGS[idx].tag}</div>
              <h3 className="mono">{RINGS[idx].title}</h3>
              <p style={{ color: 'var(--ink-soft)' }}>{RINGS[idx].desc}</p>
              <a href={RINGS[idx].url} target="_blank" rel="noopener noreferrer" className="mono" style={{ color: 'var(--ember)' }}>Open module on GitHub →</a>
            </div>
          </div>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>03 // REPRODUCIBLE BUILDS</div>
          <h2>Clone &amp; <span className="hollow">compile</span>.</h2>
          <button type="button" className="cli-line" onClick={() => copy('gh1', 'git clone https://github.com/BitTracer25/SUD.git')}>
            {copied === 'gh1' ? '[ COPIED ]' : 'git clone https://github.com/BitTracer25/SUD.git'}
          </button>
          <button type="button" className="cli-line" onClick={() => copy('gh2', 'cargo build --release -p sud-node -p sud-cli --locked')}>
            {copied === 'gh2' ? '[ COPIED ]' : 'cargo build --release -p sud-node -p sud-cli --locked'}
          </button>
          <button type="button" className="cli-line" onClick={() => copy('gh3', 'cargo test -p pqc_wallet --lib')}>
            {copied === 'gh3' ? '[ COPIED ]' : 'cargo test -p pqc_wallet --lib'}
          </button>
        </div></div>
      </section>

      <section className="giant-band" style={{ minHeight: '65vh', borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>04 // PARTICIPATE</div>
          <h2>Open-source <span className="hollow">testnet</span>.</h2>
          <p>Unaudited build (<code>SUD-CHAIN-TESTNET-1</code>) — do not store real value. Report security bugs privately to the maintainer.</p>
          <div style={{ display: 'flex', gap: 20, flexWrap: 'wrap', justifyContent: 'center', font: '400 12.5px var(--mono)' }}>
            <a href="https://github.com/BitTracer25/SUD/issues" target="_blank" rel="noopener noreferrer" style={{ color: 'var(--ember)' }}>Issues / Report Bug</a>
            <a href="https://github.com/BitTracer25/SUD/pulls" target="_blank" rel="noopener noreferrer">Pull Requests</a>
          </div>
        </div></div>
      </section>
    </div>
  );
}
