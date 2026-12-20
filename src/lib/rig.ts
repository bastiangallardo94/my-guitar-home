import { setItemDebounced } from './debouncedStorage';
export type EffectType =
  | 'gate' | 'comp' | 'drive' | 'distortion' | 'eq' | 'chorus'
  | 'delay' | 'reverb' | 'amp' | 'cab' | 'fuzz' | 'bitcrush' | 'nam' | 'ir'
  | 'ts' | 'muff' | 'rat' | 'phaser' | 'flanger' | 'tremolo';

export type PedalThemeId = 'grunge' | 'bit8' | 'bleach';

export interface PedalThemeDef {
  id: PedalThemeId;
  name: string;
  desc: string;
}

export const PEDAL_THEMES: PedalThemeDef[] = [
  { id: 'grunge', name: 'Garaje 91', desc: 'Papel envejecido, tinta y sombras duras. Fuzz y preset Riff Crudo.' },
  { id: 'bit8', name: 'Chip 8', desc: 'Índigo, menta y sprites 8×8. Bitcrusher y preset Arcade 8-bit.' },
  { id: 'bleach', name: 'Fotocopia', desc: 'Blanco y negro de fanzine. Preset Crudo B/N.' },
];

export interface ParamDef {
  key: string;
  label: string;
  min: number;
  max: number;
  step: number;
  unit: string;
  default: number;
}

export interface EffectDef {
  name: string;
  category: string;
  desc: string;
  color: string;
  theme?: PedalThemeId;
  params: ParamDef[];
}

export interface RigNode {
  id: string;
  type: EffectType;
  enabled: boolean;
  params: Record<string, number>;
}

export interface RigPreset {
  name: string;
  theme?: PedalThemeId;
  nodes: { type: EffectType; params?: Record<string, number> }[];
}

export interface FxNodeSpec {
  id: string;
  type: EffectType;
  enabled: boolean;
  params: Record<string, number>;
}

