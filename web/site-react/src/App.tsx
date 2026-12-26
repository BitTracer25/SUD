import { useCallback, useEffect, useState } from 'react';
import Scene3D from './components/Scene3D';

const NAV_ITEMS = [
  'Introduction',
  'Get started',
  'Wallets',
  'Security',
  'Developers',
  'FAQ',
  'GitHub',
];

const RPCS: Record<string, [string, string]> = {
  status: ['curl http://127.0.0.1:8080/api/status', '{"height":128,"difficulty":4,"peers":3,"mempool":2}'],
  blocks: ['curl "http://127.0.0.1:8080/api/blocks?limit=5"', '[{"height":128,"txs":2,"hash":"00009f...a41"}]'],
  utxos: ['curl http://127.0.0.1:8080/api/utxos/<address>', '[{"txid":"8ab1...99f","vout":0,"amount":50}]'],
  records: ['curl http://127.0.0.1:8080/api/records', '[{"sha256":"e3b0c4...b855","label":"spec-v1"}]'],
};

const FAQS = [
  { label: 'Falcon-512', text: 'Replaces classical ECDSA with NIST FN-DSA lattice signatures (897 B pubkey, ~655 B sig).' },
  { label: 'Maturity', text: 'Coinbase mining rewards require 10 confirmations before becoming spendable.' },
  { label: 'File proofs', text: 'Files are hashed locally with SHA-256; only the hash and label go on-chain for 5 SUD.' },
  { label: 'Testnet', text: 'SUD-CHAIN-TESTNET-1 is unaudited and experimental — do not store real value on it.' },
];

