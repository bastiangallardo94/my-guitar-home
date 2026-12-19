//! Reproductor de stems para el motor nativo: decodifica los WAV del separador
//! a buffers en memoria y los mezcla en el callback de salida sin locks ni
//! asignaciones (los comandos viajan por un ring SPSC y los controles por
//! atómicos).

use rtrb::Producer;
use std::path::PathBuf;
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

pub fn stem_kind_index(kind: &str) -> Option<usize> {
    STEM_KINDS.iter().position(|k| *k == kind)
}

pub struct StemBuffer {
    pub kind: String,
    pub slot: usize,
    /// PCM estéreo entrelazado (L, R, L, R…).
    pub samples: Vec<i16>,
    pub frames: usize,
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
    Play,
    Pause,
    Stop,
    Seek(f64),
}

/// Decodifica los WAV (PCM 16 bits) producidos por el worker a memoria.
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
        let mut reader = hound::WavReader::open(path)
            .map_err(|e| format!("No se pudo abrir el stem {kind} ({}): {e}", path.display()))?;
        let spec = reader.spec();
        if spec.sample_format != hound::SampleFormat::Int || spec.bits_per_sample != 16 {
            return Err(format!(
                "Formato de WAV no soportado en {kind}: se esperaba PCM de 16 bits."
            ));
        }
        if let Some(rate) = set_rate {
            if rate != spec.sample_rate {
                return Err(format!(
                    "Los stems tienen frecuencias de muestreo distintas ({rate} Hz y {} Hz).",
                    spec.sample_rate
                ));
            }
        } else {
            set_rate = Some(spec.sample_rate);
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
        max_frames = max_frames.max(frames);
        stems.push(StemBuffer {
            kind: kind.clone(),
            slot,
            samples,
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

/// Estado del reproductor que vive dentro del callback de salida.
pub struct PlayerRuntime {
    set: Option<Arc<StemSet>>,
    pos_frames: f64,
    playing: bool,
    out_sr: u32,
}

impl PlayerRuntime {
    pub fn new(set: Option<Arc<StemSet>>, out_sr: u32) -> Self {
        Self {
            set,
            pos_frames: 0.0,
            playing: false,
            out_sr: out_sr.max(1),
        }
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
                        // El hilo de control drenará la cola en la próxima llamada;
                        // si está llena, se libera aquí (caso excepcional).
                        drop(err);
                    }
                }
                self.pos_frames = 0.0;
                self.playing = false;
            }
            PlayerCommand::Play => {
                if let Some(set) = &self.set {
                    if self.pos_frames >= set.frames as f64 - 0.5 {
                        self.pos_frames = 0.0;
                    }
                    self.playing = true;
                }
            }
            PlayerCommand::Pause => self.playing = false,
            PlayerCommand::Stop => {
                self.playing = false;
                self.pos_frames = 0.0;
            }
            PlayerCommand::Seek(ms) => {
                if let Some(set) = &self.set {
                    let target = ms.max(0.0) * set.sample_rate as f64 / 1000.0;
                    self.pos_frames = target.min(set.frames as f64);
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

    /// Devuelve el siguiente frame estéreo de la mezcla de stems y avanza el
    /// transporte. No asigna memoria ni toma locks.
    pub fn next_frame(&mut self, controls: &StemControls) -> (f32, f32) {
        let Some(set) = self.set.as_ref() else {
            return (0.0, 0.0);
        };
        if !self.playing {
            return (0.0, 0.0);
        }
        let total = set.frames as f64;
        if self.pos_frames >= total {
            self.pos_frames = total;
            self.playing = false;
            return (0.0, 0.0);
        }
        let step = set.sample_rate as f64 / self.out_sr as f64;
        let idx = self.pos_frames.floor() as usize;
        let frac = (self.pos_frames - idx as f64) as f32;
        let next = if idx + 1 < set.frames { idx + 1 } else { idx };
        let solo_any = controls.any_solo();
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        for stem in &set.stems {
            let ctrl = &controls.controls[stem.slot];
            let audible = if solo_any {
                ctrl.solo.load(Ordering::Relaxed)
            } else {
                !ctrl.muted.load(Ordering::Relaxed)
            };
            if !audible || idx >= stem.frames {
                continue;
            }
            let gain = f32::from_bits(ctrl.gain.load(Ordering::Relaxed));
            let i0 = idx * 2;
            let i1 = next * 2;
            let l0 = stem.samples[i0] as f32 / 32768.0;
            let r0 = stem.samples[i0 + 1] as f32 / 32768.0;
            let (l1, r1) = if next < stem.frames {
                (
                    stem.samples[i1] as f32 / 32768.0,
                    stem.samples[i1 + 1] as f32 / 32768.0,
                )
            } else {
                (l0, r0)
            };
            left += (l0 + (l1 - l0) * frac) * gain;
            right += (r0 + (r1 - r0) * frac) * gain;
        }
        self.pos_frames += step;
        if self.pos_frames >= total {
            self.pos_frames = total;
            self.playing = false;
        }
        (left, right)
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
        // Salida a 48 kHz: 1 frame de salida consume 1 frame de fuente.
        let mut rt = PlayerRuntime::new(Some(set), 48000);
        assert_eq!(rt.next_frame(&controls), (0.0, 0.0));
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        let (l, r) = rt.next_frame(&controls);
        assert!((l - 0.75).abs() < 0.01, "left {l}");
        assert!((r - 0.75).abs() < 0.01, "right {r}");
        assert!(rt.position_ms() > 0.0);

        // Silenciar guitarra deja solo la batería.
        controls.set_muted(stem_kind_index("guitar").unwrap(), true);
        let (l, _) = rt.next_frame(&controls);
        assert!((l - 0.25).abs() < 0.01, "muted left {l}");
        // Solo guitarra ignora el mute de la batería con solo activo.
        controls.set_solo(stem_kind_index("guitar").unwrap(), true);
        controls.set_muted(stem_kind_index("guitar").unwrap(), false);
        let (l, _) = rt.next_frame(&controls);
        assert!((l - 0.5).abs() < 0.01, "solo left {l}");

        // Seek y fin: al llegar al final se detiene.
        rt.handle_command(PlayerCommand::Seek(100.0), &mut recycle);
        let _ = rt.next_frame(&controls);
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
        let mut rt = PlayerRuntime::new(Some(set), 48000);
        let mut recycle = rtrb::RingBuffer::<Option<Arc<StemSet>>>::new(4).0;
        rt.handle_command(PlayerCommand::Play, &mut recycle);
        for _ in 0..480 {
            let _ = rt.next_frame(&controls);
        }
        // 480 frames de salida a 48 kHz = 10 ms = 441 frames de fuente.
        assert!(
            (rt.position_ms() - 10.0).abs() < 0.3,
            "pos {}",
            rt.position_ms()
        );
        let _ = fs::remove_dir_all(dir);
    }
}
