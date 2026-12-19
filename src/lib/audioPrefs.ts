import { setItemDebounced } from './debouncedStorage';
export interface AudioPrefs {
  input: string;
  output: string;
  /** Ganancia de entrada 0–2 (1 = 100 %). */
  inputGain: number;
  /** Volumen general 0–1 (0.75 = 75 %). */
  masterGain: number;
  /** Canal de entrada seleccionado (0 = Canal 1). */
  inputChannel: number;
}

const KEY = 'mgh.audio.v1';

const DEFAULTS: AudioPrefs = {
  input: '',
  output: '',
  inputGain: 1,
  masterGain: 0.75,
  inputChannel: 0,
};

export function loadAudioPrefs(): AudioPrefs {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return { ...DEFAULTS };
    const parsed = JSON.parse(raw) as Partial<AudioPrefs>;
    return {
      input: typeof parsed.input === 'string' ? parsed.input : '',
      output: typeof parsed.output === 'string' ? parsed.output : '',
      inputGain: Number.isFinite(parsed.inputGain) ? Math.min(2, Math.max(0, Number(parsed.inputGain))) : DEFAULTS.inputGain,
      masterGain: Number.isFinite(parsed.masterGain) ? Math.min(1, Math.max(0, Number(parsed.masterGain))) : DEFAULTS.masterGain,
      inputChannel: Number.isFinite(parsed.inputChannel) ? Math.min(7, Math.max(0, Math.floor(Number(parsed.inputChannel)))) : DEFAULTS.inputChannel,
    };
  } catch {
    return { ...DEFAULTS };
  }
}

export function storeAudioPrefs(prefs: AudioPrefs): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    /* almacenamiento no disponible */
  }
}

export function storeAudioPrefsSoon(prefs: AudioPrefs): void {
  setItemDebounced(KEY, JSON.stringify(prefs));
}
