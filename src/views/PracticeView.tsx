import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { save } from '@tauri-apps/plugin-dialog';
import { getCurrentWindow } from '@tauri-apps/api/window';
import * as alphaTab from '@coderline/alphatab';
import { api, isTauri } from '../api';
import { createSettings, loadSoundFontUrl, scoreTracks, type PlaybackSource } from '../lib/alpha';
import { formatMs, instrumentLabel } from '../lib/format';
import { loadAudioPrefs } from '../lib/audioPrefs';
import {
  findAnyPreset,
  loadStoredRig,
  loadUserPresets,
  nodesFromAnyPreset,
  presetForSong,
  storeRig,
  themeForAnyPreset,
  toFxSpecs,
} from '../lib/rig';
import QuickRigModal from '../components/QuickRigModal';
import PracticeIcon from '../components/PracticeIcons';
import {
  STEM_MODELS,
  applyMixPreset,
  formatModelName,
  loadStoredMix,
  pushMixToEngine,
  storeMixSoon,
  stemLabel,
  type MixPreset,
  type StemMix,
  type StemMixState,
} from '../lib/stems';
import {
  ClickEngine,
  loadPracticeTools,
  statsSummary,
  storePracticeTools,
  type PracticeToolsSettings,
} from '../lib/practiceTools';
import { loadYouTubeApi, parseYouTubeId } from '../lib/youtube';
import { useI18n } from '../lib/i18n';
import type { AudioInfo, PlayerInfo, PracticeStats, Song, StemJobStatus } from '../types';

interface Props {
  song: Song;
  onBack: () => void;
  onOpenRig: () => void;
  onNotify: (message: string) => void;
}

interface ViewTrack {
  name: string;
  instrument: string;
}

interface LoopPoint {
  tick: number;
  ms: number;
}

interface BarBeatInfo {
  bar: number;
  barIndex: number;
  beat: number;
  beatsInBar: number;
}

const QUARTER_TICKS = 960;

/** Convierte un tick de alphaTab en compás/tiempo usando los compases maestros. */
function barBeatForTick(tickValue: number, score: any): BarBeatInfo | null {
  const bars = score?.masterBars;
  if (!bars || !bars.length) return null;
  let start = 0;
  for (let i = 0; i < bars.length; i += 1) {
    const mb = bars[i];
    const num = Math.max(1, Number(mb?.timeSignatureNumerator) || 4);
    const den = Math.max(1, Number(mb?.timeSignatureDenominator) || 4);
    const barTicks = num * (4 / den) * QUARTER_TICKS;
    if (tickValue < start + barTicks || i === bars.length - 1) {
      const beatTicks = (4 / den) * QUARTER_TICKS;
      const rel = Math.max(0, tickValue - start);
      const beat = Math.min(num, Math.floor(rel / Math.max(1, beatTicks)) + 1);
      const barNum = Number(mb?.barNumber);
      return {
        bar: Number.isFinite(barNum) && barNum > 0 ? barNum : i + 1,
        barIndex: i,
        beat,
        beatsInBar: num,
      };
    }
    start += barTicks;
  }
  return null;
}

const EMPTY_STEMS: StemJobStatus = {
  status: 'none',
  pct: 0,
  stage: '',
  error: null,
  modelId: null,
  stems: [],
};

const AUDIO_ACCEPT = '.mp3,.flac,.wav,.ogg,.m4a,.aac,.opus,audio/*';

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

/** Exporta el MIDI de una pista del score (alphaTab) como SMF tipo 0 para el synth nativo. */
function buildTrackMidi(score: any, settings: alphaTab.Settings, trackIndex: number): Uint8Array {
  const midi = (alphaTab as any).midi;
  const full = new midi.MidiFile();
  full.format = 1;
  const handler = new midi.AlphaSynthMidiFileHandler(full, true);
  const generator = new midi.MidiFileGenerator(score, settings, handler);
  generator.generate();
  const filtered = new midi.MidiFile();
  filtered.format = 0;
  filtered.division = full.division;
  const types = midi.MidiEventType;
  const keepMeta = new Set([types.TimeSignature, types.TempoChange]);
  for (const ev of full.events) {
    if (ev.track === trackIndex || keepMeta.has(ev.type)) filtered.addEvent(ev);
  }
  return filtered.toBinary();
}

