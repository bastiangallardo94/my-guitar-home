# 04 · Modelo de datos, almacenamiento e IPC

> Todo es local. La carpeta de datos se resuelve con la API de rutas de Tauri (`app_data_dir`): `~/.local/share/com.myguitarhome.app` en Linux, `~/Library/Application Support/com.myguitarhome.app` en macOS y `%APPDATA%\com.myguitarhome.app` en Windows (el identificador exacto se define al crear el proyecto).

## 1. Estructura de archivos

```
<app_data_dir>/
├── library.db                    # SQLite (biblioteca, FTS5, migraciones)
├── tabs/                         # archivos originales de tab importados
│   └── <song_id>/<nombre-original>.gp       # .gp/.gp5/.musicxml/.alphatex/...
├── audio/
│   └── <song_id>/
│       ├── original.<ext>        # audio aportado por el usuario (solo referencia)
│       └── work.wav              # PCM decodificado y normalizado (48 kHz, estéreo) para el motor
├── stems/
│   └── <audio_hash>/<model_id>/<model_version>/
│       ├── vocals.wav  drums.wav  bass.wav
│       ├── guitar.wav  piano.wav  other.wav
│       └── manifest.json         # sample rate, canales, duración, hashes, licencia
├── models/
│   ├── registry.json             # catálogo conocido (tamaño, sha256, licencia, backends, URL)
│   └── <model_id>/<version>/...  # pesos descargados + LICENSE
├── soundfonts/
│   └── default.sf2               # SoundFont para síntesis MIDI (licencia en metadata)
├── presets/
│   └── <preset_id>.json          # cadenas de efectos (portables)
├── cache/
│   ├── peaks/<audio_hash>.bin    # picos de forma de onda para la UI
│   └── waveforms/…
├── logs/                         # logs rotativos (sin audio del usuario)
└── settings.json                 # preferencias de UI y dispositivo
```

- Los stems se guardan en **WAV PCM** para reproducción sin decodificación en tiempo real (el espacio se gestiona con limpieza de caché); el audio original no se modifica.
- `tabs/` y `audio/` son la fuente de verdad del usuario; `stems/`, `cache/` y `models/` son regenerables/descargables.
- Borrar una canción elimina sus filas y sus carpetas `tabs/<id>` y `audio/<id>`, y luego limpia stems huérfanos (por hash) si ninguna otra canción los usa.

## 2. Esquema SQLite

