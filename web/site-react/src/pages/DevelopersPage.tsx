import { useState } from 'react';

const RPCS: Record<string, { curl: string; json: string }> = {
  status: {
    curl: 'curl http://127.0.0.1:8080/api/status',
    json: '{"height":128,"difficulty":4,"peers":3,"mempool":2,"mining":true}',
  },
  blocks: {
    curl: 'curl "http://127.0.0.1:8080/api/blocks?limit=5"',
    json: '[{"height":128,"txs":2,"hash":"00009f...a41"},{"height":127,"txs":1,"hash":"00004c...e12"}]',
  },
  utxos: {
    curl: 'curl http://127.0.0.1:8080/api/utxos/<address>',
    json: '[{"txid":"8ab1...99f","vout":0,"amount":50,"mature":true}]',
  },
  tx: {
    curl: 'curl -X POST http://127.0.0.1:8080/api/tx -H "Authorization: Bearer <token>" -d \'{"hex":"..."}\'',
    json: '{"accepted":true,"txid":"4f2c...8d1"}',
  },
  records: {
    curl: 'curl http://127.0.0.1:8080/api/records',
    json: '[{"sha256":"e3b0c4...b855","label":"spec-v1","height":125}]',
  },
};

export default function DevelopersPage() {
  const [ep, setEp] = useState('status');
  const [copied, setCopied] = useState(false);

  const copyCurl = async () => {
    await navigator.clipboard.writeText(RPCS[ep].curl);
    setCopied(true);
    setTimeout(() => setCopied(false), 1400);
  };

  return (
    <div className="void-ui">
      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>01 // DEVELOPERS // RUST WORKSPACE</div>
          <h1>Build directly on a <span className="hollow">post-quantum</span> UTXO ledger.</h1>
          <p className="mono" style={{ color: 'var(--lattice)' }}>Falcon-512 · BLAKE3 · libp2p · Apache-2.0</p>
          <a className="mono" href="#/github" style={{ color: 'var(--ember)', borderBottom: '1px solid var(--ember)', paddingBottom: 4 }}>Browse source &amp; crates (GitHub) →</a>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>02 // WIRE SIZES &amp; CONSENSUS</div>
          <h2>Protocol <span className="hollow">constants</span>.</h2>
          <div className="spec-lines">
            <div className="spec-line"><strong>FALCON-512 SIGNATURES</strong><span>897 B public key · ~655 B signature</span></div>
            <div className="spec-line"><strong>BLOCK &amp; TX WIRE</strong><span>~200 B coinbase block · ~1.55 KB standard spent UTXO tx · 1 MB max block · 2 MB P2P msg</span></div>
            <div className="spec-line"><strong>CONSENSUS &amp; MEMPOOL</strong><span>10-block coinbase maturity · 0.002 SUD/byte min fee · RBF · heaviest-chain · NETWORK_ID domain separation</span></div>
          </div>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>03 // 127.0.0.1:8080 RPC SWITCHBOARD</div>
          <h2>Live HTTP <span className="hollow">endpoints</span>.</h2>
          <div className="rpc-grid">
            <div className="rpc-list">
              <button type="button" className={`rpc-btn ${ep === 'status' ? 'active' : ''}`} onClick={() => setEp('status')}>GET /api/status</button>
              <button type="button" className={`rpc-btn ${ep === 'blocks' ? 'active' : ''}`} onClick={() => setEp('blocks')}>GET /api/blocks?limit=5</button>
              <button type="button" className={`rpc-btn ${ep === 'utxos' ? 'active' : ''}`} onClick={() => setEp('utxos')}>GET /api/utxos/&lt;address&gt;</button>
              <button type="button" className={`rpc-btn ${ep === 'tx' ? 'active' : ''}`} onClick={() => setEp('tx')}>POST /api/tx (Bearer token)</button>
              <button type="button" className={`rpc-btn ${ep === 'records' ? 'active' : ''}`} onClick={() => setEp('records')}>GET /api/records (5 SUD fee)</button>
            </div>
            <div className="rpc-out">
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}>
                <span className="eyebrow" style={{ marginBottom: 0 }}>CURL + JSON PREVIEW</span>
                <button type="button" className="cli-line" onClick={copyCurl} style={{ border: 'none', fontSize: 11, color: 'var(--ember)' }}>{copied ? '[ COPIED ]' : '[ COPY ]'}</button>
              </div>
              <pre className="rpc-pre">{RPCS[ep].curl}</pre>
              <pre className="rpc-pre" style={{ color: 'var(--lattice)' }}>{RPCS[ep].json}</pre>
            </div>
          </div>
        </div></div>
      </section>

      <section className="giant-band" style={{ minHeight: '68vh', borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>04 // LIBP2P MESH &amp; DISCLOSURE</div>
          <h2>Peer-to-peer <span className="hollow">propagation</span>.</h2>
          <p>Gossipsub block/tx broadcast, Kademlia DHT, and mDNS LAN discovery. Pair with encrypted <code>wallet.json</code> (Argon2id + AES-256-GCM). Unaudited testnet (<code>SUD-CHAIN-TESTNET-1</code>) — do not store real value.</p>
        </div></div>
      </section>
    </div>
  );
}
