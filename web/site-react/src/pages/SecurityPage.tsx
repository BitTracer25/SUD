export default function SecurityPage() {
  return (
    <div className="page-in">
      <div className="eyebrow">04 // SECURITY // FALCON-512 LATTICE SHIELD</div>
      <h1>Engineered against <span className="hollow">quantum</span> adversaries.</h1>
      <p>Replaces classical elliptic curves with lattice-based post-quantum signatures from block zero.</p>

      <div className="spec-list">
        <div className="spec-item">
          <strong>FALCON-512 (NIST FN-DSA)</strong>
          <span>897 B public key · ~655 B signature · ~1.55 KB standard spent UTXO tx</span>
        </div>
        <div className="spec-item">
          <strong>BLAKE3 &amp; MEMPOOL HARDENING</strong>
          <span>256-bit hashing · 10-block coinbase maturity · 0.002 SUD/byte min fee · RBF · 1 MB block cap</span>
        </div>
        <div className="spec-item">
          <strong>REPLAY &amp; AUDIT DISCLOSURE</strong>
          <span>Signed data binds to <code>SUD-CHAIN-TESTNET-1</code> (version 1). Unaudited experimental testnet — do not store real value.</span>
        </div>
      </div>

      <div className="actions">
        <a className="cli-btn" href="https://github.com/BitTracer25/SUD/issues" target="_blank" rel="noopener noreferrer">
          Report a security issue →
        </a>
      </div>
    </div>
  );
}
