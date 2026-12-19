import * as alphaTab from '@coderline/alphatab';
import type { ImportTrack, Instrument } from '../types';

export interface ParsedTab {
  title: string;
  artist: string;
  tracks: ImportTrack[];
}

export type PlaybackSource = 'tab' | 'stems' | 'tab-native';

export function createSettings(source: PlaybackSource = 'tab'): alphaTab.Settings {
  const settings = new alphaTab.Settings();
  settings.core.fontDirectory = '/font/';
  settings.core.logLevel = alphaTab.LogLevel.Error;
  const external = source === 'stems' || source === 'tab-native';
  settings.player.playerMode = external
    ? alphaTab.PlayerMode.EnabledExternalMedia
    : alphaTab.PlayerMode.EnabledAutomatic;
  settings.player.soundFont = external ? '' : '/soundfont/sonivox.sf2';
  settings.player.enableCursor = true;
  settings.player.enableUserInteraction = true;
  settings.display.layoutMode = alphaTab.LayoutMode.Page;
  settings.display.scale = 1.15;
  return settings;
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
