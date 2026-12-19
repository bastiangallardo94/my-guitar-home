import { Suspense, lazy, useCallback, useEffect, useState } from 'react';
import { api, isTauri } from './api';
import { useI18n } from './lib/i18n';
import LibraryView from './views/LibraryView';
import type { Song } from './types';

// Vistas cargadas bajo demanda: la biblioteca inicial no descarga alphaTab ni
// el resto de la app hasta que se necesita cada vista.
const PracticeView = lazy(() => import('./views/PracticeView'));
const RigView = lazy(() => import('./views/RigView'));
const SearchView = lazy(() => import('./views/SearchView'));
const SettingsView = lazy(() => import('./views/SettingsView'));

type View = 'buscar' | 'biblioteca' | 'practica' | 'guitarra' | 'ajustes';

const NAV: { id: View; label: string }[] = [
  { id: 'buscar', label: 'Buscar' },
  { id: 'biblioteca', label: 'Biblioteca' },
  { id: 'practica', label: 'Práctica' },
  { id: 'guitarra', label: 'Guitarra' },
];

export default function App() {
  const { t } = useI18n();
  const [view, setView] = useState<View>('biblioteca');
  const [songs, setSongs] = useState<Song[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [currentSong, setCurrentSong] = useState<Song | null>(null);
  const [toast, setToast] = useState('');

  const notify = useCallback((message: string) => {
    setToast(message);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(''), 5000);
    return () => window.clearTimeout(id);
  }, [toast]);

  const refreshSongs = useCallback(async () => {
    try {
      const list = await api.listSongs();
      setSongs(list);
      setError('');
      setCurrentSong((prev) => (prev ? list.find((s) => s.id === prev.id) ?? prev : prev));
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!isTauri()) {
      setLoading(false);
      setError('Esta app necesita ejecutarse dentro de Tauri (npm run tauri dev). El navegador no tiene acceso a la biblioteca ni al audio.');
      return;
    }
    void refreshSongs();
  }, [refreshSongs]);

  function openSong(song: Song) {
    setCurrentSong(song);
    setView('practica');
  }

  const practiceSong = currentSong ?? songs[0] ?? null;

  return (
    <div className="app">
      <a
        className="skip-link"
        href="#main"
        onClick={() => {
          const main = document.getElementById('main');
          main?.focus();
        }}
      >
        {t('Saltar al contenido')}
      </a>
      <header className="topbar">
        <button type="button" className="brand" onClick={() => setView('biblioteca')}>
          <span className="brand-mark" aria-hidden="true">♪</span>
          <span className="brand-text"><strong>My Guitar</strong><span>Home</span></span>
          <span className="sr-only">{t('— ir a Biblioteca')}</span>
        </button>
        <nav className="top-nav" aria-label={t('Principal')}>
          <ul className="nav-list">
            {NAV.map((item) => (
              <li key={item.id}>
                <button
                  type="button"
                  className="nav-item"
                  aria-current={view === item.id ? 'page' : undefined}
                  onClick={() => setView(item.id)}
                >
                  {t(item.label)}
                  {item.id === 'biblioteca' && <span className="nav-badge">{songs.length}</span>}
                </button>
              </li>
            ))}
          </ul>
        </nav>
        <div className="top-spacer" />
        <div className="top-tools">
          {practiceSong && (
            <button type="button" className="now-chip" onClick={() => setView('practica')}>
              <span className="now-chip-text"><strong>{practiceSong.title}</strong><small>{practiceSong.artist || t('Artista desconocido')}</small></span>
              <span className="sr-only">{t('— Ir a Práctica')}</span>
            </button>
          )}
          <button type="button" className={`icon-btn ${view === 'ajustes' ? 'is-active' : ''}`} onClick={() => setView('ajustes')} aria-label={t('Ajustes')} title={t('Ajustes')}>⚙</button>
        </div>
      </header>

      <main className="main" id="main" tabIndex={-1}>
        {error && view === 'biblioteca' && <div className="global-error" role="alert">{t(error)}</div>}

        <Suspense fallback={<div className="empty-state">{t('Cargando…')}</div>}>
          {view === 'buscar' && <SearchView songs={songs} onPractice={openSong} onNotify={notify} />}
          {view === 'biblioteca' && (
            <LibraryView songs={songs} loading={loading} error="" onRefresh={refreshSongs} onPractice={openSong} onNotify={notify} />
          )}
          {view === 'practica' && (
            practiceSong ? (
              <PracticeView
                key={practiceSong.id}
                song={practiceSong}
                onBack={() => {
                  setView('biblioteca');
                  void refreshSongs();
                }}
                onOpenRig={() => setView('guitarra')}
                onNotify={notify}
              />
            ) : (
              <div className="view-inner">
                <div className="empty-state card">
                  <span className="empty-ic" aria-hidden="true">♪</span>
                  <h2>{t('Elige una canción para practicar')}</h2>
                  <p>{t('Tu biblioteca está vacía. Importa una tab para empezar.')}</p>
                  <button type="button" className="btn btn-primary" onClick={() => setView('biblioteca')}>{t('Ir a Biblioteca')}</button>
                </div>
              </div>
            )
          )}
          {view === 'guitarra' && <RigView onNotify={notify} currentSong={currentSong} />}
          {view === 'ajustes' && <SettingsView onNotify={notify} />}
        </Suspense>
      </main>

      {toast && (
        <div className="toast" role="status" aria-live="polite" aria-atomic="true">
          <span>{toast}</span>
          <button type="button" onClick={() => setToast('')} aria-label={t('Cerrar notificación')}>×</button>
        </div>
      )}
    </div>
  );
}
