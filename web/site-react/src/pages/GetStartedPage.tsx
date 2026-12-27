import { useState } from 'react';

interface Props {
  onNavigate: (path: string) => void;
}

export default function GetStartedPage({ onNavigate }: Props) {
  const [copied, setCopied] = useState<string | null>(null);

  const copy = async (id: string, text: string) => {
    await navigator.clipboard.writeText(text);
    setCopied(id);
    setTimeout(() => setCopied(null), 1400);
  };

  return (
    <div className="page-in">
      <div className="eyebrow">02 // GET STARTED // 3D HELICAL ASCENT</div>
      <h1>From zero to a live <span className="hollow">post-quantum</span> node.</h1>
      <p>Requires Rust 1.90+, Cargo, and Git on Windows 10/11. Click any command below to copy.</p>

      <div className="spec-list">
        <div className="spec-item">
          <strong>STEP 01 // CLONE &amp; BUILD (--LOCKED)</strong>
          <button type="button" className="cli-btn" onClick={() => copy('c1', 'git clone https://github.com/BitTracer25/SUD.git && cd SUD && cargo build --release --locked')}>
            {copied === 'c1' ? '[ COPIED ]' : 'git clone https://github.com/BitTracer25/SUD.git && cd SUD && cargo build --release --locked'}
          </button>
        </div>
        <div className="spec-item">
          <strong>STEP 02 // LAUNCH FULL NODE (PORT 9000 / 8080)</strong>
          <button type="button" className="cli-btn" onClick={() => copy('c2', 'cargo run -p sud-node --bin pqc_wallet -- "$env:USERPROFILE\\.sud_chain\\node" 9000 8080')}>
            {copied === 'c2' ? '[ COPIED ]' : 'cargo run -p sud-node --bin pqc_wallet -- "$env:USERPROFILE\\.sud_chain\\node" 9000 8080'}
          </button>
        </div>
        <div className="spec-item">
          <strong>STEP 03 // EXPLORER &amp; DESKTOP WALLET</strong>
          <span>Open <code>http://127.0.0.1:8080/</code> · Mining rewards mature after 10 confirmations · File proofs cost 5 SUD.</span>
        </div>
      </div>

      <div className="actions">
        <button type="button" className="cli-btn" onClick={() => onNavigate('/wallets')}>Open Wallets →</button>
        <button type="button" className="btn" onClick={() => onNavigate('/downloads')}>Downloads</button>
      </div>
    </div>
  );
}
