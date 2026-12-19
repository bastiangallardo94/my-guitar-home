//! Cadena de efectos digitales propia (DSP en tiempo real, sin asignaciones en
//! el hilo de audio). Los parámetros se comparten con la UI mediante atómicos.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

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
        }
    }
}

/// Nodo preparado por el hilo de control: los atómicos son compartidos con la UI.
pub struct PreparedNode {
    pub kind: EffectKind,
    pub bypass: Arc<AtomicBool>,
    pub params: Vec<Arc<AtomicU32>>,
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
}

struct Effect {
    bypass: Arc<AtomicBool>,
    params: Vec<Arc<AtomicU32>>,
    processor: Processor,
}

impl Effect {
    fn new(prepared: PreparedNode, sr: f32) -> Self {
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
        };
        Self {
            bypass: prepared.bypass,
            params: prepared.params,
            processor,
        }
    }
    fn process(&mut self, x: f32, sr: f32) -> f32 {
        if self.bypass.load(Ordering::Relaxed) {
            return x;
        }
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
    pub fn process(&mut self, mut x: f32) -> f32 {
        for node in &mut self.nodes {
            x = node.process(x, self.sample_rate);
        }
        // Seguridad: evita clipping duro sin alterar la señal en rango normal.
        x.clamp(-1.0, 1.0)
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
}
