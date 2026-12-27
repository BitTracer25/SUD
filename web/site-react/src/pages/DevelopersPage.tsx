import { useState } from 'react';

const RPCS: Record<string, [string, string]> = {
  status: ['curl http://127.0.0.1:8080/api/status', '{"height":128,"difficulty":4,"peers":3,"mempool":2,"mining":true}'],
  blocks: ['curl "http://127.0.0.1:8080/api/blocks?limit=5"', '[{"height":128,"txs":2,"hash":"00009f...a41"}]'],
  utxos: ['curl http://127.0.0.1:8080/api/utxos/<address>', '[{"txid":"8ab1...99f","vout":0,"amount":50,"mature":true}]'],
  tx: ['curl -X POST http://127.0.0.1:8080/api/tx -H "Authorization: Bearer <token>"', '{"accepted":true,"txid":"4f2c...8d1"}'],
  records: ['curl http://127.0.0.1:8080/api/records', '[{"sha256":"e3b0c4...b855","label":"spec-v1","height":125}]'],
};

export default function DevelopersPage() {
  const [ep, setEp] = useState('status');
  const [copied, setCopied] = useState(false);

  const copyCurl = async () => {
    await navigator.clipboard.writeText(RPCS[ep][0]);
    setCopied(true);
    setTimeout(() => setCopied(false), 1400);
  };

  return (
    <div className="page-in">
      <div className="eyebrow">05 // DEVELOPERS // CRYPTOGRAPHIC LOOM</div>
      <h1>Build directly on a <span className="hollow">post-quantum</span> ledger.</h1>
      <div className="tel-strip">FALCON-512 (897 B) · BLAKE3 · 1 MB BLOCK · 2 MB P2P MSG · 10-BLOCK MATURITY</div>

      <div className="split-2">
        <div className="list-col">
          {Object.keys(RPCS).map((k) => (
            <button key={k} type="button" className={`list-btn ${ep === k ? 'active' : ''}`} onClick={() => setEp(k)}>
              {k === 'tx' ? 'POST /api/tx (Bearer)' : `GET /api/${k}`}
            </button>
          ))}
        </div>
        <div className="detail-col">
          <pre className="pre-open">{RPCS[ep][0]}</pre>
          <pre className="pre-open" style={{ color: 'var(--lattice)' }}>{RPCS[ep][1]}</pre>
          <button type="button" className="cli-btn" onClick={copyCurl}>{copied ? '[ COPIED ]' : '[ COPY CURL ]'}</button>
        </div>
      </div>
    </div>
  );
}
