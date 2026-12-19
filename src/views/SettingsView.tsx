import { useEffect, useState } from 'react';
import { api } from '../api';
import type { AppInfo, WorkerStatus } from '../types';

export default function SettingsView({ onNotify }: { onNotify: (message: string) => void }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [devices, setDevices] = useState<{ inputs: string[]; outputs: string[] } | null>(null);
  const [worker, setWorker] = useState<WorkerStatus | null>(null);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => undefined);
    api.listAudioDevices().then((d) => setDevices({ inputs: d.inputs, outputs: d.outputs })).catch(() => undefined);
    api.workerStatus().then(setWorker).catch(() => undefined);
  }, []);

  async function open(url: string) {
    try {
      await api.openExternal(url);
    } catch (err) {
      onNotify(`No se pudo abrir el navegador: ${String(err)}`);
    }
  }

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">Configuración</span>
          <h1>Ajustes</h1>
          <p className="subtitle">Dispositivos, separación de stems, información de esta implementación y accesos útiles.</p>
        </div>
      </header>
      <div className="settings-grid">
        <section className="card rig-card">
          <h2>Dispositivos detectados</h2>
          {devices ? (
            <>
              <h3>Entradas</h3>
              <ul className="plain-list">{devices.inputs.length ? devices.inputs.map((n) => <li key={n}>{n}</li>) : <li className="muted">Ninguna</li>}</ul>
              <h3>Salidas</h3>
              <ul className="plain-list">{devices.outputs.length ? devices.outputs.map((n) => <li key={n}>{n}</li>) : <li className="muted">Ninguna</li>}</ul>
            </>
          ) : (
            <p className="hint">Cargando dispositivos…</p>
          )}
        </section>

        <section className="card rig-card" aria-labelledby="stems-settings-title">
          <h2 id="stems-settings-title">Separación de stems</h2>
          {worker ? (
            <>
              <ul className="status-list">
                <li>
                  <span className={`status-dot ${worker.scriptReady ? 'ok' : 'bad'}`} aria-hidden="true" />
                  Worker Python {worker.scriptReady ? 'encontrado' : 'no encontrado'}
                  <code>{worker.scriptPath}</code>
                </li>
                <li>
                  <span className={`status-dot ${worker.pythonReady ? 'ok' : 'bad'}`} aria-hidden="true" />
                  Entorno Python {worker.pythonReady ? 'listo' : 'pendiente'}
                  <code>{worker.pythonPath}</code>
                </li>
                <li>
                  <span className="status-dot ok" aria-hidden="true" />
                  Carpeta de modelos
                  <code>{worker.modelsDir}</code>
                </li>
              </ul>
              <p className="hint">{worker.hint}</p>
              <h3>Modelos</h3>
              <ul className="model-status-list">
                {worker.models.map((m) => (
                  <li key={m.id}>
                    <div>
                      <strong>{m.name}</strong>
                      <span className="hint">{m.license}</span>
                    </div>
                    <span className={`chip ${m.installed ? 'chip-ok' : ''}`}>
                      {m.installed ? 'Descargado' : 'Se descarga al usar'}
                    </span>
                  </li>
                ))}
              </ul>
              <p className="hint">
                Los pesos no se incluyen en la app ni en el repositorio: se descargan bajo demanda en tu equipo.
                Para preparar o reparar el worker: <code>cd worker &amp;&amp; ./setup.sh</code>.
              </p>
            </>
          ) : (
            <p className="hint">Consultando estado del worker…</p>
          )}
        </section>

        <section className="card rig-card">
          <h2>Acerca de</h2>
          <p><strong>{info?.name ?? 'My Guitar Home'}</strong> {info?.version ?? ''} · Fase 1 (MVP en construcción)</p>
          <p className="hint">
            Licencia {info?.license ?? 'GPL-3.0-or-later'}. Hecho con Tauri 2, React, alphaTab (MPL-2.0), CPAL,
            SQLite, Signalsmith Stretch (MIT), RustySynth (MIT) y nam-rs (MIT). Letra y render de tabs: alphaTab;
            synth nativo de la tab: MIDI de alphaTab + SoundFont Sonivox con RustySynth; separación de stems:
            Demucs v4 vía audio-separator (worker local).
          </p>
          <div className="rig-actions">
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void open('https://bastiangallardo94.github.io/my-guitar-home/')}>Ver prototipo de diseño ↗</button>
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void open('https://github.com/bastiangallardo94/my-guitar-home')}>Repositorio ↗</button>
          </div>
        </section>
      </div>
    </div>
  );
}
