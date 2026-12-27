import { useState } from 'react';

interface Props {
  onPulse: () => void;
}

const ITEMS = [
  { cat: 'pq', q: 'Why Falcon-512 instead of ECDSA / Ed25519?', a: 'Lattice-based signatures (NIST FN-DSA) resist quantum adversaries with 897 B public keys and ~655 B signatures from block zero.' },
  { cat: 'mining', q: 'What is 10-block coinbase maturity?', a: 'Mining rewards require 10 confirmations before becoming spendable, protecting the UTXO ledger during short reorganizations.' },
  { cat: 'proofs', q: 'How do 5 SUD local SHA-256 file proofs work?', a: 'Your browser or desktop wallet hashes the file locally; only the SHA-256 digest and a short public label go on-chain for 5 SUD.' },
  { cat: 'wallets', q: 'How is wallet.json encrypted and backed up?', a: 'Protected with Argon2id + AES-256-GCM on disk. Back up wallet.json, wallet.key, and your passwords.' },
  { cat: 'pq', q: 'Is SUD Chain audited for real value?', a: 'No. SUD-CHAIN-TESTNET-1 is an experimental, unaudited testnet. Do not store real value on it.' },
];

export default function FaqPage({ onPulse }: Props) {
  const [cat, setCat] = useState('all');
  const [openIdx, setOpenIdx] = useState<number | null>(0);

  const visible = ITEMS.filter((item) => cat === 'all' || item.cat === cat);

  return (
    <div className="page-in">
      <div className="eyebrow">06 // FAQ // NEWTON'S CRADLE</div>
      <h1>Protocol questions, <span className="hollow">answered</span> plainly.</h1>

      <div className="tabs">
        {[
          ['all', 'ALL'],
          ['pq', 'POST-QUANTUM'],
          ['wallets', 'WALLETS'],
          ['mining', 'MINING'],
          ['proofs', 'FILE PROOFS'],
        ].map(([id, label]) => (
          <button key={id} type="button" className={`tab ${cat === id ? 'active' : ''}`} onClick={() => { setCat(id); setOpenIdx(0); }}>
            {label}
          </button>
        ))}
      </div>

      <div className="faq-list">
        {visible.map((item, i) => (
          <div key={item.q} className={`faq-row ${openIdx === i ? 'open' : ''}`}>
            <button
              type="button"
              className="faq-q"
              onClick={() => { setOpenIdx(openIdx === i ? null : i); onPulse(); }}
            >
              <span>{item.q}</span>
              <span style={{ color: 'var(--ember)' }}>{openIdx === i ? '−' : '+'}</span>
            </button>
            {openIdx === i && <div className="faq-a">{item.a}</div>}
          </div>
        ))}
      </div>
    </div>
  );
}
