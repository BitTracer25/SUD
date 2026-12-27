import { useState } from 'react';

export default function WalletsPage() {
  const [hashHex, setHashHex] = useState('');
  const ua = navigator.userAgent || '';
  const osCta = /Win/i.test(ua)
    ? 'Download for Windows (NSIS) →'
    : /Mac/i.test(ua)
    ? 'Build for macOS (source) →'
    : 'Build for Linux (source) →';
  const osNote = /Win/i.test(ua)
    ? 'Detected: Windows 10/11'
    : /Mac/i.test(ua)
    ? 'Detected: macOS'
    : /Linux/i.test(ua)
    ? 'Detected: Linux'
    : '';

  const onFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const f = e.target.files?.[0];
    if (!f) return;
    const buf = await f.arrayBuffer();
    const digest = await crypto.subtle.digest('SHA-256', buf);
    setHashHex(Array.from(new Uint8Array(digest)).map((b) => b.toString(16).padStart(2, '0')).join(''));
  };

  return (
    <div className="void-ui">
      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>SUDARSHAN COIN // FN-DSA // LOCAL CUSTODY</div>
          <h1>Your keys. <span className="hollow">Never</span> on a server.</h1>
          <div style={{ display: 'flex', gap: 24, flexWrap: 'wrap', justifyContent: 'center', alignItems: 'center' }}>
            <a className="ember-link" href="#/downloads">{osCta}</a>
            <a className="mono" href="#/downloads" style={{ color: 'var(--ink-soft)' }}>All builds (Downloads)</a>
          </div>
          {osNote && <div className="mono" style={{ color: 'var(--muted)' }}>{osNote}</div>}
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>02 // ARGON2ID + AES-256-GCM</div>
          <h2>Protected by <span className="hollow">Falcon-512</span> signatures.</h2>
          <p>Encrypted locally with Argon2id &amp; AES-256-GCM. Your <code>wallet.json</code> keystore stays strictly on your disk.</p>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>03 // LOCAL SHA-256</div>
          <h2>Anchor proof on-chain for <span className="hollow">5 SUD</span>.</h2>
          <p>Hash any file locally with SHA-256 using your browser's Web Crypto API. Zero uploads.</p>
          <label className="ember-link">
            <input type="file" onChange={onFile} style={{ display: 'none' }} />
            Select a file to hash locally →
          </label>
          {hashHex && <div className="mono" style={{ color: 'var(--ok)', wordBreak: 'break-all', maxWidth: '60ch' }}>SHA-256: {hashHex}</div>}
        </div></div>
      </section>

      <section className="giant-band" style={{ minHeight: '68vh', borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>04 // 127.0.0.1:8080 // BACKUP</div>
          <h2>Sovereign <span className="hollow">connection</span>.</h2>
          <p>Connects directly to your local node at <code>127.0.0.1:8080</code>. Back up <code>wallet.json</code>, <code>wallet.key</code>, and your passwords. Unaudited testnet (<code>SUD-CHAIN-TESTNET-1</code>) — do not store real value.</p>
        </div></div>
      </section>
    </div>
  );
}
