import { useState } from 'react';

export default function DownloadsPage() {
  const [copied, setCopied] = useState<string | null>(null);
  const copy = async (id: string, text: string) => {
    await navigator.clipboard.writeText(text);
    setCopied(id);
    setTimeout(() => setCopied(null), 1400);
  };
  const ua = navigator.userAgent || '';
  const osNote = /Win/i.test(ua)
    ? 'Detected: Windows 10/11 · Recommended: NSIS Installer'
    : /Mac/i.test(ua)
    ? 'Detected: macOS · Recommended: Locked source build'
    : /Linux/i.test(ua)
    ? 'Detected: Linux · Recommended: Locked source build'
    : 'All platforms · Locked source build & GitHub Releases';

  return (
    <div className="void-ui">
      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>01 // DOWNLOADS // SUD-CHAIN-TESTNET-1</div>
          <h1>Verified binaries &amp; <span className="hollow">reproducible</span> builds.</h1>
          <div className="mono" style={{ color: 'var(--lattice)' }}>{osNote}</div>
          <a className="mono" href="https://github.com/BitTracer25/SUD/releases" target="_blank" rel="noopener noreferrer" style={{ color: 'var(--ember)', borderBottom: '1px solid var(--ember)', paddingBottom: 4 }}>Open GitHub Releases →</a>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>02 // LOCKED SOURCE BUILD</div>
          <h2>Build with <span className="hollow">Cargo.lock</span>.</h2>
          <p>Deterministic build using the exact pinned dependency versions in the workspace lockfile.</p>
          <button type="button" className="cli-line" onClick={() => copy('b1', 'cargo build -p sud-node -p sud-cli --locked')}>
            {copied === 'b1' ? '[ COPIED ]' : 'cargo build -p sud-node -p sud-cli --locked'}
          </button>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>03 // WINDOWS NSIS INSTALLER</div>
          <h2>Bundle the <span className="hollow">desktop</span> app.</h2>
          <p>Compiles <code>sud-node</code>, bundles it into the Tauri desktop app, and outputs the installer to <code>target\release\bundle\nsis\</code>.</p>
          <button type="button" className="cli-line" onClick={() => copy('b2', '.\\scripts\\build-installer.ps1')}>
            {copied === 'b2' ? '[ COPIED ]' : '.\\scripts\\build-installer.ps1'}
          </button>
        </div></div>
      </section>

      <section className="giant-band" style={{ minHeight: '68vh', borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>04 // SHA-256 CHECKSUM</div>
          <h2>Verify every <span className="hollow">binary</span>.</h2>
          <button type="button" className="cli-line" onClick={() => copy('b3', 'Get-FileHash -Algorithm SHA256 .\\target\\release\\pqc_wallet.exe')}>
            {copied === 'b3' ? '[ COPIED ]' : 'Get-FileHash -Algorithm SHA256 .\\target\\release\\pqc_wallet.exe'}
          </button>
          <button type="button" className="cli-line" onClick={() => copy('b4', 'sha256sum SUD-Chain-Setup.exe')}>
            {copied === 'b4' ? '[ COPIED ]' : 'sha256sum SUD-Chain-Setup.exe'}
          </button>
          <p style={{ marginTop: 8 }}>Unaudited testnet (<code>SUD-CHAIN-TESTNET-1</code>) — do not store real value.</p>
        </div></div>
      </section>
    </div>
  );
}
