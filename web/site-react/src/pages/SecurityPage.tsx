export default function SecurityPage() {
  return (
    <div className="void-ui">
      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>01 // FALCON-512 (NIST FN-DSA)</div>
          <h1>Engineered against <span className="hollow">quantum</span> adversaries.</h1>
          <p>SUD Chain replaces vulnerable elliptic curves (ECDSA / Ed25519) with lattice-based post-quantum signatures from block zero.</p>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>02 // PRIMITIVES &amp; BYTE TELEMETRY</div>
          <h2>Cryptographic <span className="hollow">foundations</span>.</h2>
          <div className="spec-lines">
            <div className="spec-line"><strong>SIGNATURES // FALCON-512</strong><span>897 B public key · ~655 B signature · ~1.55 KB spent UTXO tx</span></div>
            <div className="spec-line"><strong>PROOF-OF-WORK &amp; MERKLE // BLAKE3</strong><span>256-bit hashing · 10-block coinbase maturity · heaviest-chain fork choice</span></div>
            <div className="spec-line"><strong>LOCAL KEYSTORE // WALLET.JSON</strong><span>Argon2id key derivation + AES-256-GCM authenticated encryption</span></div>
          </div>
        </div></div>
      </section>

      <section className="giant-band" style={{ borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>03 // NETWORK &amp; REPLAY HARDENING</div>
          <h2>Defense in <span className="hollow">every</span> layer.</h2>
          <div className="spec-lines">
            <div className="spec-line"><strong>NETWORK_ID DOMAIN SEPARATION</strong><span>Signed data binds to <code>SUD-CHAIN-TESTNET-1</code> and <code>TX_VERSION = 1</code> to block cross-network replay attacks.</span></div>
            <div className="spec-line"><strong>MEMPOOL &amp; UTXO VALIDATION</strong><span>Strict coinbase maturity, 0.002 SUD/byte minimum fee, fee-rate prioritization, and replace-by-fee (RBF).</span></div>
            <div className="spec-line"><strong>ZERO-UPLOAD FILE PROOFS</strong><span>SHA-256 fingerprints are computed strictly on your machine before recording on-chain.</span></div>
          </div>
        </div></div>
      </section>

      <section className="giant-band" style={{ minHeight: '68vh', borderBottom: 'none' }}>
        <div className="wrap"><div className="giant-copy">
          <div className="eyebrow" style={{ marginBottom: 0 }}>04 // AUDIT DISCLOSURE</div>
          <h2>Unaudited <span className="hollow">testnet</span>.</h2>
          <div className="spec-line" style={{ textAlign: 'left', maxWidth: 600 }}>
            <strong>SUD-CHAIN-TESTNET-1 // RESEARCH ONLY</strong>
            <span>This codebase has not undergone an independent security audit and must not hold real financial value. Never expose the HTTP API publicly without HTTPS and rate limiting.</span>
          </div>
          <a className="mono" href="https://github.com/BitTracer25/SUD/issues" target="_blank" rel="noopener noreferrer" style={{ color: 'var(--ember)' }}>Report a Security Issue →</a>
        </div></div>
      </section>
    </div>
  );
}