export default function App() {
  const [active, setActive] = useState(0);
  const [menuOpen, setMenuOpen] = useState(false);
  const [dragged, setDragged] = useState(false);
  const [resetSignal, setResetSignal] = useState(0);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [hashHex, setHashHex] = useState('');
  const [ep, setEp] = useState('status');
  const [faqIdx, setFaqIdx] = useState(0);
  const [pulseKey, setPulseKey] = useState(0);

  const go = useCallback((idx: number) => {
    setActive(Math.max(0, Math.min(7, idx)));
    setMenuOpen(false);
  }, []);

  useEffect(() => {
    let locked = false;
    const onWheel = (e: WheelEvent) => {
      if (locked || Math.abs(e.deltaY) < 18) return;
      locked = true;
      setActive((cur) => Math.max(0, Math.min(7, cur + (e.deltaY > 0 ? 1 : -1))));
      setTimeout(() => { locked = false; }, 520);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'ArrowDown' || e.key === 'PageDown') setActive((cur) => Math.min(7, cur + 1));
      if (e.key === 'ArrowUp' || e.key === 'PageUp') setActive((cur) => Math.max(0, cur - 1));
    };
    window.addEventListener('wheel', onWheel, { passive: true });
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('wheel', onWheel);
      window.removeEventListener('keydown', onKey);
    };
  }, []);

  const copyText = async (key: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey(null), 1400);
    } catch {
      // ignore clipboard errors
    }
  };

  const onFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const buf = await file.arrayBuffer();
    const digest = await crypto.subtle.digest('SHA-256', buf);
    const hex = Array.from(new Uint8Array(digest)).map((b) => b.toString(16).padStart(2, '0')).join('');
    setHashHex(hex);
  };

  const osLabel = /Win/i.test(navigator.userAgent)
    ? 'Download for Windows (NSIS) →'
    : /Mac/i.test(navigator.userAgent)
    ? 'Build for macOS (source) →'
    : 'Build for Linux (source) →';

  return (
    <>
      <Scene3D
        active={active}
        pulseKey={pulseKey}
        onDragChange={setDragged}
        resetSignal={resetSignal}
      />

      <header>
        <div className="nav">
          <a className="brand" href="#intro" onClick={(e) => { e.preventDefault(); go(0); }}>
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" aria-hidden="true">
              <rect width="120" height="120" rx="24" fill="#FF8A3D" />
              <path d="M43 26 60 43 43 60 26 43Z" fill="#070A12" />
              <path d="M77 26 94 43 77 60 60 43Z" fill="#070A12" />
              <path d="M43 60 60 77 43 94 26 77Z" fill="#070A12" />
            </svg>
            <span>SUD Chain</span>
          </a>
          <nav className={`nav-links ${menuOpen ? 'open' : ''}`} aria-label="Main navigation">
            {NAV_ITEMS.map((label, i) => (
              <button
                key={label}
                type="button"
                className={active === i ? 'active' : ''}
                onClick={() => go(i)}
              >
                {label}
              </button>
            ))}
          </nav>
          <div className="nav-actions">
            <button type="button" className="btn" onClick={() => go(7)}>Downloads</button>
            <button
              type="button"
              className="nav-toggle"
              aria-label="Toggle menu"
              aria-expanded={menuOpen}
              onClick={() => setMenuOpen((v) => !v)}
            >
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                <line x1="3" y1="6" x2="21" y2="6" />
                <line x1="3" y1="12" x2="21" y2="12" />
                <line x1="3" y1="18" x2="21" y2="18" />
              </svg>
            </button>
          </div>
        </div>
      </header>

      <main className="stage-wrap">
        {active === 0 && (
          <section className="slide">
            <div className="eyebrow">01 // INTRODUCTION</div>
            <h1>A <span className="hollow">post-quantum</span> blockchain.</h1>
            <p>Proof-of-work UTXO network secured by Falcon-512 signatures and BLAKE3 hashing.</p>
            <div className="actions">
              <label className="cli-btn">
                <input type="file" onChange={onFile} style={{ display: 'none' }} />
                Hash a file locally (SHA-256) →
              </label>
              <button type="button" className="btn" onClick={() => go(1)}>Get started</button>
            </div>
            {hashHex && <p style={{ color: 'var(--ok)', fontFamily: 'var(--mono)', fontSize: 12.5, wordBreak: 'break-all' }}>SHA-256: {hashHex}</p>}
          </section>
        )}

        {active === 1 && (
          <section className="slide">
            <div className="eyebrow">02 // GET STARTED</div>
            <h2>Launch a <span className="hollow">local</span> node.</h2>
            <p>Requires Rust 1.90+, Cargo, and Git on Windows 10/11.</p>
            <button
              type="button"
              className="cli-btn"
              onClick={() => copyText('build', 'git clone https://github.com/BitTracer25/SUD.git && cd SUD && cargo build --release --locked')}
            >
              {copiedKey === 'build' ? '[ COPIED ]' : 'git clone https://github.com/BitTracer25/SUD.git && cd SUD && cargo build --release --locked'}
            </button>
          </section>
        )}

        {active === 2 && (
          <section className="slide">
            <div className="eyebrow">03 // WALLETS</div>
            <h2>Your keys. <span className="hollow">Never</span> hosted.</h2>
            <p>Encrypted locally in <code>wallet.json</code> with Argon2id and AES-256-GCM.</p>
            <div className="actions">
              <button type="button" className="cli-btn" onClick={() => go(7)}>{osLabel}</button>
            </div>
          </section>
        )}

        {active === 3 && (
          <section className="slide">
            <div className="eyebrow">04 // SECURITY</div>
            <h2>Built for <span className="hollow">quantum</span> resilience.</h2>
            <p>Falcon-512 (897 B pubkey) · BLAKE3 · 10-block maturity · Unaudited testnet (<code>SUD-CHAIN-TESTNET-1</code>).</p>
            <div className="actions">
              <a className="cli-btn" href="https://github.com/BitTracer25/SUD/issues" target="_blank" rel="noopener noreferrer">Report a security issue →</a>
            </div>
          </section>
        )}

        {active === 4 && (
          <section className="slide">
            <div className="eyebrow">05 // DEVELOPERS</div>
            <h2>Local <span className="hollow">HTTP</span> RPC.</h2>
            <div className="tabs">
              {Object.keys(RPCS).map((k) => (
                <button key={k} type="button" className={`tab ${ep === k ? 'active' : ''}`} onClick={() => setEp(k)}>
                  /api/{k}
                </button>
              ))}
            </div>
            <p style={{ color: 'var(--ink-hi)', fontFamily: 'var(--mono)', fontSize: 13.5 }}>{RPCS[ep][0]}</p>
            <p style={{ color: 'var(--lattice)', fontFamily: 'var(--mono)', fontSize: 12.5 }}>{RPCS[ep][1]}</p>
          </section>
        )}

        {active === 5 && (
          <section className="slide">
            <div className="eyebrow">06 // FAQ</div>
            <h2>Plain <span className="hollow">answers</span>.</h2>
            <div className="tabs">
              {FAQS.map((f, i) => (
                <button
                  key={f.label}
                  type="button"
                  className={`tab ${faqIdx === i ? 'active' : ''}`}
                  onClick={() => { setFaqIdx(i); setPulseKey((p) => p + 1); }}
                >
                  {f.label}
                </button>
              ))}
            </div>
            <p>{FAQS[faqIdx].text}</p>
          </section>
        )}

        {active === 6 && (
          <section className="slide">
            <div className="eyebrow">07 // GITHUB</div>
            <h2>Open-source <span className="hollow">Rust</span> stack.</h2>
            <p>Apache-2.0 workspace: <code>sud-core</code>, <code>sud-node</code>, <code>sud-cli</code>, and <code>src-tauri</code>.</p>
            <div className="actions">
              <a className="cli-btn" href="https://github.com/BitTracer25/SUD" target="_blank" rel="noopener noreferrer">github.com/BitTracer25/SUD →</a>
            </div>
          </section>
        )}

        {active === 7 && (
          <section className="slide">
            <div className="eyebrow">08 // DOWNLOADS</div>
            <h2>Verified <span className="hollow">reproducible</span> builds.</h2>
            <p>Grab the latest release or build the Windows NSIS installer locally.</p>
            <div className="actions">
              <a className="cli-btn" href="https://github.com/BitTracer25/SUD/releases" target="_blank" rel="noopener noreferrer">GitHub Releases →</a>
              <button
                type="button"
                className="cli-btn"
                onClick={() => copyText('inst', '.\\scripts\\build-installer.ps1')}
              >
                {copiedKey === 'inst' ? '[ COPIED ]' : '.\\scripts\\build-installer.ps1'}
              </button>
            </div>
          </section>
        )}
      </main>

      <div className="stage-rail" aria-label="Chapter indicator">
        {Array.from({ length: 8 }, (_, i) => (
          <button
            key={i}
            type="button"
            className={active === i ? 'active' : ''}
            aria-label={`Slide ${i + 1}`}
            onClick={() => go(i)}
          />
        ))}
      </div>

      <button
        type="button"
        className="inspect-hud"
        onClick={() => { setResetSignal((n) => n + 1); setDragged(false); }}
      >
        {dragged ? '[ RESET ANGLE ]' : 'DRAG TO INSPECT 3D · SCROLL OR ↑/↓'}
      </button>
    </>
  );
}
