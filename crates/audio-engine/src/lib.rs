//! Motor de audio nativo (CPAL): captura la guitarra, la pasa por la cadena de
//! efectos DSP en tiempo real y la mezcla a la salida. Sin locks ni
//! asignaciones dentro de los callbacks: ring buffers SPSC (`rtrb`) y
//! parámetros en atómicos.

mod player;
mod tuner;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, StreamConfig, SupportedStreamConfig};
pub use mgh_dsp::FxNodeSpec;
use mgh_dsp::{load_ir_extra, load_nam_extra, EffectKind, ExtraData, FxChain, PreparedNode};
use player::{
    clamp_speed, load_stem_set, stem_kind_index, PlayerCommand, PlayerRuntime, StemControls,
    StemSet, StretchBank, MAX_RENDER_CHUNK,
};
use rtrb::{Consumer, Producer, RingBuffer};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
pub use tuner::TunerStatus;

pub const MAX_INPUT_CHANNELS: usize = 8;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevices {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
    pub default_sample_rate: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub running: bool,
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub sample_rate: Option<u32>,
    pub input_channels: Option<u16>,
    pub output_channels: Option<u16>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Levels {
    pub input: f32,
    pub output: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedExtra {
    pub id: String,
    pub kind: String,
    pub file_name: String,
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    pub loaded: bool,
    pub playing: bool,
    pub position_ms: f64,
    pub duration_ms: f64,
    pub sample_rate: u32,
    pub speed: f32,
    pub stems: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticCheck {
    pub id: String,
    pub status: String,
    pub title: String,
    pub detail: String,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AudioDiagnostics {
    pub host: String,
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub input_found: bool,
    pub output_found: bool,
    pub input_sample_rate: Option<u32>,
    pub output_sample_rate: Option<u32>,
    pub input_channels: Option<u16>,
    pub output_channels: Option<u16>,
    pub compatible: bool,
    pub engine_running: bool,
    pub engine_sample_rate: Option<u32>,
    pub engine_error: Option<String>,
    pub checks: Vec<DiagnosticCheck>,
}

struct InputChannelMeters {
    peaks: [AtomicU32; MAX_INPUT_CHANNELS],
}

impl InputChannelMeters {
    fn new() -> Self {
        Self {
            peaks: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }

    fn clear(&self) {
        for peak in &self.peaks {
            peak.store(0, Ordering::Relaxed);
        }
    }
}

struct NodeHandles {
    bypass: Arc<AtomicBool>,
    params: HashMap<String, Arc<AtomicU32>>,
}

#[derive(Default)]
struct FxStore {
    /// Última especificación normalizada (con valores por defecto rellenos).
    specs: Vec<FxNodeSpec>,
    handles: HashMap<String, NodeHandles>,
    /// Modelos NAM / IR cargados, indexados por id de nodo.
    extras: HashMap<String, Arc<ExtraData>>,
}

fn normalize_chain(
    specs: &[FxNodeSpec],
) -> Result<(Vec<FxNodeSpec>, HashMap<String, NodeHandles>), String> {
    let mut handles = HashMap::new();
    let mut normalized = Vec::with_capacity(specs.len());
    for spec in specs {
        let kind = EffectKind::parse(&spec.kind)
            .ok_or_else(|| format!("Efecto desconocido: {}", spec.kind))?;
        let keys = kind.param_keys();
        let defaults = kind.defaults();
        let bypass = Arc::new(AtomicBool::new(!spec.enabled));
        let mut params_map = HashMap::new();
        let mut norm_params = BTreeMap::new();
        for (i, key) in keys.iter().enumerate() {
            let value = spec
                .params
                .get(*key)
                .copied()
                .filter(|v| v.is_finite())
                .unwrap_or(defaults[i]);
            params_map.insert(
                (*key).to_string(),
                Arc::new(AtomicU32::new(value.to_bits())),
            );
            norm_params.insert((*key).to_string(), value);
        }
        handles.insert(
            spec.id.clone(),
            NodeHandles {
                bypass,
                params: params_map,
            },
        );
        normalized.push(FxNodeSpec {
            id: spec.id.clone(),
            kind: spec.kind.clone(),
            enabled: spec.enabled,
            params: norm_params,
        });
    }
    Ok((normalized, handles))
}

fn prepared_nodes(store: &FxStore) -> Vec<PreparedNode> {
    store
        .specs
        .iter()
        .filter_map(|spec| {
            let kind = EffectKind::parse(&spec.kind)?;
            let handles = store.handles.get(&spec.id)?;
            let keys = kind.param_keys();
            Some(PreparedNode {
                kind,
                bypass: Arc::clone(&handles.bypass),
                params: keys
                    .iter()
                    .filter_map(|k| handles.params.get(*k).map(Arc::clone))
                    .collect(),
                extra: store.extras.get(&spec.id).cloned(),
            })
        })
        .collect()
}

pub struct AudioEngine {
    meter_in: Arc<AtomicU32>,
    meter_out: Arc<AtomicU32>,
    gain_in: Arc<AtomicU32>,
    gain_out: Arc<AtomicU32>,
    stop_tx: Mutex<Option<Sender<()>>>,
    join: Mutex<Option<JoinHandle<()>>>,
    chain_tx: Mutex<Option<Producer<FxChain>>>,
    old_rx: Mutex<Option<Consumer<FxChain>>>,
    info: Mutex<EngineInfo>,
    store: Mutex<FxStore>,
    player_set: Mutex<Option<Arc<StemSet>>>,
    player_cmd_tx: Mutex<Option<Producer<PlayerCommand>>>,
    player_recycle_rx: Mutex<Option<Consumer<Option<Arc<StemSet>>>>>,
    stem_controls: Arc<StemControls>,
    stem_speed: Arc<AtomicU32>,
    player_pos_ms: Arc<AtomicU64>,
    player_playing: Arc<AtomicBool>,
    tuner_status: Arc<Mutex<TunerStatus>>,
    tuner_stop: Arc<AtomicBool>,
    tuner_enabled: Arc<AtomicBool>,
    tuner_join: Mutex<Option<JoinHandle<()>>>,
    /// Indica si el motor actual ya tiene un StretchBank instalado.
    stretch_prepared: Arc<AtomicBool>,
    test_tone: Arc<AtomicBool>,
    input_channel: Arc<AtomicU32>,
    input_channel_meters: Arc<InputChannelMeters>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn device_name(device: &Device) -> Option<String> {
    device.description().ok().map(|d| d.name().to_string())
}

fn find_device(host: &cpal::Host, name: Option<&str>, input: bool) -> Option<Device> {
    let default = if input {
        host.default_input_device()
    } else {
        host.default_output_device()
    };
    let Some(wanted) = name.filter(|n| !n.trim().is_empty()) else {
        return default;
    };
    if default.as_ref().and_then(device_name).as_deref() == Some(wanted) {
        return default;
    }
    let devices = if input {
        host.input_devices().ok()
    } else {
        host.output_devices().ok()
    };
    if let Some(found) =
        devices.and_then(|mut list| list.find(|d| device_name(d).as_deref() == Some(wanted)))
    {
        return Some(found);
    }
    // Algunos hosts (ALSA/PipeWire) exponen el predeterminado con un nombre que
    // no aparece en la enumeración de dispositivos concretos.
    if wanted.to_lowercase().contains("default") {
        return default;
    }
    None
}

trait InSample: Copy + Send + 'static {
    fn to_f32(self) -> f32;
}
impl InSample for f32 {
    fn to_f32(self) -> f32 {
        self
    }
}
impl InSample for i16 {
    fn to_f32(self) -> f32 {
        self as f32 / 32768.0
    }
}
impl InSample for u16 {
    fn to_f32(self) -> f32 {
        (self as f32 - 32768.0) / 32768.0
    }
}
impl InSample for i32 {
    fn to_f32(self) -> f32 {
        self as f32 / 2147483648.0
    }
}

trait OutSample: Copy + Send + 'static {
    fn from_f32(v: f32) -> Self;
}
impl OutSample for f32 {
    fn from_f32(v: f32) -> Self {
        v
    }
}
impl OutSample for i16 {
    fn from_f32(v: f32) -> Self {
        (v.clamp(-1.0, 1.0) * 32767.0) as i16
    }
}
impl OutSample for u16 {
    fn from_f32(v: f32) -> Self {
        ((v.clamp(-1.0, 1.0) * 32767.0) + 32768.0) as u16
    }
}
impl OutSample for i32 {
    fn from_f32(v: f32) -> Self {
        (v.clamp(-1.0, 1.0) * 2147483647.0) as i32
    }
}

fn build_input_stream<T: InSample + cpal::SizedSample>(
    device: &Device,
    config: &StreamConfig,
    mut producer: Producer<f32>,
    meter: Arc<AtomicU32>,
    gain: Arc<AtomicU32>,
    mut tuner_tx: Producer<f32>,
    tuner_enabled: Arc<AtomicBool>,
    input_channel: Arc<AtomicU32>,
    channel_meters: Arc<InputChannelMeters>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = config.channels.max(1) as usize;
    let err_meter = Arc::clone(&meter);
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let g = f32::from_bits(gain.load(Ordering::Relaxed));
            let tuner_on = tuner_enabled.load(Ordering::Relaxed);
            let selected = input_channel.load(Ordering::Relaxed) as usize;
            let mut peaks = [0f32; MAX_INPUT_CHANNELS];
            let mut peak = 0f32;
            for frame in data.chunks(channels) {
                for (c, sample) in frame.iter().enumerate().take(MAX_INPUT_CHANNELS) {
                    peaks[c] = peaks[c].max(sample.to_f32().abs());
                }
                let raw = if selected < frame.len() {
                    frame[selected].to_f32()
                } else {
                    frame[0].to_f32()
                };
                if tuner_on {
                    let _ = tuner_tx.push(raw.clamp(-4.0, 4.0));
                }
                let sample = raw * g;
                peak = peak.max(sample.abs());
                let _ = producer.push(sample.clamp(-4.0, 4.0));
            }
            for (i, p) in peaks.iter().enumerate() {
                channel_meters.peaks[i].store(p.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
            }
            meter.store(peak.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        },
        move |_err| {
            err_meter.store(0f32.to_bits(), Ordering::Relaxed);
        },
        None,
    )
}

struct OutputPlayer {
    runtime: PlayerRuntime,
    cmd_rx: Consumer<PlayerCommand>,
    recycle_tx: Producer<Option<Arc<StemSet>>>,
    controls: Arc<StemControls>,
    playing: Arc<AtomicBool>,
    pos_ms: Arc<AtomicU64>,
    mix_buf: Vec<f32>,
    guitar_buf: Vec<f32>,
}

fn build_output_stream<T: OutSample + cpal::SizedSample>(
    device: &Device,
    config: &StreamConfig,
    mut consumer: Consumer<f32>,
    mut chain: FxChain,
    mut chain_rx: Consumer<FxChain>,
    mut old_tx: Producer<FxChain>,
    mut player: OutputPlayer,
    meter: Arc<AtomicU32>,
    gain: Arc<AtomicU32>,
    test_tone: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = config.channels.max(1) as usize;
    let err_meter = Arc::clone(&meter);
    let out_sr = config.sample_rate.max(1) as f32;
    let mut tone_phase = 0.0f32;
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            // Intercambio de cadena y comandos del reproductor sin locks.
            while let Ok(new_chain) = chain_rx.pop() {
                let old = std::mem::replace(&mut chain, new_chain);
                if let Err(err) = old_tx.push(old) {
                    drop(err);
                }
            }
            while let Ok(cmd) = player.cmd_rx.pop() {
                player.runtime.handle_command(cmd, &mut player.recycle_tx);
            }
            let g = f32::from_bits(gain.load(Ordering::Relaxed));
            let tone_on = test_tone.load(Ordering::Relaxed);
            let mut peak = 0f32;
            let total_frames = data.len() / channels;
            let mut frame_index = 0usize;
            while frame_index < total_frames {
                let chunk = (total_frames - frame_index).min(MAX_RENDER_CHUNK);
                for i in 0..chunk {
                    player.guitar_buf[i] = consumer.pop().unwrap_or(0.0);
                }
                chain.process_block(&mut player.guitar_buf[..chunk]);
                player.runtime.render_block(
                    &player.controls,
                    chunk,
                    &mut player.mix_buf[..chunk * 2],
                );
                for i in 0..chunk {
                    let processed = player.guitar_buf[i];
                    let song_l = player.mix_buf[i * 2];
                    let song_r = player.mix_buf[i * 2 + 1];
                    let mut left = (processed + song_l) * g;
                    let mut right = (processed + song_r) * g;
                    if tone_on {
                        // Tono de prueba para diagnóstico de salida (independiente del master gain).
                        let tone = (tone_phase * std::f32::consts::TAU).sin() * 0.12;
                        tone_phase += 440.0 / out_sr;
                        if tone_phase >= 1.0 {
                            tone_phase -= 1.0;
                        }
                        left += tone;
                        right += tone;
                    }
                    let left = left.clamp(-1.0, 1.0);
                    let right = right.clamp(-1.0, 1.0);
                    peak = peak.max(left.abs()).max(right.abs());
                    let offset = (frame_index + i) * channels;
                    match channels {
                        1 => {
                            data[offset] = T::from_f32((left + right) * 0.5);
                        }
                        _ => {
                            data[offset] = T::from_f32(left);
                            data[offset + 1] = T::from_f32(right);
                            for sample in data[offset + 2..offset + channels].iter_mut() {
                                *sample = T::from_f32(0.0);
                            }
                        }
                    }
                }
                frame_index += chunk;
            }
            player
                .playing
                .store(player.runtime.is_playing(), Ordering::Relaxed);
            player
                .pos_ms
                .store(player.runtime.position_ms().to_bits(), Ordering::Relaxed);
            meter.store(peak.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        },
        move |_err| {
            err_meter.store(0f32.to_bits(), Ordering::Relaxed);
        },
        None,
    )
}

fn choose_output_config(
    device: &Device,
    target_rate: u32,
) -> Result<SupportedStreamConfig, String> {
    let label = device_name(device).unwrap_or_else(|| "salida".to_string());
    if let Ok(default) = device.default_output_config() {
        if default.sample_rate() == target_rate {
            return Ok(default);
        }
    }
    let mut saw_any = false;
    if let Ok(ranges) = device.supported_output_configs() {
        for range in ranges {
            saw_any = true;
            if range.min_sample_rate() <= target_rate && range.max_sample_rate() >= target_rate {
                return Ok(range.with_sample_rate(target_rate));
            }
        }
    }
    if !saw_any {
        Err(format!(
            "La salida «{label}» no tiene configuraciones de audio disponibles. Elige otro dispositivo de salida (idealmente la misma interfaz que la entrada)."
        ))
    } else {
        Err(format!(
            "La salida «{label}» no admite {target_rate} Hz (la entrada usa esa frecuencia). Elige una salida compatible o una entrada que comparta frecuencia."
        ))
    }
}

fn usable_device_name(device: &Device, input: bool) -> Option<String> {
    let desc = device.description().ok()?;
    if matches!(
        desc.driver(),
        Some("null" | "usbstream" | "oss" | "pipewire" | "pulse" | "jack" | "default")
    ) {
        return None;
    }
    let name = desc.name().to_string();
    if name.trim().is_empty() {
        return None;
    }
    if input {
        device.default_input_config().ok()?;
    } else {
        device.default_output_config().ok()?;
    }
    Some(name)
}

fn suggest_usable_device(host: &cpal::Host, wanted: &str, input: bool) -> Option<String> {
    let wanted_lower = wanted.to_lowercase();
    let base = wanted_lower
        .split(',')
        .next()
        .unwrap_or(&wanted_lower)
        .trim()
        .to_string();
    let devices: Vec<Device> = if input {
        host.input_devices().ok()?.collect()
    } else {
        host.output_devices().ok()?.collect()
    };
    for device in devices {
        if let Some(name) = usable_device_name(&device, input) {
            let lower = name.to_lowercase();
            if lower == wanted_lower
                || lower == base
                || lower.starts_with(&wanted_lower)
                || lower.starts_with(&base)
            {
                return Some(name);
            }
        }
    }
    None
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            meter_in: Arc::new(AtomicU32::new(0)),
            meter_out: Arc::new(AtomicU32::new(0)),
            gain_in: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            gain_out: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            stop_tx: Mutex::new(None),
            join: Mutex::new(None),
            chain_tx: Mutex::new(None),
            old_rx: Mutex::new(None),
            info: Mutex::new(EngineInfo::default()),
            store: Mutex::new(FxStore::default()),
            player_set: Mutex::new(None),
            player_cmd_tx: Mutex::new(None),
            player_recycle_rx: Mutex::new(None),
            stem_controls: Arc::new(StemControls::default()),
            stem_speed: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            player_pos_ms: Arc::new(AtomicU64::new(0f64.to_bits())),
            player_playing: Arc::new(AtomicBool::new(false)),
            tuner_status: Arc::new(Mutex::new(TunerStatus::default())),
            tuner_stop: Arc::new(AtomicBool::new(false)),
            tuner_enabled: Arc::new(AtomicBool::new(false)),
            tuner_join: Mutex::new(None),
            stretch_prepared: Arc::new(AtomicBool::new(false)),
            test_tone: Arc::new(AtomicBool::new(false)),
            input_channel: Arc::new(AtomicU32::new(0)),
            input_channel_meters: Arc::new(InputChannelMeters::new()),
        }
    }

    pub fn list_devices(&self) -> AudioDevices {
        let host = cpal::default_host();
        // CPAL/ALSA expone muchos alias PCM con el mismo nombre (surround, iec958,
        // usbstream…) y algunos sin captura/reproducción utilizable. Nos quedamos
        // solo con dispositivos con configuración válida y deduplicados por nombre.
        let mut inputs = Vec::new();
        let mut seen_in = HashSet::new();
        if let Ok(devices) = host.input_devices() {
            for device in devices {
                if let Some(name) = usable_device_name(&device, true) {
                    if seen_in.insert(name.clone()) {
                        inputs.push(name);
                    }
                }
            }
        }
        let mut outputs = Vec::new();
        let mut seen_out = HashSet::new();
        if let Ok(devices) = host.output_devices() {
            for device in devices {
                if let Some(name) = usable_device_name(&device, false) {
                    if seen_out.insert(name.clone()) {
                        outputs.push(name);
                    }
                }
            }
        }
        let default_input_device = host.default_input_device();
        let default_input = default_input_device.as_ref().and_then(device_name);
        if let Some(name) = &default_input {
            if seen_in.insert(name.clone()) {
                inputs.insert(0, name.clone());
            }
        }
        let default_output_device = host.default_output_device();
        let default_output = default_output_device.as_ref().and_then(device_name);
        if let Some(name) = &default_output {
            if seen_out.insert(name.clone()) {
                outputs.insert(0, name.clone());
            }
        }
        let default_sample_rate = default_input_device
            .and_then(|d| d.default_input_config().ok())
            .map(|c| c.sample_rate())
            .or_else(|| {
                default_output_device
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

    pub fn info(&self) -> EngineInfo {
        self.info.lock().map(|i| i.clone()).unwrap_or_default()
    }

    pub fn levels(&self) -> Levels {
        Levels {
            input: f32::from_bits(self.meter_in.load(Ordering::Relaxed)),
            output: f32::from_bits(self.meter_out.load(Ordering::Relaxed)),
        }
    }

    /// Selecciona qué canal de la entrada se envía al motor (0 = Canal 1).
    pub fn set_input_channel(&self, channel: u32) {
        self.input_channel.store(
            channel.min((MAX_INPUT_CHANNELS - 1) as u32),
            Ordering::Relaxed,
        );
    }

    pub fn input_channel(&self) -> u32 {
        self.input_channel.load(Ordering::Relaxed)
    }

    /// Picos recientes por canal de entrada (para diagnóstico y selector de canal).
    pub fn input_channel_levels(&self) -> Vec<f32> {
        (0..MAX_INPUT_CHANNELS)
            .map(|i| f32::from_bits(self.input_channel_meters.peaks[i].load(Ordering::Relaxed)))
            .collect()
    }

    pub fn tuner_status(&self) -> TunerStatus {
        self.tuner_status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    /// Activa o pausa el afinador. Desactivado no se copian muestras al anillo
    /// del afinador ni se ejecuta YIN, ahorrando CPU cuando no se ve Guitarra.
    /// Tono de prueba a 440 Hz en la salida (solo para diagnóstico).
    pub fn set_test_tone(&self, enabled: bool) {
        self.test_tone.store(enabled, Ordering::Relaxed);
    }

    /// Diagnóstico de conexión de audio sin bloquear el motor actual.
    pub fn diagnose(&self, input: Option<&str>, output: Option<&str>) -> AudioDiagnostics {
        let host = cpal::default_host();
        let devices = self.list_devices();
        let wanted_in = input.filter(|s| !s.trim().is_empty());
        let wanted_out = output.filter(|s| !s.trim().is_empty());
        let in_label = wanted_in
            .map(str::to_string)
            .or_else(|| devices.default_input.clone());
        let out_label = wanted_out
            .map(str::to_string)
            .or_else(|| devices.default_output.clone());
        let mut checks = Vec::new();
        let mut input_found = false;
        let mut output_found = false;
        let mut input_rate = None;
        let mut output_rate = None;
        let mut input_channels = None;
        let mut output_channels = None;

        let in_device = find_device(&host, wanted_in, true);
        let mut input_cfg = None;
        match &in_device {
            None => checks.push(DiagnosticCheck {
                id: "input".into(),
                status: "error".into(),
                title: "Entrada no encontrada".into(),
                detail: format!(
                    "No se encontró el dispositivo de entrada seleccionado ({}).",
                    in_label.as_deref().unwrap_or("ninguno")
                ),
                hint: Some(
                    "Conecta tu interfaz, pulsa Actualizar y elige una entrada de la lista.".into(),
                ),
            }),
            Some(device) => {
                input_found = true;
                let label = in_label.clone().unwrap_or_else(|| "entrada".into());
                match device.default_input_config() {
                    Ok(cfg) => {
                        let cfg_rate = cfg.sample_rate();
                        let cfg_channels = cfg.channels();
                        let cfg_format = cfg.sample_format();
                        input_rate = Some(cfg_rate);
                        input_channels = Some(cfg_channels);
                        input_cfg = Some(cfg);
                        let is_default = label.to_lowercase().contains("default audio device");
                        checks.push(DiagnosticCheck {
                            id: "input".into(),
                            status: if is_default { "warn".into() } else { "ok".into() },
                            title: if is_default {
                                "Entrada predeterminada del sistema".into()
                            } else {
                                "Entrada disponible".into()
                            },
                            detail: format!(
                                "{} · {} Hz · {} canal(es) · {:?}",
                                label, cfg_rate, cfg_channels, cfg_format
                            ),
                            hint: if is_default {
                                Some("Si usas una interfaz USB (p. ej. Scarlett), selecciónala explícitamente en Entrada para no capturar el micrófono del equipo.".into())
                            } else {
                                None
                            },
                        });
                    }
                    Err(err) => {
                        let suggestion = suggest_usable_device(&host, &label, true);
                        checks.push(DiagnosticCheck {
                            id: "input".into(),
                            status: "error".into(),
                            title: "La entrada no se puede abrir".into(),
                            detail: format!("{}: {err}", label),
                            hint: Some(match suggestion {
                                Some(s) => format!("Selecciona «{s}» en Entrada (puede ser la misma interfaz con otro nombre ALSA)."),
                                None => "Comprueba que la interfaz esté conectada, desbloqueada y no esté siendo usada en exclusiva por otra app.".into(),
                            }),
                        });
                    }
                }
            }
        }

        let out_device = find_device(&host, wanted_out, false);
        match &out_device {
            None => checks.push(DiagnosticCheck {
                id: "output".into(),
                status: "error".into(),
                title: "Salida no encontrada".into(),
                detail: format!(
                    "No se encontró el dispositivo de salida seleccionado ({}).",
                    out_label.as_deref().unwrap_or("ninguno")
                ),
                hint: Some(
                    "Conecta tus auriculares/salida o elige otra salida de la lista.".into(),
                ),
            }),
            Some(device) => {
                output_found = true;
                let label = out_label.clone().unwrap_or_else(|| "salida".into());
                match device.default_output_config() {
                    Ok(cfg) => {
                        output_rate = Some(cfg.sample_rate());
                        output_channels = Some(cfg.channels());
                        checks.push(DiagnosticCheck {
                            id: "output".into(),
                            status: "ok".into(),
                            title: "Salida disponible".into(),
                            detail: format!(
                                "{} · {} Hz · {} canal(es) · {:?}",
                                label,
                                cfg.sample_rate(),
                                cfg.channels(),
                                cfg.sample_format()
                            ),
                            hint: None,
                        });
                    }
                    Err(err) => {
                        let suggestion = suggest_usable_device(&host, &label, false);
                        checks.push(DiagnosticCheck {
                            id: "output".into(),
                            status: "error".into(),
                            title: "La salida no se puede abrir".into(),
                            detail: format!("{}: {err}", label),
                            hint: Some(match suggestion {
                                Some(s) => format!("Selecciona «{s}» en Salida."),
                                None => "Elige otra salida disponible en el selector.".into(),
                            }),
                        });
                    }
                }
            }
        }

        let mut compatible = false;
        if let (Some(cfg), Some(out_dev)) = (input_cfg, out_device.as_ref()) {
            match choose_output_config(out_dev, cfg.sample_rate()) {
                Ok(out_cfg) => {
                    compatible = true;
                    checks.push(DiagnosticCheck {
                        id: "rate".into(),
                        status: "ok".into(),
                        title: "Frecuencias compatibles".into(),
                        detail: format!(
                            "Entrada y salida pueden usar {} Hz (salida: {} canal(es)).",
                            cfg.sample_rate(),
                            out_cfg.channels()
                        ),
                        hint: None,
                    });
                }
                Err(err) => checks.push(DiagnosticCheck {
                    id: "rate".into(),
                    status: "error".into(),
                    title: "Frecuencias incompatibles".into(),
                    detail: err,
                    hint: Some("Elige la misma interfaz para entrada y salida o revisa la frecuencia en PipeWire/ALSA (48 kHz recomendado).".into()),
                }),
            }
        }

        let info = self.info();
        if info.running {
            checks.push(DiagnosticCheck {
                id: "engine".into(),
                status: "ok".into(),
                title: "Motor de audio activo".into(),
                detail: format!(
                    "{} · {} Hz · entrada {} can · salida {} can",
                    info.output_device
                        .clone()
                        .unwrap_or_else(|| "salida".into()),
                    info.sample_rate.unwrap_or(0),
                    info.input_channels.unwrap_or(0),
                    info.output_channels.unwrap_or(0)
                ),
                hint: None,
            });
        } else if let Some(err) = info.error.clone() {
            checks.push(DiagnosticCheck {
                id: "engine".into(),
                status: "error".into(),
                title: "El último intento de iniciar el motor falló".into(),
                detail: err,
                hint: Some("Corrige el dispositivo/frecuencia indicado arriba y pulsa de nuevo Iniciar audio.".into()),
            });
        } else {
            checks.push(DiagnosticCheck {
                id: "engine".into(),
                status: "info".into(),
                title: "Motor detenido".into(),
                detail: "Pulsa Iniciar audio para abrir entrada y salida.".into(),
                hint: None,
            });
        }

        AudioDiagnostics {
            host: format!("{:?}", host.id()),
            input_device: wanted_in.map(str::to_string),
            output_device: wanted_out.map(str::to_string),
            input_found,
            output_found,
            input_sample_rate: input_rate,
            output_sample_rate: output_rate,
            input_channels,
            output_channels,
            compatible,
            engine_running: info.running,
            engine_sample_rate: info.sample_rate,
            engine_error: info.error,
            checks,
        }
    }

    pub fn set_tuner_enabled(&self, enabled: bool) {
        self.tuner_enabled.store(enabled, Ordering::SeqCst);
        if !enabled {
            if let Ok(mut status) = self.tuner_status.lock() {
                *status = TunerStatus::default();
            }
        }
    }

    pub fn set_gains(&self, input_gain: f32, master_gain: f32) {
        let ig = if input_gain.is_finite() {
            input_gain.clamp(0.0, 4.0)
        } else {
            1.0
        };
        let og = if master_gain.is_finite() {
            master_gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.gain_in.store(ig.to_bits(), Ordering::Relaxed);
        self.gain_out.store(og.to_bits(), Ordering::Relaxed);
    }

    fn drain_player_recycle(&self) {
        if let Ok(mut guard) = self.player_recycle_rx.lock() {
            if let Some(rx) = guard.as_mut() {
                while rx.pop().is_ok() {}
            }
        }
    }

    fn send_player_command(&self, cmd: PlayerCommand) {
        self.drain_player_recycle();
        if let Ok(mut guard) = self.player_cmd_tx.lock() {
            if let Some(tx) = guard.as_mut() {
                if let Err(err) = tx.push(cmd) {
                    eprintln!("[audio] no se pudo enviar el comando del reproductor: {err:?}");
                }
            }
        }
    }

    pub fn load_stems(&self, files: &[(String, PathBuf)]) -> Result<PlayerInfo, String> {
        let set = load_stem_set(files)?;
        let set = Some(set);
        if let Ok(mut guard) = self.player_set.lock() {
            *guard = set.clone();
        }
        self.player_playing.store(false, Ordering::Relaxed);
        self.player_pos_ms.store(0f64.to_bits(), Ordering::Relaxed);
        self.send_player_command(PlayerCommand::SetStems(set));
        self.drain_player_recycle();
        Ok(self.player_info())
    }

    pub fn clear_stems(&self) {
        let old = self
            .player_set
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        self.player_playing.store(false, Ordering::Relaxed);
        self.player_pos_ms.store(0f64.to_bits(), Ordering::Relaxed);
        self.send_player_command(PlayerCommand::SetStems(None));
        self.drain_player_recycle();
        if let Some(old) = old {
            // Espera brevemente a que el callback libere su Arc para que los
            // WAV mmap puedan borrarse de inmediato (relevante en Windows).
            let deadline = Instant::now() + Duration::from_millis(100);
            while Arc::strong_count(&old) > 1 && Instant::now() < deadline {
                self.drain_player_recycle();
                thread::sleep(Duration::from_millis(2));
            }
        }
        self.drain_player_recycle();
    }

    pub fn player_info(&self) -> PlayerInfo {
        self.drain_player_recycle();
        let (loaded, stems, duration_ms, sample_rate) = match self.player_set.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(set) => (
                    true,
                    set.stems.iter().map(|s| s.kind.clone()).collect::<Vec<_>>(),
                    set.duration_ms,
                    set.sample_rate,
                ),
                None => (false, Vec::new(), 0.0, 0),
            },
            Err(_) => (false, Vec::new(), 0.0, 0),
        };
        let running = self.info.lock().map(|i| i.running).unwrap_or(false);
        PlayerInfo {
            loaded,
            playing: running && self.player_playing.load(Ordering::Relaxed),
            position_ms: f64::from_bits(self.player_pos_ms.load(Ordering::Relaxed)),
            duration_ms,
            sample_rate,
            speed: f32::from_bits(self.stem_speed.load(Ordering::Relaxed)),
            stems,
        }
    }

    fn require_player_running(&self) -> Result<(), String> {
        let loaded = self.player_set.lock().map(|g| g.is_some()).unwrap_or(false);
        if !loaded {
            return Err("No hay stems cargados. Separa una canción primero.".into());
        }
        let running = self.info.lock().map(|i| i.running).unwrap_or(false);
        if !running {
            return Err(
                "El motor de audio está detenido. Inicia el audio antes de reproducir.".into(),
            );
        }
        Ok(())
    }

    pub fn play_stems(&self) -> Result<(), String> {
        self.require_player_running()?;
        self.send_player_command(PlayerCommand::Play);
        Ok(())
    }

    pub fn pause_stems(&self) {
        self.send_player_command(PlayerCommand::Pause);
    }

    pub fn stop_stems(&self) {
        self.send_player_command(PlayerCommand::Stop);
    }

    pub fn seek_stems(&self, ms: f64) {
        if ms.is_finite() {
            self.send_player_command(PlayerCommand::Seek(ms.max(0.0)));
        }
    }

    pub fn reset_stem_mix(&self) {
        for slot in 0..player::STEM_KINDS.len() {
            self.stem_controls.set_gain(slot, 1.0);
            self.stem_controls.set_muted(slot, false);
            self.stem_controls.set_solo(slot, false);
        }
    }

    pub fn set_stem_gain(&self, kind: &str, gain: f32) -> Result<(), String> {
        let slot = stem_kind_index(kind).ok_or_else(|| format!("Stem desconocido: {kind}"))?;
        self.stem_controls.set_gain(slot, gain);
        Ok(())
    }

    pub fn set_stem_mute(&self, kind: &str, muted: bool) -> Result<(), String> {
        let slot = stem_kind_index(kind).ok_or_else(|| format!("Stem desconocido: {kind}"))?;
        self.stem_controls.set_muted(slot, muted);
        Ok(())
    }

    pub fn set_stem_solo(&self, kind: &str, solo: bool) -> Result<(), String> {
        let slot = stem_kind_index(kind).ok_or_else(|| format!("Stem desconocido: {kind}"))?;
        self.stem_controls.set_solo(slot, solo);
        Ok(())
    }

    /// Cambia la velocidad de reproducción de los stems sin alterar el tono
    /// (Signalsmith Stretch), entre 0.5× y 1.5×.
    pub fn set_stem_speed(&self, speed: f32) -> Result<(), String> {
        if !speed.is_finite() {
            return Err("Velocidad inválida.".into());
        }
        let clamped = speed.clamp(0.5, 1.5);
        self.stem_speed.store(clamped.to_bits(), Ordering::Relaxed);
        self.ensure_stretch_for_speed(clamped);
        Ok(())
    }

    /// Preconstruye el banco de Signalsmith Stretch en el hilo de control la
    /// primera vez que se pide velocidad ≠ 1×, para no asignar en el callback.
    fn ensure_stretch_for_speed(&self, speed: f32) {
        if (clamp_speed(speed) - 1.0).abs() < 1e-4 {
            return;
        }
        let (running, sample_rate) = match self.info.lock() {
            Ok(info) => (info.running, info.sample_rate.unwrap_or(44100)),
            Err(_) => return,
        };
        if !running || self.stretch_prepared.swap(true, Ordering::SeqCst) {
            return;
        }
        let bank = StretchBank::new(sample_rate);
        self.send_player_command(PlayerCommand::SetStretch(Some(Box::new(bank))));
    }

    pub fn stop_processing(&self) {
        if let Ok(mut guard) = self.stop_tx.lock() {
            if let Some(tx) = guard.take() {
                let _ = tx.send(());
            }
        }
        if let Ok(mut guard) = self.join.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
        if let Ok(mut guard) = self.chain_tx.lock() {
            guard.take();
        }
        if let Ok(mut guard) = self.old_rx.lock() {
            guard.take();
        }
        if let Ok(mut guard) = self.player_cmd_tx.lock() {
            guard.take();
        }
        if let Ok(mut guard) = self.player_recycle_rx.lock() {
            guard.take();
        }
        self.player_playing.store(false, Ordering::Relaxed);
        self.player_pos_ms.store(0f64.to_bits(), Ordering::Relaxed);
        self.tuner_stop.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.tuner_join.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
        if let Ok(mut status) = self.tuner_status.lock() {
            *status = TunerStatus::default();
        }
        self.meter_in.store(0f32.to_bits(), Ordering::Relaxed);
        self.meter_out.store(0f32.to_bits(), Ordering::Relaxed);
        self.input_channel_meters.clear();
        self.test_tone.store(false, Ordering::Relaxed);
        if let Ok(mut info) = self.info.lock() {
            info.running = false;
        }
    }

    fn push_chain_to_engine(&self, prepared: Vec<PreparedNode>) {
        let sr = self
            .info
            .lock()
            .ok()
            .and_then(|i| i.sample_rate)
            .unwrap_or(48000) as f32;
        let chain = FxChain::new(prepared, sr);
        let Ok(mut tx_guard) = self.chain_tx.lock() else {
            return;
        };
        let Some(tx) = tx_guard.as_mut() else { return };
        if let Ok(mut old_rx_guard) = self.old_rx.lock() {
            if let Some(rx) = old_rx_guard.as_mut() {
                while rx.pop().is_ok() {}
            }
        }
        if let Err(err) = tx.push(chain) {
            eprintln!("[audio] no se pudo enviar la cadena de efectos: {err:?}");
        }
    }

    /// Ids de los nodos presentes ahora mismo en la cadena activa.
    pub fn active_fx_node_ids(&self) -> Vec<String> {
        self.store
            .lock()
            .map(|store| store.specs.iter().map(|s| s.id.clone()).collect())
            .unwrap_or_default()
    }

    pub fn set_fx_chain(&self, specs: &[FxNodeSpec]) -> Result<(), String> {
        let (normalized, handles) = normalize_chain(specs)?;
        let prepared = {
            let mut store = self
                .store
                .lock()
                .map_err(|_| "Estado de efectos bloqueado".to_string())?;
            store.specs = normalized;
            store.handles = handles;
            let active: std::collections::HashSet<String> =
                store.specs.iter().map(|s| s.id.clone()).collect();
            store.extras.retain(|id, _| active.contains(id));
            prepared_nodes(&store)
        };
        self.push_chain_to_engine(prepared);
        Ok(())
    }

    /// Carga un modelo NAM en el store de extras sin reconstruir aún la cadena.
    /// Útil para la carga perezosa: el llamador aplica luego `set_fx_chain` una vez.
    pub fn preload_nam_model(
        &self,
        node_id: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<LoadedExtra, String> {
        let extra = load_nam_extra(bytes, file_name)?;
        self.insert_extra(node_id, extra)
    }

    pub fn preload_ir_model(
        &self,
        node_id: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<LoadedExtra, String> {
        let extra = load_ir_extra(bytes, file_name)?;
        self.insert_extra(node_id, extra)
    }

    pub fn load_nam_model(
        &self,
        node_id: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<LoadedExtra, String> {
        let info = self.preload_nam_model(node_id, file_name, bytes)?;
        self.refresh_fx_chain()?;
        Ok(info)
    }

    pub fn load_ir_model(
        &self,
        node_id: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<LoadedExtra, String> {
        let info = self.preload_ir_model(node_id, file_name, bytes)?;
        self.refresh_fx_chain()?;
        Ok(info)
    }

    fn insert_extra(&self, node_id: &str, extra: Arc<ExtraData>) -> Result<LoadedExtra, String> {
        let info = LoadedExtra {
            id: node_id.to_string(),
            kind: extra.kind_str().to_string(),
            file_name: extra.file_name().to_string(),
            name: extra.name().to_string(),
            detail: extra.detail().to_string(),
        };
        let mut store = self
            .store
            .lock()
            .map_err(|_| "Estado de efectos bloqueado".to_string())?;
        store.extras.insert(node_id.to_string(), extra);
        Ok(info)
    }

    fn refresh_fx_chain(&self) -> Result<(), String> {
        let prepared = {
            let store = self
                .store
                .lock()
                .map_err(|_| "Estado de efectos bloqueado".to_string())?;
            prepared_nodes(&store)
        };
        self.push_chain_to_engine(prepared);
        Ok(())
    }

    pub fn clear_fx_extra(&self, node_id: &str) -> Result<(), String> {
        let prepared = {
            let mut store = self
                .store
                .lock()
                .map_err(|_| "Estado de efectos bloqueado".to_string())?;
            store.extras.remove(node_id);
            prepared_nodes(&store)
        };
        self.push_chain_to_engine(prepared);
        Ok(())
    }

    pub fn fx_extra_info(&self, node_id: &str) -> Option<LoadedExtra> {
        let store = self.store.lock().ok()?;
        store.extras.get(node_id).map(|extra| LoadedExtra {
            id: node_id.to_string(),
            kind: extra.kind_str().to_string(),
            file_name: extra.file_name().to_string(),
            name: extra.name().to_string(),
            detail: extra.detail().to_string(),
        })
    }

    pub fn set_fx_param(&self, id: &str, key: &str, value: f32) -> Result<(), String> {
        if !value.is_finite() {
            return Err("Valor de parámetro inválido".into());
        }
        let mut store = self
            .store
            .lock()
            .map_err(|_| "Estado de efectos bloqueado".to_string())?;
        let Some(handles) = store.handles.get(id) else {
            return Err("Pedal no encontrado".into());
        };
        let Some(param) = handles.params.get(key) else {
            return Err(format!("Parámetro desconocido: {key}"));
        };
        param.store(value.to_bits(), Ordering::Relaxed);
        if let Some(spec) = store.specs.iter_mut().find(|s| s.id == id) {
            spec.params.insert(key.to_string(), value);
        }
        Ok(())
    }

    pub fn set_fx_bypass(&self, id: &str, enabled: bool) -> Result<(), String> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| "Estado de efectos bloqueado".to_string())?;
        let Some(handles) = store.handles.get(id) else {
            return Err("Pedal no encontrado".into());
        };
        handles.bypass.store(!enabled, Ordering::Relaxed);
        if let Some(spec) = store.specs.iter_mut().find(|s| s.id == id) {
            spec.enabled = enabled;
        }
        Ok(())
    }

    pub fn start_processing(
        &self,
        input: Option<String>,
        output: Option<String>,
        input_gain: Option<f32>,
        master_gain: Option<f32>,
    ) -> Result<EngineInfo, String> {
        self.stop_processing();
        self.test_tone.store(false, Ordering::Relaxed);
        self.set_gains(input_gain.unwrap_or(1.0), master_gain.unwrap_or(1.0));

        // Prepara la cadena actual con los atómicos ya compartidos.
        let prepared: Vec<PreparedNode> = {
            let store = self
                .store
                .lock()
                .map_err(|_| "Estado de efectos bloqueado".to_string())?;
            prepared_nodes(&store)
        };

        self.stretch_prepared.store(false, Ordering::SeqCst);
        let stretch_prepared = Arc::clone(&self.stretch_prepared);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<EngineInfo, String>>(1);
        let (chain_tx, chain_rx) = RingBuffer::<FxChain>::new(8);
        let (old_tx, old_rx) = RingBuffer::<FxChain>::new(8);
        let (player_cmd_tx, player_cmd_rx) = RingBuffer::<PlayerCommand>::new(16);
        let (player_recycle_tx, player_recycle_rx) = RingBuffer::<Option<Arc<StemSet>>>::new(8);
        let (tuner_tx, tuner_rx) = RingBuffer::<f32>::new(16384);
        let tuner_sr = Arc::new(AtomicU32::new(0));
        let tuner_sr_engine = Arc::clone(&tuner_sr);
        self.tuner_stop.store(false, Ordering::SeqCst);
        if let Ok(mut status) = self.tuner_status.lock() {
            *status = TunerStatus::default();
        }
        let initial_stems = self.player_set.lock().ok().and_then(|g| g.clone());
        let stem_controls = Arc::clone(&self.stem_controls);
        let tuner_enabled_for_stream = Arc::clone(&self.tuner_enabled);
        let stem_speed = Arc::clone(&self.stem_speed);
        let player_playing = Arc::clone(&self.player_playing);
        let player_pos_ms = Arc::clone(&self.player_pos_ms);

        let meter_in = Arc::clone(&self.meter_in);
        let meter_out = Arc::clone(&self.meter_out);
        let test_tone_for_stream = Arc::clone(&self.test_tone);
        let input_channel_for_stream = Arc::clone(&self.input_channel);
        let input_channel_meters_for_stream = Arc::clone(&self.input_channel_meters);
        let gain_in = Arc::clone(&self.gain_in);
        let gain_out = Arc::clone(&self.gain_out);

        // Devolvemos el extremo de control de la cola de cadenas al hilo principal
        // mediante el canal `ready` extendido: usamos un hilo que primero construye
        // todo y luego reporta; los extremos tx/old_rx ya quedan accesibles aquí.
        let mut chain_tx_holder = Some(chain_tx);
        let mut old_rx_holder = Some(old_rx);
        let mut player_cmd_tx_holder = Some(player_cmd_tx);
        let mut player_recycle_rx_holder = Some(player_recycle_rx);

        let handle = thread::Builder::new()
            .name("mgh-audio-engine".into())
            .spawn(move || {
                let result = (|| -> Result<(EngineInfo, cpal::Stream, cpal::Stream), String> {
                    let host = cpal::default_host();
                    let in_device = find_device(&host, input.as_deref(), true)
                        .ok_or_else(|| "No se encontró el dispositivo de entrada.".to_string())?;
                    let out_device = find_device(&host, output.as_deref(), false)
                        .ok_or_else(|| "No se encontró el dispositivo de salida.".to_string())?;
                    let in_name = device_name(&in_device).unwrap_or_else(|| "entrada".into());
                    let out_name = device_name(&out_device).unwrap_or_else(|| "salida".into());

                    let in_supported = in_device.default_input_config().map_err(|e| {
                        format!(
                            "La entrada «{in_name}» no tiene una configuración de audio disponible ({e}). Elige otra entrada (idealmente tu interfaz USB) o revisa que esté conectada y libre."
                        )
                    })?;
                    let in_format = in_supported.sample_format();
                    let in_rate = in_supported.sample_rate();
                    let in_config: StreamConfig = in_supported.config();
                    let out_supported = choose_output_config(&out_device, in_rate)?;
                    let out_format = out_supported.sample_format();
                    let out_config: StreamConfig = out_supported.config();

                    tuner_sr_engine.store(in_rate, Ordering::SeqCst);
                    let sr = in_rate as f32;
                    let initial_chain = FxChain::new(prepared, sr);
                    let (audio_tx, audio_rx) = RingBuffer::<f32>::new(8192);
                    let initial_speed =
                        clamp_speed(f32::from_bits(stem_speed.load(Ordering::Relaxed)));
                    let initial_stretch = if (initial_speed - 1.0).abs() >= 1e-4 {
                        stretch_prepared.store(true, Ordering::SeqCst);
                        Some(Box::new(StretchBank::new(in_rate)))
                    } else {
                        None
                    };
                    let mut player_runtime =
                        PlayerRuntime::new(initial_stems, in_rate, Arc::clone(&stem_speed));
                    player_runtime.set_stretch(initial_stretch);
                    let output_player = OutputPlayer {
                        runtime: player_runtime,
                        cmd_rx: player_cmd_rx,
                        recycle_tx: player_recycle_tx,
                        controls: Arc::clone(&stem_controls),
                        playing: Arc::clone(&player_playing),
                        pos_ms: Arc::clone(&player_pos_ms),
                        mix_buf: vec![0.0; MAX_RENDER_CHUNK * 2],
                        guitar_buf: vec![0.0; MAX_RENDER_CHUNK],
                    };

                    let input_stream = match in_format {
                        SampleFormat::F32 => build_input_stream::<f32>(
                            &in_device,
                            &in_config,
                            audio_tx,
                            Arc::clone(&meter_in),
                            Arc::clone(&gain_in),
                            tuner_tx,
                            Arc::clone(&tuner_enabled_for_stream),
                            Arc::clone(&input_channel_for_stream),
                            Arc::clone(&input_channel_meters_for_stream),
                        ),
                        SampleFormat::I16 => build_input_stream::<i16>(
                            &in_device,
                            &in_config,
                            audio_tx,
                            Arc::clone(&meter_in),
                            Arc::clone(&gain_in),
                            tuner_tx,
                            Arc::clone(&tuner_enabled_for_stream),
                            Arc::clone(&input_channel_for_stream),
                            Arc::clone(&input_channel_meters_for_stream),
                        ),
                        SampleFormat::U16 => build_input_stream::<u16>(
                            &in_device,
                            &in_config,
                            audio_tx,
                            Arc::clone(&meter_in),
                            Arc::clone(&gain_in),
                            tuner_tx,
                            Arc::clone(&tuner_enabled_for_stream),
                            Arc::clone(&input_channel_for_stream),
                            Arc::clone(&input_channel_meters_for_stream),
                        ),
                        SampleFormat::I32 => build_input_stream::<i32>(
                            &in_device,
                            &in_config,
                            audio_tx,
                            Arc::clone(&meter_in),
                            Arc::clone(&gain_in),
                            tuner_tx,
                            Arc::clone(&tuner_enabled_for_stream),
                            Arc::clone(&input_channel_for_stream),
                            Arc::clone(&input_channel_meters_for_stream),
                        ),
                        other => {
                            let _ = (audio_tx, tuner_tx);
                            return Err(format!("Formato de entrada no soportado: {other:?}"));
                        }
                    }
                    .map_err(|e| format!("No se pudo abrir la entrada: {e}"))?;

                    let output_stream = match out_format {
                        SampleFormat::F32 => build_output_stream::<f32>(
                            &out_device,
                            &out_config,
                            audio_rx,
                            initial_chain,
                            chain_rx,
                            old_tx,
                            output_player,
                            Arc::clone(&meter_out),
                            Arc::clone(&gain_out),
                            Arc::clone(&test_tone_for_stream),
                        ),
                        SampleFormat::I16 => build_output_stream::<i16>(
                            &out_device,
                            &out_config,
                            audio_rx,
                            initial_chain,
                            chain_rx,
                            old_tx,
                            output_player,
                            Arc::clone(&meter_out),
                            Arc::clone(&gain_out),
                            Arc::clone(&test_tone_for_stream),
                        ),
                        SampleFormat::U16 => build_output_stream::<u16>(
                            &out_device,
                            &out_config,
                            audio_rx,
                            initial_chain,
                            chain_rx,
                            old_tx,
                            output_player,
                            Arc::clone(&meter_out),
                            Arc::clone(&gain_out),
                            Arc::clone(&test_tone_for_stream),
                        ),
                        SampleFormat::I32 => build_output_stream::<i32>(
                            &out_device,
                            &out_config,
                            audio_rx,
                            initial_chain,
                            chain_rx,
                            old_tx,
                            output_player,
                            Arc::clone(&meter_out),
                            Arc::clone(&gain_out),
                            Arc::clone(&test_tone_for_stream),
                        ),
                        other => return Err(format!("Formato de salida no soportado: {other:?}")),
                    }
                    .map_err(|e| format!("No se pudo abrir la salida: {e}"))?;

                    input_stream
                        .play()
                        .map_err(|e| format!("No se pudo iniciar la entrada: {e}"))?;
                    output_stream
                        .play()
                        .map_err(|e| format!("No se pudo iniciar la salida: {e}"))?;

                    let info = EngineInfo {
                        running: true,
                        input_device: Some(in_name),
                        output_device: Some(out_name),
                        sample_rate: Some(in_rate),
                        input_channels: Some(in_config.channels),
                        output_channels: Some(out_config.channels),
                        error: None,
                    };
                    Ok((info, input_stream, output_stream))
                })();

                let (info, _in_stream, _out_stream) = match result {
                    Ok(v) => {
                        let _ = ready_tx.send(Ok(v.0.clone()));
                        v
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                let _ = info;
                loop {
                    match stop_rx.recv_timeout(Duration::from_millis(120)) {
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                }
                drop(_in_stream);
                drop(_out_stream);
                meter_in.store(0f32.to_bits(), Ordering::Relaxed);
                meter_out.store(0f32.to_bits(), Ordering::Relaxed);
            })
            .map_err(|e| format!("No se pudo lanzar el hilo de audio: {e}"))?;

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(info)) => {
                *self
                    .stop_tx
                    .lock()
                    .map_err(|_| "Estado bloqueado".to_string())? = Some(stop_tx);
                *self
                    .join
                    .lock()
                    .map_err(|_| "Estado bloqueado".to_string())? = Some(handle);
                *self
                    .chain_tx
                    .lock()
                    .map_err(|_| "Estado bloqueado".to_string())? = chain_tx_holder.take();
                *self
                    .old_rx
                    .lock()
                    .map_err(|_| "Estado bloqueado".to_string())? = old_rx_holder.take();
                *self
                    .player_cmd_tx
                    .lock()
                    .map_err(|_| "Estado bloqueado".to_string())? = player_cmd_tx_holder.take();
                *self
                    .player_recycle_rx
                    .lock()
                    .map_err(|_| "Estado bloqueado".to_string())? = player_recycle_rx_holder.take();
                *self
                    .info
                    .lock()
                    .map_err(|_| "Estado bloqueado".to_string())? = info.clone();
                let tuner_status = Arc::clone(&self.tuner_status);
                let tuner_stop = Arc::clone(&self.tuner_stop);
                let mut tuner_rx = tuner_rx;
                let tuner_sr = Arc::clone(&tuner_sr);
                let tuner_enabled = Arc::clone(&self.tuner_enabled);
                let handle = thread::Builder::new()
                    .name("mgh-tuner".into())
                    .spawn(move || {
                        let mut buf: Vec<f32> = Vec::with_capacity(8192);
                        let mut analyzer = tuner::PitchAnalyzer::new();
                        let mut since_analysis = 0usize;
                        loop {
                            if tuner_stop.load(Ordering::SeqCst) {
                                break;
                            }
                            if !tuner_enabled.load(Ordering::Relaxed) {
                                while tuner_rx.pop().is_ok() {}
                                buf.clear();
                                since_analysis = 0;
                                thread::sleep(Duration::from_millis(50));
                                continue;
                            }
                            let mut got = 0usize;
                            while let Ok(s) = tuner_rx.pop() {
                                buf.push(s);
                                since_analysis += 1;
                                got += 1;
                                if got >= 1024 {
                                    break;
                                }
                            }
                            if buf.len() > 8192 {
                                let drop_n = buf.len() - 4096;
                                buf.drain(..drop_n);
                            }
                            if buf.len() >= 4096 && since_analysis >= 2048 {
                                let sr = tuner_sr.load(Ordering::SeqCst);
                                let sr = if sr == 0 { 44100 } else { sr };
                                let st = analyzer.analyze(&buf, sr);
                                if let Ok(mut guard) = tuner_status.lock() {
                                    *guard = st;
                                }
                                since_analysis = 0;
                            }
                            if got == 0 {
                                thread::sleep(Duration::from_millis(12));
                            }
                        }
                    })
                    .map_err(|e| format!("No se pudo lanzar el afinador: {e}"))?;
                if let Ok(mut guard) = self.tuner_join.lock() {
                    *guard = Some(handle);
                }
                Ok(info)
            }
            Ok(Err(err)) => {
                let _ = handle.join();
                self.meter_in.store(0f32.to_bits(), Ordering::Relaxed);
                self.meter_out.store(0f32.to_bits(), Ordering::Relaxed);
                if let Ok(mut guard) = self.info.lock() {
                    *guard = EngineInfo {
                        running: false,
                        error: Some(err.clone()),
                        ..EngineInfo::default()
                    };
                }
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                let err = "El motor de audio no respondió a tiempo.".to_string();
                if let Ok(mut guard) = self.info.lock() {
                    *guard = EngineInfo {
                        running: false,
                        error: Some(err.clone()),
                        ..EngineInfo::default()
                    };
                }
                Err(err)
            }
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop_processing();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_nam_and_ir_extras_without_audio_device() {
        let engine = AudioEngine::new();
        let spec = FxNodeSpec {
            id: "n1".into(),
            kind: "nam".into(),
            enabled: true,
            params: BTreeMap::new(),
        };
        engine.set_fx_chain(&[spec]).expect("chain");
        let json = br#"{"version":"0.5.4","architecture":"Linear","config":{"receptive_field":2,"bias":false,"in_channels":1,"out_channels":1},"weights":[0.5,0.25],"sample_rate":48000}"#;
        let info = engine
            .load_nam_model("n1", "amp.nam", json)
            .expect("load nam");
        assert_eq!(info.kind, "nam");
        assert!(info.detail.contains("Linear"));
        assert!(engine.fx_extra_info("n1").is_some());

        // WAV mono 48 kHz con 3 taps.
        let mut cursor = std::io::Cursor::new(Vec::new());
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
        let ir = engine
            .load_ir_model("n1", "cab.wav", &cursor.into_inner())
            .expect("load ir");
        assert_eq!(ir.kind, "ir");
        assert!(ir.detail.contains("3 taps"));
        engine.clear_fx_extra("n1").expect("clear");
        assert!(engine.fx_extra_info("n1").is_none());
        assert!(engine.load_nam_model("x", "malo.nam", b"nope").is_err());
    }
}
