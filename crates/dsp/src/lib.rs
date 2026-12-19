//! Cadena de efectos digitales propia (DSP en tiempo real, sin asignaciones en
//! el hilo de audio). Los parámetros se comparten con la UI mediante atómicos.

use nam_rs::{Model as NamRuntime, NamModel};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const MAX_NAM_CHUNK: usize = 1024;
const MAX_IR_TAPS: usize = 2048;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxNodeSpec {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub enabled: bool,
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    Gate,
    Comp,
    Drive,
    Distortion,
    Eq,
    Chorus,
    Delay,
    Reverb,
    Amp,
    Cab,
    Fuzz,
    Bitcrush,
    Nam,
    Ir,
}

impl EffectKind {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "gate" => Self::Gate,
            "comp" => Self::Comp,
            "drive" => Self::Drive,
            "distortion" => Self::Distortion,
            "eq" => Self::Eq,
            "chorus" => Self::Chorus,
            "delay" => Self::Delay,
            "reverb" => Self::Reverb,
            "amp" => Self::Amp,
            "cab" => Self::Cab,
            "fuzz" => Self::Fuzz,
            "bitcrush" => Self::Bitcrush,
            "nam" => Self::Nam,
            "ir" => Self::Ir,
            _ => return None,
        })
    }

    pub fn param_keys(self) -> &'static [&'static str] {
        match self {
            Self::Gate => &["threshold", "release"],
            Self::Comp => &["sustain", "level", "attack"],
            Self::Drive | Self::Distortion | Self::Fuzz => &["gain", "tone", "level"],
            Self::Eq => &["low", "mid", "high"],
            Self::Chorus => &["rate", "depth", "mix"],
            Self::Delay => &["time", "feedback", "mix"],
            Self::Reverb => &["size", "damping", "mix"],
            Self::Amp => &["drive", "bass", "presence"],
            Self::Cab => &["mix", "resonance", "presence"],
            Self::Bitcrush => &["bits", "rate", "mix"],
            Self::Nam => &["input", "level", "mix"],
            Self::Ir => &["mix", "level"],
        }
    }

    pub fn defaults(self) -> &'static [f32] {
        match self {
            Self::Gate => &[-55.0, 80.0],
            Self::Comp => &[45.0, 65.0, 10.0],
            Self::Drive => &[55.0, 50.0, 65.0],
            Self::Distortion => &[70.0, 45.0, 60.0],
            Self::Eq => &[0.0, 0.0, 0.0],
            Self::Chorus => &[0.8, 35.0, 30.0],
            Self::Delay => &[320.0, 35.0, 28.0],
            Self::Reverb => &[55.0, 40.0, 22.0],
            Self::Amp => &[30.0, 45.0, 55.0],
            Self::Cab => &[100.0, 40.0, 55.0],
            Self::Fuzz => &[70.0, 45.0, 62.0],
            Self::Bitcrush => &[5.0, 40.0, 75.0],
            Self::Nam => &[0.0, 0.0, 100.0],
            Self::Ir => &[100.0, 0.0],
        }
    }
}

/// Datos externos cargados por el usuario para un nodo (modelo NAM o IR de gabinete).
pub enum ExtraData {
    Nam {
        file_name: String,
        name: String,
        detail: String,
        model: NamModel,
        /// Runtimes ya construidos y precalentados; se reutilizan al reconstruir
        /// la cadena de efectos en el hilo de control sin volver a analizar el modelo.
        runtime_pool: Mutex<Vec<NamRuntime>>,
    },
    Ir {
        file_name: String,
        name: String,
        detail: String,
        taps: Vec<f32>,
        sample_rate: u32,
    },
}

impl ExtraData {
    pub fn kind_str(&self) -> &'static str {
        match self {
            ExtraData::Nam { .. } => "nam",
            ExtraData::Ir { .. } => "ir",
        }
    }

    pub fn file_name(&self) -> &str {
        match self {
            ExtraData::Nam { file_name, .. } | ExtraData::Ir { file_name, .. } => file_name,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            ExtraData::Nam { name, .. } | ExtraData::Ir { name, .. } => name,
        }
    }

    pub fn detail(&self) -> &str {
        match self {
            ExtraData::Nam { detail, .. } | ExtraData::Ir { detail, .. } => detail,
        }
    }
}

/// Carga y valida un archivo `.nam` (WaveNet, LSTM, Linear, Sequential…).
pub fn load_nam_extra(bytes: &[u8], file_name: &str) -> Result<Arc<ExtraData>, String> {
    let model =
        NamModel::from_slice(bytes).map_err(|e| format!("No se pudo leer el modelo NAM: {e}"))?;
    // Construye el runtime una sola vez: se valida aquí y queda en el pool para
    // que el primer FxChain lo use directamente, sin doble parseo/precalentado.
    let runtime =
        NamRuntime::from_nam(&model).map_err(|e| format!("Modelo NAM no soportado: {e}"))?;
    let md = model.metadata_typed();
    let name = md
        .name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| file_name.to_string());
    let mut detail = format!(
        "{} · {:.0} Hz",
        model.architecture,
        model.expected_sample_rate()
    );
    if let Some(cab) = md.includes_cab() {
        detail.push_str(if cab {
            " · incluye cab"
        } else {
            " · sin cab"
        });
    }
    if let Some(author) = md.modeled_by.as_deref().filter(|a| !a.trim().is_empty()) {
        detail.push_str(&format!(" · por {author}"));
    }
    Ok(Arc::new(ExtraData::Nam {
        file_name: file_name.to_string(),
        name,
        detail,
        model,
        runtime_pool: Mutex::new(vec![runtime]),
    }))
}

