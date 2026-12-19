import { useMemo, useState } from 'react';
import { api } from '../api';
import { catalogInstruments, difficultyLabel, instrumentLabel, normalizeText, tuningName } from '../lib/format';
import { useI18n } from '../lib/i18n';
import type { CatalogSong, Instrument, Song } from '../types';

interface Props {
  songs: Song[];
  onPractice: (song: Song) => void;
  onNotify: (message: string) => void;
}

const INSTRUMENTS: { value: string; label: string }[] = [
  { value: 'all', label: 'Todos' },
  { value: 'guitar', label: 'Guitarra' },
  { value: 'bass', label: 'Bajo' },
  { value: 'drums', label: 'Batería' },
];

const DIFFICULTIES: { value: string; label: string }[] = [
  { value: '', label: 'Todas' },
  { value: '0', label: 'Fácil (1–2)' },
  { value: '1', label: 'Intermedia (3–5)' },
  { value: '2', label: 'Difícil (6–8)' },
];

export default function SearchView({ songs, onPractice, onNotify }: Props) {
  const { t } = useI18n();
  const [query, setQuery] = useState('');
  const [inst, setInst] = useState('all');
  const [difficulty, setDifficulty] = useState('');
  const [results, setResults] = useState<CatalogSong[]>([]);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState('');
  const [searched, setSearched] = useState(false);

  const localMatches = useMemo(() => {
    const q = normalizeText(query.trim());
    if (!q) return [];
    return songs.filter((s) => {
      const haystack = normalizeText(`${s.title} ${s.artist}`);
      const instOk = inst === 'all' || s.tracks.some((t) => t.instrument === inst);
      return haystack.includes(q) && instOk;
    });
  }, [query, inst, songs]);

  async function runSearch(e?: React.FormEvent) {
    e?.preventDefault();
    const q = query.trim();
    if (!q) return;
    setSearching(true);
    setError('');
    setSearched(true);
    try {
      const found = await api.searchCatalog(q, inst === 'all' ? undefined : inst, difficulty === '' ? undefined : Number(difficulty));
      setResults(found);
    } catch (err) {
      setResults([]);
      setError(String(err));
    } finally {
      setSearching(false);
    }
  }

  async function openExternal(url: string) {
    try {
      await api.openExternal(url);
    } catch (err) {
      onNotify(t('No se pudo abrir el navegador: {err}', { err: String(err) }));
    }
  }

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">{t('Explorar')}</span>
          <h1>{t('Buscar tabs')}</h1>
          <p className="subtitle">{t('Encuentra canciones en tu biblioteca y en el catálogo público de Songsterr. El catálogo sirve para descubrir y abrir la ficha en Songsterr; para practicar dentro de la app, importa el archivo o usa tu biblioteca.')}</p>
        </div>
      </header>

      <div className="notice">
        {t('¿Tienes Songsterr Plus? Abre la canción en Songsterr, despliega el panel del reproductor y elige Download tab → Guitar Pro o MusicXML; después pulsa «Importar última descarga» en Biblioteca. La app no automatiza descargas de Songsterr.')}
      </div>

      <form className="card search-card" onSubmit={(e) => void runSearch(e)}>
        <div className="search-row">
          <input
            type="search"
            className="input search-input"
            placeholder={t('Busca por canción o artista…')}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label={t('Buscar canciones o artistas')}
          />
          <button type="submit" className="btn btn-primary" disabled={searching || !query.trim()}>{searching ? t('Buscando…') : t('Buscar')}</button>
        </div>
        <div className="filter-row">
          <div className="segmented" role="group" aria-label={t('Instrumento')}>
            {INSTRUMENTS.map((i) => (
              <button key={i.value} type="button" aria-pressed={inst === i.value} onClick={() => setInst(i.value)}>{t(i.label)}</button>
            ))}
          </div>
          <select className="select" value={difficulty} onChange={(e) => setDifficulty(e.target.value)} aria-label={t('Dificultad')}>
            {DIFFICULTIES.map((d) => <option key={d.value} value={d.value}>{t(d.label)}</option>)}
          </select>
        </div>
      </form>

      {searched && (
        <section className="results-section" aria-live="polite">
          <h2 className="section-h">{t('Tu biblioteca')}</h2>
          {localMatches.length === 0 ? (
            <p className="hint">{t('Sin coincidencias locales para «{query}».', { query })}</p>
          ) : (
            <ul className="result-list">
              {localMatches.map((song) => (
                <li key={song.id} className="card result-row">
                  <div className="result-main">
                    <strong>{song.title}</strong>
                    <span className="muted">{song.artist || t('Artista desconocido')}</span>
                    <div className="chips">{song.tracks.map((tr) => <span key={tr.id} className="chip">{t(instrumentLabel(tr.instrument))}</span>)}</div>
                  </div>
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => onPractice(song)}>{t('Practicar')}</button>
                </li>
              ))}
            </ul>
          )}

          <h2 className="section-h">{t('Catálogo Songsterr')}</h2>
          {error && <div className="banner-error" role="alert">{t(error)}</div>}
          {searching ? (
            <p className="hint">{t('Consultando el catálogo…')}</p>
          ) : results.length === 0 && !error ? (
            <p className="hint">{t('Sin resultados en el catálogo.')}</p>
          ) : (
            <ul className="result-list">
              {results.map((song) => (
                <li key={`${song.songId}-${song.revisionId ?? 0}`} className="card result-row">
                  <div className="result-main">
                    <strong>{song.title}</strong>
                    <span className="muted">{song.artist}</span>
                    <div className="chips">
                      {catalogInstruments(song).map((i: string) => <span key={i} className="chip">{t(instrumentLabel(i as Instrument))}</span>)}
                      {tuningName(song.tuning) && <span className="chip">{t('Afinación {tuning}', { tuning: tuningName(song.tuning) ?? '' })}</span>}
                      <span className="chip">{t('Dificultad {difficulty}', { difficulty: difficultyLabel(song.difficulty) })}</span>
                    </div>
                  </div>
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void openExternal(song.url)}>{t('Ver en Songsterr ↗')}</button>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