export default function PracticeView({ song, onBack, onOpenRig, onNotify }: Props) {
  const { t } = useI18n();
  const hostRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const apiRef = useRef<any>(null);
  const scoreRef = useRef<any>(null);
  const audioInputRef = useRef<HTMLInputElement>(null);
  const atPlayingRef = useRef(false);
  const loopingRef = useRef(false);
  const lastPlayerPosRef = useRef(-1);
  const lastPlayerPlayingRef = useRef<boolean | null>(null);
  const finishedPollsRef = useRef(0);
  const speedRef = useRef(1);
  const clickEngine = useMemo(() => new ClickEngine(), []);
  const nextBeatRef = useRef(-1);
  const beatsPerBarRef = useRef(4);
  const transportRef = useRef({ tick: 0, bpm: 120, wallMs: 0 });
  const countInTimerRef = useRef<number | null>(null);
  const countingInRef = useRef(false);
  const trainerElapsedRef = useRef(0);
  const pendingPracticeMsRef = useRef(0);
  const practiceLastWallRef = useRef<number | null>(null);
  const practiceSessionOpenRef = useRef(false);
  const maxSpeedRef = useRef(0);
  const settingsRef = useRef<alphaTab.Settings | null>(null);
  const ytMountRef = useRef<HTMLDivElement>(null);
  const ytPlayerRef = useRef<any>(null);
  const ytReadyRef = useRef(false);
  const ytDurationRef = useRef(0);
  const ytStateRef = useRef(-1);
  const ytTimeMsRef = useRef(0);
  const attachHandlerRef = useRef<((durationMs: number) => void) | null>(null);
  const trackIndexRef = useRef(0);
  const synthRequestRef = useRef(0);

  const [tracks, setTracks] = useState<ViewTrack[]>([]);
  const [trackIndex, setTrackIndex] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [playing, setPlaying] = useState(false);
  const [time, setTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [speed, setSpeed] = useState(1);
  const [looping, setLooping] = useState(false);
  const [tick, setTick] = useState(0);
  const [barBeat, setBarBeat] = useState<BarBeatInfo | null>(null);
  const [loopA, setLoopA] = useState<LoopPoint | null>(null);
  const [loopB, setLoopB] = useState<LoopPoint | null>(null);
  const [tools, setTools] = useState<PracticeToolsSettings>(() => loadPracticeTools());
  const [countingIn, setCountingIn] = useState(false);
  const [stats, setStats] = useState<PracticeStats | null>(null);
  const toolsRef = useRef(tools);
  const [quickOpen, setQuickOpen] = useState(false);
  const [focusMode, setFocusModeState] = useState(false);
  type PracticePanel = 'tools' | 'view' | 'mix' | 'source' | 'shortcuts' | 'tracks';
  const [activePanel, setActivePanel] = useState<PracticePanel | null>(null);
  const [zoom, setZoom] = useState(() => {
    try {
      const raw = window.localStorage.getItem('mgh.practiceView.v1');
      const parsed = raw ? (JSON.parse(raw) as { zoom?: number }) : null;
      const z = Number(parsed?.zoom);
      return Number.isFinite(z) && z >= 0.85 && z <= 1.5 ? z : 1.15;
    } catch {
      return 1.15;
    }
  });
  const [nativeFallback, setNativeFallback] = useState(false);
  const [synthBusy, setSynthBusy] = useState(false);
  const [synthReady, setSynthReady] = useState(false);
  const [synthDurationMs, setSynthDurationMs] = useState(0);
  const focusModeRef = useRef(false);
  const zoomRef = useRef(zoom);
  const dragLoopRef = useRef<'a' | 'b' | null>(null);
  const shortcutHandlerRef = useRef<(e: KeyboardEvent) => void>(() => {});

  useEffect(() => {
    speedRef.current = speed;
  }, [speed]);

  useEffect(() => {
    zoomRef.current = zoom;
    try {
      window.localStorage.setItem('mgh.practiceView.v1', JSON.stringify({ zoom }));
    } catch {
      /* almacenamiento no disponible */
    }
  }, [zoom]);

  useEffect(() => {
    focusModeRef.current = focusMode;
    document.documentElement.classList.toggle('practice-focus-mode', focusMode);
    return () => {
      document.documentElement.classList.remove('practice-focus-mode');
    };
  }, [focusMode]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => shortcutHandlerRef.current(e);
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  useEffect(() => {
    toolsRef.current = tools;
  }, [tools]);

  /* Audio y separación de stems */
  const [audio, setAudio] = useState<AudioInfo | null>(null);
  const [audioBusy, setAudioBusy] = useState(false);
  const [stems, setStems] = useState<StemJobStatus>(EMPTY_STEMS);
  const [model, setModel] = useState('htdemucs_6s');
  const [stemsInfo, setStemsInfo] = useState<PlayerInfo | null>(null);
  const [loadingStems, setLoadingStems] = useState(false);
  const [mix, setMix] = useState<StemMixState>({});
  const [sourceChoice, setSourceChoice] = useState<'stems' | 'tab' | 'youtube' | null>(null);
  const [ytUrl, setYtUrl] = useState(() => {
    try {
      return window.localStorage.getItem(`mgh.youtube.${song.id}`) || '';
    } catch {
      return '';
    }
  });
  const [ytId, setYtId] = useState<string | null>(null);
  const [ytLoading, setYtLoading] = useState(false);
  const [ytError, setYtError] = useState('');
  const [ytReady, setYtReady] = useState(false);
  const [ytDurationMs, setYtDurationMs] = useState(0);
  const [ytState, setYtState] = useState(-1);
  const [exportFormat, setExportFormat] = useState<'wav' | 'flac' | 'mp3'>('wav');
  const [exportBusy, setExportBusy] = useState(false);
  const [sepStartedAt, setSepStartedAt] = useState<number | null>(null);
  const [elapsedSec, setElapsedSec] = useState(0);

  const stemsReady = stems.status === 'ready' && stems.stems.length > 0;
  const stemsKey = stemsReady
    ? `${song.id}|${stems.modelId ?? ''}|${stems.stems.map((s) => s.kind).join(',')}`
    : '';
  const youtubeSelected = sourceChoice === 'youtube' && ytReady && !!ytId;
  const effectiveSource: 'stems' | 'tab' | 'youtube' = youtubeSelected
    ? 'youtube'
    : stemsReady && sourceChoice !== 'tab' && sourceChoice !== 'youtube'
      ? 'stems'
      : 'tab';
  const alphaMode: 'stems' | 'tab-native' | 'tab-synth' | 'youtube' =
    effectiveSource === 'youtube'
      ? 'youtube'
      : effectiveSource === 'stems'
        ? 'stems'
        : nativeFallback
          ? 'tab-synth'
          : 'tab-native';
  const externalActive = alphaMode !== 'tab-synth';
  const nativeSpeedActive = alphaMode === 'stems' || alphaMode === 'tab-native';
  const stemKinds = stemsInfo?.stems?.length ? stemsInfo.stems : stems.stems.map((s) => s.kind);
  const hasGuitarStem = stemKinds.includes('guitar');
  const modelDef = STEM_MODELS.find((m) => m.id === model) ?? STEM_MODELS[0];

  const refreshStemStatus = useCallback(async () => {
    try {
      const st = await api.stemStatus(song.id);
      setStems(st);
      if (st.status === 'processing') setSepStartedAt((prev) => prev ?? Date.now());
      else setSepStartedAt(null);
    } catch {
      /* se reintentará con el polling o la próxima acción */
    }
  }, [song.id]);

  /* Si la canción tiene un rig asignado, se aplica al abrir la práctica */
  useEffect(() => {
    const assigned = presetForSong(song.id);
    if (!assigned) return;
    const users = loadUserPresets();
    if (!findAnyPreset(assigned, users)) return;
    const stored = loadStoredRig();
    if (stored.presetName === assigned) return;
    const nextNodes = nodesFromAnyPreset(assigned, users);
    const nextTheme = themeForAnyPreset(assigned, users) ?? stored.theme;
    storeRig({ presetName: assigned, nodes: nextNodes, theme: nextTheme });
    void api.setFxChain(toFxSpecs(nextNodes)).catch(() => undefined);
  }, [song.id]);

  /* Carga inicial de audio y estado de stems al cambiar de canción */
  useEffect(() => {
    let cancelled = false;
    setAudio(null);
    setStems(EMPTY_STEMS);
    setStemsInfo(null);
    setMix({});
    setSourceChoice(null);
    setSepStartedAt(null);
    setError('');
    api
      .getAudioInfo(song.id)
      .then((info) => {
        if (!cancelled) setAudio(info);
      })
      .catch((err) => {
        if (!cancelled) setError(t('No se pudo leer el estado del audio: {err}', { err: String(err) }));
      });
    void refreshStemStatus();
    return () => {
      cancelled = true;
    };
  }, [song.id, refreshStemStatus]);

  /* Estadísticas de práctica: carga al abrir la canción y guarda tiempo activo */
  useEffect(() => {
    let cancelled = false;
    pendingPracticeMsRef.current = 0;
    practiceLastWallRef.current = null;
    practiceSessionOpenRef.current = false;
    maxSpeedRef.current = 0;
    api
      .practiceStats(song.id)
      .then((s) => {
        if (!cancelled) setStats(s);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [song.id]);

  async function flushPractice(newSession?: boolean) {
    const delta = Math.round(pendingPracticeMsRef.current);
    if (delta < 500) return;
    pendingPracticeMsRef.current = 0;
    const session = newSession ?? !practiceSessionOpenRef.current;
    practiceSessionOpenRef.current = true;
    try {
      const updated = await api.recordPractice(song.id, delta, maxSpeedRef.current, session);
      setStats(updated);
    } catch {
      /* las estadísticas no deben interrumpir la práctica */
    }
  }

  useEffect(() => {
    if (!playing) return;
    practiceLastWallRef.current = Date.now();
    maxSpeedRef.current = Math.max(maxSpeedRef.current, speedRef.current);
    const id = window.setInterval(() => {
      const now = Date.now();
      const last = practiceLastWallRef.current ?? now;
      const delta = Math.max(0, Math.min(3000, now - last));
      practiceLastWallRef.current = now;
      pendingPracticeMsRef.current += delta;
      maxSpeedRef.current = Math.max(maxSpeedRef.current, speedRef.current);
      if (pendingPracticeMsRef.current >= 15000) void flushPractice(false);
    }, 1000);
    return () => {
      window.clearInterval(id);
      const now = Date.now();
      const last = practiceLastWallRef.current ?? now;
      const delta = Math.max(0, Math.min(3000, now - last));
      practiceLastWallRef.current = null;
      pendingPracticeMsRef.current += delta;
      if (pendingPracticeMsRef.current >= 500) void flushPractice();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playing, song.id]);

  /* Metrónomo: programa clics con antelación sobre el reloj del transporte */
  useEffect(() => {
    if (!playing || !tools.metronome) {
      clickEngine.stopAll();
      nextBeatRef.current = -1;
      return;
    }
    const id = window.setInterval(() => {
      const ctx = clickEngine.ensure();
      if (!ctx) return;
      const info = transportRef.current;
      const bpm = info.bpm > 0 ? info.bpm : 120;
      const sp = speedRef.current;
      const ticksPerSec = (bpm / 60) * 960 * sp;
      if (!(ticksPerSec > 0)) return;
      const nowWall = performance.now();
      const nowCtx = ctx.currentTime;
      const elapsed = Math.max(0, (nowWall - info.wallMs) / 1000);
      const curTick = info.tick + elapsed * ticksPerSec;
      const currentBeat = Math.floor(curTick / 960) + 1;
      if (nextBeatRef.current < currentBeat || nextBeatRef.current > currentBeat + 8) {
        nextBeatRef.current = currentBeat;
      }
      const horizon = nowCtx + 0.12;
      let guard = 0;
      while (guard < 16) {
        guard += 1;
        const beat = nextBeatRef.current;
        const target = nowCtx + (beat * 960 - curTick) / ticksPerSec;
        if (target > horizon) break;
        if (target >= nowCtx - 0.02) {
          const accent = beat % Math.max(1, beatsPerBarRef.current) === 0;
          clickEngine.schedule(target, accent);
        }
        nextBeatRef.current = beat + 1;
      }
    }, 25);
    return () => {
      window.clearInterval(id);
      clickEngine.stopAll();
      nextBeatRef.current = -1;
    };
  }, [playing, tools.metronome, clickEngine]);

  /* Speed trainer: sube la velocidad cada N segundos mientras suena */
  useEffect(() => {
    trainerElapsedRef.current = 0;
    if (!playing || !tools.trainer.enabled) return;
    const id = window.setInterval(() => {
      const trainer = toolsRef.current.trainer;
      if (!trainer.enabled) return;
      trainerElapsedRef.current += 1;
      if (trainerElapsedRef.current >= trainer.intervalSec) {
        trainerElapsedRef.current = 0;
        const cur = speedRef.current;
        if (cur < trainer.target - 0.001) {
          const next = Math.min(trainer.target, Math.round((cur + trainer.step) * 100) / 100);
          handleSpeed(next);
          onNotify(t('Speed trainer: velocidad {speed}×', { speed: next.toFixed(2) }));
        }
      }
    }, 1000);
    return () => window.clearInterval(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playing, tools.trainer.enabled, nativeSpeedActive]);

  /* Al salir: guarda la práctica pendiente y detiene clics */
  useEffect(() => {
    return () => {
      if (countInTimerRef.current) window.clearTimeout(countInTimerRef.current);
      clickEngine.stopAll();
      if (pendingPracticeMsRef.current >= 500) void flushPractice();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [song.id]);

  /* Polling del progreso de separación */
  useEffect(() => {
    if (stems.status !== 'processing') return;
    const id = window.setInterval(() => {
      void refreshStemStatus();
    }, 450);
    return () => window.clearInterval(id);
  }, [stems.status, refreshStemStatus]);

  /* Cronómetro visible durante la separación */
  useEffect(() => {
    if (sepStartedAt == null) {
      setElapsedSec(0);
      return;
    }
    setElapsedSec(Math.floor((Date.now() - sepStartedAt) / 1000));
    const id = window.setInterval(() => {
      setElapsedSec(Math.floor((Date.now() - sepStartedAt) / 1000));
    }, 1000);
    return () => window.clearInterval(id);
  }, [sepStartedAt]);

  /* Carga los stems en el motor nativo cuando están listos */
  useEffect(() => {
    if (!stemsKey) {
      setStemsInfo(null);
      return;
    }
    let cancelled = false;
    setLoadingStems(true);
    api
      .loadSongStems(song.id)
      .then((info) => {
        if (cancelled) return;
        setStemsInfo(info);
        const kinds = info.stems.length ? info.stems : stemsKey.split('|')[2]?.split(',') ?? [];
        const nextMix = loadStoredMix(song.id, kinds);
        setMix(nextMix);
        void pushMixToEngine(nextMix, api.setStemGain, api.setStemMute, api.setStemSolo, kinds);
        void api.setStemSpeed(speedRef.current).catch(() => undefined);
        setLoadingStems(false);
      })
      .catch((err) => {
        if (cancelled) return;
        setStemsInfo(null);
        setError(t('No se pudieron cargar los stems en el motor: {err}', { err: String(err) }));
        setLoadingStems(false);
      });
    return () => {
      cancelled = true;
    };
  }, [stemsKey, song.id]);

  /* Al salir de la práctica se detiene la reproducción, se libera el audio
     cargado en el motor y se destruye el reproductor de YouTube */
  useEffect(() => {
    return () => {
      void api.unloadPlayer().catch(() => undefined);
      document.documentElement.classList.remove('practice-focus-mode');
      if (focusModeRef.current && isTauri()) {
        void getCurrentWindow().setFullscreen(false).catch(() => undefined);
      }
      try {
        ytPlayerRef.current?.destroy?.();
      } catch {
        /* noop */
      }
      ytPlayerRef.current = null;
    };
  }, []);

  async function loadYouTubeVideo() {
    const id = parseYouTubeId(ytUrl);
    if (!id) {
      setYtError(t('Pega un enlace o ID válido de YouTube (11 caracteres).'));
      return;
    }
    setYtLoading(true);
    setYtError('');
    setYtReady(false);
    ytReadyRef.current = false;
    try {
      const YT = await loadYouTubeApi();
      const host = ytMountRef.current;
      if (!host) throw new Error(t('No se encontró el contenedor del reproductor.'));
      try {
        ytPlayerRef.current?.destroy?.();
      } catch {
        /* noop */
      }
      ytPlayerRef.current = null;
      host.innerHTML = '';
      const target = document.createElement('div');
      host.appendChild(target);
      const player = new YT.Player(target, {
        videoId: id,
        width: '100%',
        height: '100%',
        playerVars: {
          controls: 0,
          rel: 0,
          playsinline: 1,
          modestbranding: 1,
          disablekb: 1,
          iv_load_policy: 3,
        },
        events: {
          onReady: () => {
            if (ytPlayerRef.current !== player) return;
            const dur = Number(player.getDuration?.() || 0) * 1000;
            ytDurationRef.current = Number.isFinite(dur) && dur > 0 ? dur : 0;
            setYtDurationMs(ytDurationRef.current);
            ytReadyRef.current = true;
            setYtReady(true);
            setYtLoading(false);
            setYtId(id);
            try {
              window.localStorage.setItem(`mgh.youtube.${song.id}`, ytUrl.trim());
            } catch {
              /* almacenamiento no disponible */
            }
          },
          onStateChange: (ev: any) => {
            if (ytPlayerRef.current !== player) return;
            const st = Number(ev?.data ?? -1);
            ytStateRef.current = st;
            setYtState(st);
            const cur = Number(player.getCurrentTime?.() || 0) * 1000;
            if (Number.isFinite(cur)) ytTimeMsRef.current = cur;
          },
          onError: () => {
            if (ytPlayerRef.current !== player) return;
            setYtError(t('YouTube no pudo reproducir este vídeo (ID inválido, privado o restringido).'));
            setYtLoading(false);
            setYtReady(false);
            ytReadyRef.current = false;
          },
        },
      });
      ytPlayerRef.current = player;
    } catch (err) {
      setYtError(t(String(err instanceof Error ? err.message : err)));
      setYtLoading(false);
    }
  }

  async function ensureEngineAndPlay() {
    const status = await api.audioStatus();
    if (!status.running) {
      const prefs = loadAudioPrefs();
      // Asegura que el pedalboard guardado también suene si el motor se
      // arranca desde Práctica sin haber abierto antes la vista Guitarra.
      await api.setFxChain(toFxSpecs(loadStoredRig().nodes));
      await api.setAudioGains(prefs.inputGain, prefs.masterGain);
      await api.setInputChannel(prefs.inputChannel).catch(() => undefined);
      await api.startAudio(prefs.input || undefined, prefs.output || undefined, prefs.inputGain, prefs.masterGain);
    }
    await api.playStems();
  }

  /* Inicializa alphaTab: media externa para stems y para el synth nativo del tab,
     o synth WebAudio de alphaTab solo como reserva si la síntesis nativa falla. */
  useEffect(() => {
    if (effectiveSource === 'stems' && !stemsInfo) {
      setLoading(true);
      return;
    }
    if (effectiveSource === 'youtube' && !ytReady) {
      setLoading(true);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError('');
    setTracks([]);
    setPlaying(false);
    atPlayingRef.current = false;
    setTime(0);
    setDuration(0);
    setTick(0);
    setBarBeat(null);
    setLoopA(null);
    setLoopB(null);
    setTrackIndex(0);
    trackIndexRef.current = 0;
    setCountingIn(false);
    countingInRef.current = false;
    if (countInTimerRef.current) {
      window.clearTimeout(countInTimerRef.current);
      countInTimerRef.current = null;
    }
    clickEngine.stopAll();
    nextBeatRef.current = -1;
    transportRef.current = { tick: 0, bpm: 120, wallMs: performance.now() };
    setSynthReady(false);
    setSynthDurationMs(0);
    setSynthBusy(false);
    attachHandlerRef.current = null;
    lastPlayerPosRef.current = -1;
    lastPlayerPlayingRef.current = null;
    finishedPollsRef.current = 0;
    try {
      ytPlayerRef.current?.pauseVideo?.();
    } catch {
      /* noop */
    }

    api
      .getTabData(song.id)
      .then(async (data) => {
        if (cancelled || !hostRef.current) return;
        let soundFontUrl = '';
        if (alphaMode === 'tab-synth') {
          soundFontUrl = await loadSoundFontUrl().catch(() => '');
          if (cancelled || !hostRef.current) return;
        }
        const settings = createSettings(
          alphaMode === 'tab-synth' ? 'tab' : alphaMode === 'tab-native' ? 'tab-native' : 'stems',
          soundFontUrl,
        );
        settings.display.scale = zoomRef.current;
        settingsRef.current = settings;
        (settings.player as any).scrollElement = scrollRef.current ?? 'html';
        const at = new alphaTab.AlphaTabApi(hostRef.current, settings);
        apiRef.current = at;

        const attachExternalHandler = (durationMs: number) => {
          const inst = (at.player as any)?.instance;
          if (!inst) return;
          let tabWantsPlay = false;
          inst.handler = {
            backingTrackDuration: Math.max(1, durationMs),
            playbackRate: 1,
            masterVolume: 1,
            seekTo: (ms: number) => {
              void api
                .seekStems(ms)
                .then(async () => {
                  if (tabWantsPlay) await ensureEngineAndPlay();
                })
                .catch(() => undefined);
            },
            play: () => {
              tabWantsPlay = true;
              void ensureEngineAndPlay().catch((err) => {
                tabWantsPlay = false;
                onNotify(t('No se pudo reproducir la canción: {err}', { err: String(err) }));
                try {
                  at.pause();
                } catch {
                  /* noop */
                }
              });
            },
            pause: () => {
              tabWantsPlay = false;
              void api.pauseStems().catch(() => undefined);
            },
          };
        };
        attachHandlerRef.current = attachExternalHandler;

        const attachYouTubeHandler = (durationMs: number) => {
          const inst = (at.player as any)?.instance;
          if (!inst) return;
          let wantsPlay = false;
          inst.handler = {
            backingTrackDuration: Math.max(1, durationMs),
            playbackRate: 1,
            masterVolume: 1,
            seekTo: (ms: number) => {
              ytTimeMsRef.current = Math.max(0, ms);
              const p = ytPlayerRef.current;
              try {
                p?.seekTo?.(Math.max(0, ms / 1000), true);
                if (wantsPlay) p?.playVideo?.();
              } catch {
                /* noop */
              }
            },
            play: () => {
              wantsPlay = true;
              try {
                ytPlayerRef.current?.setPlaybackRate?.(speedRef.current);
                ytPlayerRef.current?.playVideo?.();
              } catch {
                /* noop */
              }
            },
            pause: () => {
              wantsPlay = false;
              try {
                ytPlayerRef.current?.pauseVideo?.();
              } catch {
                /* noop */
              }
            },
          };
          attachHandlerRef.current = attachYouTubeHandler;
        };

        const renderNativeTrack = async (score: any, idx: number, onDone: (durationMs: number) => void) => {
          const req = ++synthRequestRef.current;
          setSynthBusy(true);
          setSynthReady(false);
          try {
            const midi = buildTrackMidi(score, settings, idx);
            const info = await api.renderTabSynth(song.id, idx, midi);
            if (cancelled || req !== synthRequestRef.current) return;
            await api.setStemSpeed(speedRef.current).catch(() => undefined);
            if (cancelled || req !== synthRequestRef.current) return;
            setSynthDurationMs(info.durationMs);
            setSynthReady(true);
            onDone(info.durationMs);
            setSynthBusy(false);
          } catch (err) {
            if (cancelled || req !== synthRequestRef.current) return;
            setSynthBusy(false);
            setNativeFallback(true);
            onNotify(t('Síntesis nativa no disponible; usando alphaTab: {err}', { err: String(err) }));
          }
        };

        try {
          // En modo nativo la velocidad la aplica el motor (Signalsmith Stretch)
          // y alphaTab usa su eje de tiempo normal (1×).
          at.playbackSpeed = nativeSpeedActive ? 1 : speedRef.current;
          at.isLooping = loopingRef.current;
        } catch {
          /* el reproductor aún no está listo */
        }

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
          const bar0 = score?.masterBars?.[0];
          const numerator = Number(bar0?.timeSignatureNumerator);
          beatsPerBarRef.current = Number.isFinite(numerator) && numerator >= 1 && numerator <= 12 ? numerator : 4;
          const tempo = Number(bar0?.tempoAutomations?.[0]?.value);
          const bpm = Number.isFinite(tempo) && tempo > 0 ? tempo : 120;
          transportRef.current = { tick: 0, bpm, wallMs: performance.now() };
          setBarBeat(barBeatForTick(0, score));
          if (list.length > 0) applySelectedTrack(at, score, 0);
          if (effectiveSource === 'stems') {
            if (stemsInfo) attachExternalHandler(stemsInfo.durationMs);
            setLoading(false);
            return;
          }
          if (effectiveSource === 'youtube') {
            const dur = ytDurationRef.current || Number(ytPlayerRef.current?.getDuration?.() || 0) * 1000 || 1;
            attachYouTubeHandler(dur);
            lastPlayerPosRef.current = -1;
            lastPlayerPlayingRef.current = null;
            setLoading(false);
            return;
          }
          if (nativeFallback) {
            setLoading(false);
            return;
          }
          void renderNativeTrack(score, 0, (durationMs) => {
            attachExternalHandler(durationMs);
            lastPlayerPosRef.current = -1;
            lastPlayerPlayingRef.current = null;
            setLoading(false);
          });
        });
        // Doble clic en un beat (estilo Songsterr): busca ese beat y reproduce.
        let lastBeatDown = { at: 0, tick: -1 };
        at.beatMouseDown.on((beat: any) => {
          if (cancelled || !beat) return;
          const tickCache = (at as any).tickCache;
          const beatTick = Number(
            tickCache?.getBeatStart?.(beat) ?? beat.absolutePlaybackStart ?? beat.playbackStart ?? 0,
          );
          if (!Number.isFinite(beatTick)) return;
          const now = performance.now();
          if (now - lastBeatDown.at < 380 && Math.abs(beatTick - lastBeatDown.tick) <= 5) {
            lastBeatDown = { at: 0, tick: -1 };
            if (countingInRef.current) cancelCountIn();
            try {
              at.tickPosition = beatTick;
            } catch {
              /* noop */
            }
            if (!atPlayingRef.current) {
              try {
                at.playPause();
              } catch {
                /* noop */
              }
            }
          } else {
            lastBeatDown = { at: now, tick: beatTick };
          }
        });
        at.playerStateChanged.on((e: any) => {
          const playingState = (alphaTab as any).synth?.PlayerState?.Playing ?? 1;
          const isPlaying = e.state === playingState;
          atPlayingRef.current = isPlaying;
          if (!isPlaying) {
            clickEngine.stopAll();
            nextBeatRef.current = -1;
          }
          if (!cancelled) setPlaying(isPlaying);
        });
        at.playerPositionChanged.on((e: any) => {
          if (cancelled) return;
          const t = Number(e.currentTime) || 0;
          const cTick = Number(e.currentTick) || 0;
          setTime(t);
          setTick(cTick);
          const posInfo = barBeatForTick(cTick, scoreRef.current);
          if (posInfo) setBarBeat(posInfo);
          if (Number(e.endTime) > 0) setDuration(Number(e.endTime));
          const tempo = Number(e.originalTempo);
          transportRef.current = {
            tick: cTick,
            bpm: Number.isFinite(tempo) && tempo > 0 ? tempo : transportRef.current.bpm,
            wallMs: performance.now(),
          };
          if (e.isSeek) {
            clickEngine.stopAll();
            nextBeatRef.current = -1;
          }
        });
        at.error.on((err: any) => {
          if (cancelled) return;
          setError(String(err?.message ?? err));
          setLoading(false);
        });
        at.load(data);
      })
      .catch((err) => {
        if (!cancelled) {
          setError(String(err));
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
      atPlayingRef.current = false;
      synthRequestRef.current += 1;
      settingsRef.current = null;
      attachHandlerRef.current = null;
      try {
        ytPlayerRef.current?.pauseVideo?.();
      } catch {
        /* noop */
      }
      const at = apiRef.current;
      apiRef.current = null;
      scoreRef.current = null;
      try {
        at?.destroy();
      } catch {
        /* noop */
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [song.id, effectiveSource, stemsInfo?.durationMs, nativeFallback, ytReady]);

  /* Sincroniza el cursor de alphaTab con la posición del motor nativo o del vídeo */
  useEffect(() => {
    if (alphaMode === 'youtube') {
      if (!ytReady) return;
      let cancelled = false;
      let timer: number | undefined;
      const tick = () => {
        if (cancelled) return;
        const p = ytPlayerRef.current;
        const inst = (apiRef.current?.player as any)?.instance;
        const out = inst?.output;
        if (p && out && typeof out.updatePosition === 'function') {
          let cur = 0;
          try {
            cur = Number(p.getCurrentTime?.() || 0) * 1000;
          } catch {
            cur = 0;
          }
          if (Number.isFinite(cur)) ytTimeMsRef.current = cur;
          const ms = Number.isFinite(cur) ? cur : ytTimeMsRef.current;
          const playingNow = ytStateRef.current === 1;
          if (Math.abs(ms - lastPlayerPosRef.current) > 0.5 || playingNow !== lastPlayerPlayingRef.current) {
            lastPlayerPosRef.current = ms;
            lastPlayerPlayingRef.current = playingNow;
            out.updatePosition(ms);
          }
          if (ytStateRef.current === 0 && atPlayingRef.current) {
            const endMs = ytDurationRef.current || ms;
            out.updatePosition(endMs);
            if (!loopingRef.current && finishedPollsRef.current >= 1) {
              try {
                apiRef.current?.pause();
              } catch {
                /* noop */
              }
            }
            finishedPollsRef.current += 1;
          } else {
            finishedPollsRef.current = 0;
          }
        }
        timer = window.setTimeout(tick, ytStateRef.current === 1 ? 100 : 350);
      };
      void tick();
      return () => {
        cancelled = true;
        if (timer) window.clearTimeout(timer);
      };
    }
    const shouldPoll =
      (alphaMode === 'stems' && !!stemsInfo) || (alphaMode === 'tab-native' && synthReady);
    if (!shouldPoll) return;
    let cancelled = false;
    let timer: number | undefined;
    const tick = async () => {
      try {
        const info = await api.playerStatus();
        if (cancelled) return;
        const inst = (apiRef.current?.player as any)?.instance;
        const out = inst?.output;
        if (out && typeof out.updatePosition === 'function') {
          const changed =
            Math.abs(info.positionMs - lastPlayerPosRef.current) > 0.001 ||
            info.playing !== lastPlayerPlayingRef.current;
          if (changed) {
            lastPlayerPosRef.current = info.positionMs;
            lastPlayerPlayingRef.current = info.playing;
            out.updatePosition(info.positionMs);
          }
          const atEnd = info.loaded && info.durationMs > 0 && info.positionMs >= info.durationMs - 1;
          if (!info.playing && atEnd && atPlayingRef.current && !loopingRef.current) {
            finishedPollsRef.current += 1;
            if (finishedPollsRef.current >= 2) {
              try {
                apiRef.current?.pause();
              } catch {
                /* noop */
              }
            }
          } else {
            finishedPollsRef.current = 0;
          }
        }
      } catch {
        /* sin conexión con el motor: se reintenta */
      }
      // Mientras suena se refresca a 45 ms para mover el cursor; en pausa
      // basta con 300 ms para detectar seeks y el final de pista.
      const delay = playing ? (document.hidden ? 200 : 45) : 300;
      if (!cancelled) timer = window.setTimeout(tick, delay);
    };
    void tick();
    return () => {
      cancelled = true;
      if (timer) window.clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [alphaMode, stemsInfo, synthReady, synthDurationMs, ytReady, playing]);

  function selectTrack(idx: number) {
    if (synthBusy) return;
    setTrackIndex(idx);
    trackIndexRef.current = idx;
    const at = apiRef.current;
    const score = scoreRef.current;
    if (at && score) applySelectedTrack(at, score, idx);
    if (alphaMode !== 'tab-native' || !at || !score || !settingsRef.current) return;
    const settings = settingsRef.current;
    try {
      at.pause();
    } catch {
      /* noop */
    }
    void api.stopStems().catch(() => undefined);
    setSynthReady(false);
    setSynthBusy(true);
    setLoading(true);
    lastPlayerPosRef.current = -1;
    lastPlayerPlayingRef.current = null;
    setTime(0);
    setBarBeat(barBeatForTick(0, score));
    const req = ++synthRequestRef.current;
    void (async () => {
      try {
        const midi = buildTrackMidi(score, settings, idx);
        const info = await api.renderTabSynth(song.id, idx, midi);
        if (req !== synthRequestRef.current) return;
        await api.setStemSpeed(speedRef.current).catch(() => undefined);
        if (req !== synthRequestRef.current) return;
        setSynthDurationMs(info.durationMs);
        setSynthReady(true);
        attachHandlerRef.current?.(info.durationMs);
        try {
          at.timePosition = 0;
        } catch {
          /* noop */
        }
        setLoading(false);
        setSynthBusy(false);
      } catch (err) {
        if (req !== synthRequestRef.current) return;
        setSynthBusy(false);
        setNativeFallback(true);
        onNotify(t('Síntesis nativa no disponible para esta pista: {err}', { err: String(err) }));
      }
    })();
  }

  function updateTools(next: PracticeToolsSettings) {
    toolsRef.current = next;
    setTools(next);
    storePracticeTools(next);
  }

  function applyLoopRange(a: LoopPoint | null, b: LoopPoint | null) {
    const at = apiRef.current;
    if (!at) return;
    if (a && b && b.tick > a.tick) {
      try {
        at.playbackRange = { startTick: a.tick, endTick: b.tick };
      } catch {
        /* el reproductor aún no está listo */
      }
      if (!loopingRef.current) {
        loopingRef.current = true;
        setLooping(true);
        try {
          at.isLooping = true;
        } catch {
          /* noop */
        }
      }
    } else {
      try {
        at.playbackRange = null;
      } catch {
        /* noop */
      }
    }
  }

  function markA() {
    if (loading || synthBusy) return;
    const point = { tick, ms: time };
    setLoopA(point);
    if (loopB && loopB.tick <= point.tick + 20) {
      setLoopB(null);
      applyLoopRange(point, null);
      onNotify(t('Punto A marcado en {time} (se limpió B)', { time: formatMs(time) }));
      return;
    }
    if (loopB) applyLoopRange(point, loopB);
    onNotify(t('Punto A marcado en {time}', { time: formatMs(time) }));
  }

  function markB() {
    if (!loopA || loading || synthBusy) return;
    if (tick <= loopA.tick + 20) {
      onNotify(t('El punto B debe estar después del punto A.'));
      return;
    }
    const point = { tick, ms: time };
    setLoopB(point);
    applyLoopRange(loopA, point);
    onNotify(t('Bucle A–B activo: {from} → {to}', { from: formatMs(loopA.ms), to: formatMs(time) }));
  }

  function clearLoopRange() {
    setLoopA(null);
    setLoopB(null);
    applyLoopRange(null, null);
  }

  function toggleMetronome() {
    clickEngine.ensure();
    const next = { ...toolsRef.current, metronome: !toolsRef.current.metronome };
    updateTools(next);
    if (!next.metronome) clickEngine.stopAll();
  }

  function toggleCountIn() {
    updateTools({ ...toolsRef.current, countIn: !toolsRef.current.countIn });
  }

  function toggleTrainer() {
    const enabled = !toolsRef.current.trainer.enabled;
    trainerElapsedRef.current = 0;
    updateTools({
      ...toolsRef.current,
      trainer: { ...toolsRef.current.trainer, enabled },
    });
    if (enabled) {
      onNotify(t('Speed trainer activo: {from}× → {to}×', { from: speedRef.current.toFixed(2), to: toolsRef.current.trainer.target.toFixed(2) }));
    }
  }

  function changeTrainer(patch: Partial<PracticeToolsSettings['trainer']>) {
    updateTools({
      ...toolsRef.current,
      trainer: { ...toolsRef.current.trainer, ...patch },
    });
  }

  function cancelCountIn() {
    if (countInTimerRef.current) {
      window.clearTimeout(countInTimerRef.current);
      countInTimerRef.current = null;
    }
    countingInRef.current = false;
    setCountingIn(false);
    clickEngine.stopAll();
  }

  function startCountInThenPlay() {
    const ctx = clickEngine.ensure();
    const beats = Math.max(2, Math.min(8, beatsPerBarRef.current || 4));
    const bpm = transportRef.current.bpm > 0 ? transportRef.current.bpm : 120;
    const wallPerBeat = 60 / (bpm * Math.max(0.25, speedRef.current));
    const delay = 0.08;
    if (ctx) {
      const startAt = ctx.currentTime + delay;
      for (let i = 0; i < beats; i += 1) {
        clickEngine.schedule(startAt + i * wallPerBeat, i === 0);
      }
    }
    countingInRef.current = true;
    setCountingIn(true);
    const totalMs = Math.max(200, (delay + beats * wallPerBeat) * 1000);
    countInTimerRef.current = window.setTimeout(() => {
      countInTimerRef.current = null;
      countingInRef.current = false;
      setCountingIn(false);
      try {
        apiRef.current?.playPause();
      } catch (err) {
        onNotify(t('No se pudo reproducir: {err}', { err: String(err) }));
      }
    }, totalMs);
  }

  function togglePlay() {
    if (countingInRef.current) {
      cancelCountIn();
      return;
    }
    if (playing) {
      try {
        apiRef.current?.playPause();
      } catch (err) {
        onNotify(t('No se pudo pausar: {err}', { err: String(err) }));
      }
      return;
    }
    if (loopA && loopB && (time < loopA.ms - 50 || time > loopB.ms + 50)) {
      applyLoopRange(loopA, loopB);
    }
    if (toolsRef.current.metronome || toolsRef.current.countIn) clickEngine.ensure();
    if (toolsRef.current.countIn) {
      startCountInThenPlay();
      return;
    }
    try {
      apiRef.current?.playPause();
    } catch (err) {
      onNotify(t('No se pudo reproducir: {err}', { err: String(err) }));
    }
  }

  function handleStop() {
    if (countingInRef.current) cancelCountIn();
    try {
      apiRef.current?.stop();
    } catch {
      /* noop */
    }
    if (loopA && loopB) {
      applyLoopRange(loopA, loopB);
      setTime(loopA.ms);
      setTick(loopA.tick);
      setBarBeat(barBeatForTick(loopA.tick, scoreRef.current));
    } else {
      setTime(0);
      setTick(0);
      setBarBeat(barBeatForTick(0, scoreRef.current));
    }
    setPlaying(false);
    atPlayingRef.current = false;
    clickEngine.stopAll();
    nextBeatRef.current = -1;
    if (alphaMode === 'youtube') {
      try {
        ytPlayerRef.current?.pauseVideo?.();
        ytPlayerRef.current?.seekTo?.(0, true);
      } catch {
        /* noop */
      }
    }
    if (externalActive) void api.stopStems().catch(() => undefined);
  }

  function handleSpeed(value: number) {
    speedRef.current = value;
    setSpeed(value);
    if (atPlayingRef.current) {
      maxSpeedRef.current = Math.max(maxSpeedRef.current, value);
    }
    if (alphaMode === 'youtube') {
      try {
        ytPlayerRef.current?.setPlaybackRate?.(value);
      } catch {
        /* noop */
      }
      return;
    }
    if (nativeSpeedActive) {
      void api.setStemSpeed(value).catch((err) => onNotify(t('No se pudo cambiar la velocidad: {err}', { err: String(err) })));
      return;
    }
    try {
      if (apiRef.current) apiRef.current.playbackSpeed = value;
    } catch {
      /* noop */
    }
  }

  function toggleLoop() {
    const next = !looping;
    loopingRef.current = next;
    setLooping(next);
    try {
      if (apiRef.current) apiRef.current.isLooping = next;
    } catch {
      /* noop */
    }
  }

  function seekToMs(ms: number) {
    const at = apiRef.current;
    if (!at) return;
    if (countingInRef.current) cancelCountIn();
    const max = duration > 0 ? duration : ms;
    const clamped = Math.max(0, Math.min(max, ms));
    try {
      at.timePosition = clamped;
    } catch {
      /* noop */
    }
    const targetInfo = barBeatForTick(tickForMs(clamped), scoreRef.current);
    if (targetInfo) setBarBeat(targetInfo);
    // Mantén visible la posición actual aunque el seek ocurra en pausa.
    window.setTimeout(() => {
      try {
        apiRef.current?.scrollToCursor?.();
      } catch {
        /* noop */
      }
    }, 80);
  }

  function chooseSource(src: 'stems' | 'tab' | 'youtube') {
    if (src === effectiveSource) return;
    setSourceChoice(src);
    if (src === 'tab') {
      void api.unloadPlayer().catch(() => undefined);
    } else if (src === 'youtube') {
      void api.unloadPlayer().catch(() => undefined);
      clickEngine.stopAll();
      nextBeatRef.current = -1;
    } else {
      void api.setStemSpeed(speedRef.current).catch(() => undefined);
      // Al volver de la fuente Tab el motor tiene el synth del tab cargado:
      // recarga los stems reales y su mezcla.
      void api
        .loadSongStems(song.id)
        .then(() => pushMixToEngine(mix, api.setStemGain, api.setStemMute, api.setStemSolo))
        .catch((err) => onNotify(t('No se pudieron recargar los stems: {err}', { err: String(err) })));
    }
  }

  async function handleAudioFile(files: FileList | null) {
    const file = files?.[0];
    if (!file) return;
    setAudioBusy(true);
    setError('');
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const info = await api.attachAudio(song.id, file.name, bytes);
      setAudio(info);
      setStems(EMPTY_STEMS);
      setStemsInfo(null);
      setMix({});
      setSourceChoice(null);
      await refreshStemStatus();
      onNotify(t('Audio vinculado a la canción.'));
    } catch (err) {
      setError(t('No se pudo añadir el audio: {err}', { err: String(err) }));
    } finally {
      setAudioBusy(false);
      if (audioInputRef.current) audioInputRef.current.value = '';
    }
  }

  async function handleRemoveAudio() {
    if (!window.confirm(t('¿Quitar el audio vinculado y los stems generados de esta canción?'))) return;
    setAudioBusy(true);
    setError('');
    try {
      await api.removeAudio(song.id);
      setAudio(null);
      setStems(EMPTY_STEMS);
      setStemsInfo(null);
      setMix({});
      setSourceChoice(null);
      onNotify(t('Audio y stems eliminados.'));
    } catch (err) {
      setError(t('No se pudo quitar el audio: {err}', { err: String(err) }));
    } finally {
      setAudioBusy(false);
    }
  }

  async function startSeparation() {
    setError('');
    try {
      await api.startStemSeparation(song.id, model);
      await refreshStemStatus();
      onNotify(t('Separación de stems iniciada.'));
    } catch (err) {
      setError(t('No se pudo iniciar la separación: {err}', { err: String(err) }));
    }
  }

  async function cancelSeparation() {
    try {
      await api.cancelStemSeparation(song.id);
    } catch (err) {
      onNotify(t('No se pudo cancelar: {err}', { err: String(err) }));
    }
    await refreshStemStatus();
  }

  async function handleClearStems() {
    if (!window.confirm(t('¿Borrar los stems generados? Podrás volver a separarlos cuando quieras.'))) return;
    setError('');
    try {
      await api.clearStems(song.id);
      setStemsInfo(null);
      setMix({});
      setSourceChoice(null);
      await refreshStemStatus();
      onNotify(t('Stems eliminados.'));
    } catch (err) {
      setError(t('No se pudieron borrar los stems: {err}', { err: String(err) }));
    }
  }

  async function handleExportBacking() {
    if (!stemsInfo) return;
    setError('');
    let target: string | null = null;
    try {
      const base =
        (song.title || 'backing')
          .replace(/[\\/:*?"<>|]+/g, '_')
          .trim() || 'backing';
      target = await save({
        title: 'Exportar backing sin guitarra',
        defaultPath: `${base} - backing.${exportFormat}`,
        filters: [{ name: exportFormat.toUpperCase(), extensions: [exportFormat] }],
      });
    } catch (err) {
      setError(t('No se pudo abrir el diálogo de guardado: {err}', { err: String(err) }));
      return;
    }
    if (!target) return;
    setExportBusy(true);
    try {
      const res = await api.exportBacking(song.id, mix, exportFormat, target);
      const kb = Math.max(1, Math.round(res.bytes / 1024));
      onNotify(t('Backing exportado ({kb} KB): {path}', { kb, path: res.path }));
    } catch (err) {
      setError(t('No se pudo exportar el backing: {err}', { err: String(err) }));
    } finally {
      setExportBusy(false);
    }
  }

  function updateMix(next: StemMixState) {
    setMix(next);
    storeMixSoon(song.id, next);
    void pushMixToEngine(next, api.setStemGain, api.setStemMute, api.setStemSolo);
  }

  function changeStem(kind: string, patch: Partial<StemMix>) {
    const current = mix[kind] ?? { gain: 1, muted: false, solo: false };
    updateMix({ ...mix, [kind]: { ...current, ...patch } });
  }

  function setPreset(preset: MixPreset) {
    updateMix(applyMixPreset(mix, preset));
  }


  const toolsControls = (
    <>

              <div className="tool-group ab-group">
                <span className="tool-label">{t('Bucle A–B')}</span>
                <button type="button" className="mini-tool" onClick={markA} disabled={loading || synthBusy} aria-label={t('Marcar punto A')}>A</button>
                <button type="button" className="mini-tool" onClick={markB} disabled={!loopA || loading || synthBusy} aria-label={t('Marcar punto B')}>B</button>
                <button type="button" className="mini-tool" onClick={clearLoopRange} disabled={!loopA && !loopB}>{t('Limpiar')}</button>
                <span className="hint ab-readout">
                  {loopA ? `A ${formatMs(loopA.ms)}` : 'A —'} {loopB ? `· B ${formatMs(loopB.ms)}` : '· B —'}
                </span>
              </div>
              <div className="tool-group">
                <button type="button" className="mini-tool" aria-pressed={tools.metronome} onClick={toggleMetronome}>{t('Metrónomo')}</button>
                <button type="button" className="mini-tool" aria-pressed={tools.countIn} onClick={toggleCountIn} title={t('Un compás de clics antes de empezar a tocar')}>{t('Count-in')}</button>
              </div>
              <div className="tool-group trainer-group">
                <button type="button" className="mini-tool" aria-pressed={tools.trainer.enabled} onClick={toggleTrainer}>{t('Speed trainer')}</button>
                <label className="mini-select">
                  {t('cada')}
                  <select
                    value={tools.trainer.intervalSec}
                    aria-label={t('Intervalo del speed trainer en segundos')}
                    onChange={(e) => changeTrainer({ intervalSec: Number(e.target.value) })}
                  >
                    {[5, 10, 20, 30, 60].map((s) => <option key={s} value={s}>{s} s</option>)}
                  </select>
                </label>
                <label className="mini-select">
                  +
                  <select
                    value={tools.trainer.step}
                    aria-label={t('Incremento de velocidad')}
                    onChange={(e) => changeTrainer({ step: Number(e.target.value) })}
                  >
                    <option value={0.05}>0.05×</option>
                    <option value={0.1}>0.10×</option>
                  </select>
                </label>
                <label className="mini-select">
                  {t('hasta')}
                  <select
                    value={tools.trainer.target}
                    aria-label={t('Velocidad objetivo del speed trainer')}
                    onChange={(e) => changeTrainer({ target: Number(e.target.value) })}
                  >
                    {[0.6, 0.7, 0.8, 0.9, 1, 1.1, 1.2, 1.25].map((v) => <option key={v} value={v}>{v.toFixed(2)}×</option>)}
                  </select>
                </label>
                {tools.trainer.enabled && (
                  <span className="hint trainer-readout">
                    {speed >= tools.trainer.target - 0.001
                      ? t('Objetivo alcanzado')
                      : t('Sube a {speed}× cada {sec} s', {
                          speed: Math.min(tools.trainer.target, Math.round((speed + tools.trainer.step) * 100) / 100).toFixed(2),
                          sec: tools.trainer.intervalSec,
                        })}
                  </span>
                )}
              </div>
    </>
  );

  function togglePanel(panel: PracticePanel) {
    setActivePanel((prev) => (prev === panel ? null : panel));
  }

  function closePanel() {
    setActivePanel(null);
  }

  async function toggleFocusMode(next?: boolean) {
    const target = next ?? !focusModeRef.current;
    setFocusModeState(target);
    focusModeRef.current = target;
    if (!target) setActivePanel(null);
    let handled = false;
    if (isTauri()) {
      try {
        await getCurrentWindow().setFullscreen(target);
        handled = true;
      } catch {
        handled = false;
      }
    }
    if (!handled) {
      try {
        if (target) await document.documentElement.requestFullscreen?.();
        else if (document.fullscreenElement) await document.exitFullscreen?.();
      } catch {
        /* el modo enfoque visual sigue funcionando aunque el SO rechace pantalla completa */
      }
    }
    requestAnimationFrame(() => {
      try {
        apiRef.current?.resizeRender?.();
      } catch {
        /* noop */
      }
    });
  }

  function applyZoom(next: number) {
    const z = Math.max(0.85, Math.min(1.5, Math.round(next * 100) / 100));
    zoomRef.current = z;
    setZoom(z);
    const at = apiRef.current;
    const settings = settingsRef.current;
    if (at && settings) {
      try {
        settings.display.scale = z;
        if (at.settings?.display) at.settings.display.scale = z;
        at.updateSettings?.();
        at.render?.();
      } catch {
        /* noop */
      }
    }
  }

  function tickForMs(targetMs: number): number {
    const maxMs = duration > 0 ? duration : targetMs;
    const clamped = Math.max(0, Math.min(maxMs, targetMs));
    const score = scoreRef.current;
    if (score?.masterBars?.length) {
      const QUARTER = 960;
      let ticks = 0;
      let elapsedMs = 0;
      for (const mb of score.masterBars) {
        const num = Number(mb.timeSignatureNumerator ?? 4) || 4;
        const den = Number(mb.timeSignatureDenominator ?? 4) || 4;
        const barTicks = num * (4 / den) * QUARTER;
        const tempo = Number(mb.tempoAutomations?.[0]?.value);
        const bpm = Number.isFinite(tempo) && tempo > 0 ? tempo : 120;
        const barMs = (barTicks / QUARTER) * (60000 / bpm);
        if (clamped <= elapsedMs + barMs) {
          const frac = barMs > 0 ? (clamped - elapsedMs) / barMs : 0;
          return Math.round(ticks + Math.max(0, Math.min(1, frac)) * barTicks);
        }
        ticks += barTicks;
        elapsedMs += barMs;
      }
      return Math.round(ticks);
    }
    return Math.round((clamped / Math.max(1, maxMs)) * 4 * 4 * 960);
  }

  function updateLoopBoundary(kind: 'a' | 'b', ms: number) {
    if (!(duration > 0)) return;
    const clampMs = (v: number) => Math.max(0, Math.min(duration, v));
    if (kind === 'a') {
      const aMs = clampMs(ms);
      const a: LoopPoint = { ms: aMs, tick: tickForMs(aMs) };
      setLoopA(a);
      if (loopB) {
        const bMs = Math.max(aMs + 80, loopB.ms);
        const b: LoopPoint = { ms: bMs, tick: Math.max(a.tick + 20, tickForMs(bMs)) };
        setLoopB(b);
        applyLoopRange(a, b);
      } else {
        applyLoopRange(a, null);
      }
    } else if (loopA) {
      const bMs = Math.max(loopA.ms + 80, clampMs(ms));
      const b: LoopPoint = { ms: bMs, tick: Math.max(loopA.tick + 20, tickForMs(bMs)) };
      setLoopB(b);
      applyLoopRange(loopA, b);
    }
  }

  function handleBackToStart() {
    if (countingInRef.current) cancelCountIn();
    seekToMs(loopA && loopB ? loopA.ms : 0);
  }

  function toggleStemShortcut(kind: string, mode: 'mute' | 'solo') {
    if (!stemKinds.includes(kind)) {
      onNotify(t('No hay stem «{kind}» disponible en esta canción.', { kind: t(stemLabel(kind)) }));
      return;
    }
    const current = mix[kind] ?? { gain: 1, muted: false, solo: false };
    changeStem(kind, mode === 'mute' ? { muted: !current.muted } : { solo: !current.solo });
  }

  shortcutHandlerRef.current = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey) return;
    const target = e.target as HTMLElement | null;
    if (target) {
      const tag = target.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable) return;
      if (target.getAttribute('role') === 'slider' && (e.key.startsWith('Arrow') || ['Home', 'End', 'PageUp', 'PageDown'].includes(e.key))) return;
    }
    if (quickOpen) return;
    const key = e.key;
    if (key === 'Escape') {
      if (activePanel) {
        e.preventDefault();
        setActivePanel(null);
        return;
      }
      if (focusMode) {
        e.preventDefault();
        void toggleFocusMode(false);
      }
      return;
    }
    if (e.altKey) {
      if (key.toLowerCase() === 'm') {
        e.preventDefault();
        toggleStemShortcut('guitar', 'solo');
      }
      return;
    }
    const lower = key.toLowerCase();
    if (key === ' ' || e.code === 'Space') {
      e.preventDefault();
      if (!loading && !synthBusy) togglePlay();
      return;
    }
    if (lower === 'f') {
      e.preventDefault();
      void toggleFocusMode();
      return;
    }
    if (lower === 'l') {
      e.preventDefault();
      toggleLoop();
      return;
    }
    if (key === '[') {
      e.preventDefault();
      markA();
      return;
    }
    if (key === ']') {
      e.preventDefault();
      markB();
      return;
    }
    if (key === 'Backspace') {
      e.preventDefault();
      handleBackToStart();
      return;
    }
    if (key === '?' || key === 'F1') {
      e.preventDefault();
      setActivePanel((prev) => (prev === 'shortcuts' ? null : 'shortcuts'));
      return;
    }
    if (lower === 's') {
      e.preventDefault();
      const presets = [0.5, 0.75, 1, 1.25];
      const next = presets.find((v) => v > speedRef.current + 0.001) ?? presets[0];
      handleSpeed(next);
      return;
    }
    if (key === '+' || key === '=') {
      e.preventDefault();
      handleSpeed(Math.min(1.25, Math.round((speedRef.current + 0.05) * 100) / 100));
      return;
    }
    if (key === '-' || key === '_') {
      e.preventDefault();
      handleSpeed(Math.max(0.5, Math.round((speedRef.current - 0.05) * 100) / 100));
      return;
    }
    if (lower === 'n') {
      e.preventDefault();
      toggleMetronome();
      return;
    }
    if (lower === 'c') {
      e.preventDefault();
      toggleCountIn();
      return;
    }
    if (lower === 'm') {
      e.preventDefault();
      toggleStemShortcut('guitar', 'mute');
      return;
    }
    if (lower === 't') {
      e.preventDefault();
      if (focusMode) togglePanel('tracks');
      return;
    }
    if (key === ',' || key === '.') {
      e.preventDefault();
      const bpm = transportRef.current.bpm > 0 ? transportRef.current.bpm : 120;
      const barMs = (60000 / bpm) * (beatsPerBarRef.current || 4);
      seekToMs(time + (key === '.' ? 1 : -1) * barMs);
      return;
    }
    if (key === 'ArrowLeft' || key === 'ArrowRight') {
      e.preventDefault();
      const bpm = transportRef.current.bpm > 0 ? transportRef.current.bpm : 120;
      const beatMs = 60000 / bpm;
      const dir = key === 'ArrowRight' ? 1 : -1;
      if (e.shiftKey) {
        if (loopA && loopB) updateLoopBoundary('b', loopB.ms + dir * beatMs);
        else seekToMs(time + dir * beatMs * (beatsPerBarRef.current || 4));
      } else {
        seekToMs(time + dir * beatMs);
      }
    }
  };

  const progress = duration > 0 ? Math.min(100, Math.max(0, (time / duration) * 100)) : 0;
  const anySolo = Object.values(mix).some((m) => m.solo);
  const guitarMuted = Boolean(mix.guitar?.muted) && !anySolo;
  const guitarOnly = Boolean(mix.guitar?.solo);

  return (
    <div className={`view-inner wide ${focusMode ? 'practice-focus' : ''} ${activePanel ? `panel-${activePanel}-open` : ''}`}>
      <header className="practice-head">
        <div>
          <button type="button" className="btn btn-ghost btn-sm" onClick={onBack}>← {t('Biblioteca')}</button>
          <span className="eyebrow">{t('Práctica')}</span>
          <h1>{song.title}</h1>
          <p className="subtitle">
            {song.artist || t('Artista desconocido')} · tab .{song.tabFormat} ·{' '}
            {stemsReady ? t('stems separados en este equipo') : t('tab con synth nativo del motor')}
          </p>
          <p className="hint practice-stats-line" aria-live="polite">
            {statsSummary(stats, t)}
          </p>
        </div>
        <div className="head-actions">
          <button type="button" className="btn btn-secondary btn-sm" onClick={() => void toggleFocusMode(true)}>⛶ {t('Pantalla completa')}</button>
          <button type="button" className="btn btn-secondary btn-sm" onClick={() => setQuickOpen(true)}>{t('Pedalboard rápido')}</button>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenRig}>{t('Pedalboard →')}</button>
        </div>
      </header>

      {tracks.length > 0 && (
        <div className="track-bar" role="group" aria-label={t('Pistas del tab')}>
          <span className="filter-label">{t('Pistas')}</span>
          {tracks.map((tr, i) => (
            <button key={i} type="button" className="track-tab" aria-pressed={i === trackIndex} onClick={() => selectTrack(i)}>
              <strong>{tr.name}</strong>
              <small>{t(instrumentLabel(tr.instrument))}</small>
            </button>
          ))}
        </div>
      )}

      {error && <div className="banner-error" role="alert">{t(error)}</div>}

      <div className="practice-layout">
        <div className="practice-main">
          <div className="card viewer">
            {loading && (
              <div className="viewer-loading">
                {synthBusy ? t('Sintetizando pista con el motor nativo…') : t('Cargando tablatura…')}
              </div>
            )}
            <div className="tab-scroll" ref={scrollRef}>
              <div ref={hostRef} className="alpha-host" />
            </div>
          </div>

          <div className="card transport" aria-label={t('Controles de reproducción')}>
            <span className="sr-only" role="status" aria-live="polite">
              {loading
                ? t('Cargando tablatura')
                : synthBusy
                  ? t('Sintetizando pista')
                  : countingIn
                    ? t('Cuenta atrás')
                    : playing
                      ? t('Reproduciendo')
                      : t('Detenido')}
            </span>
            <div className="transport-row">
              <div className="transport-buttons">
                <button type="button" className="btn btn-secondary" onClick={handleStop} aria-label={t('Detener')}>■</button>
                <button type="button" className="btn btn-secondary" onClick={handleBackToStart} aria-label={t('Volver al inicio del bucle o de la canción')} title={t('Volver al inicio del bucle o de la canción')}>↺</button>
                <button
                  type="button"
                  className="btn btn-primary btn-play"
                  disabled={loading || synthBusy}
                  onClick={togglePlay}
                  aria-label={countingIn ? t('Cancelar cuenta atrás') : playing ? t('Pausar') : t('Reproducir')}
                >
                  {countingIn ? '…' : playing ? '❚❚' : '▶'}
                </button>
                <button type="button" className="btn btn-secondary toggle-btn" aria-pressed={looping} onClick={toggleLoop}>{t('Bucle')}</button>
              </div>
              <div className="seek-wrap">
                <div className="time-row">
                  <strong>{formatMs(time)}</strong> / {formatMs(duration)}
                  {barBeat && (
                    <span className="bar-beat-chip" title={t('Posición actual del cursor')}>
                      {t('Compás {bar}', { bar: barBeat.bar })} · {t('Tiempo {beat}/{total}', { beat: barBeat.beat, total: barBeat.beatsInBar })}
                    </span>
                  )}
                  {alphaMode === 'stems' && <span className="source-tag">{t('Stems · motor nativo')}</span>}
                  {alphaMode === 'tab-native' && <span className="source-tag">{t('Tab · synth nativo')}</span>}
                  {alphaMode === 'youtube' && <span className="source-tag">{t('YouTube · sync tab')}</span>}
                  {countingIn && <span className="source-tag countin-tag">{t('Cuenta atrás…')}</span>}
                </div>
                <div className="seek-line-wrap">
                <div
                  className="progress-line seek-line"
                  role="slider"
                  tabIndex={0}
                  aria-label={t('Posición de reproducción')}
                  aria-valuemin={0}
                  aria-valuemax={Math.round(duration)}
                  aria-valuenow={Math.round(time)}
                  aria-valuetext={t('{time} de {total}', { time: formatMs(time), total: formatMs(duration) })}
                  onClick={(e) => {
                    const rect = e.currentTarget.getBoundingClientRect();
                    if (rect.width > 0 && duration > 0) {
                      seekToMs(((e.clientX - rect.left) / rect.width) * duration);
                    }
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
                      e.preventDefault();
                      seekToMs(time + (e.key === 'ArrowRight' ? 1 : -1) * 5000);
                    } else if (e.key === 'Home') {
                      e.preventDefault();
                      seekToMs(0);
                    } else if (e.key === 'End') {
                      e.preventDefault();
                      seekToMs(duration);
                    } else if (e.key === 'PageUp') {
                      e.preventDefault();
                      seekToMs(time + 10000);
                    } else if (e.key === 'PageDown') {
                      e.preventDefault();
                      seekToMs(time - 10000);
                    }
                  }}
                >
                  <span style={{ width: `${progress}%` }} />
                  {loopA && duration > 0 && (
                    <i className="loop-marker marker-a" style={{ left: `${Math.min(100, Math.max(0, (loopA.ms / duration) * 100))}%` }} />
                  )}
                  {loopB && duration > 0 && (
                    <i className="loop-marker marker-b" style={{ left: `${Math.min(100, Math.max(0, (loopB.ms / duration) * 100))}%` }} />
                  )}
                </div>
                  {loopA && duration > 0 && (
                    <button
                      type="button"
                      className="loop-handle handle-a"
                      style={{ left: `${Math.min(100, Math.max(0, (loopA.ms / duration) * 100))}%` }}
                      aria-label={t('Ajustar punto A')}
                      title={t('Arrastrar punto A')}
                      onClick={(e) => e.stopPropagation()}
                      onPointerDown={(e) => {
                        e.stopPropagation();
                        dragLoopRef.current = 'a';
                        try {
                          e.currentTarget.setPointerCapture(e.pointerId);
                        } catch {
                          /* noop */
                        }
                      }}
                      onPointerMove={(e) => {
                        if (dragLoopRef.current !== 'a') return;
                        const parent = e.currentTarget.parentElement;
                        if (!parent) return;
                        const rect = parent.getBoundingClientRect();
                        if (rect.width > 0) updateLoopBoundary('a', ((e.clientX - rect.left) / rect.width) * duration);
                      }}
                      onPointerUp={(e) => {
                        e.stopPropagation();
                        dragLoopRef.current = null;
                        try {
                          e.currentTarget.releasePointerCapture(e.pointerId);
                        } catch {
                          /* noop */
                        }
                      }}
                      onPointerCancel={() => {
                        dragLoopRef.current = null;
                      }}
                      onKeyDown={(e) => {
                        if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
                        e.preventDefault();
                        e.stopPropagation();
                        const bpm = transportRef.current.bpm > 0 ? transportRef.current.bpm : 120;
                        updateLoopBoundary('a', loopA.ms + (e.key === 'ArrowRight' ? 1 : -1) * (60000 / bpm));
                      }}
                    >
                      A
                    </button>
                  )}
                  {loopB && duration > 0 && (
                    <button
                      type="button"
                      className="loop-handle handle-b"
                      style={{ left: `${Math.min(100, Math.max(0, (loopB.ms / duration) * 100))}%` }}
                      aria-label={t('Ajustar punto B')}
                      title={t('Arrastrar punto B')}
                      onClick={(e) => e.stopPropagation()}
                      onPointerDown={(e) => {
                        e.stopPropagation();
                        dragLoopRef.current = 'b';
                        try {
                          e.currentTarget.setPointerCapture(e.pointerId);
                        } catch {
                          /* noop */
                        }
                      }}
                      onPointerMove={(e) => {
                        if (dragLoopRef.current !== 'b') return;
                        const parent = e.currentTarget.parentElement;
                        if (!parent) return;
                        const rect = parent.getBoundingClientRect();
                        if (rect.width > 0) updateLoopBoundary('b', ((e.clientX - rect.left) / rect.width) * duration);
                      }}
                      onPointerUp={(e) => {
                        e.stopPropagation();
                        dragLoopRef.current = null;
                        try {
                          e.currentTarget.releasePointerCapture(e.pointerId);
                        } catch {
                          /* noop */
                        }
                      }}
                      onPointerCancel={() => {
                        dragLoopRef.current = null;
                      }}
                      onKeyDown={(e) => {
                        if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
                        e.preventDefault();
                        e.stopPropagation();
                        const bpm = transportRef.current.bpm > 0 ? transportRef.current.bpm : 120;
                        updateLoopBoundary('b', loopB.ms + (e.key === 'ArrowRight' ? 1 : -1) * (60000 / bpm));
                      }}
                    >
                      B
                    </button>
                  )}
                </div>
              </div>
            </div>
            <div className="transport-row transport-row-2">
              <div className="speed-wrap" role="group" aria-label={t('Velocidad')}>
                <span>{t('Velocidad')}</span>
                <button type="button" className="mini-btn" onClick={() => handleSpeed(Math.max(0.5, Math.round((speed - 0.05) * 100) / 100))} aria-label={t('Bajar velocidad')} disabled={speed <= 0.5}>−</button>
                <input
                  type="range"
                  min="0.5"
                  max="1.25"
                  step="0.05"
                  value={speed}
                  aria-label={t('Velocidad')}
                  onChange={(e) => handleSpeed(Number(e.target.value))}
                />
                <button type="button" className="mini-btn" onClick={() => handleSpeed(Math.min(1.25, Math.round((speed + 0.05) * 100) / 100))} aria-label={t('Subir velocidad')} disabled={speed >= 1.25}>+</button>
                <output>{`${speed.toFixed(2)}×`}</output>
              </div>
              <span className="hint">
                {alphaMode === 'youtube'
                  ? t('En fuente YouTube la velocidad usa el reproductor del vídeo (cambia el tono). El cursor, el bucle A–B, el metrónomo y el count-in siguen sincronizados.')
                  : nativeSpeedActive
                    ? t('Velocidad con time-stretch (Signalsmith Stretch): cambia el tempo sin alterar el tono. Tu guitarra pasa por el pedalboard en la misma mezcla.')
                    : t('Puedes cambiar de pista para ver y escuchar solo ese instrumento de la tab.')}
              </span>
            </div>
            <div className="practice-tools" role="group" aria-label={t('Herramientas de práctica')}>{toolsControls}</div>
          </div>

          <section className="card youtube-card" aria-labelledby="yt-title">
            <div className="yt-head">
              <div>
                <h2 id="yt-title">{t('Vídeo de YouTube')}</h2>
                <p className="hint">{t('Opcional: sincroniza la tab con un vídeo de YouTube (iframe + cursor), sin descargar su audio.')}</p>
              </div>
              <div className="yt-head-actions">
                {ytReady && (
                  <span className="chip chip-ok">{alphaMode === 'youtube' ? t('Fuente activa') : t('Vídeo listo')}</span>
                )}
                <button type="button" className="floating-panel-close focus-only" onClick={closePanel} aria-label={t('Cerrar panel')}>✕</button>
              </div>
            </div>
            <div className="yt-controls">
              <input
                className="text-input yt-url"
                type="url"
                value={ytUrl}
                placeholder={t('https://www.youtube.com/watch?v=… o ID de 11 caracteres')}
                aria-label={t('Enlace o ID del vídeo de YouTube')}
                onChange={(e) => {
                  setYtUrl(e.target.value);
                  setYtError('');
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    void loadYouTubeVideo();
                  }
                }}
              />
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                disabled={ytLoading || !ytUrl.trim()}
                onClick={() => void loadYouTubeVideo()}
              >
                {ytLoading ? t('Cargando vídeo…') : ytId ? t('Cargar otro') : t('Cargar vídeo')}
              </button>
              {ytReady && (
                <button
                  type="button"
                  className={`btn btn-sm ${alphaMode === 'youtube' ? 'btn-secondary' : 'btn-primary'}`}
                  onClick={() => chooseSource(alphaMode === 'youtube' ? (stemsReady ? 'stems' : 'tab') : 'youtube')}
                >
                  {alphaMode === 'youtube' ? t('Salir de YouTube') : t('Usar vídeo como fuente')}
                </button>
              )}
            </div>
            {ytError && <p className="banner-error yt-error" role="alert">{t(ytError)}</p>}
            <div className="yt-stage" hidden={!ytId && !ytLoading}>
              <div ref={ytMountRef} className="yt-player" />
            </div>
            {ytReady && (
              <p className="hint">
                {alphaMode === 'youtube'
                  ? t('Sincronizado con la tab · duración del vídeo {dur} · controles en el transporte.', { dur: formatMs(ytDurationMs) })
                  : t('Vídeo cargado ({dur}). Pulsa «Usar vídeo como fuente» para controlar la reproducción desde el transporte y sincronizar el cursor.', { dur: formatMs(ytDurationMs) })}
              </p>
            )}
          </section>
        </div>

        <aside className="card stems-panel" aria-label={t('Audio y stems de la canción')}>
          <div className="stems-head">
            <h2>{t('Canción y stems')}</h2>
            <div className="stems-head-actions">
              {stemsReady && <span className="dot-on" aria-label={t('Stems listos')} />}
              <button type="button" className="floating-panel-close focus-only" onClick={closePanel} aria-label={t('Cerrar panel')}>✕</button>
            </div>
          </div>

          <input
            ref={audioInputRef}
            type="file"
            accept={AUDIO_ACCEPT}
            hidden
            onChange={(e) => void handleAudioFile(e.target.files)}
          />

          {!audio ? (
            <div className="stems-empty">
              <p className="hint">
                {t('Añade el audio original de la canción (MP3, FLAC, WAV, OGG, M4A) para separarlo en pistas y tocar encima sin la guitarra original.')}
              </p>
              <button type="button" className="btn btn-primary btn-sm" disabled={audioBusy} onClick={() => audioInputRef.current?.click()}>
                {audioBusy ? t('Procesando audio…') : t('+ Añadir audio')}
              </button>
              <p className="hint">{t('El audio se guarda solo en este equipo; nada se sube a internet.')}</p>
            </div>
          ) : (
            <>
              <div className="audio-file">
                <div className="audio-file-meta">
                  <strong title={audio.fileName}>{audio.fileName}</strong>
                  <small>{t('{dur} · {rate} kHz · WAV de trabajo estéreo', { dur: formatMs(audio.durationMs), rate: (audio.sampleRate / 1000).toFixed(1) })}</small>
                </div>
                <div className="audio-file-actions">
                  <button type="button" className="btn btn-ghost btn-sm" disabled={audioBusy || stems.status === 'processing'} onClick={() => audioInputRef.current?.click()}>
                    {t('Cambiar')}
                  </button>
                  <button type="button" className="btn btn-ghost btn-sm" disabled={audioBusy || stems.status === 'processing'} onClick={() => void handleRemoveAudio()}>
                    {t('Quitar')}
                  </button>
                </div>
              </div>

              {stems.status === 'processing' && (
                <section className="stem-progress" aria-label={t('Progreso de separación')}>
                  <p className="stem-stage">
                    <strong>{t(stems.stage || 'Separando pistas…')}</strong>
                    <span>{Math.round(stems.pct)} %</span>
                  </p>
                  <progress max={100} value={stems.pct} aria-label={t('Progreso de separación de stems')} />
                  <div className="stem-progress-foot">
                    <span className="hint">{t('Lleva {sec} s · modelo {model}', { sec: elapsedSec, model: t(formatModelName(stems.modelId ?? model)) })}</span>
                    <button type="button" className="btn btn-ghost btn-sm" onClick={() => void cancelSeparation()}>{t('Cancelar')}</button>
                  </div>
                </section>
              )}

              {stems.status === 'error' && (
                <div className="stem-error" role="alert">
                  <strong>{t('No se pudo separar')}</strong>
                  <p>{t(stems.error || 'Error desconocido del worker.')}</p>
                </div>
              )}

              {stemsReady && (
                <section className="stems-mixer" aria-label={t('Mezcla de stems')}>
                  <p className="stem-ready-line">
                    <span className="dot-on" aria-hidden="true" /> {t('Separado en este equipo · {model}', { model: t(formatModelName(stems.modelId ?? model)) })}
                  </p>

                  <div className="source-switch" role="group" aria-label={t('Fuente de sonido')}>
                    <span className="tool-label">{t('Fuente')}</span>
                    <div className="segmented">
                      <button
                        type="button"
                        aria-pressed={effectiveSource === 'stems'}
                        disabled={!stemsInfo}
                        onClick={() => chooseSource('stems')}
                      >
                        {t('Stems')}
                      </button>
                      <button type="button" aria-pressed={effectiveSource === 'tab'} onClick={() => chooseSource('tab')}>
                        {t('Tab (MIDI)')}
                      </button>
                    </div>
                  </div>

                  {loadingStems && <p className="hint">{t('Cargando stems en el motor…')}</p>}

                  {stemsInfo && (
                    <>
                      <div className="mix-presets" role="group" aria-label={t('Modos rápidos de mezcla')}>
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          aria-pressed={guitarMuted}
                          disabled={!hasGuitarStem}
                          title={hasGuitarStem ? t('Silencia la guitarra original para tocar tú') : t('El modelo rápido no separa la guitarra; usa Equilibrado')}
                          onClick={() => setPreset('no-guitar')}
                        >
                          {t('Sin guitarra')}
                        </button>
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          aria-pressed={guitarOnly}
                          disabled={!hasGuitarStem}
                          title={hasGuitarStem ? t('Aísla la guitarra original para estudiarla') : t('El modelo rápido no separa la guitarra; usa Equilibrado')}
                          onClick={() => setPreset('guitar-only')}
                        >
                          {t('Solo guitarra')}
                        </button>
                        <button type="button" className="btn btn-ghost btn-sm" onClick={() => setPreset('all')}>
                          {t('Todo')}
                        </button>
                      </div>
                      {!hasGuitarStem && (
                        <p className="hint">{t('Este modelo junta la guitarra en «Otros». Usa Equilibrado para poder silenciarla por separado.')}</p>
                      )}

                      <ul className="stem-rows">
                        {stemKinds.map((kind) => {
                          const label = t(stemLabel(kind));
                          const item = mix[kind] ?? { gain: 1, muted: false, solo: false };
                          const audible = anySolo ? item.solo : !item.muted;
                          return (
                            <li key={kind} className={`stem-row ${audible ? '' : 'is-off'} ${item.solo ? 'is-solo' : ''}`}>
                              <div className="stem-row-top">
                                <strong>{label}</strong>
                                <div className="stem-toggles">
                                  <button
                                    type="button"
                                    className="mini-btn"
                                    aria-label={t('Silenciar {label}', { label })}
                                    aria-pressed={item.muted}
                                    onClick={() => changeStem(kind, { muted: !item.muted })}
                                  >
                                    M
                                  </button>
                                  <button
                                    type="button"
                                    className="mini-btn"
                                    aria-label={t('Solo {label}', { label })}
                                    aria-pressed={item.solo}
                                    onClick={() => changeStem(kind, { solo: !item.solo })}
                                  >
                                    S
                                  </button>
                                </div>
                              </div>
                              <input
                                type="range"
                                min="0"
                                max="1"
                                step="0.01"
                                value={item.gain}
                                aria-label={t('Volumen de {label}', { label })}
                                onChange={(e) => changeStem(kind, { gain: Number(e.target.value) })}
                              />
                              {kind === 'guitar' && !audible && (
                                <span className="stem-note">{t('Fuera — suena tu guitarra')}</span>
                              )}
                            </li>
                          );
                        })}
                      </ul>

                      <div className="stems-foot">
                        <span className="hint">
                          {effectiveSource === 'stems'
                            ? t('Pulsa ▶ para escuchar. El motor de audio se inicia solo si estaba detenido.')
                            : t('Fuente Tab (MIDI): se sintetiza el tab con SoundFont.')}
                        </span>
                        <div className="export-row" aria-label={t('Exportar backing')}>
                          <label className="tool-label" htmlFor="export-format">{t('Exportar backing')}</label>
                          <select
                            id="export-format"
                            className="select select-sm"
                            value={exportFormat}
                            aria-label={t('Formato de exportación')}
                            onChange={(e) => setExportFormat(e.target.value as 'wav' | 'flac' | 'mp3')}
                          >
                            <option value="wav">WAV</option>
                            <option value="flac">FLAC</option>
                            <option value="mp3">MP3 192k</option>
                          </select>
                          <button
                            type="button"
                            className="btn btn-secondary btn-sm"
                            disabled={exportBusy}
                            title={t('Aplica la mezcla actual (M/S/volumen)')}
                            onClick={() => void handleExportBacking()}
                          >
                            {exportBusy ? t('Exportando…') : t('Exportar')}
                          </button>
                        </div>
                        <span className="hint">{t('La exportación aplica la mezcla actual (M/S/volumen); WAV/FLAC/MP3 se codifican en este equipo.')}</span>
                        <button type="button" className="btn btn-ghost btn-sm" onClick={() => void handleClearStems()}>
                          {t('Borrar stems')}
                        </button>
                      </div>
                    </>
                  )}
                </section>
              )}

              {stems.status !== 'processing' && stems.status !== 'ready' && (
                <section className="stem-setup" aria-label={t('Separar pistas')}>
                  {stems.status === 'cancelled' && <p className="hint">{t('Separación cancelada.')}</p>}
                  <label className="field">
                    <span>{t('Modelo de separación')}</span>
                    <select className="select" value={model} onChange={(e) => setModel(e.target.value)} disabled={audioBusy}>
                      {STEM_MODELS.map((m) => (
                        <option key={m.id} value={m.id}>{t(m.name)}</option>
                      ))}
                    </select>
                  </label>
                  <p className="hint">{t(modelDef.description)}</p>
                  <button type="button" className="btn btn-primary btn-sm" disabled={audioBusy} onClick={() => void startSeparation()}>
                    {stems.status === 'error' ? t('Reintentar separación') : t('Separar pistas')}
                  </button>
                  <p className="hint">
                    {t('La primera vez se descarga el modelo (necesita internet). La inferencia corre en este equipo y usa CUDA si está disponible.')}
                  </p>
                  <p className="hint license-note">{t(modelDef.license)}</p>
                </section>
              )}
            </>
          )}
        </aside>
      </div>

      {focusMode && (
        <>
          <div className="practice-hud hud-song" role="group" aria-label={t('Canción en práctica')}>
            <div className="hud-cover" aria-hidden="true">♪</div>
            <div className="hud-song-meta">
              <strong>{song.title}</strong>
              <small>{song.artist || t('Artista desconocido')}</small>
            </div>
            {tracks.length > 0 && (
              <button
                type="button"
                className="hud-track-btn"
                onClick={() => togglePanel('tracks')}
                aria-expanded={activePanel === 'tracks'}
                title={t('Cambiar pista')}
              >
                {tracks[trackIndex]?.name ?? t('Pista')} · {t(instrumentLabel(tracks[trackIndex]?.instrument ?? 'other'))} ▾
              </button>
            )}
          </div>
          <div className="practice-hud hud-view" role="group" aria-label={t('Ajustes de vista')}>
            <button type="button" className="hud-icon-btn" onClick={() => applyZoom(zoom - 0.05)} aria-label={t('Reducir zoom')} title={t('Reducir zoom')}>−</button>
            <span className="hud-zoom">{Math.round(zoom * 100)} %</span>
            <button type="button" className="hud-icon-btn" onClick={() => applyZoom(zoom + 0.05)} aria-label={t('Aumentar zoom')} title={t('Aumentar zoom')}>+</button>
            <button type="button" onClick={() => togglePanel('view')} aria-expanded={activePanel === 'view'}>{t('Vista')}</button>
            <button type="button" className="hud-exit-btn" onClick={() => void toggleFocusMode(false)} title={t('Salir de pantalla completa (Esc)')}>⛶ {t('Salir')}</button>
          </div>
          <div className="floating-fab-rail" role="group" aria-label={t('Paneles flotantes')}>
            <button
              type="button"
              className="floating-fab fab-primary"
              onClick={() => setQuickOpen(true)}
              title={t('Pedalboard')}
              aria-label={t('Abrir pedalboard rápido')}
            >
              <span className="fab-ic"><PracticeIcon name="pedalboard" /></span>
              <span className="fab-label">{t('Pedalboard')}</span>
            </button>
            <button
              type="button"
              className={`floating-fab ${activePanel === 'tools' ? 'active' : ''}`}
              aria-pressed={activePanel === 'tools'}
              aria-expanded={activePanel === 'tools'}
              onClick={() => togglePanel('tools')}
              title={t('Herramientas')}
            >
              <span className="fab-ic"><PracticeIcon name="tools" /></span>
              <span className="fab-label">{t('Herramientas')}</span>
            </button>
            <button
              type="button"
              className={`floating-fab ${activePanel === 'mix' ? 'active' : ''}`}
              aria-pressed={activePanel === 'mix'}
              aria-expanded={activePanel === 'mix'}
              onClick={() => togglePanel('mix')}
              title={t('Mezcla')}
            >
              <span className="fab-ic"><PracticeIcon name="mix" /></span>
              <span className="fab-label">{t('Mezcla')}</span>
            </button>
            <button
              type="button"
              className={`floating-fab ${activePanel === 'source' ? 'active' : ''}`}
              aria-pressed={activePanel === 'source'}
              aria-expanded={activePanel === 'source'}
              onClick={() => togglePanel('source')}
              title={t('Fuente')}
            >
              <span className="fab-ic"><PracticeIcon name="source" /></span>
              <span className="fab-label">{t('Fuente')}</span>
            </button>
            <button
              type="button"
              className={`floating-fab ${activePanel === 'shortcuts' ? 'active' : ''}`}
              aria-pressed={activePanel === 'shortcuts'}
              aria-expanded={activePanel === 'shortcuts'}
              onClick={() => togglePanel('shortcuts')}
              title={t('Atajos')}
            >
              <span className="fab-ic"><PracticeIcon name="shortcuts" /></span>
              <span className="fab-label">{t('Atajos')}</span>
            </button>
          </div>
        </>
      )}

      {activePanel === 'tools' && (
        <section className="floating-panel panel-tools" role="dialog" aria-label={t('Herramientas de práctica')}>
          <header className="floating-panel-head">
            <h2>{t('Herramientas')}</h2>
            <button type="button" className="floating-panel-close" onClick={closePanel} aria-label={t('Cerrar panel')}>✕</button>
          </header>
          <div className="practice-tools floating-tools" role="group" aria-label={t('Herramientas de práctica')}>{toolsControls}</div>
          <div className="floating-panel-foot">
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => togglePanel('shortcuts')}>{t('Ver atajos')}</button>
          </div>
        </section>
      )}

      {activePanel === 'view' && (
        <section className="floating-panel panel-view" role="dialog" aria-label={t('Ajustes de vista')}>
          <header className="floating-panel-head">
            <h2>{t('Vista')}</h2>
            <button type="button" className="floating-panel-close" onClick={closePanel} aria-label={t('Cerrar panel')}>✕</button>
          </header>
          <div className="floating-zoom-row">
            <span>{t('Zoom')}</span>
            <button type="button" className="mini-tool" onClick={() => applyZoom(zoom - 0.05)} aria-label={t('Reducir zoom')}>−</button>
            <output>{Math.round(zoom * 100)} %</output>
            <button type="button" className="mini-tool" onClick={() => applyZoom(zoom + 0.05)} aria-label={t('Aumentar zoom')}>+</button>
            <button type="button" className="mini-tool" onClick={() => applyZoom(1.15)}>{t('Restablecer zoom')}</button>
          </div>
          <p className="hint">{t('El tab ocupa toda la pantalla; pulsa Esc o Salir para volver.')}</p>
          <div className="floating-panel-foot">
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => togglePanel('shortcuts')}>{t('Ver atajos')}</button>
          </div>
        </section>
      )}

      {activePanel === 'tracks' && (
        <section className="floating-panel panel-tracks" role="dialog" aria-label={t('Pistas del tab')}>
          <header className="floating-panel-head">
            <h2>{t('Pistas')}</h2>
            <button type="button" className="floating-panel-close" onClick={closePanel} aria-label={t('Cerrar panel')}>✕</button>
          </header>
          <div className="floating-track-list" role="group" aria-label={t('Pistas del tab')}>
            {tracks.map((tr, i) => (
              <button
                key={i}
                type="button"
                className="track-tab"
                aria-pressed={i === trackIndex}
                onClick={() => {
                  selectTrack(i);
                  closePanel();
                }}
              >
                <strong>{tr.name}</strong>
                <small>{t(instrumentLabel(tr.instrument))}</small>
              </button>
            ))}
          </div>
        </section>
      )}

      {activePanel === 'shortcuts' && (
        <section className="floating-panel panel-shortcuts" role="dialog" aria-label={t('Atajos de teclado')}>
          <header className="floating-panel-head">
            <h2>{t('Atajos')}</h2>
            <button type="button" className="floating-panel-close" onClick={closePanel} aria-label={t('Cerrar panel')}>✕</button>
          </header>
          <div className="shortcut-grid">
            {[
              [t('Espacio'), t('Reproducir / pausar')],
              ['F', t('Entrar / salir de pantalla completa')],
              ['Esc', t('Cerrar panel o salir de pantalla completa')],
              ['L', t('Activar / desactivar bucle')],
              ['[', t('Marcar punto A')],
              [']', t('Marcar punto B')],
              ['Backspace', t('Volver al inicio del bucle')],
              ['← / →', t('Mover cursor ±1 beat')],
              [', / .', t('Mover cursor ±1 compás')],
              ['Doble clic', t('Reproducir desde ese beat')],
              ['Shift + ←/→', t('Ajustar límite del bucle ±1 beat')],
              ['S', t('Ciclar velocidad (0.5× → 1.25×)')],
              ['+ / −', t('Velocidad ±0.05×')],
              ['N', t('Activar / desactivar metrónomo')],
              ['C', t('Activar / desactivar count-in')],
              ['M', t('Silenciar / restaurar stem de guitarra')],
              ['Alt + M', t('Solo del stem de guitarra')],
              ['T', t('Abrir / cerrar selector de pistas')],
              ['?', t('Abrir / cerrar atajos')],
            ].map(([keys, label]) => (
              <div key={keys} className="shortcut-row">
                <kbd>{keys}</kbd>
                <span>{label}</span>
              </div>
            ))}
          </div>
        </section>
      )}

      {quickOpen && (
        <QuickRigModal
          onClose={() => setQuickOpen(false)}
          onOpenRig={onOpenRig}
          onNotify={onNotify}
        />
      )}
    </div>
  );
}