/// Carga un IR de gabinete WAV (PCM 16/24/32 o float 32), lo mezcla a mono,
/// lo normaliza en pico y lo recorta a 2048 taps.
pub fn load_ir_extra(bytes: &[u8], file_name: &str) -> Result<Arc<ExtraData>, String> {
    let mut reader = hound::WavReader::new(Cursor::new(bytes))
        .map_err(|e| format!("No se pudo leer el WAV del IR: {e}"))?;
    let spec = reader.spec();
    if spec.channels == 0 {
        return Err("El WAV del IR no tiene canales.".into());
    }
    if spec.sample_rate < 8000 {
        return Err(format!(
            "Frecuencia de muestreo del IR no soportada: {} Hz.",
            spec.sample_rate
        ));
    }
    let raw: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Int, 16) => reader
            .samples::<i16>()
            .map(|s| s.map(|v| v as f32 / 32768.0))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?,
        (hound::SampleFormat::Int, 24) => reader
            .samples::<i32>()
            .map(|s| s.map(|v| v as f32 / 8_388_608.0))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?,
        (hound::SampleFormat::Int, 32) => reader
            .samples::<i32>()
            .map(|s| s.map(|v| v as f32 / 2_147_483_648.0))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?,
        (hound::SampleFormat::Float, 32) => reader
            .samples::<f32>()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?,
        (fmt, bits) => {
            return Err(format!(
                "Formato de WAV no soportado para IR: {bits} bits {fmt:?}."
            ))
        }
    };
    let ch = spec.channels as usize;
    let total_frames = raw.len() / ch;
    let mut truncated = false;
    let frames = total_frames.min(MAX_IR_TAPS);
    if total_frames > MAX_IR_TAPS {
        truncated = true;
    }
    let mut taps = Vec::with_capacity(frames);
    let mut peak = 0.0f32;
    for frame in 0..frames {
        let mut sum = 0.0f32;
        for c in 0..ch {
            sum += raw[frame * ch + c];
        }
        let v = sum / ch as f32;
        peak = peak.max(v.abs());
        taps.push(v);
    }
    if taps.is_empty() || peak <= 1e-9 {
        return Err("El IR está vacío o en silencio.".into());
    }
    for t in &mut taps {
        *t /= peak;
    }
    let mut detail = format!("{} taps · {} Hz", taps.len(), spec.sample_rate);
    if truncated {
        detail.push_str(" · recortado");
    }
    let name = file_name
        .rsplit_once('.')
        .map(|(n, _)| n)
        .unwrap_or(file_name)
        .to_string();
    Ok(Arc::new(ExtraData::Ir {
        file_name: file_name.to_string(),
        name,
        detail,
        taps,
        sample_rate: spec.sample_rate,
    }))
}

/// Nodo preparado por el hilo de control: los atómicos son compartidos con la UI.
pub struct PreparedNode {
    pub kind: EffectKind,
    pub bypass: Arc<AtomicBool>,
    pub params: Vec<Arc<AtomicU32>>,
    /// Modelo NAM o IR cargado para este nodo (solo efectos `nam` / `ir`).
    pub extra: Option<Arc<ExtraData>>,
}

