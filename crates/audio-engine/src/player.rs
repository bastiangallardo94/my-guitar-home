//! Reproductor de stems para el motor nativo: decodifica los WAV del separador
//! a buffers en memoria y los mezcla en el callback de salida sin locks.
//! Los comandos viajan por un ring SPSC, los controles por atómicos y el
//! time-stretch sin cambio de tono usa Signalsmith Stretch (solo cuando la
//! velocidad es distinta de 1×; a 1× se usa interpolación lineal directa).

use memmap2::Mmap;
use rtrb::Producer;
use signalsmith_stretch::Stretch;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

pub const STEM_KINDS: [&str; 7] = [
    "vocals",
    "drums",
    "bass",
    "guitar",
    "piano",
    "other",
    "instrumental",
];

/// Bloques máximos que se procesan por llamada al reproductor (muestras de salida).
pub const MAX_RENDER_CHUNK: usize = 1024;
const MAX_INPUT_FRAMES: usize = 2048;
const MIN_SPEED: f32 = 0.5;
const MAX_SPEED: f32 = 1.5;

pub fn stem_kind_index(kind: &str) -> Option<usize> {
    STEM_KINDS.iter().position(|k| *k == kind)
}

enum StemStorage {
    /// PCM ya decodificado (mono duplicado a estéreo o WAV no mapeable).
    Owned(Vec<i16>),
    /// Vista mmap sobre el chunk `data` de un WAV PCM16 estéreo/mono.
    Mapped { map: Mmap, offset: usize },
}

pub struct StemBuffer {
    pub kind: String,
    pub slot: usize,
    storage: StemStorage,
    /// Canales almacenados en `storage` (1 o 2; los Owned siempre son 2).
    channels: usize,
    pub frames: usize,
}

impl StemBuffer {
    #[inline]
    fn raw(&self) -> &[i16] {
        match &self.storage {
            StemStorage::Owned(v) => v.as_slice(),
            StemStorage::Mapped { map, offset } => {
                // SAFETY: el loader valida PCM16 little-endian, offset par y
                // longitud; el Mmap vive tanto como este buffer.
                let len = self.frames * self.channels;
                unsafe { std::slice::from_raw_parts(map.as_ptr().add(*offset) as *const i16, len) }
            }
        }
    }

    #[inline]
    fn frame_at(&self, idx: usize) -> (i16, i16) {
        let raw = self.raw();
        let base = idx * self.channels;
        if self.channels == 1 {
            let s = raw[base];
            (s, s)
        } else {
            (raw[base], raw[base + 1])
        }
    }
}

pub struct StemSet {
    pub stems: Vec<StemBuffer>,
    pub sample_rate: u32,
    pub frames: usize,
    pub duration_ms: f64,
}

pub struct StemControl {
    pub gain: AtomicU32,
    pub muted: AtomicBool,
    pub solo: AtomicBool,
}

impl Default for StemControl {
    fn default() -> Self {
        Self {
            gain: AtomicU32::new(1.0f32.to_bits()),
            muted: AtomicBool::new(false),
            solo: AtomicBool::new(false),
        }
    }
}

pub struct StemControls {
    pub controls: [StemControl; 7],
}

impl Default for StemControls {
    fn default() -> Self {
        Self {
            controls: std::array::from_fn(|_| StemControl::default()),
        }
    }
}

impl StemControls {
    pub fn set_gain(&self, slot: usize, gain: f32) {
        let value = if gain.is_finite() {
            gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.controls[slot]
            .gain
            .store(value.to_bits(), Ordering::Relaxed);
    }

    pub fn set_muted(&self, slot: usize, muted: bool) {
        self.controls[slot].muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_solo(&self, slot: usize, solo: bool) {
        self.controls[slot].solo.store(solo, Ordering::Relaxed);
    }

    fn any_solo(&self) -> bool {
        self.controls.iter().any(|c| c.solo.load(Ordering::Relaxed))
    }
}

pub enum PlayerCommand {
    SetStems(Option<Arc<StemSet>>),
    SetStretch(Option<Box<StretchBank>>),
    Play,
    Pause,
    Stop,
    Seek(f64),
}

/// Normaliza la velocidad de reproducción al rango soportado.
pub fn clamp_speed(speed: f32) -> f32 {
    if speed.is_finite() {
        speed.clamp(MIN_SPEED, MAX_SPEED)
    } else {
        1.0
    }
}

struct WavInfo {
    format: u16,
    channels: u16,
    sample_rate: u32,
    bits: u16,
    data_offset: usize,
    data_len: usize,
}

/// Parser RIFF/WAVE mínimo para localizar el chunk `data` sin decodificar muestras.
fn parse_wav_info(bytes: &[u8]) -> Option<WavInfo> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut format: Option<u16> = None;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut data: Option<(usize, usize)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body = pos + 8;
        if id == b"fmt " {
            if body + 16 > bytes.len() {
                return None;
            }
            format = Some(u16::from_le_bytes([bytes[body], bytes[body + 1]]));
            channels = u16::from_le_bytes([bytes[body + 2], bytes[body + 3]]);
            sample_rate = u32::from_le_bytes(bytes[body + 4..body + 8].try_into().ok()?);
            bits = u16::from_le_bytes([bytes[body + 14], bytes[body + 15]]);
        } else if id == b"data" {
            let avail = bytes.len().saturating_sub(body);
            data = Some((body, size.min(avail)));
            if format.is_some() {
                break;
            }
        }
        let advance = size.checked_add(size & 1)?;
        let next = body.checked_add(advance)?;
        if next <= pos {
            break;
        }
        pos = next;
        if format.is_some() && data.is_some() {
            break;
        }
    }
    let format = format?;
    let (data_offset, data_len) = data?;
    Some(WavInfo {
        format,
        channels,
        sample_rate,
        bits,
        data_offset,
        data_len,
    })
}

