//! Síntesis nativa de la tab: renderiza un MIDI (generado por alphaTab) con
//! un SoundFont a WAV PCM 16 bits estéreo usando RustySynth, para reproducirlo
//! con el mismo reproductor nativo (transporte, loop, velocidad y seek) que
//! los stems.

use rustysynth::{MidiFile, MidiFileSequencer, SoundFont, Synthesizer, SynthesizerSettings};
use serde::Serialize;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

/// Límite por defecto de la caché de WAV sintetizados (LRU por fecha de uso).
pub const MAX_SYNTH_CACHE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthRenderInfo {
    pub duration_ms: i64,
    pub frames: i64,
    pub sample_rate: u32,
    pub cached: bool,
    pub render_ms: i64,
}

/// Renderiza `midi_bytes` a `out_wav` (o reutiliza el WAV si ya existe).
pub fn render_midi_to_wav(
    midi_bytes: &[u8],
    soundfont_path: &Path,
    out_wav: &Path,
    sample_rate: u32,
) -> Result<SynthRenderInfo, String> {
    if midi_bytes.len() < 14 || &midi_bytes[..4] != b"MThd" {
        return Err("El MIDI recibido no es un archivo SMF válido.".into());
    }
    if out_wav.exists() {
        if let Ok(reader) = hound::WavReader::open(out_wav) {
            let spec = reader.spec();
            let frames = reader.len() as i64 / spec.channels.max(1) as i64;
            if frames > 0 && spec.sample_rate == sample_rate as u32 {
                return Ok(SynthRenderInfo {
                    duration_ms: frames * 1000 / sample_rate as i64,
                    frames,
                    sample_rate,
                    cached: true,
                    render_ms: 0,
                });
            }
        }
    }
    let started = Instant::now();
    let mut sf_file = fs::File::open(soundfont_path).map_err(|e| {
        format!(
            "No se encontró el SoundFont ({}): {e}",
            soundfont_path.display()
        )
    })?;
    let sound_font =
        Arc::new(SoundFont::new(&mut sf_file).map_err(|e| format!("SoundFont inválido: {e}"))?);
    let mut midi_cursor = Cursor::new(midi_bytes);
    let midi_file =
        Arc::new(MidiFile::new(&mut midi_cursor).map_err(|e| format!("MIDI inválido: {e}"))?);
    let length = midi_file.get_length();
    if !(length.is_finite() && length > 0.0) {
        return Err("La tab no tiene duración reproducible.".into());
    }
    let settings = SynthesizerSettings::new(sample_rate as i32);
    let synth = Synthesizer::new(&sound_font, &settings)
        .map_err(|e| format!("No se pudo crear el sintetizador: {e}"))?;
    let mut sequencer = MidiFileSequencer::new(synth);
    sequencer.play(&midi_file, false);
    let total_frames = ((length * sample_rate as f64).ceil() as usize).max(1);

    if let Some(parent) = out_wav.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta de synth: {e}"))?;
    }
    let tmp = out_wav.with_extension("wav.tmp");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&tmp, spec).map_err(|e| e.to_string())?;
    const BLOCK: usize = 4096;
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    let mut remaining = total_frames;
    let mut peak = 0.0f32;
    while remaining > 0 {
        let n = remaining.min(BLOCK);
        sequencer.render(&mut left[..n], &mut right[..n]);
        for i in 0..n {
            let l = left[i].clamp(-1.0, 1.0);
            let r = right[i].clamp(-1.0, 1.0);
            peak = peak.max(l.abs()).max(r.abs());
            writer
                .write_sample((l * 32767.0) as i16)
                .map_err(|e| e.to_string())?;
            writer
                .write_sample((r * 32767.0) as i16)
                .map_err(|e| e.to_string())?;
        }
        remaining -= n;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    if peak < 1e-5 {
        let _ = fs::remove_file(&tmp);
        return Err(
            "La síntesis produjo silencio (¿SoundFont sin presets para esta pista?).".into(),
        );
    }
    fs::rename(&tmp, out_wav).map_err(|e| format!("No se pudo guardar el WAV sintetizado: {e}"))?;
    Ok(SynthRenderInfo {
        duration_ms: total_frames as i64 * 1000 / sample_rate as i64,
        frames: total_frames as i64,
        sample_rate,
        cached: false,
        render_ms: started.elapsed().as_millis() as i64,
    })
}