fn val(params: &[Arc<AtomicU32>], i: usize, default: f32) -> f32 {
    params
        .get(i)
        .map(|a| f32::from_bits(a.load(Ordering::Relaxed)))
        .unwrap_or(default)
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn one_pole_coef(cutoff_hz: f32, sr: f32) -> f32 {
    let fc = clamp(cutoff_hz, 10.0, sr * 0.45);
    1.0 - (-2.0 * PI * fc / sr).exp()
}

/* ------------------------------- Efectos ------------------------------- */

struct Gate {
    env: f32,
    gain: f32,
    att: f32,
}
impl Gate {
    fn new(sr: f32) -> Self {
        Self {
            env: 0.0,
            gain: 0.0,
            att: 1.0 - (-1.0 / (0.002 * sr)).exp(),
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>], sr: f32) -> f32 {
        let threshold = db_to_lin(clamp(val(p, 0, -55.0), -80.0, -20.0));
        let release_ms = clamp(val(p, 1, 80.0), 10.0, 500.0);
        let rel = (-1.0 / (release_ms * 0.001 * sr)).exp();
        let a = x.abs();
        self.env = if a > self.env {
            a
        } else {
            self.env * rel + a * (1.0 - rel)
        };
        let target = if self.env > threshold { 1.0 } else { 0.0 };
        let coef = if target > self.gain {
            self.att
        } else {
            1.0 - rel
        };
        self.gain += (target - self.gain) * coef;
        x * self.gain
    }
}

struct Comp {
    env: f32,
    gain: f32,
    rel: f32,
}
impl Comp {
    fn new(sr: f32) -> Self {
        Self {
            env: 0.0,
            gain: 1.0,
            rel: (-1.0 / (0.12 * sr)).exp(),
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>], sr: f32) -> f32 {
        let sustain = clamp(val(p, 0, 45.0), 0.0, 100.0);
        let level = clamp(val(p, 1, 65.0), 0.0, 100.0);
        let attack_ms = clamp(val(p, 2, 10.0), 1.0, 100.0);
        let att = 1.0 - (-1.0 / (attack_ms * 0.001 * sr)).exp();
        let a = x.abs();
        self.env = if a > self.env {
            self.env + (a - self.env) * 0.5
        } else {
            self.env * self.rel + a * (1.0 - self.rel)
        };
        let thresh_db = -6.0 - (sustain / 100.0) * 30.0;
        let ratio = 2.0 + (sustain / 100.0) * 6.0;
        let level_db = 20.0 * (self.env.max(1e-6)).log10();
        let over = (level_db - thresh_db).max(0.0);
        let target = db_to_lin(-over * (1.0 - 1.0 / ratio));
        let coef = if target < self.gain {
            att
        } else {
            1.0 - self.rel
        };
        self.gain += (target - self.gain) * coef;
        let makeup = db_to_lin((level / 100.0) * 18.0 - 9.0);
        x * self.gain * makeup
    }
}

#[derive(Clone, Copy)]
enum StageMode {
    Drive,
    Distortion,
    Fuzz,
}
struct Stage {
    mode: StageMode,
    lp: f32,
}
impl Stage {
    fn new(mode: StageMode) -> Self {
        Self { mode, lp: 0.0 }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>], sr: f32) -> f32 {
        let gain = clamp(val(p, 0, 55.0), 0.0, 100.0);
        let tone = clamp(val(p, 1, 50.0), 0.0, 100.0);
        let level = clamp(val(p, 2, 65.0), 0.0, 100.0);
        let shaped = match self.mode {
            StageMode::Drive => {
                let pre = 1.0 + (gain / 100.0) * 14.0;
                (pre * x).tanh()
            }
            StageMode::Distortion => {
                let pre = 1.0 + (gain / 100.0) * 30.0;
                ((pre * x).tanh() * 1.8).clamp(-1.0, 1.0)
            }
            StageMode::Fuzz => {
                let pre = 1.0 + (gain / 100.0) * 45.0;
                let v = pre * x;
                if v >= 0.0 {
                    1.0 - (-v).exp()
                } else {
                    -(1.0 - (v * 0.7).exp())
                }
            }
        };
        let cutoff = 500.0 + (tone / 100.0).powi(2) * 6000.0;
        let coef = one_pole_coef(cutoff, sr);
        self.lp += coef * (shaped - self.lp);
        self.lp * (level / 50.0)
    }
}

struct Eq {
    lp_low: f32,
    lp_high: f32,
    c_low: f32,
    c_high: f32,
}
impl Eq {
    fn new(sr: f32) -> Self {
        Self {
            lp_low: 0.0,
            lp_high: 0.0,
            c_low: one_pole_coef(250.0, sr),
            c_high: one_pole_coef(2500.0, sr),
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>]) -> f32 {
        let low_db = clamp(val(p, 0, 0.0), -12.0, 12.0);
        let mid_db = clamp(val(p, 1, 0.0), -12.0, 12.0);
        let high_db = clamp(val(p, 2, 0.0), -12.0, 12.0);
        self.lp_low += self.c_low * (x - self.lp_low);
        self.lp_high += self.c_high * (x - self.lp_high);
        let low = self.lp_low;
        let high = x - self.lp_high;
        let mid = self.lp_high - self.lp_low;
        low * db_to_lin(low_db) + mid * db_to_lin(mid_db) + high * db_to_lin(high_db)
    }
}

struct Chorus {
    buf: Vec<f32>,
    idx: usize,
    phase: f32,
}
impl Chorus {
    fn new(sr: f32) -> Self {
        Self {
            buf: vec![0.0; (sr * 0.06).max(64.0) as usize],
            idx: 0,
            phase: 0.0,
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>], sr: f32) -> f32 {
        let rate = clamp(val(p, 0, 0.8), 0.1, 5.0);
        let depth = clamp(val(p, 1, 35.0), 0.0, 100.0) / 100.0;
        let mix = clamp(val(p, 2, 30.0), 0.0, 100.0) / 100.0;
        let base = 0.018 * sr;
        let mod_s = depth * 0.008 * sr * (2.0 * PI * self.phase).sin();
        let delay = (base + mod_s).max(1.0);
        let len = self.buf.len() as f32;
        let read_pos = (self.idx as f32 - delay + len) % len;
        let i0 = read_pos.floor() as usize % self.buf.len();
        let i1 = (i0 + 1) % self.buf.len();
        let frac = read_pos - read_pos.floor();
        let delayed = self.buf[i0] * (1.0 - frac) + self.buf[i1] * frac;
        self.buf[self.idx] = x;
        self.idx = (self.idx + 1) % self.buf.len();
        self.phase = (self.phase + rate / sr) % 1.0;
        x * (1.0 - mix) + delayed * mix
    }
}