struct MappedStem {
    map: Mmap,
    offset: usize,
    sample_rate: u32,
    channels: usize,
    frames: usize,
}

fn try_map_stem(path: &Path, kind: &str) -> Result<Option<MappedStem>, String> {
    let file = File::open(path)
        .map_err(|e| format!("No se pudo abrir el stem {kind} ({}): {e}", path.display()))?;
    // Solo lectura: los stems son inmutables mientras están cargados.
    let map = match unsafe { Mmap::map(&file) } {
        Ok(map) => map,
        Err(_) => return Ok(None),
    };
    let Some(info) = parse_wav_info(&map) else {
        return Ok(None);
    };
    if info.format != 1 || info.bits != 16 {
        return Err(format!(
            "Formato de WAV no soportado en {kind}: se esperaba PCM de 16 bits."
        ));
    }
    if info.channels == 0 {
        return Err(format!("El stem {kind} no tiene canales."));
    }
    if info.channels > 2
        || info.sample_rate == 0
        || info.data_offset % 2 != 0
        || cfg!(target_endian = "big")
    {
        return Ok(None);
    }
    let channels = info.channels as usize;
    let frames = info.data_len / (channels * 2);
    Ok(Some(MappedStem {
        map,
        offset: info.data_offset,
        sample_rate: info.sample_rate,
        channels,
        frames,
    }))
}

/// Carga los stems: usa mmap directo sobre los WAV PCM16 estéreo/mono y solo
/// decodifica en memoria los casos no mapeables (p. ej. WAV con chunks raros).
/// Así el kernel puede paginar y reclamar las pistas sin mantener una copia heap.
pub fn load_stem_set(files: &[(String, PathBuf)]) -> Result<Arc<StemSet>, String> {
    if files.is_empty() {
        return Err("No hay stems para cargar.".into());
    }
    let mut stems = Vec::with_capacity(files.len());
    let mut set_rate: Option<u32> = None;
    let mut max_frames = 0usize;
    for (kind, path) in files {
        let Some(slot) = stem_kind_index(kind) else {
            continue;
        };
        let (sample_rate, frames, storage, channels) =
            if let Some(mapped) = try_map_stem(path, kind)? {
                (
                    mapped.sample_rate,
                    mapped.frames,
                    StemStorage::Mapped {
                        map: mapped.map,
                        offset: mapped.offset,
                    },
                    mapped.channels,
                )
            } else {
                let mut reader = hound::WavReader::open(path).map_err(|e| {
                    format!("No se pudo abrir el stem {kind} ({}): {e}", path.display())
                })?;
                let spec = reader.spec();
                if spec.sample_format != hound::SampleFormat::Int || spec.bits_per_sample != 16 {
                    return Err(format!(
                        "Formato de WAV no soportado en {kind}: se esperaba PCM de 16 bits."
                    ));
                }
                let channels = spec.channels as usize;
                if channels == 0 {
                    return Err(format!("El stem {kind} no tiene canales."));
                }
                let raw: Vec<i16> = reader
                    .samples::<i16>()
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| format!("No se pudo leer el audio de {kind}: {e}"))?;
                let frames = raw.len() / channels;
                let mut samples = Vec::with_capacity(frames * 2);
                if channels == 1 {
                    for &s in &raw[..frames] {
                        samples.push(s);
                        samples.push(s);
                    }
                } else {
                    for frame in raw.chunks_exact(channels).take(frames) {
                        samples.push(frame[0]);
                        samples.push(frame[1]);
                    }
                }
                (
                    spec.sample_rate,
                    frames,
                    StemStorage::Owned(samples),
                    2usize,
                )
            };
        if let Some(rate) = set_rate {
            if rate != sample_rate {
                return Err(format!(
                    "Los stems tienen frecuencias de muestreo distintas ({rate} Hz y {sample_rate} Hz)."
                ));
            }
        } else {
            set_rate = Some(sample_rate);
        }
        max_frames = max_frames.max(frames);
        stems.push(StemBuffer {
            kind: kind.clone(),
            slot,
            storage,
            channels,
            frames,
        });
    }
    if stems.is_empty() {
        return Err("No se encontraron stems con un tipo reconocible.".into());
    }
    let sample_rate = set_rate.unwrap_or(44100);
    let duration_ms = max_frames as f64 * 1000.0 / sample_rate as f64;
    Ok(Arc::new(StemSet {
        stems,
        sample_rate,
        frames: max_frames,
        duration_ms,
    }))
}