```sql
-- Migraciones versionadas con PRAGMA user_version (o refinery/rusqlite_migration)
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

CREATE TABLE songs (
  id            TEXT PRIMARY KEY,              -- uuid v7 / nanoid
  title         TEXT NOT NULL,
  artist        TEXT NOT NULL DEFAULT '',
  album         TEXT,
  duration_ms   INTEGER,                       -- del audio o de la tab
  bpm           REAL,
  difficulty    INTEGER CHECK (difficulty BETWEEN 1 AND 8),
  source_kind   TEXT NOT NULL CHECK (source_kind IN ('imported','community','songsterr_link')),
  source_url    TEXT,                          -- p. ej. ficha de Songsterr (informativa)
  tab_format    TEXT NOT NULL,                 -- gp3..gp8, gpx, musicxml, mxl, capx, alphatex
  tab_path      TEXT NOT NULL,                 -- relativo a tabs/
  tab_sha256    TEXT NOT NULL,
  has_audio     INTEGER NOT NULL DEFAULT 0,
  progress      REAL NOT NULL DEFAULT 0,       -- 0..1 (práctica)
  progress_note TEXT,                          -- p. ej. "Coro"
  last_practiced_at TEXT,
  created_at    TEXT NOT NULL,
  updated_at    TEXT NOT NULL
);

CREATE TABLE tracks (
  id            TEXT PRIMARY KEY,
  song_id       TEXT NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
  idx           INTEGER NOT NULL,              -- orden en el tab
  instrument    TEXT NOT NULL CHECK (instrument IN ('guitar','bass','drums','vocals','piano','other')),
  name          TEXT NOT NULL,                 -- "Guitarra eléctrica", "Bajo", "Batería"
  tuning        TEXT,                          -- MIDI notes JSON, p. ej. [64,59,55,50,45,40]
  difficulty    INTEGER,
  midi_program  INTEGER,                       -- General MIDI (1024 = percusión)
  UNIQUE (song_id, idx)
);

CREATE TABLE audio_assets (
  id            TEXT PRIMARY KEY,
  song_id       TEXT NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
  kind          TEXT NOT NULL CHECK (kind IN ('user_audio','reference')),
  original_path TEXT NOT NULL,                 -- relativo a audio/
  work_path     TEXT NOT NULL,                 -- work.wav
  sha256        TEXT NOT NULL,                 -- hash del original
  sample_rate   INTEGER NOT NULL,
  channels      INTEGER NOT NULL,
  duration_ms   INTEGER NOT NULL,
  created_at    TEXT NOT NULL,
  UNIQUE (song_id, kind)
);

CREATE TABLE stem_sets (
  id            TEXT PRIMARY KEY,
  audio_asset_id TEXT NOT NULL REFERENCES audio_assets(id) ON DELETE CASCADE,
  model_id      TEXT NOT NULL,                 -- htdemucs_6s, bs_roformer_sw, mel_roformer_guitar
  model_version TEXT NOT NULL,
  params_hash   TEXT NOT NULL,                 -- p. ej. hash de ajustes de inferencia
  dir_path      TEXT NOT NULL,                 -- relativo a stems/
  stems_json    TEXT NOT NULL,                 -- {"vocals":"vocals.wav","guitar":"guitar.wav",...}
  status        TEXT NOT NULL CHECK (status IN ('pending','processing','ready','failed','cancelled')),
  error         TEXT,
  created_at    TEXT NOT NULL,
  finished_at   TEXT,
  UNIQUE (audio_asset_id, model_id, model_version, params_hash)
);

CREATE TABLE midi_synth_cache (
  song_id       TEXT PRIMARY KEY REFERENCES songs(id) ON DELETE CASCADE,
  tab_sha256    TEXT NOT NULL,
  midi_blob     BLOB NOT NULL,                 -- SMF 1.0 exportado por alphaTab + plan de tiempos
  created_at    TEXT NOT NULL
);

CREATE TABLE rig_presets (
  id            TEXT PRIMARY KEY,
  name          TEXT NOT NULL UNIQUE,
  description   TEXT,
  chain_json    TEXT NOT NULL,                 -- ver §3 (EffectChain)
  is_factory    INTEGER NOT NULL DEFAULT 0,
  created_at    TEXT NOT NULL,
  updated_at    TEXT NOT NULL
);

CREATE TABLE song_settings (
  song_id       TEXT PRIMARY KEY REFERENCES songs(id) ON DELETE CASCADE,
  rig_preset_id TEXT REFERENCES rig_presets(id) ON DELETE SET NULL,
  practice_json TEXT NOT NULL DEFAULT '{}',    -- última pista, bucle A-B, velocidad, mezcla
  updated_at    TEXT NOT NULL
);

-- Búsqueda local: título, artista, nombre de pista, etiquetas
CREATE VIRTUAL TABLE songs_fts USING fts5(
  title, artist, track_names, content='', tokenize='unicode61 remove_diacritics 2'
);
-- Triggers de songs/tracks mantienen songs_fts sincronizado.
```

`tracks.tuning` guarda notas MIDI de la cuerda más aguda a la más grave (convención del API de búsqueda de Songsterr). `difficulty` usa la escala 1–8 de Songsterr (1–2 fácil, 3–5 intermedia, 6–8 difícil), mapeada a etiquetas en la UI.

## 3. Tipos de dominio (Rust ↔ TypeScript)

```ts
// Compartidos entre core y UI (se generan bindings con tauri-specta o ts-rs)

export type Instrument = 'guitar' | 'bass' | 'drums' | 'vocals' | 'piano' | 'other';

export interface TrackInfo {
  id: string; idx: number; instrument: Instrument; name: string;
  tuning?: number[]; difficulty?: number; midiProgram?: number;
}

export interface Song {
  id: string; title: string; artist: string; album?: string;
  durationMs?: number; bpm?: number; difficulty?: number;
  sourceKind: 'imported' | 'community' | 'songsterr_link';
  sourceUrl?: string; tabFormat: string; tracks: TrackInfo[];
  hasAudio: boolean; audio?: AudioAssetInfo; stems?: StemSetInfo;
  progress: number; progressNote?: string; lastPracticedAt?: string;
}

export type StemKind = 'vocals' | 'drums' | 'bass' | 'guitar' | 'piano' | 'other';

export interface StemSetInfo {
  id: string; modelId: string; modelVersion: string; status: 'pending'|'processing'|'ready'|'failed'|'cancelled';
  stems: Partial<Record<StemKind, string>>; error?: string;
}

export interface SearchResult {
  id: string; source: 'library' | 'songsterr';
  title: string; artist: string; instruments: Instrument[];
  difficulty?: number; tuning?: number[]; hasAudio?: boolean;
  // Solo catálogo:
  songsterr?: { songId: number; revisionId?: number; defaultTrack: number;
                hasChords: boolean; hasPlayer: boolean; webUrl: string; tracks: {instrument: Instrument; difficulty?: number; tuning?: number[]}[] };
}

export interface EffectNode {
  id: string;        // uuid local
  type: string;      // gate | comp | drive | distortion | eq | chorus | delay | reverb | amp | cab
  enabled: boolean;
  params: Record<string, number>; // valores ya validados contra el esquema del efecto
}

export interface EffectChain {
  version: 1;
  nodes: EffectNode[];       // orden = orden de la cadena (serie)
  inputGainDb: number;       // -24..+24
  outputGainDb: number;
}

export interface RigPreset { id: string; name: string; description?: string; chain: EffectChain; isFactory: boolean; }

export interface PracticeState {
  trackId: string;
  loop?: { startBar: number; endBar: number; enabled: boolean };
  speed: number;             // 0.5..1.5
  metronome: boolean; countIn: boolean;
  source: 'stems' | 'midi';
  stemMode: 'full' | 'no_guitar' | 'only_guitar' | 'custom';
  stemMix: Record<StemKind, { muted: boolean; solo: boolean; volume: number }>;
  midiMix: Record<string, { muted: boolean; solo: boolean; volume: number }>;
}

export interface DeviceProfile {
  host: string;              // coreaudio | wasapi | asio | alsa | jack
  inputDeviceId?: string; inputChannel?: number;
  outputDeviceId?: string;
  sampleRate: 44100 | 48000 | 96000;
  bufferFrames: 64 | 128 | 256 | 512 | 1024;
  inputGainDb: number; monitorEnabled: boolean; latencyCompensation: boolean;
  inputLatencyMs?: number; outputLatencyMs?: number; // medidos/estimados
}
```