struct Delay {
    buf: Vec<f32>,
    idx: usize,
}
impl Delay {
    fn new(sr: f32) -> Self {
        Self {
            buf: vec![0.0; (sr * 1.0).max(128.0) as usize],
            idx: 0,
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>], sr: f32) -> f32 {
        let time_ms = clamp(val(p, 0, 320.0), 60.0, 900.0);
        let feedback = clamp(val(p, 1, 35.0), 0.0, 90.0) / 100.0 * 0.95;
        let mix = clamp(val(p, 2, 28.0), 0.0, 100.0) / 100.0;
        let len = self.buf.len() as f32;
        let delay = ((time_ms * 0.001 * sr) as f32).min(len - 2.0);
        let read_pos = (self.idx as f32 - delay + len) % len;
        let i0 = read_pos.floor() as usize % self.buf.len();
        let i1 = (i0 + 1) % self.buf.len();
        let frac = read_pos - read_pos.floor();
        let delayed = self.buf[i0] * (1.0 - frac) + self.buf[i1] * frac;
        self.buf[self.idx] = x + delayed * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        x * (1.0 - mix) + delayed * mix
    }
}

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    lp: f32,
}
impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(2)],
            idx: 0,
            lp: 0.0,
        }
    }
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.lp = out * (1.0 - damp) + self.lp * damp;
        self.buf[self.idx] = x + self.lp * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}
struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}
impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(2)],
            idx: 0,
        }
    }
    fn process(&mut self, x: f32) -> f32 {
        let buffered = self.buf[self.idx];
        let out = -x + buffered;
        self.buf[self.idx] = x + buffered * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}
struct Reverb {
    combs: [Comb; 4],
    allpasses: [Allpass; 2],
    base: f32,
}
impl Reverb {
    fn new(sr: f32) -> Self {
        let s = sr / 44100.0;
        let ms = |m: f32| (m * 0.001 * sr) as usize;
        Self {
            combs: [
                Comb::new(ms(29.7 * s.max(0.5))),
                Comb::new(ms(37.1 * s.max(0.5))),
                Comb::new(ms(41.1 * s.max(0.5))),
                Comb::new(ms(43.7 * s.max(0.5))),
            ],
            allpasses: [
                Allpass::new(ms(5.0 * s.max(0.5))),
                Allpass::new(ms(1.7 * s.max(0.5))),
            ],
            base: s,
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>]) -> f32 {
        let _ = self.base;
        let size = clamp(val(p, 0, 55.0), 0.0, 100.0) / 100.0;
        let damping = clamp(val(p, 1, 40.0), 0.0, 100.0) / 100.0 * 0.85;
        let mix = clamp(val(p, 2, 22.0), 0.0, 100.0) / 100.0;
        let feedback = 0.70 + size * 0.23;
        let input = x * 0.25;
        let mut acc = 0.0;
        for c in &mut self.combs {
            acc += c.process(input, feedback, damping);
        }
        let mut wet = acc;
        for a in &mut self.allpasses {
            wet = a.process(wet);
        }
        x * (1.0 - mix) + wet * mix
    }
}

struct Amp {
    lp_low: f32,
    lp_high: f32,
    c_low: f32,
    c_high: f32,
}
impl Amp {
    fn new(sr: f32) -> Self {
        Self {
            lp_low: 0.0,
            lp_high: 0.0,
            c_low: one_pole_coef(180.0, sr),
            c_high: one_pole_coef(2800.0, sr),
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>]) -> f32 {
        let drive = clamp(val(p, 0, 30.0), 0.0, 100.0);
        let bass = clamp(val(p, 1, 45.0), 0.0, 100.0);
        let presence = clamp(val(p, 2, 55.0), 0.0, 100.0);
        let pre = 1.0 + (drive / 100.0) * 9.0;
        let shaped = (pre * x).tanh();
        self.lp_low += self.c_low * (shaped - self.lp_low);
        self.lp_high += self.c_high * (shaped - self.lp_high);
        let low = self.lp_low;
        let high = shaped - self.lp_high;
        let mid = self.lp_high - self.lp_low;
        let low_gain = db_to_lin((bass - 50.0) / 50.0 * 8.0);
        let high_gain = db_to_lin((presence - 50.0) / 50.0 * 8.0);
        (low * low_gain + mid + high * high_gain) * 0.6
    }
}

struct Cab {
    lp: f32,
    hp_prev_in: f32,
    hp_prev_out: f32,
    res_prev: f32,
}
impl Cab {
    fn new() -> Self {
        Self {
            lp: 0.0,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            res_prev: 0.0,
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>], sr: f32) -> f32 {
        let mix = clamp(val(p, 0, 100.0), 0.0, 100.0) / 100.0;
        let resonance = clamp(val(p, 1, 40.0), 0.0, 100.0) / 100.0;
        let presence = clamp(val(p, 2, 55.0), 0.0, 100.0) / 100.0;
        // High-pass ~70 Hz (elimina graves de guitarra)
        let hp_coef = 0.997;
        let hp = x - self.hp_prev_in + hp_coef * self.hp_prev_out;
        self.hp_prev_in = x;
        self.hp_prev_out = hp;
        // Low-pass tipo cono de parlante (3.2–5.5 kHz según presencia)
        let cutoff = 3200.0 + presence * 2600.0;
        let c = one_pole_coef(cutoff, sr);
        self.lp += c * (hp - self.lp);
        // Resonancia sencilla: realce de la banda media-alta
        let res = (self.lp - self.res_prev) * resonance * 0.35;
        self.res_prev = self.lp;
        let wet = self.lp + res;
        x * (1.0 - mix) + wet * mix
    }
}