/// Banco de 7 instancias de Signalsmith Stretch (una por tipo de stem, estéreo)
/// con buffers reutilizables. Se construye en el hilo de control y solo se
/// instala cuando hace falta velocidad ≠ 1×.
pub struct StretchBank {
    out_sr: u32,
    voices: Vec<Stretch>,
    input_buf: Vec<f32>,
    output_buf: Vec<f32>,
    preroll_buf: Vec<f32>,
    preroll_frames: usize,
    feed_pos: [f64; 7],
    voice_active: [bool; 7],
    in_latency: usize,
    out_latency: usize,
    acc: f64,
    active: bool,
    rate: f32,
}

impl StretchBank {
    pub fn new(out_sr: u32) -> Self {
        let out_sr = out_sr.max(8000);
        let mut voices = Vec::with_capacity(STEM_KINDS.len());
        for _ in 0..STEM_KINDS.len() {
            let mut voice = Stretch::preset_cheaper(2, out_sr);
            // Precalienta los buffers internos (reset/seek/process) fuera del callback.
            let warm = [0.0f32; 64];
            voice.reset();
            voice.seek(&warm, 1.0);
            let mut out = [0.0f32; 64];
            voice.process(&warm, &mut out);
            voices.push(voice);
        }
        let in_latency = voices[0].input_latency();
        let out_latency = voices[0].output_latency();
        // El pre-roll debe cubrir la ventana STFT usada por seek(); con las
        // latencias reales del preset (≈0,14 s en 48 kHz) basta y ahorra
        // rellenar de más en cada arranque/seek.
        let preroll_frames = (in_latency + out_latency + 32).max(32);
        Self {
            out_sr,
            voices,
            input_buf: vec![0.0; MAX_INPUT_FRAMES * 2],
            output_buf: vec![0.0; MAX_RENDER_CHUNK * 2],
            preroll_buf: vec![0.0; preroll_frames * 2],
            preroll_frames,
            feed_pos: [0.0; 7],
            voice_active: [false; 7],
            in_latency,
            out_latency,
            acc: 0.0,
            active: false,
            rate: 1.0,
        }
    }

    #[inline]
    fn audible(controls: &StemControls, slot: usize, solo_any: bool) -> bool {
        let ctrl = &controls.controls[slot];
        if solo_any {
            ctrl.solo.load(Ordering::Relaxed)
        } else {
            !ctrl.muted.load(Ordering::Relaxed)
        }
    }

    /// Prepara una voz para sonar desde `pos_frames` (frames de la fuente) a la
    /// velocidad `speed`, alimentando el pre-roll anterior y adelantando la
    /// lectura lo necesario para compensar la latencia del STFT.
    fn begin_voice(&mut self, stem: &StemBuffer, pos_frames: f64, speed: f32, src_ratio: f64) {
        let ahead_out_frames = self.in_latency as f64 + self.out_latency as f64 * speed as f64;
        let ahead_src = ahead_out_frames * src_ratio;
        let start_src = pos_frames + ahead_src;
        let pre_src = self.preroll_frames as f64 * src_ratio;
        let mut sp = start_src - pre_src;
        let mut w = 0usize;
        for _ in 0..self.preroll_frames {
            let (l, r) = sample_stem(stem, sp);
            self.preroll_buf[w] = l;
            self.preroll_buf[w + 1] = r;
            w += 2;
            sp += src_ratio;
        }
        let voice = &mut self.voices[stem.slot];
        voice.reset();
        voice.seek(&self.preroll_buf, speed as f64);
        self.feed_pos[stem.slot] = start_src;
        self.voice_active[stem.slot] = true;
    }

