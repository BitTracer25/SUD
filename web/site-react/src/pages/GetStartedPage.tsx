import { useState } from 'react';

export default function GetStartedPage() {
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
          <div className="alt-num">01</div>
          <div className="eyebrow" style={{ marginBottom: 0 }}>RUST 1.90+ · CARGO · GIT · SUD-CHAIN-TESTNET-1</div>
          <h1>From zero to a live <span className="hollow">post-quantum</span> node.</h1>
          <a className="mono" href="#/downloads" style={{ color: 'var(--ember)', borderBottom: '1px solid var(--ember)', paddingBottom: 4 }}>Prebuilt releases (Downloads) →</a>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="alt-num">02</div>
          <div className="eyebrow" style={{ marginBottom: 0 }}>CLONE &amp; COMPILE FROM SOURCE</div>
          <h2>Build the <span className="hollow">Rust</span> workspace.</h2>
          <p>Click the command below to copy and compile with pinned <code>Cargo.lock</code> versions.</p>
          <button type="button" className="cli-line" onClick={() => copy('gs1', 'git clone https://github.com/BitTracer25/SUD.git && cd SUD && cargo build --release --locked')}>
            {copied === 'gs1' ? '[ COPIED ]' : 'git clone https://github.com/BitTracer25/SUD.git && cd SUD && cargo build --release --locked'}
          </button>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="alt-num">03</div>
          <div className="eyebrow" style={{ marginBottom: 0 }}>START SUD-NODE &amp; CONNECT WALLET</div>
          <h2>Launch <span className="hollow">127.0.0.1:8080</span>.</h2>
          <button type="button" className="cli-line" onClick={() => copy('gs2', 'cargo run -p sud-node --bin pqc_wallet -- "$env:USERPROFILE\\.sud_chain\\node" 9000 8080')}>
            {copied === 'gs2' ? '[ COPIED ]' : 'cargo run -p sud-node --bin pqc_wallet -- "$env:USERPROFILE\\.sud_chain\\node" 9000 8080'}
          </button>
          <button type="button" className="cli-line" onClick={() => copy('gs3', 'http://127.0.0.1:8080/')}>
            {copied === 'gs3' ? '[ COPIED ]' : 'http://127.0.0.1:8080/'}
          </button>
          <a className="mono" href="#/wallets" style={{ color: 'var(--ember)' }}>Open Tauri Desktop Wallet (Wallets) →</a>
        </div></div>
      </section>

      <section className="giant-band" style={{ minHeight: '68vh', borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="alt-num">04</div>
          <div className="eyebrow" style={{ marginBottom: 0 }}>MINE · TIMESTAMP · DISCLOSURE</div>
          <h2>Seal <span className="hollow">testnet</span> proofs.</h2>
          <p>Mining rewards mature after <strong>10 confirmations</strong>. Anchor local SHA-256 file proofs for <strong>5 SUD</strong>. Unaudited testnet (<code>SUD-CHAIN-TESTNET-1</code>) — do not store real value.</p>
        </div></div>
      </section>
    </div>
  );
}
