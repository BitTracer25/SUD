import { useState } from 'react';

interface Props {
  onNavigate: (path: string) => void;
}

export default function IntroPage({ onNavigate }: Props) {
  const [hashHex, setHashHex] = useState('');
  const [label, setLabel] = useState('');
  const [copied, setCopied] = useState(false);

  const onFile = async (file?: File) => {
    if (!file) return;
    const buf = await file.arrayBuffer();
    const digest = await crypto.subtle.digest('SHA-256', buf);
    setHashHex(Array.from(new Uint8Array(digest)).map((b) => b.toString(16).padStart(2, '0')).join(''));
  };

  const copyHash = async () => {
    if (!hashHex) return;
    await navigator.clipboard.writeText(hashHex);
    setCopied(true);
    setTimeout(() => setCopied(false), 1400);
  };

  return (
    <div className="page-in">
      <div className="eyebrow">01 // INTRODUCTION // BRUTALIST CITY OF BLOCKS</div>
      <h1>A <span className="hollow">post-quantum</span> peer-to-peer blockchain</h1>
      <p>Proof-of-work UTXO network secured by Falcon-512 signatures, BLAKE3 hashing, and local file timestamping.</p>
      <div className="tel-strip">SUD-CHAIN-TESTNET-1 · FALCON-512 (897 B) · BLAKE3 · 10-BLOCK MATURITY · APACHE-2.0</div>

      <div className="roles-row">
        <button type="button" className="role-link" onClick={() => onNavigate('/wallets')}>
          <span className="eyebrow">01 // INDIVIDUALS</span>
          <strong>Tauri Desktop Wallet</strong>
          <span>Local Falcon-512 keys &amp; 5 SUD proofs →</span>
        </button>
        <button type="button" className="role-link" onClick={() => onNavigate('/developers')}>
          <span className="eyebrow">02 // DEVELOPERS</span>
          <strong>Rust Cargo Workspace</strong>
          <span>UTXO ledger, consensus &amp; RPC →</span>
        </button>
        <button type="button" className="role-link" onClick={() => onNavigate('/get-started')}>
          <span className="eyebrow">03 // NODE OPERATORS</span>
          <strong>libp2p &amp; Mining</strong>
          <span>Peer discovery &amp; BLAKE3 PoW →</span>
        </button>
      </div>

      <div className="actions">
        <label className="cli-btn">
          <input type="file" onChange={(e) => onFile(e.target.files?.[0])} style={{ display: 'none' }} />
          Hash a file locally (SHA-256) →
        </label>
        <button type="button" className="btn" onClick={() => onNavigate('/get-started')}>Get started</button>
      </div>

      {hashHex && (
        <div className="hash-result">
          <div className="mono" style={{ color: 'var(--ok)', wordBreak: 'break-all' }}>SHA-256: {hashHex}</div>
          <input
            type="text"
            className="label-in"
            maxLength={64}
            value={label}
            onChange={(e) => setLabel(e.target.value)}
            placeholder="Optional public label (no private info)"
          />
          <pre className="pre-open">{JSON.stringify({
            network_id: 'SUD-CHAIN-TESTNET-1',
            tx_version: 1,
            type: 'RECORD',
            fee_sud: 5,
            commitment_sha256: hashHex,
            public_label: label.trim() || '(none)',
            receipt: 'SIMULATED (local preview)'
          }, null, 2)}</pre>
          <button type="button" className="cli-btn" onClick={copyHash}>{copied ? '[ COPIED ]' : '[ COPY SHA-256 ]'}</button>
        </div>
      )}
    </div>
  );
}