    /// Prepara todas las voces audibles desde `pos_frames`. Los stems
    /// silenciados se omiten hasta que vuelvan a ser audibles.
    fn begin(&mut self, set: &StemSet, controls: &StemControls, pos_frames: f64, speed: f32) {
        let src_ratio = set.sample_rate as f64 / self.out_sr as f64;
        let speed = clamp_speed(speed);
        for voice in self.voices.iter_mut() {
            voice.reset();
        }
        self.voice_active = [false; STEM_KINDS.len()];
        let solo_any = controls.any_solo();
        for stem in &set.stems {
            if Self::audible(controls, stem.slot, solo_any) {
                self.begin_voice(stem, pos_frames, speed, src_ratio);
            }
        }
        self.acc = 0.0;
        self.active = true;
        self.rate = speed;
    }

    /// Renderiza un bloque de stems con time-stretch y lo suma en `out`
    /// (estéreo entrelazado, previamente a cero).
    fn render(
        &mut self,
        set: &StemSet,
        controls: &StemControls,
        frames: usize,
        out: &mut [f32],
        speed: f32,
        pos_frames: &mut f64,
    ) {
        let speed = clamp_speed(speed);
        self.rate = speed;
        // Cuántas muestras de entrada (a la frecuencia de salida) hay que
        // alimentar para producir `frames` muestras de salida a esta velocidad.
        self.acc += frames as f64 * speed as f64;
        let mut n_in = self.acc.floor() as usize;
        self.acc -= n_in as f64;
        if n_in == 0 && frames > 0 {
            n_in = 1;
            self.acc -= 1.0;
        }
        let n_in = n_in.min(MAX_INPUT_FRAMES);
        let src_ratio = set.sample_rate as f64 / self.out_sr as f64;
        let solo_any = controls.any_solo();
        let block_start_pos = *pos_frames;
        for stem in &set.stems {
            if !Self::audible(controls, stem.slot, solo_any) {
                // No gastar CPU en STFT de pistas silenciadas; al desmutear
                // se re-sincroniza la voz en la posición actual.
                self.voice_active[stem.slot] = false;
                continue;
            }
            if !self.voice_active[stem.slot] {
                self.begin_voice(stem, block_start_pos, speed, src_ratio);
            }
            let sp = &mut self.feed_pos[stem.slot];
            let mut src_pos = *sp;
            let mut w = 0usize;
            for _ in 0..n_in {
                let (l, r) = sample_stem(stem, src_pos);
                self.input_buf[w] = l;
                self.input_buf[w + 1] = r;
                w += 2;
                src_pos += src_ratio;
            }
            *sp = src_pos;
            let voice = &mut self.voices[stem.slot];
            let out_slice = &mut self.output_buf[..frames * 2];
            voice.process(&self.input_buf[..n_in * 2], &mut *out_slice);
            let ctrl = &controls.controls[stem.slot];
            let gain = f32::from_bits(ctrl.gain.load(Ordering::Relaxed));
            if gain == 0.0 {
                continue;
            }
            for i in 0..frames {
                out[i * 2] += out_slice[i * 2] * gain;
                out[i * 2 + 1] += out_slice[i * 2 + 1] * gain;
            }
        }
        let total = set.frames as f64;
        *pos_frames += frames as f64 * speed as f64 * src_ratio;
        if *pos_frames >= total {
            *pos_frames = total;
        }
    }
}

#[inline]
fn sample_stem(stem: &StemBuffer, pos: f64) -> (f32, f32) {
    if pos < 0.0 {
        return (0.0, 0.0);
    }
    let idx = pos.floor() as usize;
    if idx >= stem.frames {
        return (0.0, 0.0);
    }
    let frac = (pos - idx as f64) as f32;
    const SCALE: f32 = 1.0 / 32768.0;
    let (l0i, r0i) = stem.frame_at(idx);
    let l0 = l0i as f32 * SCALE;
    let r0 = r0i as f32 * SCALE;
    let next = idx + 1;
    if next < stem.frames {
        let (l1i, r1i) = stem.frame_at(next);
        let l1 = l1i as f32 * SCALE;
        let r1 = r1i as f32 * SCALE;
        (l0 + (l1 - l0) * frac, r0 + (r1 - r0) * frac)
    } else {
        (l0, r0)
    }
}