**Cadena de efectos por defecto (preset `Crunch (Mi rig)`):**

| Orden | Tipo | Parámetros iniciales |
| --- | --- | --- |
| 1 | `gate` Noise Gate | Umbral −55 dB · Release 80 ms |
| 2 | `comp` Compresor | Sustain 45 · Nivel 65 · Ataque 10 ms |
| 3 | `drive` Overdrive | Ganancia 55 · Tono 50 · Nivel 65 |
| 4 | `amp` Amp (NAM) | Drive 30 · Graves 45 · Presencia 55 · modelo `clean-american.nam` |
| 5 | `cab` Cabinet (IR) | Mezcla 100 % · Resonancia 40 · Presencia 55 · IR `4x12-sm57.wav` |
| 6 | `delay` Delay | Tiempo 320 ms · Feedback 35 % · Mezcla 28 % |
| 7 | `reverb` Reverb | Tamaño 55 % · Damping 40 % · Mezcla 22 % |

Efectos adicionales disponibles en el catálogo: `distortion` (Gain 70 · Tone 45 · Level 60), `eq` (Low 0 dB · Mid 0 dB · High 0 dB), `chorus` (Rate 0,8 Hz · Depth 35 % · Mix 30 %).

## 4. Catálogo de modelos de stems

`models/registry.json` (se actualiza con la app o se descarga; cada entrada incluye su licencia):

```json
{
  "schema": 1,
  "models": [
    {
      "id": "htdemucs_6s",
      "version": "4.x",
      "name": "Equilibrado",
      "stems": ["vocals", "drums", "bass", "guitar", "piano", "other"],
      "sizeBytes": 734003200,
      "sha256": "…",
      "runtime": "python-torch",
      "speed": "cpu ~1x duración",
      "license": { "name": "Pesos: solo uso científico (Demucs issue #327)", "url": "https://github.com/facebookresearch/demucs/issues/327", "commercialUse": false }
    },
    {
      "id": "bs_roformer_sw",
      "version": "…",
      "name": "Máxima calidad",
      "stems": ["vocals", "drums", "bass", "guitar", "piano", "other"],
      "runtime": "python-onnx",
      "speed": "cpu ~5-10x · gpu mucho más rápido",
      "license": { "name": "Sin licencia declarada", "commercialUse": "unknown" }
    },
    {
      "id": "mel_roformer_guitar",
      "version": "…",
      "name": "Solo guitarra",
      "stems": ["guitar", "other"],
      "runtime": "python-onnx",
      "speed": "cpu ~2-3x",
      "license": { "name": "Sin licencia declarada", "commercialUse": "unknown" }
    }
  ]
}
```

La UI de Ajustes muestra el nombre, licencia, tamaño y velocidad; no se descarga nada sin acción explícita del usuario. La clave de caché de stems incluye `model_id`, `model_version` y `params_hash`.

## 5. Protocolo Stem Worker (sidecar)

Transporte: **JSON por línea** sobre `stdin`/`stdout` (logs por `stderr`). El core lanza el worker con `tauri-plugin-shell` (sidecar) o `std::process::Command` con permisos acotados.