export const EFFECT_DEFS: Record<EffectType, EffectDef> = {
  gate: {
    name: 'Noise Gate', category: 'Dinámica', color: '#2f7f6f',
    desc: 'Corta el ruido y el zumbido cuando no tocas. Un umbral más alto corta antes y de forma más agresiva.',
    params: [
      { key: 'threshold', label: 'Umbral', min: -80, max: -20, step: 1, unit: ' dB', default: -55 },
      { key: 'release', label: 'Release', min: 10, max: 500, step: 5, unit: ' ms', default: 80 },
    ],
  },
  comp: {
    name: 'Compresor', category: 'Dinámica', color: '#2f7fa6',
    desc: 'Empareja el volumen de las notas y alarga la sustain sin subir el ruido de fondo.',
    params: [
      { key: 'sustain', label: 'Sustain', min: 0, max: 100, step: 1, unit: ' %', default: 45 },
      { key: 'level', label: 'Nivel', min: 0, max: 100, step: 1, unit: ' %', default: 65 },
      { key: 'attack', label: 'Ataque', min: 1, max: 100, step: 1, unit: ' ms', default: 10 },
    ],
  },
  drive: {
    name: 'Overdrive', category: 'Ganancia', color: '#c9511f',
    desc: 'Saturación de op-amp con recorte asimétrico y sobremuestreo 2×: reacciona al volumen de tu guitarra como un pedal de válvula.',
    params: [
      { key: 'gain', label: 'Ganancia', min: 0, max: 100, step: 1, unit: ' %', default: 55 },
      { key: 'tone', label: 'Tono', min: 0, max: 100, step: 1, unit: ' %', default: 50 },
      { key: 'level', label: 'Nivel', min: 0, max: 100, step: 1, unit: ' %', default: 65 },
    ],
  },
  distortion: {
    name: 'Distortion', category: 'Ganancia', color: '#a8322a',
    desc: 'Clip de diodos con más ganancia, cuerpo saturado y sobremuestreo 2× para riffs pesados y leads sin aliasing.',
    params: [
      { key: 'gain', label: 'Ganancia', min: 0, max: 100, step: 1, unit: ' %', default: 70 },
      { key: 'tone', label: 'Tono', min: 0, max: 100, step: 1, unit: ' %', default: 45 },
      { key: 'level', label: 'Nivel', min: 0, max: 100, step: 1, unit: ' %', default: 60 },
    ],
  },
  ts: {
    name: 'Tube Screamer', category: 'Ganancia', color: '#3f8f6b',
    desc: 'Overdrive de inspiración circuital: recorta medios y agudos con diodos asimétricos, deja pasar el grave limpio y realza la zona media.',
    params: [
      { key: 'gain', label: 'Ganancia', min: 0, max: 100, step: 1, unit: ' %', default: 55 },
      { key: 'tone', label: 'Tono', min: 0, max: 100, step: 1, unit: ' %', default: 55 },
      { key: 'level', label: 'Nivel', min: 0, max: 100, step: 1, unit: ' %', default: 65 },
    ],
  },
  muff: {
    name: 'Big Muff', category: 'Fuzz', color: '#c0552e',
    desc: 'Fuzz de dos etapas en cascada con recorte asimétrico y stack de tono pasivo: graves enormes, medios hundidos y sustain infinito.',
    params: [
      { key: 'gain', label: 'Sustain', min: 0, max: 100, step: 1, unit: ' %', default: 75 },
      { key: 'tone', label: 'Tono', min: 0, max: 100, step: 1, unit: ' %', default: 50 },
      { key: 'level', label: 'Nivel', min: 0, max: 100, step: 1, unit: ' %', default: 60 },
    ],
  },
  rat: {
    name: 'RAT', category: 'Distorsión', color: '#8a3c2d',
    desc: 'Distorsión de op-amp con diodos de silicio a masa y filtro posterior: mordisco agudo, medios ásperos y gran definición en acordes.',
    params: [
      { key: 'gain', label: 'Ganancia', min: 0, max: 100, step: 1, unit: ' %', default: 70 },
      { key: 'tone', label: 'Filtro', min: 0, max: 100, step: 1, unit: ' %', default: 50 },
      { key: 'level', label: 'Nivel', min: 0, max: 100, step: 1, unit: ' %', default: 60 },
    ],
  },
  phaser: {
    name: 'Phaser', category: 'Modulación', color: '#7b5ea7',
    desc: 'Cuatro etapas all-pass barridas por LFO con realimentación: valles móviles en el espectro, del rock psicodélico al funk.',
    params: [
      { key: 'rate', label: 'Velocidad', min: 0.05, max: 5, step: 0.05, unit: ' Hz', default: 0.5 },
      { key: 'depth', label: 'Profundidad', min: 0, max: 100, step: 1, unit: ' %', default: 70 },
      { key: 'feedback', label: 'Realimentación', min: 0, max: 90, step: 1, unit: ' %', default: 35 },
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 50 },
    ],
  },
  flanger: {
    name: 'Flanger', category: 'Modulación', color: '#2f6f8f',
    desc: 'Retardo corto modulado por LFO con realimentación: barrido metálico «jet plane» de los 70 y 80.',
    params: [
      { key: 'rate', label: 'Velocidad', min: 0.05, max: 3, step: 0.05, unit: ' Hz', default: 0.25 },
      { key: 'depth', label: 'Profundidad', min: 0, max: 100, step: 1, unit: ' %', default: 60 },
      { key: 'feedback', label: 'Realimentación', min: 0, max: 90, step: 1, unit: ' %', default: 45 },
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 50 },
    ],
  },
  tremolo: {
    name: 'Trémolo', category: 'Modulación', color: '#b5651d',
    desc: 'Modulación de amplitud con forma de seno a onda cuadrada: el pulso clásico del rock de los 60 y el surf.',
    params: [
      { key: 'rate', label: 'Velocidad', min: 0.5, max: 15, step: 0.1, unit: ' Hz', default: 4.5 },
      { key: 'depth', label: 'Profundidad', min: 0, max: 100, step: 1, unit: ' %', default: 55 },
      { key: 'shape', label: 'Forma', min: 0, max: 100, step: 1, unit: ' %', default: 20 },
    ],
  },
  eq: {
    name: 'EQ 3 bandas', category: 'Tono', color: '#6b5b95',
    desc: 'Ajusta graves, medios y agudos antes o después de los pedales de ganancia.',
    params: [
      { key: 'low', label: 'Graves', min: -12, max: 12, step: 0.5, unit: ' dB', default: 0 },
      { key: 'mid', label: 'Medios', min: -12, max: 12, step: 0.5, unit: ' dB', default: 0 },
      { key: 'high', label: 'Agudos', min: -12, max: 12, step: 0.5, unit: ' dB', default: 0 },
    ],
  },
  chorus: {
    name: 'Chorus', category: 'Modulación', color: '#2e8f9e',
    desc: 'Duplica ligeramente la señal con desafinación y retardo para un sonido amplio y cristalino.',
    params: [
      { key: 'rate', label: 'Velocidad', min: 0.1, max: 5, step: 0.1, unit: ' Hz', default: 0.8 },
      { key: 'depth', label: 'Profundidad', min: 0, max: 100, step: 1, unit: ' %', default: 35 },
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 30 },
    ],
  },
  delay: {
    name: 'Delay', category: 'Ambiente', color: '#c98a1f',
    desc: 'Repite lo que tocas con un tiempo ajustable y repeticiones que se oscurecen (filtro de tono en la realimentación).',
    params: [
      { key: 'time', label: 'Tiempo', min: 60, max: 900, step: 10, unit: ' ms', default: 320 },
      { key: 'feedback', label: 'Feedback', min: 0, max: 90, step: 1, unit: ' %', default: 35 },
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 28 },
      { key: 'tone', label: 'Tono', min: 0, max: 100, step: 1, unit: ' %', default: 50 },
    ],
  },
  reverb: {
    name: 'Reverb', category: 'Ambiente', color: '#3e6f62',
    desc: 'Coloca tu sonido en un espacio. Auméntalo en pasajes limpios y baladas.',
    params: [
      { key: 'size', label: 'Tamaño', min: 0, max: 100, step: 1, unit: ' %', default: 55 },
      { key: 'damping', label: 'Damping', min: 0, max: 100, step: 1, unit: ' %', default: 40 },
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 22 },
    ],
  },
  amp: {
    name: 'Amp · Clean', category: 'Amplificador', color: '#b05a1f',
    desc: 'Amplificador de válvulas simplificado (saturación suave + tono). Para un modelo neuronal real, añade Amp NAM.',
    params: [
      { key: 'drive', label: 'Drive', min: 0, max: 100, step: 1, unit: ' %', default: 30 },
      { key: 'bass', label: 'Graves', min: 0, max: 100, step: 1, unit: ' %', default: 45 },
      { key: 'presence', label: 'Presencia', min: 0, max: 100, step: 1, unit: ' %', default: 55 },
    ],
  },
  cab: {
    name: 'Cabinet 4x12', category: 'Gabinete', color: '#5b564d',
    desc: 'Filtro de gabinete aproximado (graves/agudos + resonancia). Para una respuesta de impulso real, añade Cabinet IR.',
    params: [
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 100 },
      { key: 'resonance', label: 'Resonancia', min: 0, max: 100, step: 1, unit: ' %', default: 40 },
      { key: 'presence', label: 'Presencia', min: 0, max: 100, step: 1, unit: ' %', default: 55 },
    ],
  },
  fuzz: {
    name: 'Fuzz', category: 'Ganancia', color: '#d9771f', theme: 'grunge',
    desc: 'Fuzz de garaje con bias hambriento y puerta por envolvente: saturación gruesa, ronca y con sustain vivo.',
    params: [
      { key: 'gain', label: 'Ganancia', min: 0, max: 100, step: 1, unit: ' %', default: 70 },
      { key: 'tone', label: 'Tono', min: 0, max: 100, step: 1, unit: ' %', default: 45 },
      { key: 'level', label: 'Nivel', min: 0, max: 100, step: 1, unit: ' %', default: 62 },
    ],
  },
  bitcrush: {
    name: 'Bitcrusher', category: '8-bit', color: '#2dbf7f', theme: 'bit8',
    desc: 'Reduce bits y frecuencia de muestreo para un sonido de videojuego retro.',
    params: [
      { key: 'bits', label: 'Bits', min: 1, max: 8, step: 1, unit: ' bit', default: 5 },
      { key: 'rate', label: 'Sample rate', min: 5, max: 100, step: 1, unit: ' %', default: 40 },
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 75 },
    ],
  },
  nam: {
    name: 'Amp NAM', category: 'Amplificador NAM', color: '#8a5a2b',
    desc: 'Modelo neuronal .nam (WaveNet, LSTM, Linear, Sequential) cargado desde archivo o desde la biblioteca de 20 amplis. Sin modelo, la señal pasa limpia. Remuestrea si el modelo usa otra frecuencia.',
    params: [
      { key: 'input', label: 'Entrada', min: -24, max: 24, step: 0.5, unit: ' dB', default: 0 },
      { key: 'level', label: 'Nivel', min: -24, max: 24, step: 0.5, unit: ' dB', default: 0 },
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 100 },
    ],
  },
  ir: {
    name: 'Cabinet IR', category: 'Gabinete IR', color: '#4f5a63',
    desc: 'Respuesta de impulso .wav real: convolución FIR directa con tu IR (mono, hasta 2048 taps) o elige uno de la biblioteca de 20 amplis. Sin archivo, la señal pasa limpia.',
    params: [
      { key: 'mix', label: 'Mezcla', min: 0, max: 100, step: 1, unit: ' %', default: 100 },
      { key: 'level', label: 'Nivel', min: -24, max: 12, step: 0.5, unit: ' dB', default: 0 },
    ],
  },
};

