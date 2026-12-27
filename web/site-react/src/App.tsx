import { useCallback, useEffect, useState } from 'react';
import Scene3D from './components/Scene3D';
import IntroPage from './pages/IntroPage';
import GetStartedPage from './pages/GetStartedPage';
import WalletsPage from './pages/WalletsPage';
import SecurityPage from './pages/SecurityPage';
import DevelopersPage from './pages/DevelopersPage';
import FaqPage from './pages/FaqPage';
import GithubPage from './pages/GithubPage';
import DownloadsPage from './pages/DownloadsPage';

const ROUTES = [
  { path: '/', label: 'Introduction' },
  { path: '/get-started', label: 'Get started' },
  { path: '/wallets', label: 'Wallets' },
  { path: '/security', label: 'Security' },
  { path: '/developers', label: 'Developers' },
  { path: '/faq', label: 'FAQ' },
  { path: '/github', label: 'GitHub' },
  { path: '/downloads', label: 'Downloads' },
];

function getRoute(): string {
  const raw = window.location.hash.replace(/^#/, '') || '/';
  return ROUTES.some((r) => r.path === raw) ? raw : '/';
}

export default function App() {
  const [route, setRoute] = useState<string>(getRoute);
  const [menuOpen, setMenuOpen] = useState(false);
  const [dragged, setDragged] = useState(false);
  const [resetSignal, setResetSignal] = useState(0);
  const [pulseKey, setPulseKey] = useState(0);

  const navigate = useCallback((path: string) => {
    window.location.hash = `#${path}`;
    setRoute(path);
    setMenuOpen(false);
    window.scrollTo({ top: 0, behavior: 'smooth' });
  }, []);

  useEffect(() => {
    const onHash = () => setRoute(getRoute());
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, []);

  const activeIdx = Math.max(0, ROUTES.findIndex((r) => r.path === route));

  return (
    <>
      <Scene3D
        active={activeIdx}
        pulseKey={pulseKey}
        onDragChange={setDragged}
        resetSignal={resetSignal}
      />

      <header>
        <div className="nav">
          <a
            className="brand"
            href="#/"
            onClick={(e) => { e.preventDefault(); navigate('/'); }}
          >
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" aria-hidden="true">
              <rect width="120" height="120" rx="24" fill="#FF8A3D" />
              <path d="M43 26 60 43 43 60 26 43Z" fill="#070A12" />
              <path d="M77 26 94 43 77 60 60 43Z" fill="#070A12" />
              <path d="M43 60 60 77 43 94 26 77Z" fill="#070A12" />
            </svg>
            <span>SUD Chain</span>
          </a>

          <nav className={`nav-links ${menuOpen ? 'open' : ''}`} aria-label="Main navigation">
            {ROUTES.slice(0, 7).map((r) => (
              <button
                key={r.path}
                type="button"
                className={route === r.path ? 'active' : ''}
                onClick={() => navigate(r.path)}
              >
                {r.label}
              </button>
            ))}
          </nav>

          <div className="nav-actions">
            <button type="button" className="btn" onClick={() => navigate('/downloads')}>Downloads</button>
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

      <main className="page-shell">
        {route === '/' && <IntroPage onNavigate={navigate} />}
        {route === '/get-started' && <GetStartedPage onNavigate={navigate} />}
        {route === '/wallets' && <WalletsPage onNavigate={navigate} />}
        {route === '/security' && <SecurityPage />}
        {route === '/developers' && <DevelopersPage />}
        {route === '/faq' && <FaqPage onPulse={() => setPulseKey((p) => p + 1)} />}
        {route === '/github' && <GithubPage />}
        {route === '/downloads' && <DownloadsPage />}
      </main>

      <button
        type="button"
        className="inspect-hud"
        onClick={() => { setResetSignal((n) => n + 1); setDragged(false); }}
      >
        {dragged ? '[ RESET ANGLE ]' : 'DRAG TO INSPECT 3D'}
      </button>
    </>
  );
}
