//! Motor de audio nativo (primera rebanada): enumeración de dispositivos CPAL y
//! medidor de entrada en vivo para la guitarra. El motor completo (transporte,
//! stems, synth, cadena FX) se construye sobre este mismo hilo/crate.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevices {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
    pub default_sample_rate: Option<u32>,
}

fn store_peak(level: &AtomicU32, peak: f32) {
    let clamped = peak.abs().clamp(0.0, 1.0);
    level.store(clamped.to_bits(), Ordering::Relaxed);
}

fn input_peak_f32(data: &[f32]) -> f32 {
    data.iter().fold(0.0f32, |acc, s| acc.max(s.abs()))
}
fn input_peak_i16(data: &[i16]) -> f32 {
    data.iter()
        .fold(0.0f32, |acc, s| acc.max((*s as f32 / 32768.0).abs()))
}
fn input_peak_u16(data: &[u16]) -> f32 {
    data.iter().fold(0.0f32, |acc, s| {
        acc.max(((*s as f32 - 32768.0) / 32768.0).abs())
    })
}
fn input_peak_i32(data: &[i32]) -> f32 {
    data.iter()
        .fold(0.0f32, |acc, s| acc.max((*s as f32 / 2147483648.0).abs()))
}

pub struct AudioEngine {
    level: Arc<AtomicU32>,
    stop_tx: Mutex<Option<mpsc::Sender<()>>>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            level: Arc::new(AtomicU32::new(0)),
            stop_tx: Mutex::new(None),
        }
    }

    pub fn list_devices(&self) -> AudioDevices {
        let host = cpal::default_host();
        let mut inputs: Vec<String> = host
            .input_devices()
            .map(|devices| {
                devices
                    .filter_map(|d| d.description().ok().map(|desc| desc.name().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let mut outputs: Vec<String> = host
            .output_devices()
            .map(|devices| {
                devices
                    .filter_map(|d| d.description().ok().map(|desc| desc.name().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        inputs.dedup();
        outputs.dedup();
        let default_input = host
            .default_input_device()
            .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));
        let default_output = host
            .default_output_device()
            .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));
        let default_sample_rate = host
            .default_input_device()
            .and_then(|d| d.default_input_config().ok())
            .map(|c| c.sample_rate())
            .or_else(|| {
                host.default_output_device()
                    .and_then(|d| d.default_output_config().ok())
                    .map(|c| c.sample_rate())
            });
        AudioDevices {
            inputs,
            outputs,
            default_input,
            default_output,
            default_sample_rate,
        }
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    pub fn stop_input(&self) {
        if let Ok(mut guard) = self.stop_tx.lock() {
            if let Some(tx) = guard.take() {
                let _ = tx.send(());
            }
        }
        self.level.store(0f32.to_bits(), Ordering::Relaxed);
    }

    /// Abre el dispositivo de entrada (por nombre o el predeterminado) y publica
    /// el pico de señal en `level()`. Devuelve cuando el stream ya está activo.
    pub fn start_input(&self, device_name: Option<String>, gain: f32) -> Result<(), String> {
        self.stop_input();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let level = Arc::clone(&self.level);
        let gain = gain.clamp(0.0, 4.0);
        *self
            .stop_tx
            .lock()
            .map_err(|_| "Estado de audio bloqueado".to_string())? = Some(stop_tx);

        thread::Builder::new()
            .name("mgh-input-meter".into())
            .spawn(move || {
                let host = cpal::default_host();
                let device = match device_name.as_deref() {
                    Some(name) => host.input_devices().ok().and_then(|mut devices| {
                        devices.find(|d| {
                            d.description()
                                .map(|desc| desc.name() == name)
                                .unwrap_or(false)
                        })
                    }),
                    None => host.default_input_device(),
                };
                let Some(device) = device else {
                    let _ = ready_tx.send(Err("No se encontró el dispositivo de entrada.".into()));
                    return;
                };
                let supported = match device.default_input_config() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!(
                            "El dispositivo no ofrece una configuración de entrada: {e}"
                        )));
                        return;
                    }
                };
                let sample_format = supported.sample_format();
                let config: cpal::StreamConfig = supported.into();
                let err_level = Arc::clone(&level);
                let err_fn = move |err| {
                    eprintln!("[audio] error en stream de entrada: {err}");
                    err_level.store(0f32.to_bits(), Ordering::Relaxed);
                };
                let stream_result: Result<cpal::Stream, cpal::BuildStreamError> =
                    match sample_format {
                        cpal::SampleFormat::F32 => {
                            let lv = Arc::clone(&level);
                            device.build_input_stream(
                                &config,
                                move |data: &[f32], _| store_peak(&lv, input_peak_f32(data) * gain),
                                err_fn,
                                None,
                            )
                        }
                        cpal::SampleFormat::I16 => {
                            let lv = Arc::clone(&level);
                            device.build_input_stream(
                                &config,
                                move |data: &[i16], _| store_peak(&lv, input_peak_i16(data) * gain),
                                err_fn,
                                None,
                            )
                        }
                        cpal::SampleFormat::U16 => {
                            let lv = Arc::clone(&level);
                            device.build_input_stream(
                                &config,
                                move |data: &[u16], _| store_peak(&lv, input_peak_u16(data) * gain),
                                err_fn,
                                None,
                            )
                        }
                        cpal::SampleFormat::I32 => {
                            let lv = Arc::clone(&level);
                            device.build_input_stream(
                                &config,
                                move |data: &[i32], _| store_peak(&lv, input_peak_i32(data) * gain),
                                err_fn,
                                None,
                            )
                        }
                        other => {
                            let _ = ready_tx
                                .send(Err(format!("Formato de muestra no soportado: {other:?}")));
                            return;
                        }
                    };
                let stream = match stream_result {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("No se pudo abrir la entrada: {e}")));
                        return;
                    }
                };
                if let Err(e) = stream.play() {
                    let _ = ready_tx.send(Err(format!("No se pudo iniciar la entrada: {e}")));
                    return;
                }
                let _ = ready_tx.send(Ok(()));
                // Mantiene vivo el stream hasta recibir la señal de stop.
                loop {
                    match stop_rx.recv_timeout(Duration::from_millis(150)) {
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                }
                drop(stream);
                level.store(0f32.to_bits(), Ordering::Relaxed);
            })
            .map_err(|e| format!("No se pudo lanzar el hilo de audio: {e}"))?;

        match ready_rx.recv_timeout(Duration::from_secs(4)) {
            Ok(result) => result,
            Err(_) => Err("El dispositivo de entrada no respondió a tiempo.".into()),
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop_input();
    }
}