export const EFFECT_TYPES = Object.keys(EFFECT_DEFS) as EffectType[];

export const RIG_PRESETS: RigPreset[] = [
  {
    name: 'Clean',
    nodes: [
      { type: 'gate' }, { type: 'comp', params: { sustain: 30, level: 60, attack: 20 } },
      { type: 'amp', params: { drive: 18, bass: 50, presence: 60 } }, { type: 'cab' },
      { type: 'chorus', params: { rate: 0.6, depth: 25, mix: 22 } }, { type: 'reverb', params: { size: 60, damping: 45, mix: 20 } },
    ],
  },
  {
    name: 'Crunch (Mi rig)',
    nodes: [{ type: 'gate' }, { type: 'comp' }, { type: 'drive' }, { type: 'amp' }, { type: 'cab' }, { type: 'delay' }, { type: 'reverb' }],
  },
  {
    name: 'Lead',
    nodes: [
      { type: 'gate' }, { type: 'comp' },
      { type: 'drive', params: { gain: 75, tone: 52, level: 68 } },
      { type: 'eq', params: { mid: 2.5, high: 1.5 } },
      { type: 'delay', params: { time: 420, feedback: 45, mix: 30 } },
      { type: 'reverb', params: { size: 70, mix: 26 } },
    ],
  },
  {
    name: 'Ambient',
    nodes: [
      { type: 'comp' },
      { type: 'chorus', params: { rate: 0.4, depth: 45, mix: 35 } },
      { type: 'delay', params: { time: 520, feedback: 55, mix: 38 } },
      { type: 'reverb', params: { size: 85, damping: 30, mix: 45 } },
    ],
  },
  {
    name: 'Riff Crudo',
    theme: 'grunge',
    nodes: [
      { type: 'gate' }, { type: 'fuzz', params: { gain: 72, tone: 48, level: 62 } },
      { type: 'drive', params: { gain: 38, tone: 55, level: 60 } },
      { type: 'amp', params: { drive: 42, bass: 48, presence: 58 } }, { type: 'cab' },
      { type: 'reverb', params: { size: 50, damping: 45, mix: 18 } },
    ],
  },
  {
    name: 'Arcade 8-bit',
    theme: 'bit8',
    nodes: [
      { type: 'bitcrush', params: { bits: 5, rate: 40, mix: 75 } },
      { type: 'comp', params: { sustain: 40, level: 62, attack: 8 } },
      { type: 'drive', params: { gain: 48, tone: 60, level: 62 } },
      { type: 'delay', params: { time: 260, feedback: 40, mix: 30 } },
      { type: 'reverb', params: { size: 45, damping: 50, mix: 18 } },
    ],
  },
  {
    name: 'Crudo B/N',
    theme: 'bleach',
    nodes: [
      { type: 'gate' }, { type: 'comp', params: { sustain: 40, level: 65, attack: 8 } },
      { type: 'amp', params: { drive: 38, bass: 55, presence: 60 } }, { type: 'cab' },
      { type: 'reverb', params: { size: 42, damping: 55, mix: 14 } },
    ],
  },
  {
    name: 'Blues Screamer',
    nodes: [
      { type: 'gate' }, { type: 'comp', params: { sustain: 35, level: 62, attack: 15 } },
      { type: 'ts', params: { gain: 45, tone: 58, level: 65 } },
      { type: 'amp', params: { drive: 22, bass: 48, presence: 58 } }, { type: 'cab' },
      { type: 'reverb', params: { size: 48, damping: 45, mix: 18 } },
    ],
  },
  {
    name: 'Muro de Fuzz',
    theme: 'grunge',
    nodes: [
      { type: 'gate' }, { type: 'muff', params: { gain: 78, tone: 52, level: 58 } },
      { type: 'amp', params: { drive: 25, bass: 55, presence: 46 } }, { type: 'cab' },
      { type: 'reverb', params: { size: 55, damping: 40, mix: 20 } },
    ],
  },
  {
    name: 'RAT de Metal',
    nodes: [
      { type: 'gate' }, { type: 'rat', params: { gain: 82, tone: 55, level: 58 } },
      { type: 'eq', params: { low: 1.5, mid: -2, high: 1.5 } },
      { type: 'amp', params: { drive: 35, bass: 52, presence: 62 } }, { type: 'cab' },
      { type: 'delay', params: { time: 340, feedback: 30, mix: 18, tone: 45 } },
      { type: 'reverb', params: { size: 50, damping: 45, mix: 18 } },
    ],
  },
  {
    name: 'Swirl Psych',
    nodes: [
      { type: 'comp', params: { sustain: 35, level: 62, attack: 12 } },
      { type: 'phaser', params: { rate: 0.3, depth: 85, feedback: 55, mix: 60 } },
      { type: 'flanger', params: { rate: 0.18, depth: 50, feedback: 38, mix: 32 } },
      { type: 'amp', params: { drive: 16, bass: 52, presence: 62 } }, { type: 'cab' },
      { type: 'delay', params: { time: 480, feedback: 45, mix: 28, tone: 42 } },
      { type: 'reverb', params: { size: 76, damping: 36, mix: 32 } },
    ],
  },
  {
    name: 'Trémolo Surf',
    nodes: [
      { type: 'comp', params: { sustain: 30, level: 62, attack: 15 } },
      { type: 'tremolo', params: { rate: 5.2, depth: 65, shape: 12 } },
      { type: 'amp', params: { drive: 15, bass: 55, presence: 70 } }, { type: 'cab' },
      { type: 'reverb', params: { size: 78, damping: 32, mix: 32 } },
    ],
  },
];

