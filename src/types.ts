export type Instrument = 'guitar' | 'bass' | 'drums' | 'vocals' | 'piano' | 'other';

export interface TrackInfo {
  id: string;
  idx: number;
  instrument: Instrument;
  name: string;
  tuning?: string | null;
  difficulty?: number | null;
}

export interface Song {
  id: string;
  title: string;
  artist: string;
  tabFormat: string;
  tracks: TrackInfo[];
  createdAt: number;
  hasAudio: boolean;
  hasStems: boolean;
}

export interface ImportTrack {
  instrument: Instrument;
  name: string;
  tuning?: string | null;
  difficulty?: number | null;
}

export interface ImportTabInput {
  fileName: string;
  title: string;
  artist: string;
  tracks: ImportTrack[];
}

export interface CatalogTrack {
  instrument: string;
  name?: string | null;
  difficulty?: number | null;
}

export interface CatalogSong {
  songId: number;
  title: string;
  artist: string;
  tracks: CatalogTrack[];
  defaultTrack: number;
  difficulty?: number | null;
  tuning?: number[] | null;
  url: string;
  revisionId?: number | null;
}

export interface AudioDevices {
  inputs: string[];
  outputs: string[];
  defaultInput?: string | null;
  defaultOutput?: string | null;
  defaultSampleRate?: number | null;
}

export interface AppInfo {
  name: string;
  version: string;
  license: string;
}

export interface EngineInfo {
  running: boolean;
  inputDevice?: string | null;
  outputDevice?: string | null;
  sampleRate?: number | null;
  inputChannels?: number | null;
  outputChannels?: number | null;
  error?: string | null;
}

export interface Levels {
  input: number;
  output: number;
}

export interface DiagnosticCheck {
  id: string;
  status: 'ok' | 'warn' | 'error' | 'info' | string;
  title: string;
  detail: string;
  hint?: string | null;
}

export interface AudioDiagnostics {
  host: string;
  inputDevice?: string | null;
  outputDevice?: string | null;
  inputFound: boolean;
  outputFound: boolean;
  inputSampleRate?: number | null;
  outputSampleRate?: number | null;
  inputChannels?: number | null;
  outputChannels?: number | null;
  compatible: boolean;
  engineRunning: boolean;
  engineSampleRate?: number | null;
  engineError?: string | null;
  checks: DiagnosticCheck[];
}

export interface AudioInfo {
  fileName: string;
  durationMs: number;
  sampleRate: number;
  channels: number;
}

export interface StemInfo {
  kind: string;
  fileName: string;
}

export interface StemJobStatus {
  status: 'none' | 'processing' | 'ready' | 'error' | 'cancelled' | string;
  pct: number;
  stage: string;
  error?: string | null;
  modelId?: string | null;
  stems: StemInfo[];
}

export interface PlayerInfo {
  loaded: boolean;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  sampleRate: number;
  speed: number;
  stems: string[];
}

export interface TunerStatus {
  active: boolean;
  frequency: number;
  note: string;
  octave: number;
  cents: number;
  level: number;
  confidence: number;
}

export interface LoadedExtra {
  id: string;
  kind: string;
  fileName: string;
  name: string;
  detail: string;
}

export interface StemModelStatus {
  id: string;
  name: string;
  license: string;
  installed: boolean;
}

export interface WorkerStatus {
  pythonPath: string;
  pythonReady: boolean;
  scriptPath: string;
  scriptReady: boolean;
  modelsDir: string;
  models: StemModelStatus[];
  hint: string;
}

export interface TabSynthInfo {
  durationMs: number;
  frames: number;
  sampleRate: number;
  cached: boolean;
  renderMs: number;
  track: number;
}

export interface PracticeStats {
  songId: string;
  totalMs: number;
  sessions: number;
  maxSpeed: number;
  lastPracticedAt: number;
}

export interface ExportResult {
  path: string;
  format: string;
  durationMs: number;
  sampleRate: number;
  bytes: number;
}

export interface DownloadTabInfo {
  path: string;
  fileName: string;
  modifiedMs: number;
  size: number;
}

export interface StorageUsage {
  tabsBytes: number;
  audioBytes: number;
  stemsBytes: number;
  synthBytes: number;
  fxBytes: number;
  dbBytes: number;
  totalBytes: number;
}
