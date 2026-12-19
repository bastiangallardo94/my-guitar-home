import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { formatPracticeTime } from '../lib/practiceTools';
import { initials, instrumentLabel, normalizeInstrument } from '../lib/format';
import { parseTabMetadata } from '../lib/alpha';
import { findAnyPreset, loadUserPresets, presetForSong } from '../lib/rig';
import type { PracticeStats, Song } from '../types';

interface Props {
  songs: Song[];
  loading: boolean;
  error: string;
  onRefresh: () => Promise<void>;
  onPractice: (song: Song) => void;
  onNotify: (message: string) => void;
}

const ACCEPT = '.gp,.gp3,.gp4,.gp5,.gp6,.gpx,.musicxml,.mxl,.xml,.capx,.alphatex,.tex';

export default function LibraryView({ songs, loading, error, onRefresh, onPractice, onNotify }: Props) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [statsMap, setStatsMap] = useState<Record<string, PracticeStats>>({});

  useEffect(() => {
    let cancelled = false;
    api
      .listPracticeStats()
      .then((list) => {
        if (cancelled) return;
        const map: Record<string, PracticeStats> = {};
        for (const st of list) map[st.songId] = st;
        setStatsMap(map);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [songs]);

  async function handleFiles(files: FileList | null) {
    if (!files || files.length === 0) return;
    setBusy(true);
    let imported = 0;
    for (const file of Array.from(files)) {
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        let meta = { title: file.name.replace(/\.[^.]+$/, ''), artist: '', tracks: [] as ReturnType<typeof parseTabMetadata>['tracks'] };
        try {
          meta = parseTabMetadata(bytes);
        } catch (err) {
          onNotify(`No se pudo leer «${file.name}» como tab: ${String(err)}`);
          continue;
        }
        await api.importTab({
          fileName: file.name,
          data: Array.from(bytes),
          title: meta.title || file.name.replace(/\.[^.]+$/, ''),
          artist: meta.artist,
          tracks: meta.tracks.map((t) => ({ ...t, instrument: normalizeInstrument(t.instrument) })),
        });
        imported += 1;
      } catch (err) {
        onNotify(`Error al importar «${file.name}»: ${String(err)}`);
      }
    }
    await onRefresh();
    setBusy(false);
    if (inputRef.current) inputRef.current.value = '';
    if (imported > 0) onNotify(imported === 1 ? 'Tab importada a tu biblioteca.' : `${imported} tabs importadas a tu biblioteca.`);
  }

  async function handleDelete(song: Song) {
    if (!window.confirm(`¿Eliminar «${song.title}» de tu biblioteca? Se borrarán el tab, el audio vinculado y los stems generados en este equipo.`)) return;
    try {
      await api.deleteSong(song.id);
      await onRefresh();
      onNotify(`«${song.title}» eliminada.`);
    } catch (err) {
      onNotify(`No se pudo eliminar: ${String(err)}`);
    }
  }

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">Tu música</span>
          <h1>Biblioteca</h1>
          <p className="subtitle">Tus tabs locales. Importa archivos Guitar Pro, MusicXML, Capella o alphaTex y practícalos con alphaTab.</p>
        </div>
        <div className="head-actions">
          <input ref={inputRef} type="file" accept={ACCEPT} multiple hidden onChange={(e) => void handleFiles(e.target.files)} />
          <button type="button" className="btn btn-primary" disabled={busy} onClick={() => inputRef.current?.click()}>
            {busy ? 'Importando…' : '+ Importar tab'}
          </button>
        </div>
      </header>

      <div className="notice">
        <strong>Formatos:</strong>&nbsp;.gp3–.gp8, .gpx, .gp, .musicxml, .mxl, .capx, .alphatex. Los archivos se copian a la carpeta local de la app; nada se sube a internet.
      </div>

      {error && <div className="banner-error" role="alert">{error}</div>}

      {loading ? (
        <div className="empty-state">Cargando biblioteca…</div>
      ) : songs.length === 0 ? (
        <div className="empty-state card">
          <span className="empty-ic" aria-hidden="true">♪</span>
          <h2>Aún no hay canciones</h2>
          <p>Importa una tab desde tu computador para empezar a practicar. También puedes buscarlas en el catálogo y enlazar a Songsterr.</p>
          <button type="button" className="btn btn-primary" onClick={() => inputRef.current?.click()}>Importar mi primera tab</button>
        </div>
      ) : (
        <ul className="song-grid">
          {songs.map((song) => (
            <li key={song.id} className="card song-card">
              <div className="song-cover" aria-hidden="true"><span className="initials">{initials(song.title)}</span><span className="fmt-badge">.{song.tabFormat}</span></div>
              <div className="song-body">
                <h2 className="song-title">{song.title}</h2>
                <p className="song-artist">{song.artist || 'Artista desconocido'}</p>
                {statsMap[song.id] && statsMap[song.id].totalMs > 0 && (
                  <p className="song-stats">
                    Practicado {formatPracticeTime(statsMap[song.id].totalMs)}
                    {statsMap[song.id].sessions > 1 ? ` · ${statsMap[song.id].sessions} sesiones` : ''}
                    {statsMap[song.id].maxSpeed > 0 ? ` · máx ${statsMap[song.id].maxSpeed.toFixed(2)}×` : ''}
                  </p>
                )}
                <div className="chips">
                  {song.tracks.map((t) => <span key={t.id} className="chip">{instrumentLabel(t.instrument)}</span>)}
                  {song.hasStems ? (
                    <span className="chip chip-ok">Stems listos</span>
                  ) : song.hasAudio ? (
                    <span className="chip chip-info">Con audio</span>
                  ) : (
                    <span className="chip">Solo tab</span>
                  )}
                  {(() => {
                    const assigned = presetForSong(song.id);
                    return assigned && findAnyPreset(assigned, loadUserPresets()) ? (
                      <span className="chip chip-rig">Rig: {assigned}</span>
                    ) : null;
                  })()}
                </div>
                <div className="song-actions">
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => onPractice(song)}>Practicar</button>
                  <button type="button" className="btn btn-ghost btn-sm" onClick={() => void handleDelete(song)} aria-label={`Eliminar ${song.title}`}>Eliminar</button>
                </div>
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
