//! Afinador nativo: análisis de tono (YIN simplificado) sobre la señal cruda de
//! entrada, ejecutado en un hilo aparte para no cargar el callback de audio.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TunerStatus {
    pub active: bool,
    pub frequency: f32,
    pub note: String,
    pub octave: i32,
    pub cents: f32,
    /// Nivel normalizado 0..1 (RMS aproximado).
    pub level: f32,
    /// Confianza 0..1 (1 = muy periódica).
    pub confidence: f32,
}

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Analizador reutilizable: conserva los buffers de trabajo entre análisis
/// para no reservar memoria en cada pasada del hilo del afinador.
pub struct PitchAnalyzer {
    diff: Vec<f32>,
    cmnd: Vec<f32>,
    decimated: Vec<f32>,
}

impl Default for PitchAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchAnalyzer {
    pub fn new() -> Self {
        Self {
            diff: Vec::new(),
            cmnd: Vec::new(),
            decimated: Vec::new(),
        }
    }

    /// Analiza la señal de entrada. En frecuencias de muestreo altas (44.1/48 kHz)
    /// decima ×2 para reducir ~4× el coste de YIN sin perder resolución para
    /// notas de guitarra/bajo (35–1200 Hz).
    pub fn analyze(&mut self, samples: &[f32], sample_rate: u32) -> TunerStatus {
        if samples.len() < 512 || sample_rate < 16000 {
            return TunerStatus::default();
        }
        if sample_rate >= 32000 {
            let frames = samples.len().min(4096);
            let start = samples.len() - frames;
            let pairs = frames / 2;
            self.decimated.clear();
            self.decimated.reserve(pairs);
            for i in 0..pairs {
                let a = samples[start + i * 2];
                let b = samples[start + i * 2 + 1];
                self.decimated.push(0.5 * (a + b));
            }
            let Self {
                diff,
                cmnd,
                decimated,
            } = self;
            analyze_internal(decimated, sample_rate / 2, diff, cmnd)
        } else {
            let n = samples.len().min(4096);
            let x = &samples[samples.len() - n..];
            let Self { diff, cmnd, .. } = self;
            analyze_internal(x, sample_rate, diff, cmnd)
        }
    }
}