/// Borra los WAV sintetizados más antiguos hasta que la caché baje de
/// `max_bytes`, conservando siempre `keep`. Devuelve los bytes liberados.
pub fn prune_synth_cache(data_dir: &Path, max_bytes: u64, keep: &Path) -> u64 {
    let root = data_dir.join("synth");
    let mut entries: Vec<(SystemTime, u64, std::path::PathBuf)> = Vec::new();
    let mut total = 0u64;
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let size = meta.len();
                total += size;
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                entries.push((mtime, size, path));
            }
        }
    }
    if total <= max_bytes {
        return 0;
    }
    entries.sort_by_key(|(mtime, _, _)| *mtime);
    let mut freed = 0u64;
    for (_mtime, size, path) in entries {
        if total <= max_bytes {
            break;
        }
        if path == keep {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
            freed += size;
            if let Some(parent) = path.parent() {
                // Solo elimina carpetas de canción vacías.
                if parent != root {
                    let _ = fs::remove_dir(parent);
                }
            }
        }
    }
    freed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tiny_midi() -> Vec<u8> {
        // SMF tipo 0, división 480: program change piano (0), Do central 0.5 s.
        let track: Vec<u8> = vec![
            0x00, 0xC0, 0x00, // program change ch0 = 0 (piano)
            0x00, 0x90, 0x3C, 0x64, // note on C4 vel 100
            0x83, 0x60, 0x80, 0x3C, 0x00, // delta 480, note off
            0x00, 0xFF, 0x2F, 0x00, // fin de pista
        ];
        let mut out = Vec::new();
        out.extend_from_slice(b"MThd");
        out.extend_from_slice(&6u32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&480u16.to_be_bytes());
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&(track.len() as u32).to_be_bytes());
        out.extend_from_slice(&track);
        out
    }

    #[test]
    fn renders_midi_with_soundfont_and_caches() {
        let sf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("resources/soundfont/sonivox.sf2");
        if !sf.exists() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("mgh-synth-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("track-0.wav");
        let midi = tiny_midi();
        let first = render_midi_to_wav(&midi, &sf, &wav, 44100).expect("render");
        assert!(!first.cached);
        assert!(first.frames > 10000, "frames {}", first.frames);
        assert!(
            (first.duration_ms - 500).abs() < 150,
            "ms {}",
            first.duration_ms
        );
        assert!(wav.exists() && fs::metadata(&wav).unwrap().len() > 44);
        let second = render_midi_to_wav(&midi, &sf, &wav, 44100).expect("cached");
        assert!(second.cached);
        assert_eq!(second.frames, first.frames);
        assert!(render_midi_to_wav(b"nope", &sf, &wav, 44100).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn prune_synth_cache_keeps_newest_and_current() {
        let dir = std::env::temp_dir().join(format!("mgh-synth-prune-{}", uuid::Uuid::new_v4()));
        let a = dir.join("synth").join("s1").join("track-0.wav");
        let b = dir.join("synth").join("s2").join("track-0.wav");
        let keep = dir.join("synth").join("s3").join("track-0.wav");
        for p in [&a, &b, &keep] {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, vec![0u8; 1000]).unwrap();
        }
        // max 0 → borra todo salvo keep, respetando el archivo actual.
        let freed = prune_synth_cache(&dir, 0, &keep);
        assert_eq!(freed, 2000);
        assert!(!a.exists() && !b.exists() && keep.exists());
        // Si cabe en el límite no borra nada.
        let freed = prune_synth_cache(&dir, 1000, &keep);
        assert_eq!(freed, 0);
        let _ = fs::remove_dir_all(dir);
    }
}
