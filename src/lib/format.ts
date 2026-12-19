import type { CatalogSong, Instrument } from '../types';

export const INSTRUMENT_LABEL: Record<string, string> = {
  guitar: 'Guitarra',
  bass: 'Bajo',
  drums: 'Batería',
  vocals: 'Voces',
  piano: 'Piano',
  other: 'Otro',
};

export function instrumentLabel(kind: string): string {
  return INSTRUMENT_LABEL[kind] ?? kind;
}

export function formatMs(ms: number): string {
  const safe = Number.isFinite(ms) && ms > 0 ? ms : 0;
  const total = Math.floor(safe / 1000);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

export function tuningName(tuning?: number[] | null): string | null {
  if (!tuning || tuning.length === 0) return null;
  const key = tuning.join(',');
  if (key === '64,59,55,50,45,40') return 'E standard';
  if (key === '43,38,33,28') return 'E standard 4c';
  if (key === '63,58,54,49,44,39') return 'E♭ standard';
  if (key === '62,57,53,48,43,38') return 'D standard';
  if (key === '62,57,54,50,45,38') return 'Drop D';
  return tuning.map((n) => `${NOTE_NAMES[((n % 12) + 12) % 12]}${Math.floor(n / 12) - 1}`).join(' ');
}

export function catalogInstruments(song: CatalogSong): string[] {
  return Array.from(new Set(song.tracks.map((t) => (t.instrument || 'other').toLowerCase())));
}

export function difficultyLabel(level?: number | null): string {
  if (!level) return '—';
  return `${level}/8`;
}

export function initials(title: string): string {
  const words = title.trim().split(/\s+/).filter(Boolean);
  return (words.slice(0, 2).map((w) => w[0]?.toUpperCase() ?? '').join('') || '♪');
}

export function normalizeText(value: string): string {
  return value.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
}

export function normalizeInstrument(value: string): Instrument {
  const allowed: Instrument[] = ['guitar', 'bass', 'drums', 'vocals', 'piano', 'other'];
  return (allowed as string[]).includes(value) ? (value as Instrument) : 'other';
}