fn analyze_internal(
    x: &[f32],
    sr_u32: u32,
    diff: &mut Vec<f32>,
    cmnd: &mut Vec<f32>,
) -> TunerStatus {
    if x.len() < 512 || sr_u32 == 0 {
        return TunerStatus::default();
    }
    let sr = sr_u32 as f32;
    let n = x.len();
    let x = &x[x.len() - n..];

    let energy: f32 = x.iter().map(|v| v * v).sum::<f32>() / n as f32;
    let rms = energy.sqrt();
    let level = (rms / 0.2).clamp(0.0, 1.0);
    if rms < 0.0025 {
        return TunerStatus {
            level,
            ..TunerStatus::default()
        };
    }

    // Rango de afinación: 35 Hz (bajo en Mi) a 1200 Hz.
    let min_lag = ((sr / 1200.0).floor() as usize).max(2);
    let max_lag = ((sr / 35.0).ceil() as usize).min(n.saturating_sub(128));
    if max_lag <= min_lag + 2 || max_lag + 2 > n {
        return TunerStatus::default();
    }
    let w = n - max_lag - 1;

    // Función de diferencia (YIN): d(tau) = sum (x[i] - x[i+tau])^2.
    if diff.len() < max_lag + 2 {
        diff.resize(max_lag + 2, 0.0);
    }
    if cmnd.len() < max_lag + 2 {
        cmnd.resize(max_lag + 2, 0.0);
    }
    diff[..=max_lag + 1].fill(0.0);
    for tau in min_lag..=max_lag + 1 {
        let mut sum = 0.0f32;
        for i in 0..w {
            let d = x[i] - x[i + tau];
            sum += d * d;
        }
        diff[tau] = sum;
    }

    // Diferencia normalizada acumulada (CMND).
    let mut running = 0.0f32;
    for tau in 1..=max_lag + 1 {
        running += diff[tau];
        cmnd[tau] = if running > 1e-12 {
            diff[tau] * tau as f32 / running
        } else {
            1.0
        };
    }

    // Primer mínimo local por debajo de 0,15 (evita saltos de octava).
    let mut best_tau = 0usize;
    let mut best_val = 1e9f32;
    let mut tau = min_lag.max(1);
    while tau <= max_lag {
        if cmnd[tau] < 0.15 {
            while tau + 1 <= max_lag && cmnd[tau + 1] < cmnd[tau] {
                tau += 1;
            }
            best_tau = tau;
            best_val = cmnd[tau];
            break;
        }
        tau += 1;
    }
    if best_tau == 0 {
        // Señal poco periódica: cae al mínimo global si es razonable.
        for t in min_lag.max(1)..=max_lag {
            if cmnd[t] < best_val {
                best_val = cmnd[t];
                best_tau = t;
            }
        }
        if best_tau == 0 || best_val > 0.4 {
            return TunerStatus {
                level,
                ..TunerStatus::default()
            };
        }
    }

    // Interpolación parabólica del periodo.
    let y0 = diff[best_tau - 1];
    let y1 = diff[best_tau];
    let y2 = diff[best_tau + 1];
    let denom = y0 - 2.0 * y1 + y2;
    let shift = if denom.abs() > 1e-12 {
        (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let tau_ref = best_tau as f32 + shift;
    if tau_ref <= 0.0 {
        return TunerStatus::default();
    }
    let frequency = sr / tau_ref;
    if !(30.0..=2000.0).contains(&frequency) {
        return TunerStatus {
            level,
            ..TunerStatus::default()
        };
    }

    let midi = 69.0 + 12.0 * (frequency / 440.0).log2();
    let nearest = midi.round() as i32;
    let cents = (midi - nearest as f32) * 100.0;
    let idx = ((nearest % 12) + 12) % 12;
    let octave = nearest / 12 - 1;

    TunerStatus {
        active: true,
        frequency,
        note: NOTE_NAMES[idx as usize].to_string(),
        octave,
        cents,
        level,
        confidence: (1.0 - best_val).clamp(0.0, 1.0),
    }
}

/// Detecta la frecuencia fundamental de un tramo de audio mono.
#[cfg(test)]
pub fn analyze_pitch(samples: &[f32], sample_rate: u32) -> TunerStatus {
    let mut analyzer = PitchAnalyzer::new();
    analyzer.analyze(samples, sample_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, sr: u32, frames: usize, amp: f32) -> Vec<f32> {
        (0..frames)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / sr as f32).sin() * amp)
            .collect()
    }

    #[test]
    fn detects_standard_guitar_and_bass_notes() {
        // A2 = 110 Hz, E2 = 82.41 Hz, A4 = 440 Hz, E1 = 41.2 Hz.
        for (freq, note, octave) in [
            (110.0f32, "A", 2),
            (82.407, "E", 2),
            (440.0, "A", 4),
            (41.203, "E", 1),
        ] {
            let buf = sine(freq, 44100, 4096, 0.3);
            let st = analyze_pitch(&buf, 44100);
            assert!(st.active, "no detectó {note}{octave}");
            assert_eq!(st.note, note, "nota para {freq} Hz: {:?}", st);
            assert_eq!(st.octave, octave, "octava para {freq} Hz: {:?}", st);
            assert!(
                (st.frequency - freq).abs() / freq < 0.01,
                "frecuencia {} vs {freq}",
                st.frequency
            );
            assert!(st.cents.abs() < 2.0, "cents {}", st.cents);
        }
    }

    #[test]
    fn reports_cents_deviation() {
        // A4 + 20 cents.
        let freq = 440.0 * 2f32.powf(20.0 / 1200.0);
        let buf = sine(freq, 48000, 4096, 0.3);
        let st = analyze_pitch(&buf, 48000);
        assert!(st.active);
        assert_eq!(st.note, "A");
        assert_eq!(st.octave, 4);
        assert!((st.cents - 20.0).abs() < 3.0, "cents {}", st.cents);
    }

    #[test]
    fn silence_is_inactive() {
        let buf = vec![0.0f32; 4096];
        let st = analyze_pitch(&buf, 44100);
        assert!(!st.active);
        assert_eq!(st.level, 0.0);
    }

    #[test]
    fn reuses_scratch_buffers() {
        let buf = sine(110.0, 48000, 4096, 0.3);
        let mut an = PitchAnalyzer::new();
        let first = an.analyze(&buf, 48000);
        assert!(first.active);
        let cap = an.diff.capacity();
        for _ in 0..5 {
            assert!(an.analyze(&buf, 48000).active);
        }
        assert_eq!(an.diff.capacity(), cap);
    }
}
