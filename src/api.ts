import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import type { AppInfo, AudioDevices, AudioDiagnostics, AudioInfo, CatalogSong, DownloadTabInfo, EngineInfo, ExportResult, ImportTabInput, Levels, LoadedExtra, PlayerInfo, PracticeStats, Song, StemJobStatus, StorageUsage, TabSynthInfo, TunerStatus, WorkerStatus } from './types';
import type { FxNodeSpec } from './lib/rig';

export const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const api = {
  listSongs: () => invoke<Song[]>('list_songs'),
  importTab: (input: ImportTabInput & { data: Uint8Array }) =>
    invoke<Song>('import_tab', input.data, {
      headers: {
        'x-tab-meta': encodeURIComponent(
          JSON.stringify({
            fileName: input.fileName,
            title: input.title,
            artist: input.artist,
            tracks: input.tracks,
          }),
        ),
      },
    }),
  latestDownloadTab: () => invoke<DownloadTabInfo | null>('latest_download_tab'),
  readDownloadTab: async (path: string): Promise<Uint8Array> => {
    const raw = await invoke<ArrayBuffer | Uint8Array | number[]>('read_download_tab', { path });
    if (raw instanceof Uint8Array) return raw;
    if (raw instanceof ArrayBuffer) return new Uint8Array(raw);
    return new Uint8Array(raw);
  },
  getTabData: async (id: string): Promise<Uint8Array> => {
    const raw = await invoke<ArrayBuffer | Uint8Array | number[]>('get_tab_data', { id });
    if (raw instanceof Uint8Array) return raw;
    if (raw instanceof ArrayBuffer) return new Uint8Array(raw);
    return new Uint8Array(raw);
  },
  getSoundFont: async (): Promise<Uint8Array> => {
    const raw = await invoke<ArrayBuffer | Uint8Array | number[]>('get_soundfont');
    if (raw instanceof Uint8Array) return raw;
    if (raw instanceof ArrayBuffer) return new Uint8Array(raw);
    return new Uint8Array(raw);
  },
  deleteSong: (id: string) => invoke<void>('delete_song', { id }),
  searchCatalog: (query: string, inst?: string, difficulty?: number) =>
    invoke<CatalogSong[]>('search_catalog', { query, inst: inst ?? null, difficulty: difficulty ?? null }),
  listAudioDevices: () => invoke<AudioDevices>('list_audio_devices'),
  startAudio: (input?: string, output?: string, inputGain?: number, masterGain?: number) =>
    invoke<EngineInfo>('start_audio', { input: input ?? null, output: output ?? null, inputGain: inputGain ?? 1, masterGain: masterGain ?? 1 }),
  stopAudio: () => invoke<void>('stop_audio'),
  audioStatus: () => invoke<EngineInfo>('audio_status'),
  audioLevels: () => invoke<Levels>('audio_levels'),
  audioMeters: () => invoke<{ levels: Levels; tuner: TunerStatus; inputChannelLevels: number[] }>('audio_meters'),
  setInputChannel: (channel: number) => invoke<void>('set_input_channel', { channel }),
  audioDiagnostics: (input?: string, output?: string) =>
    invoke<AudioDiagnostics>('audio_diagnostics', { input: input ?? null, output: output ?? null }),
  setTestTone: (enabled: boolean) => invoke<void>('set_test_tone', { enabled }),
  setTunerEnabled: (enabled: boolean) => invoke<void>('set_tuner_enabled', { enabled }),
  setAudioGains: (inputGain: number, masterGain: number) => invoke<void>('set_audio_gains', { inputGain, masterGain }),
  setFxChain: async (nodes: FxNodeSpec[]) => {
    // Carga perezosa: precarga modelos NAM/IR guardados solo si la cadena los usa.
    const modelIds = nodes
      .filter((n) => n.type === 'nam' || n.type === 'ir')
      .map((n) => n.id);
    if (modelIds.length) {
      await invoke<void>('preload_fx_models', { nodeIds: modelIds }).catch(() => undefined);
    }
    return invoke<void>('set_fx_chain', { nodes });
  },
  setFxParam: (id: string, key: string, value: number) => invoke<void>('set_fx_param', { id, key, value }),
  setFxBypass: (id: string, enabled: boolean) => invoke<void>('set_fx_bypass', { id, enabled }),
  getAudioInfo: (songId: string) => invoke<AudioInfo | null>('get_audio_info', { songId }),
  attachAudio: (songId: string, fileName: string, bytes: Uint8Array) =>
    invoke<AudioInfo>('attach_audio', bytes, {
      headers: { 'x-song-id': songId, 'x-file-name': encodeURIComponent(fileName) },
    }),
  removeAudio: (songId: string) => invoke<void>('remove_audio', { songId }),
  stemStatus: (songId: string) => invoke<StemJobStatus>('stem_status', { songId }),
  startStemSeparation: (songId: string, model: string) =>
    invoke<void>('start_stem_separation', { songId, model }),
  cancelStemSeparation: (songId: string) => invoke<void>('cancel_stem_separation', { songId }),
  clearStems: (songId: string) => invoke<void>('clear_stems', { songId }),
  loadSongStems: (songId: string) => invoke<PlayerInfo>('load_song_stems', { songId }),
  playerStatus: () => invoke<PlayerInfo>('player_status'),
  playStems: () => invoke<void>('play_stems'),
  pauseStems: () => invoke<void>('pause_stems'),
  stopStems: () => invoke<void>('stop_stems'),
  unloadPlayer: () => invoke<void>('unload_player'),
  seekStems: (ms: number) => invoke<void>('seek_stems', { ms }),
  setStemGain: (kind: string, gain: number) => invoke<void>('set_stem_gain', { kind, gain }),
  setStemMute: (kind: string, muted: boolean) => invoke<void>('set_stem_mute', { kind, muted }),
  setStemSolo: (kind: string, solo: boolean) => invoke<void>('set_stem_solo', { kind, solo }),
  setStemSpeed: (speed: number) => invoke<void>('set_stem_speed', { speed }),
  tunerStatus: () => invoke<TunerStatus>('tuner_status'),
  loadFxNam: (nodeId: string, fileName: string, bytes: Uint8Array) =>
    invoke<LoadedExtra>('load_fx_nam', bytes, {
      headers: { 'x-node-id': nodeId, 'x-file-name': encodeURIComponent(fileName) },
    }),
  loadFxIr: (nodeId: string, fileName: string, bytes: Uint8Array) =>
    invoke<LoadedExtra>('load_fx_ir', bytes, {
      headers: { 'x-node-id': nodeId, 'x-file-name': encodeURIComponent(fileName) },
    }),
  listFxModels: () => invoke<LoadedExtra[]>('list_fx_models'),
  removeFxModel: (nodeId: string) => invoke<void>('remove_fx_model', { nodeId }),
  workerStatus: () => invoke<WorkerStatus>('worker_status'),
  renderTabSynth: (songId: string, trackIndex: number, bytes: Uint8Array) =>
    invoke<TabSynthInfo>('render_tab_synth', bytes, {
      headers: { 'x-song-id': songId, 'x-track-index': String(trackIndex) },
    }),
  recordPractice: (songId: string, deltaMs: number, maxSpeed: number, newSession: boolean) =>
    invoke<PracticeStats>('record_practice', { songId, deltaMs, maxSpeed, newSession }),
  practiceStats: (songId: string) => invoke<PracticeStats>('practice_stats', { songId }),
  listPracticeStats: () => invoke<PracticeStats[]>('list_practice_stats'),
  exportBacking: (
    songId: string,
    mix: Record<string, { gain: number; muted: boolean; solo: boolean }>,
    format: string,
    path: string,
  ) => invoke<ExportResult>('export_backing', { songId, mix, format, path }),
  storageUsage: () => invoke<StorageUsage>('storage_usage'),
  clearSynthCache: () => invoke<number>('clear_synth_cache'),
  appInfo: () => invoke<AppInfo>('app_info'),
  openExternal: (url: string) => openUrl(url),
};
