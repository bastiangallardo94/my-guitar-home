import type { PracticeStats } from '../types';

export interface TrainerSettings {
  enabled: boolean;
  intervalSec: number;
  step: number;
  target: number;
}

export interface PracticeToolsSettings {
  metronome: boolean;
  countIn: boolean;
  trainer: TrainerSettings;
}

const TOOLS_KEY = 'mgh.practiceTools.v1';

export const DEFAULT_PRACTICE_TOOLS: PracticeToolsSettings = {
  metronome: false,
  countIn: false,
  trainer: { enabled: false, intervalSec: 20, step: 0.05, target: 1.2 },
};

export function loadPracticeTools(): PracticeToolsSettings {
  try {
    const raw = window.localStorage.getItem(TOOLS_KEY);
    if (!raw) return { ...DEFAULT_PRACTICE_TOOLS, trainer: { ...DEFAULT_PRACTICE_TOOLS.trainer } };
    const parsed = JSON.parse(raw) as Partial<PracticeToolsSettings>;
    const trainer = parsed.trainer ?? DEFAULT_PRACTICE_TOOLS.trainer;
    return {
      metronome: Boolean(parsed.metronome),
      countIn: Boolean(parsed.countIn),
      trainer: {
        enabled: Boolean(trainer.enabled),
        intervalSec: [5, 10, 20, 30, 60].includes(Number(trainer.intervalSec)) ? Number(trainer.intervalSec) : 20,
        step: [0.05, 0.1].includes(Number(trainer.step)) ? Number(trainer.step) : 0.05,
        target: Number.isFinite(trainer.target) ? Math.min(1.25, Math.max(0.5, Number(trainer.target))) : 1.2,
      },
    };
  } catch {
    return { ...DEFAULT_PRACTICE_TOOLS, trainer: { ...DEFAULT_PRACTICE_TOOLS.trainer } };
  }
}

export function storePracticeTools(settings: PracticeToolsSettings): void {
  try {
    window.localStorage.setItem(TOOLS_KEY, JSON.stringify(settings));
  } catch {
    /* almacenamiento no disponible */
  }
}

export function formatPracticeTime(ms: number): string {
  const safe = Number.isFinite(ms) && ms > 0 ? ms : 0;
  const totalSec = Math.floor(safe / 1000);
  if (totalSec < 60) return `${totalSec} s`;
  const minutes = Math.floor(totalSec / 60);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return `${hours} h ${minutes % 60} min`;
}

export function statsSummary(
  stats: PracticeStats | null | undefined,
  t: (key: string, vars?: Record<string, string | number>) => string,
): string {
  if (!stats || stats.totalMs <= 0) return t('Sin práctica registrada');
  const parts = [t('{time} practicados', { time: formatPracticeTime(stats.totalMs) })];
  if (stats.sessions > 0) {
    parts.push(
      stats.sessions === 1
        ? t('{n} sesión', { n: stats.sessions })
        : t('{n} sesiones', { n: stats.sessions }),
    );
  }
  if (stats.maxSpeed > 0) parts.push(t('máx {speed}×', { speed: stats.maxSpeed.toFixed(2) }));
  return parts.join(' · ');
}

/** Genera clics de metrónomo/count-in con WebAudio y los programa con antelación. */
export class ClickEngine {
  private ctx: AudioContext | null = null;
  private accentBuffer: AudioBuffer | null = null;
  private normalBuffer: AudioBuffer | null = null;
  private scheduled = new Set<AudioBufferSourceNode>();

  ensure(): AudioContext | null {
    if (!this.ctx) {
      const Ctor =
        (window as any).AudioContext || (window as any).webkitAudioContext;
      if (!Ctor) return null;
      try {
        this.ctx = new Ctor();
        this.accentBuffer = this.makeBuffer(1568);
        this.normalBuffer = this.makeBuffer(988);
      } catch {
        this.ctx = null;
        return null;
      }
    }
    const ctx = this.ctx;
    if (!ctx) return null;
    if (ctx.state === 'suspended') {
      void ctx.resume().catch(() => undefined);
    }
    return ctx;
  }

  private makeBuffer(freq: number): AudioBuffer | null {
    const ctx = this.ctx;
    if (!ctx) return null;
    const sr = ctx.sampleRate;
    const length = Math.max(1, Math.floor(sr * 0.06));
    const buffer = ctx.createBuffer(1, length, sr);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < length; i += 1) {
      const t = i / sr;
      const env = Math.exp(-t * 55);
      data[i] = Math.sin(2 * Math.PI * freq * t) * env * 0.8;
    }
    return buffer;
  }

  schedule(atTime: number, accent: boolean): void {
    const ctx = this.ensure();
    if (!ctx) return;
    const buffer = accent ? this.accentBuffer : this.normalBuffer;
    if (!buffer) return;
    const src = ctx.createBufferSource();
    src.buffer = buffer;
    const gain = ctx.createGain();
    gain.gain.value = accent ? 0.75 : 0.5;
    src.connect(gain);
    gain.connect(ctx.destination);
    src.onended = () => this.scheduled.delete(src);
    this.scheduled.add(src);
    try {
      src.start(Math.max(atTime, ctx.currentTime + 0.002));
    } catch {
      this.scheduled.delete(src);
    }
  }

  stopAll(): void {
    for (const src of this.scheduled) {
      try {
        src.stop();
      } catch {
        /* ya terminó */
      }
    }
    this.scheduled.clear();
  }
}
