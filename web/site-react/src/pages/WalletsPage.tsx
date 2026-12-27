interface Props {
  onNavigate: (path: string) => void;
}

export default function WalletsPage({ onNavigate }: Props) {
  const ua = navigator.userAgent || '';
  const osText = /Win/i.test(ua)
    ? 'Download for Windows (NSIS) →'
    : /Mac/i.test(ua)
    ? 'Build for macOS (source) →'
    : 'Build for Linux (source) →';

  return (
    <div className="page-in">
      <div className="eyebrow">03 // WALLETS // SUDARSHAN COIN</div>
      <h1>Your keys. <span className="hollow">Never</span> on a server.</h1>
      <p>The Tauri Desktop Wallet and <code>pqc_cli</code> keep private keys encrypted on disk with Argon2id + AES-256-GCM and sign Falcon-512 transactions locally.</p>

      <div className="spec-list">
        <div className="spec-item">
          <strong>LOCAL CUSTODY // WALLET.JSON</strong>
          <span>Back up <code>%USERPROFILE%\.sud_chain\wallet.json</code>, <code>wallet.key</code>, and your passwords.</span>
        </div>
        <div className="spec-item">
          <strong>SOVEREIGN RPC // 127.0.0.1:8080</strong>
          <span>Connects directly to your node with zero third-party trackers. Only signed transactions leave your PC.</span>
        </div>
      </div>

      <div className="actions">
        <button type="button" className="cli-btn" onClick={() => onNavigate('/downloads')}>{osText}</button>
        <button type="button" className="btn" onClick={() => onNavigate('/get-started')}>CLI setup</button>
      </div>
    </div>
  );
}
