import { useEffect, useRef, useState } from 'react';
import * as alphaTab from '@coderline/alphatab';
import { api } from '../api';
import { createSettings, scoreTracks } from '../lib/alpha';
import { formatMs, instrumentLabel } from '../lib/format';
import type { Song } from '../types';

interface Props {
  song: Song;
  onBack: () => void;
  onNotify: (message: string) => void;
}

interface ViewTrack {
  name: string;
  instrument: string;
}

function applySelectedTrack(at: any, score: any, idx: number) {
  const list = scoreTracks(score);
  const track = list[idx];
  if (!track) return;
  at.renderTracks([track]);
  list.forEach((t: any, i: number) => {
    try {
      at.changeTrackMute([t], i !== idx);
    } catch {
      /* el reproductor aún no está listo */
    }
  });
}

export default function PracticeView({ song, onBack, onNotify }: Props) {
  const hostRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const apiRef = useRef<any>(null);
  const scoreRef = useRef<any>(null);

  const [tracks, setTracks] = useState<ViewTrack[]>([]);
  const [trackIndex, setTrackIndex] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [playing, setPlaying] = useState(false);
  const [time, setTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [speed, setSpeed] = useState(1);
  const [looping, setLooping] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError('');
    setTracks([]);
    setPlaying(false);
    setTime(0);
    setDuration(0);
    setSpeed(1);
    setLooping(false);
    setTrackIndex(0);

    api
      .getTabData(song.id)
      .then(({ data }) => {
        if (cancelled || !hostRef.current) return;
        const settings = createSettings();
        (settings.player as any).scrollElement = scrollRef.current ?? 'html';
        const at = new alphaTab.AlphaTabApi(hostRef.current, settings);
        apiRef.current = at;

        at.scoreLoaded.on((score: any) => {
          if (cancelled) return;
          scoreRef.current = score;
          const list = scoreTracks(score);
          const viewTracks: ViewTrack[] = list.map((t: any, i: number) => ({
            name: String(t.name || t.shortName || `Pista ${i + 1}`),
            instrument: song.tracks[i]?.instrument ?? 'other',
          }));
          setTracks(viewTracks);
          setDuration(Number(at.endTime) || 0);
          setLoading(false);
          if (list.length > 0) applySelectedTrack(at, score, 0);
        });
        at.playerStateChanged.on((e: any) => {
          const playingState = (alphaTab as any).synth?.PlayerState?.Playing ?? 1;
          if (!cancelled) setPlaying(e.state === playingState);
        });
        at.playerPositionChanged.on((e: any) => {
          if (cancelled) return;
          setTime(Number(e.currentTime) || 0);
          if (Number(e.endTime) > 0) setDuration(Number(e.endTime));
        });
        at.error.on((err: any) => {
          if (cancelled) return;
          setError(String(err?.message ?? err));
          setLoading(false);
        });
        at.load(new Uint8Array(data));
      })
      .catch((err) => {
        if (!cancelled) {
          setError(String(err));
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
      const at = apiRef.current;
      apiRef.current = null;
      scoreRef.current = null;
      try {
        at?.destroy();
      } catch {
        /* noop */
      }
    };
  }, [song.id]);

  function selectTrack(idx: number) {
    setTrackIndex(idx);
    const at = apiRef.current;
    const score = scoreRef.current;
    if (at && score) applySelectedTrack(at, score, idx);
  }

  function togglePlay() {
    try {
      apiRef.current?.playPause();
    } catch (err) {
      onNotify(`No se pudo reproducir: ${String(err)}`);
    }
  }

  function handleStop() {
    try {
      apiRef.current?.stop();
    } catch {
      /* noop */
    }
    setTime(0);
    setPlaying(false);
  }

  function handleSpeed(value: number) {
    setSpeed(value);
    try {
      if (apiRef.current) apiRef.current.playbackSpeed = value;
    } catch {
      /* noop */
    }
  }

  function toggleLoop() {
    const next = !looping;
    setLooping(next);
    try {
      if (apiRef.current) apiRef.current.isLooping = next;
    } catch {
      /* noop */
    }
  }

  const progress = duration > 0 ? Math.min(100, Math.max(0, (time / duration) * 100)) : 0;

  return (
    <div className="view-inner wide">
      <header className="practice-head">
        <div>
          <button type="button" className="btn btn-ghost btn-sm" onClick={onBack}>← Biblioteca</button>
          <span className="eyebrow">Práctica</span>
          <h1>{song.title}</h1>
          <p className="subtitle">{song.artist || 'Artista desconocido'} · tab .{song.tabFormat} · render y sonido con alphaTab</p>
        </div>
      </header>

      {tracks.length > 0 && (
        <div className="track-bar" role="group" aria-label="Pistas del tab">
          <span className="filter-label">Pistas</span>
          {tracks.map((t, i) => (
            <button key={i} type="button" className="track-tab" aria-pressed={i === trackIndex} onClick={() => selectTrack(i)}>
              <strong>{t.name}</strong>
              <small>{instrumentLabel(t.instrument)}</small>
            </button>
          ))}
        </div>
      )}

      {error && <div className="banner-error" role="alert">{error}</div>}

      <div className="card viewer">
        {loading && <div className="viewer-loading">Cargando tablatura…</div>}
        <div className="tab-scroll" ref={scrollRef}>
          <div ref={hostRef} className="alpha-host" />
        </div>
      </div>

      <div className="card transport" aria-label="Controles de reproducción">
        <div className="transport-row">
          <div className="transport-buttons">
            <button type="button" className="btn btn-secondary" onClick={handleStop} aria-label="Detener">■</button>
            <button type="button" className="btn btn-primary btn-play" onClick={togglePlay} aria-label={playing ? 'Pausar' : 'Reproducir'}>
              {playing ? '❚❚' : '▶'}
            </button>
            <button type="button" className="btn btn-secondary toggle-btn" aria-pressed={looping} onClick={toggleLoop}>Bucle</button>
          </div>
          <div className="seek-wrap">
            <div className="time-row"><strong>{formatMs(time)}</strong> / {formatMs(duration)}</div>
            <div className="progress-line" aria-hidden="true"><span style={{ width: `${progress}%` }} /></div>
          </div>
        </div>
        <div className="transport-row transport-row-2">
          <label className="speed-wrap">
            Velocidad
            <input type="range" min="0.5" max="1.25" step="0.05" value={speed} onChange={(e) => handleSpeed(Number(e.target.value))} />
            <output>{speed.toFixed(2)}×</output>
          </label>
          <span className="hint">Puedes cambiar de pista para ver y escuchar solo ese instrumento de la tab.</span>
        </div>
      </div>
    </div>
  );
}