let idCounter = 0;
export function newNodeId(): string {
  idCounter += 1;
  return `fx-${Date.now().toString(36)}-${idCounter}`;
}

export function defaultParams(type: EffectType): Record<string, number> {
  const out: Record<string, number> = {};
  for (const p of EFFECT_DEFS[type].params) out[p.key] = p.default;
  return out;
}

export function makeNode(type: EffectType, overrides?: Record<string, number>): RigNode {
  return { id: newNodeId(), type, enabled: true, params: { ...defaultParams(type), ...(overrides ?? {}) } };
}

export function nodesFromPreset(name: string): RigNode[] {
  const preset = RIG_PRESETS.find((p) => p.name === name) ?? RIG_PRESETS[1];
  return preset.nodes.map((n) => makeNode(n.type, n.params));
}

export function themeForPreset(name: string): PedalThemeId | null {
  return RIG_PRESETS.find((p) => p.name === name)?.theme ?? null;
}

/* ------------------------- Presets de usuario y asignación ------------------------- */

export interface UserRigPreset {
  name: string;
  theme: PedalThemeId;
  nodes: { type: EffectType; enabled?: boolean; params?: Record<string, number> }[];
}

export interface PresetOption {
  name: string;
  theme?: PedalThemeId;
  factory: boolean;
  nodeCount: number;
}