struct Bitcrush {
    phase: f32,
    held: f32,
}
impl Bitcrush {
    fn new() -> Self {
        Self {
            phase: 1.0,
            held: 0.0,
        }
    }
    fn process(&mut self, x: f32, p: &[Arc<AtomicU32>]) -> f32 {
        let bits = clamp(val(p, 0, 5.0), 1.0, 8.0);
        let rate = clamp(val(p, 1, 40.0), 5.0, 100.0) / 100.0;
        let mix = clamp(val(p, 2, 75.0), 0.0, 100.0) / 100.0;
        let steps = 2f32.powf(bits - 1.0);
        let quantized = (x * steps).round() / steps;
        self.phase += rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.held = quantized;
        }
        x * (1.0 - mix) + self.held * mix
    }
}

/* --------------------------- Modelos NAM e IR --------------------------- */

struct NamEffect {
    model: Option<NamRuntime>,
    extra: Arc<ExtraData>,
    model_sr: f64,
    host_sr: f32,
    needs_resample: bool,
    // Estado del remuestreo continuo por bloques (alineado con el tiempo absoluto).
    host_block_start: u64,
    next_model_k: u64,
    prev_host: f32,
    prev_y: f32,
    in_buf: Vec<f32>,
}

impl NamEffect {
    fn new(extra: &Arc<ExtraData>, sr: f32) -> Option<Self> {
        let ExtraData::Nam {
            model,
            runtime_pool,
            ..
        } = extra.as_ref()
        else {
            return None;
        };
        let host_sr = if sr > 0.0 { sr } else { 48000.0 };
        let model_sr = model.expected_sample_rate();
        let pooled = runtime_pool.lock().ok().and_then(|mut pool| pool.pop());
        let runtime = match pooled {
            Some(mut rt) => {
                rt.reset();
                rt
            }
            None => NamRuntime::from_nam(model).ok()?,
        };
        let needs_resample = (model_sr - host_sr as f64).abs() > 1.0;
        let ratio = (model_sr / host_sr as f64).max(0.01);
        let max_m = ((MAX_NAM_CHUNK as f64) * ratio).ceil() as usize + 8;
        Some(Self {
            model: Some(runtime),
            extra: Arc::clone(extra),
            model_sr,
            host_sr,
            needs_resample,
            host_block_start: 0,
            next_model_k: 0,
            prev_host: 0.0,
            prev_y: 0.0,
            in_buf: vec![0.0; max_m.max(MAX_NAM_CHUNK + 8)],
        })
    }

    #[inline]
    fn process_model(&mut self, io: &mut [f32]) {
        if let Some(model) = self.model.as_mut() {
            model.process_buffer(io);
        }
    }

    fn process_block(&mut self, buf: &mut [f32], p: &[Arc<AtomicU32>]) {
        let input_gain = db_to_lin(clamp(val(p, 0, 0.0), -24.0, 24.0));
        let out_gain = db_to_lin(clamp(val(p, 1, 0.0), -24.0, 24.0));
        let mix = clamp(val(p, 2, 100.0), 0.0, 100.0) / 100.0;
        if !self.needs_resample {
            let mut dry = [0.0f32; MAX_NAM_CHUNK];
            for chunk in buf.chunks_mut(MAX_NAM_CHUNK) {
                let n = chunk.len();
                if mix < 0.999 {
                    dry[..n].copy_from_slice(chunk);
                }
                for s in chunk.iter_mut() {
                    *s *= input_gain;
                }
                self.process_model(chunk);
                if mix >= 0.999 {
                    for s in chunk.iter_mut() {
                        *s *= out_gain;
                    }
                } else {
                    for i in 0..n {
                        let wet = chunk[i] * out_gain;
                        chunk[i] = dry[i] * (1.0 - mix) + wet * mix;
                    }
                }
            }
            return;
        }

        let ratio = self.model_sr / self.host_sr as f64;
        let max_host_chunk =
            ((self.in_buf.len().saturating_sub(8)) as f64 / ratio).floor() as usize;
        let step = max_host_chunk.clamp(1, MAX_NAM_CHUNK);
        let mut dry = [0.0f32; MAX_NAM_CHUNK];
        for chunk in buf.chunks_mut(step) {
            let n = chunk.len();
            dry[..n].copy_from_slice(chunk);
            let h0 = self.host_block_start;
            let last_host = (h0 + n as u64 - 1) as f64;
            let k_end = (last_host * ratio).floor() as u64 + 1;
            let k_start = self.next_model_k;
            let m = if k_end >= k_start {
                (k_end - k_start + 1) as usize
            } else {
                0
            };
            if m == 0 || m > self.in_buf.len() {
                for i in 0..n {
                    chunk[i] = dry[i];
                }
                self.prev_host = dry[n - 1];
                self.host_block_start = h0 + n as u64;
                continue;
            }
            for j in 0..m {
                let k = k_start + j as u64;
                let host_pos = k as f64 / ratio;
                let rel = host_pos - h0 as f64;
                let val = if rel <= 0.0 {
                    let t = (rel + 1.0).clamp(0.0, 1.0) as f32;
                    self.prev_host + (dry[0] - self.prev_host) * t
                } else if rel >= n as f64 - 1.0 {
                    if n >= 2 {
                        let extra = (rel - (n as f64 - 1.0)) as f32;
                        dry[n - 1] + (dry[n - 1] - dry[n - 2]) * extra
                    } else {
                        dry[n - 1]
                    }
                } else {
                    let idx = rel.floor() as usize;
                    let frac = (rel - idx as f64) as f32;
                    dry[idx] + (dry[idx + 1] - dry[idx]) * frac
                };
                self.in_buf[j] = val * input_gain;
            }
            if let Some(model) = self.model.as_mut() {
                model.process_buffer(&mut self.in_buf[..m]);
            }
            for i in 0..n {
                let h = (h0 + i as u64) as f64;
                let ppos = h * ratio;
                let kidx = ppos.floor() as i64;
                let frac = (ppos - kidx as f64) as f32;
                let (y0, y1) = if kidx < k_start as i64 {
                    (self.prev_y, self.in_buf[0])
                } else {
                    let local = (kidx as u64 - k_start) as usize;
                    if local + 1 < m {
                        (self.in_buf[local], self.in_buf[local + 1])
                    } else {
                        (self.in_buf[local.min(m - 1)], self.in_buf[local.min(m - 1)])
                    }
                };
                let wet = (y0 + (y1 - y0) * frac) * out_gain;
                chunk[i] = dry[i] * (1.0 - mix) + wet * mix;
            }
            self.prev_host = dry[n - 1];
            self.prev_y = self.in_buf[m - 1];
            self.next_model_k = k_start + m as u64;
            self.host_block_start = h0 + n as u64;
        }
    }
}

