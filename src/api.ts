import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import type { AppInfo, AudioDevices, CatalogSong, EngineInfo, ImportTabInput, Levels, Song, TabData } from './types';
import type { FxNodeSpec } from './lib/rig';

export const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const api = {
  listSongs: () => invoke<Song[]>('list_songs'),
  importTab: (input: ImportTabInput) => invoke<Song>('import_tab', { input }),
  getTabData: (id: string) => invoke<TabData>('get_tab_data', { id }),
  deleteSong: (id: string) => invoke<void>('delete_song', { id }),
  searchCatalog: (query: string, inst?: string, difficulty?: number) =>
    invoke<CatalogSong[]>('search_catalog', { query, inst: inst ?? null, difficulty: difficulty ?? null }),
  listAudioDevices: () => invoke<AudioDevices>('list_audio_devices'),
  startAudio: (input?: string, output?: string, inputGain?: number, masterGain?: number) =>
    invoke<EngineInfo>('start_audio', { input: input ?? null, output: output ?? null, inputGain: inputGain ?? 1, masterGain: masterGain ?? 1 }),
  stopAudio: () => invoke<void>('stop_audio'),
  audioStatus: () => invoke<EngineInfo>('audio_status'),
  audioLevels: () => invoke<Levels>('audio_levels'),
  setAudioGains: (inputGain: number, masterGain: number) => invoke<void>('set_audio_gains', { inputGain, masterGain }),
  setFxChain: (nodes: FxNodeSpec[]) => invoke<void>('set_fx_chain', { nodes }),
  setFxParam: (id: string, key: string, value: number) => invoke<void>('set_fx_param', { id, key, value }),
  setFxBypass: (id: string, enabled: boolean) => invoke<void>('set_fx_bypass', { id, enabled }),
  appInfo: () => invoke<AppInfo>('app_info'),
  openExternal: (url: string) => openUrl(url),
};