const USER_PRESETS_KEY = 'mgh.presets.v1';
const SONG_RIG_KEY = 'mgh.songRig.v1';

function validPresetNode(n: any): boolean {
  return (
    n &&
    typeof n === 'object' &&
    typeof n.type === 'string' &&
    n.type in EFFECT_DEFS &&
    (n.params === undefined || (typeof n.params === 'object' && n.params !== null))
  );
}

export function loadUserPresets(): UserRigPreset[] {
  try {
    const raw = window.localStorage.getItem(USER_PRESETS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as UserRigPreset[];
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (p) =>
          p &&
          typeof p.name === 'string' &&
          p.name.trim().length > 0 &&
          !RIG_PRESETS.some((f) => f.name === p.name) &&
          Array.isArray(p.nodes) &&
          p.nodes.every(validPresetNode),
      )
      .map((p) => ({
        name: p.name,
        theme: isPedalTheme(p.theme) ? p.theme : 'grunge',
        nodes: p.nodes.map((n) => ({
          type: n.type,
          enabled: n.enabled !== false,
          params: n.params ? { ...defaultParams(n.type), ...n.params } : defaultParams(n.type),
        })),
      }));
  } catch {
    return [];
  }
}

export function storeUserPresets(presets: UserRigPreset[]): void {
  try {
    window.localStorage.setItem(USER_PRESETS_KEY, JSON.stringify(presets));
  } catch {
    /* almacenamiento no disponible */
  }
}