impl Drop for NamEffect {
    fn drop(&mut self) {
        // Devuelve el runtime al pool del modelo para reutilizarlo en la próxima
        // reconstrucción de la cadena sin volver a construirlo/precalentarlo.
        if let Some(mut runtime) = self.model.take() {
            runtime.reset();
            if let ExtraData::Nam { runtime_pool, .. } = self.extra.as_ref() {
                if let Ok(mut pool) = runtime_pool.lock() {
                    if pool.len() < 2 {
                        pool.push(runtime);
                    }
                }
            }
        }
    }
}

struct IrEffect {
    taps: Vec<f32>,
    history: Vec<f32>,
    write: usize,
}

impl IrEffect {
    fn new(extra: &Arc<ExtraData>, sr: f32) -> Option<Self> {
        let ExtraData::Ir {
            taps, sample_rate, ..
        } = extra.as_ref()
        else {
            return None;
        };
        if taps.is_empty() {
            return None;
        }
        let host_sr = if sr > 0.0 { sr } else { 48000.0 };
        let resampled: Vec<f32> = if *sample_rate == host_sr.round() as u32 {
            taps.clone()
        } else {
            let ratio = *sample_rate as f32 / host_sr;
            let len = ((taps.len() as f32 / ratio).round() as usize).clamp(2, MAX_IR_TAPS);
            let mut out = Vec::with_capacity(len);
            for i in 0..len {
                let pos = i as f32 * ratio;
                let idx = pos.floor() as usize;
                let frac = pos - idx as f32;
                let a = taps[idx.min(taps.len() - 1)];
                let b = taps[(idx + 1).min(taps.len() - 1)];
                out.push(a + (b - a) * frac);
            }
            out
        };
        let l = resampled.len();
        Some(Self {
            taps: resampled,
            history: vec![0.0; l * 2],
            write: 0,
        })
    }

    fn process_block(&mut self, buf: &mut [f32], p: &[Arc<AtomicU32>]) {
        let mix = clamp(val(p, 0, 100.0), 0.0, 100.0) / 100.0;
        let level = db_to_lin(clamp(val(p, 1, 0.0), -24.0, 12.0));
        let l = self.taps.len();
        if l == 0 {
            return;
        }
        for s in buf.iter_mut() {
            let dry = *s;
            self.history[self.write] = dry;
            self.history[self.write + l] = dry;
            let base = self.write + l;
            let mut acc = 0.0f32;
            for k in 0..l {
                acc += self.taps[k] * self.history[base - k];
            }
            self.write += 1;
            if self.write == l {
                self.write = 0;
            }
            *s = dry * (1.0 - mix) + acc * level * mix;
        }
    }
}

enum Processor {
    Gate(Gate),
    Comp(Comp),
    Stage(Stage),
    Eq(Eq),
    Chorus(Chorus),
    Delay(Delay),
    Reverb(Reverb),
    Amp(Amp),
    Cab(Cab),
    Bitcrush(Bitcrush),
    Nam(Option<NamEffect>),
    Ir(Option<IrEffect>),
}

struct Effect {
    bypass: Arc<AtomicBool>,
    params: Vec<Arc<AtomicU32>>,
    processor: Processor,
}

impl Effect {
    fn new(prepared: PreparedNode, sr: f32) -> Self {
        let extra = prepared.extra.as_ref();
        let processor = match prepared.kind {
            EffectKind::Gate => Processor::Gate(Gate::new(sr)),
            EffectKind::Comp => Processor::Comp(Comp::new(sr)),
            EffectKind::Drive => Processor::Stage(Stage::new(StageMode::Drive)),
            EffectKind::Distortion => Processor::Stage(Stage::new(StageMode::Distortion)),
            EffectKind::Fuzz => Processor::Stage(Stage::new(StageMode::Fuzz)),
            EffectKind::Eq => Processor::Eq(Eq::new(sr)),
            EffectKind::Chorus => Processor::Chorus(Chorus::new(sr)),
            EffectKind::Delay => Processor::Delay(Delay::new(sr)),
            EffectKind::Reverb => Processor::Reverb(Reverb::new(sr)),
            EffectKind::Amp => Processor::Amp(Amp::new(sr)),
            EffectKind::Cab => Processor::Cab(Cab::new()),
            EffectKind::Bitcrush => Processor::Bitcrush(Bitcrush::new()),
            EffectKind::Nam => Processor::Nam(extra.and_then(|e| NamEffect::new(e, sr))),
            EffectKind::Ir => Processor::Ir(extra.and_then(|e| IrEffect::new(e, sr))),
        };
        Self {
            bypass: prepared.bypass,
            params: prepared.params,
            processor,
        }
    }