```jsonc
// Core → Worker
{ "id": "job_01", "cmd": "prepare", "modelId": "htdemucs_6s" }
{ "id": "job_01", "cmd": "separate", "input": "/…/audio/<id>/work.wav",
  "outDir": "/…/stems/<hash>/htdemucs_6s/4.x/<params_hash>", "stems": ["vocals","drums","bass","guitar","piano","other"] }
{ "id": "job_01", "cmd": "cancel" }

// Worker → Core
{ "id": "job_01", "event": "progress", "pct": 42.0, "stage": "chunk 3/8", "etaSec": 95 }
{ "id": "job_01", "event": "log", "level": "info", "message": "…" }
{ "id": "job_01", "event": "done", "stems": { "vocals": "vocals.wav", "guitar": "guitar.wav" },
  "sampleRate": 48000, "channels": 2, "durationMs": 222000 }
{ "id": "job_01", "event": "error", "code": "MODEL_NOT_INSTALLED", "message": "…" }
```

- Un trabajo pesado a la vez por defecto (configurable); cola FIFO persistida en `stem_sets.status`.
- El core valida que existan todos los stems pedidos, que sean WAV válidos y que la duración coincida con el `work.wav` antes de marcar `ready`.
- Cancelar envía `cancel` y, si no responde en 5 s, termina el proceso hijo.

## 6. Contratos IPC (Tauri)

### Comandos principales (UI → Core)

| Comando | Entrada | Salida |
| --- | --- | --- |
| `search_all` | `{ query, instruments?, difficulty?, origin, page }` | `{ results: SearchResult[], total, sourceErrors? }` |
| `import_tab` | `{ path, title?, artist?, source? }` | `Song` |
| `attach_audio` | `{ songId, path }` | `AudioAssetInfo` |
| `list_library` | `{ filter?, query?, sort? }` | `Song[]` |
| `get_song` | `{ songId }` | `Song + PracticeState + tabPath` |
| `delete_song` | `{ songId }` | `{}` |
| `start_stem_job` | `{ songId, modelId }` | `{ jobId }` |
| `cancel_stem_job` | `{ jobId }` | `{}` |
| `clear_stems_cache` | `{}` | `{ freedBytes }` |
| `get_tab_midi` | `{ songId, trackIdx }` | binario/estructura MIDI + mapa de tiempos |
| `transport_play / pause / stop / seek / set_loop / set_speed` | posición (ticks/ms), rango, velocidad | estado del transporte |
| `set_playback_source` | `{ source: 'stems'|'midi', mix }` | estado de mezcla |
| `set_stem_mix` / `set_midi_mix` | `{ songId, mix }` | estado de mezcla |
| `list_audio_devices` | `{}` | `{ inputs, outputs, hosts }` |
| `apply_device_profile` | `DeviceProfile` | perfil aplicado + latencias medidas |
| `set_input_monitor` | `{ enabled, gainDb }` | estado |
| `get_rig_presets` / `save_rig_preset` / `delete_rig_preset` | `{ preset }` | `RigPreset[]` |
| `set_chain` | `{ chain: EffectChain }` | estado del motor (aplica en caliente) |
| `set_effect_param` | `{ nodeId, param, value }` | `{}` (suavizado en el motor) |
| `list_available_effects` | `{}` | catálogo con esquema de parámetros |
| `get_settings` / `update_settings` | `{}` / parcial | `Settings` |

### Eventos (Core → UI, con *rate limit*)

| Evento | Frecuencia máx. | Contenido |
| --- | --- | --- |
| `transport:state` | 60 Hz | `{ playing, positionMs, positionBeats, bar, beat, loop, speed, totalMs }` |
| `mix:meters` | 30 Hz | niveles de entrada/salida, CPU del motor, `xruns` |
| `stem:progress` | 4 Hz | `{ jobId, songId, pct, stage, etaSec }` + `stem:done`, `stem:error` |
| `device:changed` | por evento | dispositivos disponibles, dispositivo activo, latencias |
| `tuner:pitch` | 20 Hz | `{ note, octave, cents, confidence }` (solo con afinador visible) |
| `library:changed` | por evento | canción creada/actualizada/eliminada |

Todos los eventos pesados (medidores, posición) se agrupan en el core antes de cruzar el puente Tauri; el hilo de audio escribe a *ring buffers* sin bloqueo y un hilo agregador los convierte en eventos.

## 7. Política de caché y limpieza

- `cache/` se puede borrar en cualquier momento (se regenera).
- `stems/`: al eliminar una canción o limpiar caché se recorre `stems/` y se borran carpetas no referenciadas por `stem_sets.ready`.
- `models/`: se conservan instalados; Ajustes muestra su tamaño y permite borrarlos.
- Límite de almacenamiento configurable (aviso, no borrado automático en el MVP).
- Copia de seguridad/exportación: `library.db` + `presets/` + `tabs/` + `audio/` (los stems se regeneran). Se documenta como receta manual en el MVP.