export function makeUserPreset(name: string, nodes: RigNode[], theme: PedalThemeId): UserRigPreset {
  return {
    name,
    theme,
    nodes: nodes.map((n) => ({
      type: n.type,
      enabled: n.enabled,
      params: { ...n.params },
    })),
  };
}

export function validatePresetName(
  rawName: string,
  userPresets: UserRigPreset[],
  options?: { allowExisting?: string },
): { ok: true; name: string } | { ok: false; error: string } {
  const name = rawName.trim().replace(/\s+/g, ' ');
  if (!name) return { ok: false, error: 'Escribe un nombre para el preset.' };
  if (name.length > 48) return { ok: false, error: 'El nombre es demasiado largo (máximo 48).' };
  const lower = name.toLowerCase();
  if (RIG_PRESETS.some((p) => p.name.toLowerCase() === lower)) {
    return { ok: false, error: 'Ese nombre es de un preset de fábrica; elige otro.' };
  }
  if (
    userPresets.some(
      (p) => p.name.toLowerCase() === lower && p.name.toLowerCase() !== options?.allowExisting?.toLowerCase(),
    )
  ) {
    return { ok: false, error: 'Ya existe un preset con ese nombre.' };
  }
  return { ok: true, name };
}

export function allPresetOptions(userPresets: UserRigPreset[]): PresetOption[] {
  return [
    ...RIG_PRESETS.map((p) => ({
      name: p.name,
      theme: p.theme,
      factory: true,
      nodeCount: p.nodes.length,
    })),
    ...userPresets.map((p) => ({
      name: p.name,
      theme: p.theme,
      factory: false,
      nodeCount: p.nodes.length,
    })),
  ];
}

