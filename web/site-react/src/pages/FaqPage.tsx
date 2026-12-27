import { useState } from 'react';

interface Props {
  onPulse: () => void;
}

const ITEMS = [
  { cat: 'pq', q: 'Why Falcon-512 instead of classical ECDSA / Ed25519?', a: 'Classical elliptic-curve signatures could eventually be broken by sufficiently large quantum computers. SUD Chain uses Falcon-512 (NIST FN-DSA family) with 897-byte public keys and ~655-byte signatures from block zero.' },
  { cat: 'mining', q: 'What is 10-block coinbase maturity?', a: 'Mining rewards (coinbase outputs) must wait for 10 confirmations before they become spendable, protecting the UTXO ledger during short chain reorganizations.' },
  { cat: 'proofs', q: 'How does 5 SUD local SHA-256 file timestamping work?', a: 'Your browser or desktop wallet computes the file\'s SHA-256 fingerprint locally — the file never leaves your PC. Only the hash and a short public label are recorded on-chain for a flat 5 SUD fee.' },
  { cat: 'wallets', q: 'How is wallet.json encrypted and backed up?', a: 'Private keys are encrypted on disk with Argon2id key derivation and AES-256-GCM authenticated encryption. Back up wallet.json, wallet.key, and your passwords — there is no central reset.' },
  { cat: 'mining', q: 'What runs on 127.0.0.1:8080?', a: 'The full node\'s local HTTP API and built-in web explorer. Read-only endpoints are open; control endpoints (POST /api/tx, mining, peers) always require the Bearer api_token.' },
  { cat: 'pq', q: 'Is SUD Chain audited for real financial value?', a: 'No. SUD-CHAIN-TESTNET-1 is an experimental, unaudited test network whose transaction format may still change. Do not put real value on it.' },
];

export default function FaqPage({ onPulse }: Props) {
  const [cat, setCat] = useState('all');
  const [openIdx, setOpenIdx] = useState<number | null>(0);
  const visible = ITEMS.filter((item) => cat === 'all' || item.cat === cat);

  return (
    <div className="void-ui">
      <div className="giant-copy" style={{ paddingTop: 108, paddingBottom: 36 }}>
        <div className="eyebrow" style={{ marginBottom: 0 }}>FAQ // SUD-CHAIN-TESTNET-1</div>
        <h1>Protocol questions, <span className="hollow">answered</span> plainly.</h1>
        <div className="faq-filters">
          {[
            ['all', 'ALL'],
            ['pq', 'POST-QUANTUM'],
            ['wallets', 'WALLETS'],
            ['mining', 'MINING & NODES'],
            ['proofs', 'FILE PROOFS'],
          ].map(([id, label]) => (
            <button key={id} type="button" className={`f-btn ${cat === id ? 'active' : ''}`} onClick={() => { setCat(id); setOpenIdx(0); }}>
              {label}
            </button>
          ))}
        </div>
      </div>

      <div className="faq-list" style={{ margin: '0 auto', padding: '0 24px 120px' }}>
        {visible.map((item, i) => (
          <div key={item.q} className={`faq-row ${openIdx === i ? 'open' : ''}`}>
            <button type="button" className="faq-q" onClick={() => { setOpenIdx(openIdx === i ? null : i); onPulse(); }}>
              <span>{item.q}</span>
              <span style={{ color: 'var(--ember)', fontFamily: 'var(--mono)' }}>{openIdx === i ? '−' : '+'}</span>
            </button>
            {openIdx === i && <div className="faq-a">{item.a}</div>}
          </div>
        ))}
      </div>
    </div>
  );
}