/// Estado del reproductor que vive dentro del callback de salida.
pub struct PlayerRuntime {
    set: Option<Arc<StemSet>>,
    pos_frames: f64,
    playing: bool,
    out_sr: u32,
    speed: Arc<AtomicU32>,
    stretch: Option<StretchBank>,
    restart_stretch: bool,
}

impl PlayerRuntime {
    pub fn new(set: Option<Arc<StemSet>>, out_sr: u32, speed: Arc<AtomicU32>) -> Self {
        Self {
            set,
            pos_frames: 0.0,
            playing: false,
            out_sr: out_sr.max(1),
            speed,
            stretch: None,
            restart_stretch: true,
        }
    }

    /// Instala un banco de Stretch preconstruido en el hilo de control.
    pub fn set_stretch(&mut self, bank: Option<Box<StretchBank>>) {
        self.stretch = bank.map(|b| *b);
    }

    pub fn handle_command(
        &mut self,
        cmd: PlayerCommand,
        recycle: &mut Producer<Option<Arc<StemSet>>>,
    ) {
        match cmd {
            PlayerCommand::SetStems(new_set) => {
                let old = std::mem::replace(&mut self.set, new_set);
                if let Some(old) = old {
                    if let Err(err) = recycle.push(Some(old)) {
                        drop(err);
                    }
                }
                self.pos_frames = 0.0;
                self.playing = false;
                self.restart_stretch = true;
            }
            PlayerCommand::SetStretch(bank) => {
                // El control solo lo envía una vez por motor; no hay que
                // liberar bancos anteriores dentro del callback.
                self.stretch = bank.map(|b| *b);
            }
            PlayerCommand::Play => {
                if let Some(set) = &self.set {
                    if self.pos_frames >= set.frames as f64 - 0.5 {
                        self.pos_frames = 0.0;
                        self.restart_stretch = true;
                    }
                    self.playing = true;
                }
            }
            PlayerCommand::Pause => self.playing = false,
            PlayerCommand::Stop => {
                self.playing = false;
                self.pos_frames = 0.0;
                self.restart_stretch = true;
            }
            PlayerCommand::Seek(ms) => {
                if let Some(set) = &self.set {
                    let target = ms.max(0.0) * set.sample_rate as f64 / 1000.0;
                    self.pos_frames = target.min(set.frames as f64);
                    self.restart_stretch = true;
                }
            }
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn position_ms(&self) -> f64 {
        match &self.set {
            Some(set) => self.pos_frames * 1000.0 / set.sample_rate.max(1) as f64,
            None => 0.0,
        }
    }

    /// Renderiza `frames` muestras estéreo de la mezcla de stems (entrelazadas)
    /// en `out` y avanza el transporte. `frames` debe ser <= `MAX_RENDER_CHUNK`.
    pub fn render_block(&mut self, controls: &StemControls, frames: usize, out: &mut [f32]) {
        let Some(len) = frames.checked_mul(2) else {
            return;
        };
        let avail = out.len();
        let out = &mut out[..len.min(avail)];
        out.fill(0.0);
        if !self.playing {
            return;
        }
        if out.len() < len {
            return;
        }
        let Some(set) = self.set.as_ref() else {
            return;
        };
        let total = set.frames as f64;
        if self.pos_frames >= total {
            self.pos_frames = total;
            self.playing = false;
            return;
        }
        let speed = clamp_speed(f32::from_bits(self.speed.load(Ordering::Relaxed)));
        let src_ratio = set.sample_rate as f64 / self.out_sr as f64;
        if (speed - 1.0).abs() < 1e-4 {
            // Camino directo a 1×: interpolación lineal al sample rate de salida.
            if let Some(stretch) = self.stretch.as_mut() {
                stretch.active = false;
            }
            self.restart_stretch = true;
            let solo_any = controls.any_solo();
            let step = src_ratio;
            for i in 0..frames {
                if self.pos_frames >= total {
                    self.pos_frames = total;
                    self.playing = false;
                    break;
                }
                let mut left = 0.0f32;
                let mut right = 0.0f32;
                for stem in &set.stems {
                    let ctrl = &controls.controls[stem.slot];
                    let audible = if solo_any {
                        ctrl.solo.load(Ordering::Relaxed)
                    } else {
                        !ctrl.muted.load(Ordering::Relaxed)
                    };
                    if !audible {
                        continue;
                    }
                    let gain = f32::from_bits(ctrl.gain.load(Ordering::Relaxed));
                    if gain == 0.0 {
                        continue;
                    }
                    let (l, r) = sample_stem(stem, self.pos_frames);
                    left += l * gain;
                    right += r * gain;
                }
                out[i * 2] = left;
                out[i * 2 + 1] = right;
                self.pos_frames += step;
            }
            if self.pos_frames >= total {
                self.pos_frames = total;
                self.playing = false;
            }
            return;
        }

        // Time-stretch con Signalsmith Stretch (mantiene el tono). El banco se
        // crea en el hilo de control al pedir velocidad ≠ 1×; este camino solo
        // existe como respaldo si la carrera de arranque lo deja vacío.
        if self.stretch.is_none() {
            self.stretch = Some(StretchBank::new(self.out_sr));
        }
        if let Some(stretch) = self.stretch.as_mut() {
            if !stretch.active || self.restart_stretch {
                stretch.begin(set, controls, self.pos_frames, speed);
                self.restart_stretch = false;
            }
            stretch.render(set, controls, frames, out, speed, &mut self.pos_frames);
        }
        if self.pos_frames >= total {
            self.pos_frames = total;
            self.playing = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mgh-player-test-{tag}-{}", uuid_like()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn uuid_like() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64
            ^ (std::process::id() as u64) << 32
    }

    fn write_wav(path: &PathBuf, sample_rate: u32, frames: usize, value: f32) {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        let v = (value * 32767.0) as i16;
        for _ in 0..frames {
            writer.write_sample(v).unwrap();
            writer.write_sample(v).unwrap();
        }
        writer.finalize().unwrap();
    }

    fn write_sine(path: &PathBuf, sample_rate: u32, frames: usize, freq: f32, amp: f32) {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..frames {
            let t = i as f32 / sample_rate as f32;
            let s = ((2.0 * std::f32::consts::PI * freq * t).sin() * amp * 32767.0) as i16;
            writer.write_sample(s).unwrap();
            writer.write_sample(s).unwrap();
        }
        writer.finalize().unwrap();
    }

    fn speed_atomic(v: f32) -> Arc<AtomicU32> {
        Arc::new(AtomicU32::new(v.to_bits()))
    }

    #[test]
    fn load_and_mix_stems_resampled() {
        let dir = temp_dir("mix");
        let guitar = dir.join("guitar.wav");
        let drums = dir.join("drums.wav");
        write_wav(&guitar, 48000, 4800, 0.5);
        write_wav(&drums, 48000, 4800, 0.25);
        let set =
            load_stem_set(&[("guitar".into(), guitar), ("drums".into(), drums)]).expect("load");
        assert_eq!(set.sample_rate, 48000);
        assert_eq!(set.frames, 4800);
        assert!((set.duration_ms - 100.0).abs() < 0.01);
        let controls = StemControls::default();
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        let mut rt = PlayerRuntime::new(Some(set), 48000, speed_atomic(1.0));
        let mut out = vec![0.0f32; 16];
        rt.render_block(&controls, 8, &mut out);
        assert!(out.iter().all(|v| *v == 0.0));
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        rt.render_block(&controls, 1, &mut out);
        assert!((out[0] - 0.75).abs() < 0.01, "left {}", out[0]);
        assert!((out[1] - 0.75).abs() < 0.01, "right {}", out[1]);
        assert!(rt.position_ms() > 0.0);

        // Silenciar guitarra deja solo la batería.
        controls.set_muted(stem_kind_index("guitar").unwrap(), true);
        rt.render_block(&controls, 1, &mut out);
        assert!((out[0] - 0.25).abs() < 0.01, "muted left {}", out[0]);
        // Solo guitarra ignora el mute.
        controls.set_solo(stem_kind_index("guitar").unwrap(), true);
        controls.set_muted(stem_kind_index("guitar").unwrap(), false);
        rt.render_block(&controls, 1, &mut out);
        assert!((out[0] - 0.5).abs() < 0.01, "solo left {}", out[0]);

        // Seek y fin: al llegar al final se detiene.
        rt.handle_command(PlayerCommand::Seek(100.0), &mut recycle);
        rt.render_block(&controls, 1, &mut out);
        assert!(!rt.is_playing());
        assert!((rt.position_ms() - 100.0).abs() < 0.01);
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        assert!(rt.is_playing());
        assert_eq!(rt.position_ms(), 0.0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn resamples_when_output_rate_differs() {
        let dir = temp_dir("rate");
        let drums = dir.join("drums.wav");
        write_wav(&drums, 44100, 4410, 0.5);
        let set = load_stem_set(&[("drums".into(), drums)]).unwrap();
        let controls = StemControls::default();
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        let mut rt = PlayerRuntime::new(Some(set), 48000, speed_atomic(1.0));
        let mut out = vec![0.0f32; 480 * 2];
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        for _ in 0..10 {
            rt.render_block(&controls, 48, &mut out);
        }
        // 480 frames de salida a 48 kHz = 10 ms = 441 frames de fuente.
        assert!(
            (rt.position_ms() - 10.0).abs() < 0.3,
            "pos {}",
            rt.position_ms()
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn stretch_preserves_pitch_and_speed() {
        let dir = temp_dir("stretch");
        let stem = dir.join("guitar.wav");
        let sr = 44100u32;
        write_sine(&stem, sr, (sr as usize) * 4, 440.0, 0.4);
        let set = load_stem_set(&[("guitar".into(), stem)]).unwrap();
        let controls = StemControls::default();
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;

        for (speed, expected_pos_ms) in [(0.75f32, 1125.0f64), (1.25f32, 1875.0f64)] {
            let mut rt = PlayerRuntime::new(Some(set.clone()), 44100, speed_atomic(speed));
            let mut out = vec![0.0f32; 480 * 2];
            rt.handle_command(PlayerCommand::Play, &mut recycle);
            let mut samples: Vec<f32> = Vec::new();
            // 1.5 s de salida a 44.1 kHz.
            for _ in 0..(1500 * 44100 / 1000 / 480) {
                rt.render_block(&controls, 480, &mut out);
                for i in 0..480 {
                    samples.push(out[i * 2]);
                }
            }
            let pos = rt.position_ms();
            assert!(
                (pos - expected_pos_ms).abs() < 30.0,
                "speed {speed}: pos {pos} esperado {expected_pos_ms}"
            );
            // Ventana tras la latencia del stretch para contar cruces por cero.
            let start = 44100 / 2;
            let end = 44100 * 12 / 10;
            let mut crossings = 0usize;
            let mut prev = samples[start];
            for &s in &samples[start + 1..end] {
                if (prev <= 0.0 && s > 0.0) || (prev >= 0.0 && s < 0.0) {
                    crossings += 1;
                }
                prev = s;
            }
            let seconds = (end - start) as f32 / 44100.0;
            let est_freq = crossings as f32 / (2.0 * seconds);
            assert!(
                (est_freq - 440.0).abs() < 35.0,
                "speed {speed}: frecuencia estimada {est_freq} Hz (se esperaba ~440)"
            );
            let rms = (samples[start..end].iter().map(|s| s * s).sum::<f32>()
                / (end - start) as f32)
                .sqrt();
            assert!(rms > 0.1, "speed {speed}: salida silenciosa (rms {rms})");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn live_speed_change_and_seek_while_stretching() {
        let dir = temp_dir("live");
        let stem = dir.join("guitar.wav");
        let sr = 44100u32;
        write_sine(&stem, sr, (sr as usize) * 5, 440.0, 0.4);
        let set = load_stem_set(&[("guitar".into(), stem)]).unwrap();
        let controls = StemControls::default();
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        let speed = speed_atomic(0.75);
        let mut rt = PlayerRuntime::new(Some(set), 44100, Arc::clone(&speed));
        let mut out = vec![0.0f32; 441 * 2];
        rt.handle_command(PlayerCommand::Play, &mut recycle);

        // 0.5 s a 0.75× → 375 ms de avance.
        for _ in 0..50 {
            rt.render_block(&controls, 441, &mut out);
        }
        let pos = rt.position_ms();
        assert!((pos - 375.0).abs() < 25.0, "pos 0.75× {pos}");

        // Cambio en vivo a 1× (camino directo) durante 0.5 s → +500 ms.
        speed.store(1.0f32.to_bits(), Ordering::Relaxed);
        let before = rt.position_ms();
        for _ in 0..50 {
            rt.render_block(&controls, 441, &mut out);
        }
        let advanced = rt.position_ms() - before;
        assert!((advanced - 500.0).abs() < 25.0, "avance a 1× {advanced}");

        // Cambio en vivo a 1.25× y comprobación de que sigue sonando.
        speed.store(1.25f32.to_bits(), Ordering::Relaxed);
        let before = rt.position_ms();
        let mut energy = 0.0f32;
        for _ in 0..50 {
            rt.render_block(&controls, 441, &mut out);
            for i in 0..441 {
                energy += out[i * 2] * out[i * 2];
            }
        }
        let advanced = rt.position_ms() - before;
        assert!((advanced - 625.0).abs() < 30.0, "avance a 1.25× {advanced}");
        assert!(energy > 0.5, "salida silenciosa tras cambio de velocidad");

        // Seek mientras hay stretch activo: la posición salta y sigue avanzando.
        rt.handle_command(PlayerCommand::Seek(2000.0), &mut recycle);
        rt.render_block(&controls, 441, &mut out);
        let after_seek = rt.position_ms();
        assert!(
            after_seek >= 2000.0 && after_seek < 2100.0,
            "seek en stretch {after_seek}"
        );
        for _ in 0..10 {
            rt.render_block(&controls, 441, &mut out);
        }
        assert!(rt.position_ms() > after_seek + 80.0);
        let _ = fs::remove_dir_all(dir);
    }
    fn write_wav_mono(path: &PathBuf, sample_rate: u32, frames: usize, value: f32) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        let v = (value * 32767.0) as i16;
        for _ in 0..frames {
            writer.write_sample(v).unwrap();
        }
        writer.finalize().unwrap();
    }

    #[test]
    fn loads_mono_wav_through_mmap_path() {
        let dir = temp_dir("mono");
        let stem = dir.join("drums.wav");
        write_wav_mono(&stem, 44100, 4410, 0.5);
        let set = load_stem_set(&[("drums".into(), stem)]).unwrap();
        let controls = StemControls::default();
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        let mut rt = PlayerRuntime::new(Some(set), 44100, speed_atomic(1.0));
        let mut out = vec![0.0f32; 8];
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        rt.render_block(&controls, 4, &mut out);
        assert!((out[0] - 0.5).abs() < 0.01, "mono left {}", out[0]);
        assert!((out[1] - 0.5).abs() < 0.01, "mono right {}", out[1]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn stretch_bank_is_lazy_until_non_unity_speed() {
        let dir = temp_dir("lazy");
        let drums = dir.join("drums.wav");
        write_wav(&drums, 44100, 44100, 0.25);
        let set = load_stem_set(&[("drums".into(), drums)]).unwrap();
        let controls = StemControls::default();
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        let speed = speed_atomic(1.0);
        let mut rt = PlayerRuntime::new(Some(set), 44100, Arc::clone(&speed));
        assert!(rt.stretch.is_none());
        let mut out = vec![0.0f32; 441 * 2];
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        for _ in 0..3 {
            rt.render_block(&controls, 441, &mut out);
        }
        assert!(rt.stretch.is_none(), "no debe crear StretchBank a 1×");

        // Instalación desde el hilo de control (como hace AudioEngine) y uso real.
        speed.store(0.75f32.to_bits(), Ordering::Relaxed);
        rt.handle_command(
            PlayerCommand::SetStretch(Some(Box::new(StretchBank::new(44100)))),
            &mut recycle,
        );
        for _ in 0..20 {
            rt.render_block(&controls, 441, &mut out);
        }
        let bank = rt.stretch.as_ref().expect("banco instalado");
        assert!(bank.active);
        assert!(
            out.iter().any(|v| v.abs() > 0.05),
            "time-stretch silencioso"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn muted_stems_skip_stretch_processing_and_resync() {
        let dir = temp_dir("muted-stretch");
        let guitar = dir.join("guitar.wav");
        let drums = dir.join("drums.wav");
        let sr = 44100u32;
        write_wav(&guitar, sr, sr as usize * 3, 0.5);
        write_wav(&drums, sr, sr as usize * 3, 0.25);
        let set = load_stem_set(&[("guitar".into(), guitar), ("drums".into(), drums)]).unwrap();
        let controls = StemControls::default();
        let guitar_slot = stem_kind_index("guitar").unwrap();
        let drums_slot = stem_kind_index("drums").unwrap();
        controls.set_muted(guitar_slot, true);
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        let mut rt = PlayerRuntime::new(Some(set), 44100, speed_atomic(0.75));
        let mut out = vec![0.0f32; 441 * 2];
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        for _ in 0..40 {
            rt.render_block(&controls, 441, &mut out);
        }
        {
            let bank = rt.stretch.as_ref().expect("stretch");
            assert!(!bank.voice_active[guitar_slot]);
            assert!(bank.voice_active[drums_slot]);
        }
        let avg: f32 = out.iter().step_by(2).sum::<f32>() / 441.0;
        assert!(
            (avg - 0.25).abs() < 0.1,
            "solo batería esperado ~0.25, avg {avg}"
        );

        controls.set_muted(guitar_slot, false);
        for _ in 0..80 {
            rt.render_block(&controls, 441, &mut out);
        }
        let bank = rt.stretch.as_ref().expect("stretch");
        assert!(
            bank.voice_active[guitar_slot],
            "guitarra debe re-sincronizarse"
        );
        let avg2: f32 = out.iter().step_by(2).sum::<f32>() / 441.0;
        assert!(
            (avg2 - 0.75).abs() < 0.15,
            "mezcla completa esperada ~0.75, avg {avg2}"
        );
        let _ = fs::remove_dir_all(dir);
    }
}
