import * as alphaTab from '@coderline/alphatab';
import { api } from '../api';
import type { ImportTrack, Instrument } from '../types';

export interface ParsedTab {
  title: string;
  artist: string;
  tracks: ImportTrack[];
}

export type PlaybackSource = 'tab' | 'stems' | 'tab-native';

export function createSettings(source: PlaybackSource = 'tab', soundFontUrl = ''): alphaTab.Settings {
  const settings = new alphaTab.Settings();
  settings.core.fontDirectory = '/font/';
  settings.core.logLevel = alphaTab.LogLevel.Error;
  const external = source === 'stems' || source === 'tab-native';
  settings.player.playerMode = external
    ? alphaTab.PlayerMode.EnabledExternalMedia
    : alphaTab.PlayerMode.EnabledAutomatic;
  settings.player.soundFont = external ? '' : soundFontUrl;
  settings.player.enableCursor = true;
  settings.player.enableAnimatedBeatCursor = true;
  // Click en un beat para buscar; el rango A–B lo gestiona la app para no
  // chocar con la selección nativa de alphaTab.
  settings.player.enableSeekToClick = true;
  settings.player.enablePlaybackRangeSelection = false;
  settings.player.enableElementHighlighting = true;
  // Estilo Songsterr: seguir la línea actual y mostrar la siguiente; solo
  // desplaza cuando el compás activo sale de pantalla.
  settings.player.scrollMode = alphaTab.ScrollMode.OffScreen;
  settings.player.scrollSpeed = 260;
  settings.player.scrollOffsetY = 18;
  settings.display.layoutMode = alphaTab.LayoutMode.Page;
  settings.display.scale = 1.15;
  return settings;
}

let soundFontUrlPromise: Promise<string> | null = null;

/** URL de objeto perezosa con el SoundFont (solo para el fallback WebAudio). */
export function loadSoundFontUrl(): Promise<string> {
  if (!soundFontUrlPromise) {
    soundFontUrlPromise = api
      .getSoundFont()
      .then((bytes) => {
        const buffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
        return URL.createObjectURL(new Blob([buffer], { type: 'application/octet-stream' }));
      })
      .catch((err) => {
        soundFontUrlPromise = null;
        throw err;
      });
  }
  return soundFontUrlPromise;
}

function guessInstrument(track: any): Instrument {
  const name = String(track?.name ?? '').toLowerCase();
  const program = Number(track?.playbackInfo?.program ?? 0);
  const percussion = Boolean(track?.isPercussion) || Number(program) >= 1024 || /drum|bater|perc/.test(name);
  if (percussion) return 'drums';
  if (/bass|bajo/.test(name) || (program >= 32 && program <= 39)) return 'bass';
  if (/vocal|voice|voz|cant/.test(name)) return 'vocals';
  if (/piano|key|tecl/.test(name) || (program >= 0 && program <= 7)) return 'piano';
  if (/guitar|guitarra|gtr/.test(name) || (program >= 24 && program <= 31)) return 'guitar';
  return 'other';
}

/** Lee metadatos de un archivo de tab usando el importador de alphaTab. */
export function parseTabMetadata(bytes: Uint8Array): ParsedTab {
  const score = alphaTab.importer.ScoreLoader.loadScoreFromBytes(bytes, createSettings()) as any;
  const rawTracks: any[] = Array.from(score.tracks ?? []);
  const tracks: ImportTrack[] = rawTracks.map((t) => ({
    instrument: guessInstrument(t),
    name: String(t?.name || t?.shortName || 'Pista'),
    tuning: null,
    difficulty: null,
  }));
  return {
    title: String(score.title || '').trim(),
    artist: String(score.artist || '').trim(),
    tracks,
  };
}

export function scoreTracks(score: any): any[] {
  return Array.from(score?.tracks ?? []);
}

export function alphaInstrumentLabel(kind: string): string {
  return kind;
}
