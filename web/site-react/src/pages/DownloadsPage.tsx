import { useState } from 'react';

export default function DownloadsPage() {
  const [copied, setCopied] = useState<string | null>(null);

  const copy = async (id: string, text: string) => {
    await navigator.clipboard.writeText(text);
    setCopied(id);
    setTimeout(() => setCopied(null), 1400);
  };

  const ua = navigator.userAgent || '';
  const osText = /Win/i.test(ua)
    ? 'Detected: Windows 10/11 · Recommended: NSIS Installer'
    : /Mac/i.test(ua)
    ? 'Detected: macOS · Recommended: Locked source build'
    : 'Detected: Linux · Recommended: Locked source build';

  return (
    <div className="page-in">
      <div className="eyebrow">08 // DOWNLOADS // CHECKSUM SEAL</div>
      <h1>Verified <span className="hollow">reproducible</span> builds.</h1>
      <div className="tel-strip">{osText}</div>

      <div className="spec-list">
        <div className="spec-item">
          <strong>LOCKED CARGO BUILD</strong>
          <button type="button" className="cli-btn" onClick={() => copy('b1', 'cargo build -p sud-node -p sud-cli --locked')}>
            {copied === 'b1' ? '[ COPIED ]' : 'cargo build -p sud-node -p sud-cli --locked'}
          </button>
        </div>
        <div className="spec-item">
          <strong>WINDOWS NSIS INSTALLER</strong>
          <button type="button" className="cli-btn" onClick={() => copy('b2', '.\\scripts\\build-installer.ps1')}>
            {copied === 'b2' ? '[ COPIED ]' : '.\\scripts\\build-installer.ps1'}
          </button>
        </div>
        <div className="spec-item">
          <strong>SHA-256 CHECKSUM</strong>
          <button type="button" className="cli-btn" onClick={() => copy('b3', 'sha256sum SUD-Chain-Setup.exe')}>
            {copied === 'b3' ? '[ COPIED ]' : 'sha256sum SUD-Chain-Setup.exe'}
          </button>
        </div>
      </div>

      <div className="actions">
        <a className="cli-btn" href="https://github.com/BitTracer25/SUD/releases" target="_blank" rel="noopener noreferrer">
          Open GitHub Releases →
        </a>
      </div>
    </div>
  );
}
