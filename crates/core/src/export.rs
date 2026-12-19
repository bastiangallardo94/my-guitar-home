//! Exportación de la mezcla de stems (backing) a WAV, FLAC o MP3.
//! Aplica la mezcla activa (M/S/volumen) igual que el motor nativo.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixChannel {
    #[serde(default = "default_gain")]
    pub gain: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub solo: bool,
}

fn default_gain() -> f32 {
    1.0
}

impl Default for MixChannel {
    fn default() -> Self {
        Self {
            gain: 1.0,
            muted: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub format: String,
    pub duration_ms: i64,
    pub sample_rate: u32,
    pub bytes: u64,
}

/// Mezcla los stems indicados y escribe el resultado en `out_path`.
/// `format` debe ser `wav`, `flac` o `mp3`.
pub fn export_backing(
    files: &[(String, PathBuf)],
    mix: &BTreeMap<String, MixChannel>,
    format: &str,
    out_path: &Path,
) -> Result<ExportResult, String> {
    let format = format.trim().to_lowercase();
    if !matches!(format.as_str(), "wav" | "flac" | "mp3") {
        return Err(format!("Formato de exportación no soportado: {format}"));
    }
    if files.is_empty() {
        return Err("No hay stems para exportar. Separa las pistas primero.".into());
    }
    if out_path.as_os_str().is_empty() {
        return Err("Ruta de salida vacía.".into());
    }
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("No se pudo crear la carpeta de salida: {e}"))?;
        }
    }

    // Metadatos de todos los stems para conocer la duración total y el sample rate.
    let mut infos: Vec<(String, PathBuf, u32, usize, usize)> = Vec::new();
    for (kind, path) in files {
        let reader = hound::WavReader::open(path)
            .map_err(|e| format!("No se pudo abrir el stem {kind}: {e}"))?;
        let spec = reader.spec();
        if spec.sample_format != hound::SampleFormat::Int || spec.bits_per_sample != 16 {
            return Err(format!(
                "WAV no soportado en {kind}: se esperaba PCM 16 bits."
            ));
        }
        let ch = spec.channels as usize;
        if ch == 0 {
            return Err(format!("El stem {kind} no tiene canales."));
        }
        let frames = reader.len() as usize / ch;
        infos.push((kind.clone(), path.clone(), spec.sample_rate, ch, frames));
    }
    let solo_any = mix.values().any(|m| m.solo);
    let is_audible = |kind: &str| {
        let channel = mix.get(kind).cloned().unwrap_or_default();
        let audible = if solo_any {
            channel.solo
        } else {
            !channel.muted
        };
        let gain = if channel.gain.is_finite() {
            channel.gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        audible && gain > 0.0
    };
    let sample_rate = infos
        .iter()
        .find(|(kind, _, _, _, _)| is_audible(kind))
        .map(|i| i.2)
        .unwrap_or(infos[0].2);
    let total_frames = infos.iter().map(|i| i.4).max().unwrap_or(0);
    if total_frames == 0 {
        return Err("Los stems están vacíos.".into());
    }

    struct MixInput {
        kind: String,
        reader: hound::WavReader<std::io::BufReader<std::fs::File>>,
        ch: usize,
        frames_done: usize,
        frames_total: usize,
        gain: f32,
        buf: Vec<i16>,
    }
    let mut inputs: Vec<MixInput> = Vec::new();
    for (kind, path, sr, ch, frames) in &infos {
        if *sr != sample_rate {
            return Err("Los stems tienen frecuencias de muestreo distintas.".into());
        }
        if !is_audible(kind) || *frames == 0 {
            continue;
        }
        let channel = mix.get(kind).cloned().unwrap_or_default();
        let gain = if channel.gain.is_finite() {
            channel.gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        let reader = hound::WavReader::open(path)
            .map_err(|e| format!("No se pudo abrir el stem {kind}: {e}"))?;
        inputs.push(MixInput {
            kind: kind.clone(),
            reader,
            ch: *ch,
            frames_done: 0,
            frames_total: *frames,
            gain,
            buf: Vec::new(),
        });
    }
    if inputs.is_empty() {
        return Err("La mezcla no tiene ningún stem audible: activa al menos uno.".into());
    }

    let temp_wav = if format == "wav" {
        out_path.to_path_buf()
    } else {
        let unique = uuid::Uuid::new_v4();
        out_path.with_extension(format!("mgh-tmp-{unique}.wav"))
    };
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&temp_wav, spec)
        .map_err(|e| format!("No se pudo crear el WAV de exportación: {e}"))?;
    // Mezcla por bloques: evita reservar un acumulador f32 del tamaño completo
    // de la canción y leer cada stem entero en memoria.
    const BLOCK_FRAMES: usize = 4096;
    let mut acc = vec![0.0f32; BLOCK_FRAMES * 2];
    let mut done = 0usize;
    while done < total_frames {
        let n = (total_frames - done).min(BLOCK_FRAMES);
        acc[..n * 2].fill(0.0);
        for input in &mut inputs {
            if input.frames_done >= input.frames_total {
                continue;
            }
            let available = (input.frames_total - input.frames_done).min(n);
            let values = available * input.ch;
            input.buf.clear();
            {
                let mut samples = input.reader.samples::<i16>();
                for _ in 0..values {
                    match samples.next() {
                        Some(Ok(v)) => input.buf.push(v),
                        Some(Err(e)) => {
                            return Err(format!("No se pudo leer el audio de {}: {e}", input.kind))
                        }
                        None => break,
                    }
                }
            }
            let available = (input.buf.len() / input.ch).min(available);
            if input.ch == 1 {
                for i in 0..available {
                    let s = input.buf[i] as f32 / 32768.0 * input.gain;
                    acc[i * 2] += s;
                    acc[i * 2 + 1] += s;
                }
            } else {
                for i in 0..available {
                    let l = input.buf[i * input.ch] as f32 / 32768.0 * input.gain;
                    let r = input.buf[i * input.ch + 1] as f32 / 32768.0 * input.gain;
                    acc[i * 2] += l;
                    acc[i * 2 + 1] += r;
                }
            }
            input.frames_done += available;
        }
        for frame in acc[..n * 2].chunks_exact(2) {
            let l = (frame[0].clamp(-1.0, 1.0) * 32767.0) as i16;
            let r = (frame[1].clamp(-1.0, 1.0) * 32767.0) as i16;
            writer.write_sample(l).map_err(|e| e.to_string())?;
            writer.write_sample(r).map_err(|e| e.to_string())?;
        }
        done += n;
    }
    writer.finalize().map_err(|e| e.to_string())?;

    if format != "wav" {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-v", "error", "-y", "-i"]).arg(&temp_wav);
        if format == "flac" {
            cmd.args(["-c:a", "flac"]);
        } else {
            cmd.args(["-c:a", "libmp3lame", "-b:a", "192k"]);
        }
        cmd.arg(out_path);
        let output = cmd
            .output()
            .map_err(|e| format!("No se pudo ejecutar ffmpeg: {e}"))?;
        let _ = fs::remove_file(&temp_wav);
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let msg = stderr
                .lines()
                .rev()
                .take(3)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" | ");
            return Err(format!(
                "ffmpeg no pudo codificar el {format}: {}",
                if msg.is_empty() {
                    "error desconocido".into()
                } else {
                    msg
                }
            ));
        }
    }
    let bytes = fs::metadata(out_path).map(|m| m.len()).unwrap_or(0);
    Ok(ExportResult {
        path: out_path.display().to_string(),
        format,
        duration_ms: total_frames as i64 * 1000 / sample_rate.max(1) as i64,
        sample_rate,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_const_wav(path: &Path, sr: u32, frames: usize, value: f32) {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        let s = (value * 32767.0) as i16;
        for _ in 0..frames {
            w.write_sample(s).unwrap();
            w.write_sample(s).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn mixes_and_exports_wav_flac_mp3() {
        let dir = std::env::temp_dir().join(format!("mgh-export-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let guitar = dir.join("guitar.wav");
        let drums = dir.join("drums.wav");
        write_const_wav(&guitar, 48000, 4800, 0.5);
        write_const_wav(&drums, 48000, 4800, 0.25);
        let files = vec![("guitar".to_string(), guitar), ("drums".to_string(), drums)];

        let mut mix = BTreeMap::new();
        mix.insert(
            "guitar".to_string(),
            MixChannel {
                gain: 1.0,
                muted: true,
                solo: false,
            },
        );
        mix.insert(
            "drums".to_string(),
            MixChannel {
                gain: 0.5,
                muted: false,
                solo: false,
            },
        );
        let out = dir.join("backing.wav");
        let res = export_backing(&files, &mix, "wav", &out).expect("export wav");
        assert_eq!(res.format, "wav");
        assert_eq!(res.duration_ms, 100);
        assert!(res.bytes > 44);
        let mut reader = hound::WavReader::open(&out).unwrap();
        let samples: Vec<i16> = reader.samples::<i16>().collect::<Result<_, _>>().unwrap();
        assert_eq!(samples.len(), 4800 * 2);
        let expected = (0.25f32 * 0.5 * 32767.0) as i16;
        assert!(
            (samples[0] as i32 - expected as i32).abs() <= 2,
            "sample {}",
            samples[0]
        );

        // Solo guitarra ignora el mute (como el motor nativo).
        mix.insert(
            "guitar".to_string(),
            MixChannel {
                gain: 1.0,
                muted: true,
                solo: true,
            },
        );
        let out_solo = dir.join("solo.wav");
        export_backing(&files, &mix, "wav", &out_solo).expect("solo");
        let mut reader = hound::WavReader::open(&out_solo).unwrap();
        let samples: Vec<i16> = reader.samples::<i16>().collect::<Result<_, _>>().unwrap();
        assert!((samples[1] as i32 - 16383).abs() <= 3);

        // Nada audible → error.
        let mut silent = BTreeMap::new();
        silent.insert(
            "guitar".to_string(),
            MixChannel {
                gain: 1.0,
                muted: true,
                solo: false,
            },
        );
        silent.insert(
            "drums".to_string(),
            MixChannel {
                gain: 1.0,
                muted: true,
                solo: false,
            },
        );
        assert!(export_backing(&files, &silent, "wav", &dir.join("x.wav")).is_err());

        // FLAC y MP3 si ffmpeg está disponible.
        if Command::new("ffmpeg").arg("-version").output().is_ok() {
            let flac =
                export_backing(&files, &mix, "flac", &dir.join("backing.flac")).expect("flac");
            assert!(flac.bytes > 100);
            assert_eq!(flac.format, "flac");
            let mp3 = export_backing(&files, &mix, "mp3", &dir.join("backing.mp3")).expect("mp3");
            assert!(mp3.bytes > 100);
            assert_eq!(mp3.format, "mp3");
        }
        assert!(export_backing(&files, &mix, "ogg", &dir.join("x.ogg")).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
