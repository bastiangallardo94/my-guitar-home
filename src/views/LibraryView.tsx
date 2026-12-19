import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { formatPracticeTime } from '../lib/practiceTools';
import { initials, instrumentLabel, normalizeInstrument } from '../lib/format';
import type { ParsedTab } from '../lib/alpha';
import { findAnyPreset, loadUserPresets, presetForSong } from '../lib/rig';
import { useI18n } from '../lib/i18n';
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
  const { t } = useI18n();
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

  async function importBytes(fileName: string, bytes: Uint8Array): Promise<boolean> {
    // alphaTab se carga bajo demanda: solo al importar o abrir Práctica.
    let meta: ParsedTab = { title: fileName.replace(/\.[^.]+$/, ''), artist: '', tracks: [] };
    try {
      const { parseTabMetadata } = await import('../lib/alpha');
      meta = parseTabMetadata(bytes);
    } catch (err) {
      onNotify(t('No se pudo leer «{name}» como tab: {err}', { name: fileName, err: String(err) }));
      return false;
    }
    await api.importTab({
      fileName,
      data: bytes,
      title: meta.title || fileName.replace(/\.[^.]+$/, ''),
      artist: meta.artist,
      tracks: meta.tracks.map((t) => ({ ...t, instrument: normalizeInstrument(t.instrument) })),
    });
    return true;
  }

  async function handleFiles(files: FileList | null) {
    if (!files || files.length === 0) return;
    setBusy(true);
    let imported = 0;
    for (const file of Array.from(files)) {
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        if (await importBytes(file.name, bytes)) imported += 1;
      } catch (err) {
        onNotify(t('Error al importar «{name}»: {err}', { name: file.name, err: String(err) }));
      }
    }
    await onRefresh();
    setBusy(false);
    if (inputRef.current) inputRef.current.value = '';
    if (imported > 0) onNotify(imported === 1 ? t('Tab importada a tu biblioteca.') : t('{count} tabs importadas a tu biblioteca.', { count: imported }));
  }

  async function handleLatestDownload() {
    if (busy) return;
    setBusy(true);
    try {
      const info = await api.latestDownloadTab();
      if (!info) {
        onNotify(t('No se encontró ninguna tab descargada en la carpeta de descargas.'));
        return;
      }
      const bytes = await api.readDownloadTab(info.path);
      if (await importBytes(info.fileName, bytes)) {
        await onRefresh();
        onNotify(t('Importada la descarga más reciente: {name}', { name: info.fileName }));
      }
    } catch (err) {
      onNotify(t('No se pudo importar la última descarga: {err}', { err: String(err) }));
    } finally {
      setBusy(false);
    }
  }

  async function handleDelete(song: Song) {
    if (!window.confirm(t('¿Eliminar «{title}» de tu biblioteca? Se borrarán el tab, el audio vinculado y los stems generados en este equipo.', { title: song.title }))) return;
    try {
      await api.deleteSong(song.id);
      await onRefresh();
      onNotify(t('«{title}» eliminada.', { title: song.title }));
    } catch (err) {
      onNotify(t('No se pudo eliminar: {err}', { err: String(err) }));
    }
  }

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">{t('Tu música')}</span>
          <h1>{t('Biblioteca')}</h1>
          <p className="subtitle">{t('Tus tabs locales. Importa archivos Guitar Pro, MusicXML, Capella o alphaTex y practícalos con alphaTab.')}</p>
        </div>
        <div className="head-actions">
          <input ref={inputRef} type="file" accept={ACCEPT} multiple hidden onChange={(e) => void handleFiles(e.target.files)} />
          <button type="button" className="btn btn-secondary" disabled={busy} onClick={() => void handleLatestDownload()}>
            {t('Importar última descarga')}
          </button>
          <button type="button" className="btn btn-primary" disabled={busy} onClick={() => inputRef.current?.click()}>
            {busy ? t('Importando…') : t('+ Importar tab')}
          </button>
        </div>
      </header>

      <div className="notice">
        <strong>{t('Formatos:')}</strong>&nbsp;{t('.gp3–.gp8, .gpx, .gp, .musicxml, .mxl, .capx, .alphatex. Los archivos se copian a la carpeta local de la app; nada se sube a internet.')}
      </div>

      {error && <div className="banner-error" role="alert">{t(error)}</div>}

      {loading ? (
        <div className="empty-state">{t('Cargando biblioteca…')}</div>
      ) : songs.length === 0 ? (
        <div className="empty-state card">
          <span className="empty-ic" aria-hidden="true">♪</span>
          <h2>{t('Aún no hay canciones')}</h2>
          <p>{t('Importa una tab desde tu computador para empezar a practicar. También puedes buscarlas en el catálogo y enlazar a Songsterr.')}</p>
          <button type="button" className="btn btn-primary" onClick={() => inputRef.current?.click()}>{t('Importar mi primera tab')}</button>
        </div>
      ) : (
        <ul className="song-grid">
          {songs.map((song) => (
            <li key={song.id} className="card song-card">
              <div className="song-cover" aria-hidden="true"><span className="initials">{initials(song.title)}</span><span className="fmt-badge">.{song.tabFormat}</span></div>
              <div className="song-body">
                <h2 className="song-title">{song.title}</h2>
                <p className="song-artist">{song.artist || t('Artista desconocido')}</p>
                {statsMap[song.id] && statsMap[song.id].totalMs > 0 && (
                  <p className="song-stats">
                    {t('Practicado {time}', { time: formatPracticeTime(statsMap[song.id].totalMs) })}
                    {statsMap[song.id].sessions > 1 ? t(' · {count} sesiones', { count: statsMap[song.id].sessions }) : ''}
                    {statsMap[song.id].maxSpeed > 0 ? t(' · máx {speed}×', { speed: statsMap[song.id].maxSpeed.toFixed(2) }) : ''}
                  </p>
                )}
                <div className="chips">
                  {song.tracks.map((tr) => <span key={tr.id} className="chip">{t(instrumentLabel(tr.instrument))}</span>)}
                  {song.hasStems ? (
                    <span className="chip chip-ok">{t('Stems listos')}</span>
                  ) : song.hasAudio ? (
                    <span className="chip chip-info">{t('Con audio')}</span>
                  ) : (
                    <span className="chip">{t('Solo tab')}</span>
                  )}
                  {(() => {
                    const assigned = presetForSong(song.id);
                    return assigned && findAnyPreset(assigned, loadUserPresets()) ? (
                      <span className="chip chip-rig">{t('Rig: {name}', { name: t(assigned) })}</span>
                    ) : null;
                  })()}
                </div>
                <div className="song-actions">
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => onPractice(song)}>{t('Practicar')}</button>
                  <button type="button" className="btn btn-ghost btn-sm" onClick={() => void handleDelete(song)} aria-label={t('Eliminar {name}', { name: song.title })}>{t('Eliminar')}</button>
                </div>
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