    fn process_one(&mut self, x: f32, sr: f32) -> f32 {
        let p = &self.params;
        match &mut self.processor {
            Processor::Gate(d) => d.process(x, p, sr),
            Processor::Comp(d) => d.process(x, p, sr),
            Processor::Stage(d) => d.process(x, p, sr),
            Processor::Eq(d) => d.process(x, p),
            Processor::Chorus(d) => d.process(x, p, sr),
            Processor::Delay(d) => d.process(x, p, sr),
            Processor::Reverb(d) => d.process(x, p),
            Processor::Amp(d) => d.process(x, p),
            Processor::Cab(d) => d.process(x, p, sr),
            Processor::Bitcrush(d) => d.process(x, p),
            Processor::Nam(_) | Processor::Ir(_) => x,
        }
    }

    fn process_block(&mut self, buf: &mut [f32], sr: f32) {
        if self.bypass.load(Ordering::Relaxed) {
            return;
        }
        match &mut self.processor {
            Processor::Nam(n) => {
                if let Some(effect) = n.as_mut() {
                    effect.process_block(buf, &self.params);
                }
            }
            Processor::Ir(i) => {
                if let Some(effect) = i.as_mut() {
                    effect.process_block(buf, &self.params);
                }
            }
            _ => {
                for s in buf.iter_mut() {
                    *s = self.process_one(*s, sr);
                }
            }
        }
    }
}

/// Cadena completa en orden de señal. `process` no reserva memoria ni bloquea.
pub struct FxChain {
    nodes: Vec<Effect>,
    sample_rate: f32,
}

