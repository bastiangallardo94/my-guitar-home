import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import type { AudioDevices } from '../types';

const PEDAL_ART = [
  ['gate', 'Noise Gate'],
  ['comp', 'Compresor'],
  ['drive', 'Overdrive'],
  ['distortion', 'Distortion'],
  ['eq', 'EQ 3 bandas'],
  ['chorus', 'Chorus'],
  ['delay', 'Delay'],
  ['reverb', 'Reverb'],
  ['amp', 'Amp · Clean'],
  ['cab', 'Cabinet 4x12'],
  ['fuzz', 'Fuzz'],
  ['bitcrush', 'Bitcrusher'],
];

export default function RigView({ onNotify }: { onNotify: (message: string) => void }) {
  const [devices, setDevices] = useState<AudioDevices | null>(null);
  const [device, setDevice] = useState('');
  const [running, setRunning] = useState(false);
  const [level, setLevel] = useState(0);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const runningRef = useRef(false);

  useEffect(() => {
    api
      .listAudioDevices()
      .then((d) => {
        setDevices(d);
        setDevice(d.defaultInput || d.inputs[0] || '');
      })
      .catch((err) => setError(`No se pudieron listar los dispositivos de audio: ${String(err)}`));
  }, []);

  useEffect(() => {
    runningRef.current = running;
    if (!running) return;
    const id = window.setInterval(async () => {
      try {
        const value = await api.getInputLevel();
        setLevel((prev) => Math.max(Math.max(0, Math.min(1, value)), prev * 0.8));
      } catch {
        /* noop */
      }
    }, 70);
    return () => window.clearInterval(id);
  }, [running]);

  async function start() {
    setBusy(true);
    setError('');
    try {
      await api.startInputMeter(device || undefined, 1);
      setLevel(0);
      setRunning(true);
    } catch (err) {
      setError(String(err));
      setRunning(false);
    } finally {
      setBusy(false);
    }
  }

  async function stop() {
    try {
      await api.stopInputMeter();
    } catch (err) {
      onNotify(`No se pudo detener la entrada: ${String(err)}`);
    }
    setRunning(false);
    setLevel(0);
  }

  useEffect(() => {
    return () => {
      if (runningRef.current) void api.stopInputMeter();
    };
  }, []);

  const bars = 22;
  const activeBars = Math.round(level * bars);

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">Estudio</span>
          <h1>Tu guitarra</h1>
          <p className="subtitle">Detecta tu interfaz de audio y comprueba la señal de entrada. La cadena de efectos editable (pedalboard) y el monitoreo por software llegan en la siguiente iteración.</p>
        </div>
      </header>

      {error && <div className="banner-error" role="alert">{error}</div>}

      <div className="rig-grid">
        <section className="card rig-card" aria-labelledby="rig-input-title">
          <h2 id="rig-input-title">Entrada de guitarra</h2>
          <p className="hint">Usa el host nativo del sistema (CPAL: PipeWire/ALSA en Linux). Elige una interfaz USB como la Scarlett 2i2 para mejor latencia y sonido.</p>
          <label className="field">
            <span>Dispositivo de entrada</span>
            <select className="select" value={device} onChange={(e) => setDevice(e.target.value)} disabled={running}>
              {(!devices || devices.inputs.length === 0) && <option value="">Sin entradas detectadas</option>}
              {devices?.inputs.map((name) => <option key={name} value={name}>{name}{name === devices.defaultInput ? ' (predeterminado)' : ''}</option>)}
            </select>
          </label>
          <div className="rig-meta">
            <span className="chip">Frecuencia del sistema: {devices?.defaultSampleRate ? `${devices.defaultSampleRate / 1000} kHz` : '—'}</span>
            <span className="chip">Salida: {devices?.defaultOutput ?? 'sin salida'}</span>
          </div>
          <div className="level-meter" role="img" aria-label={`Nivel de entrada ${Math.round(level * 100)} por ciento`}>
            {Array.from({ length: bars }).map((_, i) => (
              <i key={i} className={running && i < activeBars ? 'on' : ''} />
            ))}
          </div>
          <div className="rig-actions">
            {running ? (
              <button type="button" className="btn btn-secondary" onClick={() => void stop()}>Detener entrada</button>
            ) : (
              <button type="button" className="btn btn-primary" disabled={busy || !device} onClick={() => void start()}>{busy ? 'Abriendo…' : 'Probar entrada'}</button>
            )}
            <span className="hint">{running ? 'Escuchando la entrada en vivo (medidor).' : 'Selecciona tu interfaz y pulsa «Probar entrada».'}</span>
          </div>
        </section>

        <section className="card rig-card" aria-labelledby="rig-fx-title">
          <h2 id="rig-fx-title">Próximamente: tu pedalboard</h2>
          <p className="hint">Estética y temas del prototipo ya definidos; el motor DSP en Rust (gate, compresor, overdrive, delay, reverb, NAM + IR) se implementa en la Fase 2.</p>
          <ul className="pedal-art-grid">
            {PEDAL_ART.map(([file, label]) => (
              <li key={file}><img src={`/img/pedals/${file}.svg`} alt="" width="92" height="64" loading="lazy" /><span>{label}</span></li>
            ))}
          </ul>
        </section>
      </div>
    </div>
  );
}
