import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import type { AppInfo, AudioDevices, CatalogSong, ImportTabInput, Song, TabData } from './types';

export const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const api = {
  listSongs: () => invoke<Song[]>('list_songs'),
  importTab: (input: ImportTabInput) => invoke<Song>('import_tab', { input }),
  getTabData: (id: string) => invoke<TabData>('get_tab_data', { id }),
  deleteSong: (id: string) => invoke<void>('delete_song', { id }),
  searchCatalog: (query: string, inst?: string, difficulty?: number) =>
    invoke<CatalogSong[]>('search_catalog', { query, inst: inst ?? null, difficulty: difficulty ?? null }),
  listAudioDevices: () => invoke<AudioDevices>('list_audio_devices'),
  startInputMeter: (device?: string, gain?: number) =>
    invoke<void>('start_input_meter', { device: device ?? null, gain: gain ?? 1 }),
  stopInputMeter: () => invoke<void>('stop_input_meter'),
  getInputLevel: () => invoke<number>('get_input_level'),
  appInfo: () => invoke<AppInfo>('app_info'),
  openExternal: (url: string) => openUrl(url),
};