impl FxChain {
    pub fn new(prepared: Vec<PreparedNode>, sample_rate: f32) -> Self {
        let sr = if sample_rate > 0.0 {
            sample_rate
        } else {
            48000.0
        };
        Self {
            nodes: prepared.into_iter().map(|n| Effect::new(n, sr)).collect(),
            sample_rate: sr,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
    pub fn process(&mut self, x: f32) -> f32 {
        let mut buf = [x];
        self.process_block(&mut buf);
        buf[0]
    }

    /// Procesa un bloque mono completo (permite NAM/IR por bloques).
    pub fn process_block(&mut self, buf: &mut [f32]) {
        for node in &mut self.nodes {
            node.process_block(buf, self.sample_rate);
        }
        // Seguridad: evita clipping duro sin alterar la señal en rango normal.
        for x in buf.iter_mut() {
            *x = x.clamp(-1.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind: EffectKind, bypass: bool) -> PreparedNode {
        let bypass = Arc::new(AtomicBool::new(bypass));
        let params = kind
            .defaults()
            .iter()
            .map(|v| Arc::new(AtomicU32::new(v.to_bits())))
            .collect();
        PreparedNode {
            kind,
            bypass,
            params,
            extra: None,
        }
    }

    fn sine(n: usize, sr: f32, hz: f32, amp: f32) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * PI * hz * i as f32 / sr).sin() * amp)
            .collect()
    }

    #[test]
    fn bypass_is_transparent() {
        let mut chain = FxChain::new(vec![node(EffectKind::Drive, true)], 48000.0);
        for i in 0..200 {
            let x = (i as f32 * 0.01).sin() * 0.5;
            let y = chain.process(x);
            assert!((y - x).abs() < 1e-4, "bypass alteró la señal: {x} vs {y}");
        }
    }

    #[test]
    fn drive_modifies_and_stays_finite() {
        let mut chain = FxChain::new(vec![node(EffectKind::Drive, false)], 48000.0);
        let input = sine(4800, 48000.0, 440.0, 0.3);
        let out: Vec<f32> = input.iter().map(|&x| chain.process(x)).collect();
        assert!(out.iter().all(|v| v.is_finite()));
        let peak = out.iter().fold(0f32, |a, b| a.max(b.abs()));
        assert!(
            peak > 0.3,
            "la distorsión debería realzar la señal (peak={peak})"
        );
        let diff: f32 = out
            .iter()
            .zip(&input)
            .take(2000)
            .skip(500)
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(diff > 50.0, "la señal debería cambiar con el overdrive");
    }

    #[test]
    fn gate_attenuates_quiet_signal() {
        let mut chain = FxChain::new(vec![node(EffectKind::Gate, false)], 48000.0);
        let mut peak = 0f32;
        for i in 0..4800 {
            let x = (i as f32 * 0.05).sin() * 0.0005;
            let y = chain.process(x);
            if i > 2400 {
                peak = peak.max(y.abs());
            }
        }
        assert!(
            peak < 0.0002,
            "la puerta debería atenuar el silencio (peak={peak})"
        );
    }

    #[test]
    fn delay_has_echo_after_delay_time() {
        let mut chain = FxChain::new(vec![node(EffectKind::Delay, false)], 8000.0);
        // tiempo por defecto 320 ms -> ~2560 muestras; primeras muestras solo dry
        let early: Vec<f32> = (0..50)
            .map(|i| chain.process(if i == 0 { 1.0 } else { 0.0 }))
            .collect();
        assert!(early[10].abs() < 0.05);
        let mut found_echo = false;
        for _ in 50..3200 {
            if chain.process(0.0).abs() > 0.02 {
                found_echo = true;
                break;
            }
        }
        assert!(
            found_echo,
            "debería aparecer un eco tras el tiempo de delay"
        );
    }

    #[test]
    fn full_chain_is_stable() {
        let kinds = [
            EffectKind::Gate,
            EffectKind::Comp,
            EffectKind::Drive,
            EffectKind::Distortion,
            EffectKind::Fuzz,
            EffectKind::Eq,
            EffectKind::Chorus,
            EffectKind::Delay,
            EffectKind::Reverb,
            EffectKind::Amp,
            EffectKind::Cab,
            EffectKind::Bitcrush,
        ];
        let mut chain = FxChain::new(kinds.iter().map(|k| node(*k, false)).collect(), 44100.0);
        let input = sine(4410, 44100.0, 220.0, 0.4);
        let out: Vec<f32> = input.iter().map(|&x| chain.process(x)).collect();
        assert!(out.iter().all(|v| v.is_finite() && v.abs() <= 1.2));
        assert!(out.iter().skip(2000).any(|v| v.abs() > 0.01));
    }

    fn with_extra(kind: EffectKind, extra: Arc<ExtraData>) -> PreparedNode {
        let mut n = node(kind, false);
        n.extra = Some(extra);
        n
    }

    #[test]
    fn ir_convolves_impulse_response() {
        // WAV mono 16 bits con taps [0.5, 0.25, 0.125] → normalizado [1, 0.5, 0.25].
        let mut cursor = Cursor::new(Vec::new());
        {
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 48000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::new(&mut cursor, spec).unwrap();
            for v in [0.5f32, 0.25, 0.125] {
                w.write_sample((v * 32767.0) as i16).unwrap();
            }
            w.finalize().unwrap();
        }
        let extra = load_ir_extra(&cursor.into_inner(), "test.wav").expect("ir");
        assert_eq!(extra.kind_str(), "ir");
        let mut chain = FxChain::new(vec![with_extra(EffectKind::Ir, extra)], 48000.0);
        let mut buf = vec![0.0f32; 32];
        buf[0] = 1.0;
        chain.process_block(&mut buf);
        assert!((buf[0] - 1.0).abs() < 0.01, "tap0 {}", buf[0]);
        assert!((buf[1] - 0.5).abs() < 0.01, "tap1 {}", buf[1]);
        assert!((buf[2] - 0.25).abs() < 0.01, "tap2 {}", buf[2]);
        assert!(buf[3].abs() < 0.01, "cola {}", buf[3]);
    }

    #[test]
    fn nam_linear_model_processes_and_resamples() {
        let json = r#"{"version":"0.5.4","architecture":"Linear","config":{"receptive_field":2,"bias":false,"in_channels":1,"out_channels":1},"weights":[0.5,0.25],"sample_rate":48000}"#;
        let extra = load_nam_extra(json.as_bytes(), "test.nam").expect("nam");
        assert_eq!(extra.kind_str(), "nam");
        assert!(extra.detail().contains("Linear"));
        // A 48 kHz (misma frecuencia): impulso → respuesta [0.5, 0.25, 0...].
        let mut chain = FxChain::new(vec![with_extra(EffectKind::Nam, extra.clone())], 48000.0);
        let mut buf = vec![0.0f32; 64];
        buf[0] = 1.0;
        chain.process_block(&mut buf);
        assert!(buf.iter().all(|v| v.is_finite()));
        assert!((buf[0] - 0.5).abs() < 0.02, "y0 {}", buf[0]);
        assert!((buf[1] - 0.25).abs() < 0.02, "y1 {}", buf[1]);
        // A 44.1 kHz: debe remuestrear sin NaN ni silencios y sonar.
        let mut chain2 = FxChain::new(vec![with_extra(EffectKind::Nam, extra)], 44100.0);
        let input = sine(4410, 44100.0, 220.0, 0.3);
        let mut buf = input.clone();
        chain2.process_block(&mut buf);
        assert!(buf.iter().all(|v| v.is_finite()));
        let rms = (buf[1000..].iter().map(|v| v * v).sum::<f32>() / 3410.0).sqrt();
        assert!(rms > 0.05, "salida NAM débil (rms {rms})");
        // En bloques pequeños el resultado debe ser consistente.
        let mut chain3 = FxChain::new(
            vec![with_extra(
                EffectKind::Nam,
                load_nam_extra(json.as_bytes(), "t.nam").unwrap(),
            )],
            44100.0,
        );
        let mut streamed = input;
        for chunk in streamed.chunks_mut(128) {
            chain3.process_block(chunk);
        }
        let diff: f32 = streamed
            .iter()
            .zip(&buf)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(diff < 0.01, "diferencia por tamaño de bloque: {diff}");
    }

    #[test]
    fn invalid_extras_are_rejected_without_panicking() {
        assert!(load_nam_extra(br#"{"version":"0.5.4","architecture":"Nope"}"#, "x").is_err());
        assert!(load_ir_extra(b"no es wav", "x.wav").is_err());
    }
}