export function findAnyPreset(name: string, userPresets: UserRigPreset[]): PresetOption & { nodes: any[] } | null {
  const factory = RIG_PRESETS.find((p) => p.name === name);
  if (factory) return { name: factory.name, theme: factory.theme, factory: true, nodeCount: factory.nodes.length, nodes: factory.nodes };
  const user = userPresets.find((p) => p.name === name);
  if (user) return { name: user.name, theme: user.theme, factory: false, nodeCount: user.nodes.length, nodes: user.nodes };
  return null;
}

export function nodesFromAnyPreset(name: string, userPresets: UserRigPreset[]): RigNode[] {
  const found = findAnyPreset(name, userPresets);
  if (!found) return nodesFromPreset(name);
  return found.nodes.map((n: any) => {
    const node = makeNode(n.type, n.params);
    if (n.enabled === false) node.enabled = false;
    return node;
  });
}

export function themeForAnyPreset(name: string, userPresets: UserRigPreset[]): PedalThemeId | null {
  return findAnyPreset(name, userPresets)?.theme ?? null;
}

export function presetForSong(songId: string): string | null {
  try {
    const raw = window.localStorage.getItem(SONG_RIG_KEY);
    if (!raw) return null;
    const map = JSON.parse(raw) as Record<string, string>;
    return map && typeof map[songId] === 'string' ? map[songId] : null;
  } catch {
    return null;
  }
}

export function assignPresetToSong(songId: string, presetName: string | null): void {
  try {
    const raw = window.localStorage.getItem(SONG_RIG_KEY);
    const map = raw ? (JSON.parse(raw) as Record<string, string>) : {};
    if (presetName) map[songId] = presetName;
    else delete map[songId];
    window.localStorage.setItem(SONG_RIG_KEY, JSON.stringify(map));
  } catch {
    /* almacenamiento no disponible */
  }
}

export function effectsForTheme(theme: PedalThemeId): EffectType[] {
  return EFFECT_TYPES.filter((t) => {
    const def = EFFECT_DEFS[t];
    return !def.theme || def.theme === theme;
  });
}

export function isPedalTheme(value: unknown): value is PedalThemeId {
  return value === 'grunge' || value === 'bit8' || value === 'bleach';
}

export function pedalArtSrc(type: EffectType, theme: PedalThemeId): string {
  return theme === 'bit8' ? `/img/pedals/bit8/${type}.svg` : `/img/pedals/${type}.svg`;
}

export function toFxSpecs(nodes: RigNode[]): FxNodeSpec[] {
  return nodes.map((n) => ({ id: n.id, type: n.type, enabled: n.enabled, params: n.params }));
}

const STORAGE_KEY = 'mgh.rig.v1';

export interface StoredRig {
  presetName: string;
  nodes: RigNode[];
  theme: PedalThemeId;
}

export function loadStoredRig(): StoredRig {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as StoredRig;
      if (parsed && Array.isArray(parsed.nodes) && parsed.nodes.every((n) => n && typeof n.id === 'string' && n.type in EFFECT_DEFS && n.params)) {
        const presetTheme = themeForPreset(parsed.presetName || '');
        const theme = isPedalTheme(parsed.theme) ? parsed.theme : presetTheme ?? 'grunge';
        return { presetName: parsed.presetName || 'Personalizado', nodes: parsed.nodes, theme };
      }
    }
  } catch {
    /* almacenamiento no disponible o corrupto */
  }
  return { presetName: 'Crunch (Mi rig)', nodes: nodesFromPreset('Crunch (Mi rig)'), theme: 'grunge' };
}

export function storeRig(rig: StoredRig): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(rig));
  } catch {
    /* noop */
  }
}

/** Persistencia diferida para sliders/efectos frecuentes (evita escrituras por evento). */
export function storeRigSoon(rig: StoredRig): void {
  setItemDebounced(STORAGE_KEY, JSON.stringify(rig));
}

export function formatParam(value: number, def: ParamDef): string {
  const rounded = Math.round(value * 100) / 100;
  return `${rounded}${def.unit}`;
}
