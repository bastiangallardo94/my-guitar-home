import { setItemDebounced } from './debouncedStorage';
export interface StemModelDef {
  id: string;
  name: string;
  description: string;
  license: string;
}

export const STEM_MODELS: StemModelDef[] = [
  {
    id: 'htdemucs_6s',
    name: 'Equilibrado · 6 pistas',
    description: 'Separa voces, batería, bajo, guitarra, piano y otros. Usa la GPU (CUDA) si está disponible.',
    license: 'Demucs v4 (htdemucs_6s) · código MIT · pesos solo uso científico según su autor',
  },
  {
    id: 'htdemucs',
    name: 'Rápido · 4 pistas',
    description: 'Voces, batería, bajo y otros (guitarra y demás instrumentos juntos). Modelo más ligero.',
    license: 'Demucs v4 (htdemucs) · código MIT · pesos solo uso científico según su autor',
  },
];

export interface StemKindDef {
  kind: string;
  name: string;
}

export const STEM_KINDS: StemKindDef[] = [
  { kind: 'vocals', name: 'Voces' },
  { kind: 'drums', name: 'Batería' },
  { kind: 'bass', name: 'Bajo' },
  { kind: 'guitar', name: 'Guitarra' },
  { kind: 'piano', name: 'Piano' },
  { kind: 'other', name: 'Otros' },
  { kind: 'instrumental', name: 'Instrumental' },
];

export function stemLabel(kind: string): string {
  return STEM_KINDS.find((k) => k.kind === kind)?.name ?? kind;
}

export function formatModelName(id: string): string {
  return STEM_MODELS.find((m) => m.id === id)?.name ?? id;
}

export interface StemMix {
  gain: number;
  muted: boolean;
  solo: boolean;
}

export type StemMixState = Record<string, StemMix>;

export function defaultStemMix(kinds: string[]): StemMixState {
  const mix: StemMixState = {};
  for (const kind of kinds) mix[kind] = { gain: 1, muted: false, solo: false };
  return mix;
}

function mixKey(songId: string) {
  return `mgh.mix.${songId}`;
}

export function loadStoredMix(songId: string, kinds: string[]): StemMixState {
  const base = defaultStemMix(kinds);
  try {
    const raw = localStorage.getItem(mixKey(songId));
    if (!raw) return base;
    const parsed = JSON.parse(raw) as Record<string, Partial<StemMix>>;
    for (const kind of kinds) {
      const saved = parsed[kind];
      if (saved) {
        base[kind] = {
          gain: Number.isFinite(saved.gain) ? Math.min(1, Math.max(0, Number(saved.gain))) : 1,
          muted: Boolean(saved.muted),
          solo: Boolean(saved.solo),
        };
      }
    }
  } catch {
    /* ignorar almacenamiento corrupto */
  }
  return base;
}

export function storeMix(songId: string, mix: StemMixState): void {
  try {
    localStorage.setItem(mixKey(songId), JSON.stringify(mix));
  } catch {
    /* almacenamiento no disponible */
  }
}

export function storeMixSoon(songId: string, mix: StemMixState): void {
  setItemDebounced(mixKey(songId), JSON.stringify(mix));
}

export type MixPreset = 'all' | 'no-guitar' | 'guitar-only';

/** Devuelve una mezcla nueva aplicando un preset rápido tipo "Sin guitarra". */
export function applyMixPreset(mix: StemMixState, preset: MixPreset): StemMixState {
  const next: StemMixState = {};
  for (const [kind, value] of Object.entries(mix)) {
    const item = { ...value, muted: false, solo: false };
    if (preset === 'no-guitar' && kind === 'guitar') item.muted = true;
    if (preset === 'guitar-only' && kind === 'guitar') item.solo = true;
    next[kind] = item;
  }
  return next;
}

/** Transcripción del estado de mezcla al motor nativo. */
export async function pushMixToEngine(
  mix: StemMixState,
  setGain: (kind: string, gain: number) => Promise<unknown>,
  setMute: (kind: string, muted: boolean) => Promise<unknown>,
  setSolo: (kind: string, solo: boolean) => Promise<unknown>,
  kinds?: string[],
): Promise<void> {
  const list = kinds ?? Object.keys(mix);
  for (const kind of list) {
    const item = mix[kind];
    if (!item) continue;
    await Promise.all([setGain(kind, item.gain), setMute(kind, item.muted), setSolo(kind, item.solo)]);
  }
}
