import { useEffect, useState } from 'react';
import { api } from '../api';
import type { AppInfo } from '../types';

export default function SettingsView({ onNotify }: { onNotify: (message: string) => void }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [devices, setDevices] = useState<{ inputs: string[]; outputs: string[] } | null>(null);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => undefined);
    api.listAudioDevices().then((d) => setDevices({ inputs: d.inputs, outputs: d.outputs })).catch(() => undefined);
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
          <p className="subtitle">Información de esta primera implementación y accesos útiles.</p>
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
        <section className="card rig-card">
          <h2>Acerca de</h2>
          <p><strong>{info?.name ?? 'My Guitar Home'}</strong> {info?.version ?? ''} · Fase 1 (MVP en construcción)</p>
          <p className="hint">Licencia {info?.license ?? 'GPL-3.0-or-later'}. Hecho con Tauri 2, React, alphaTab (MPL-2.0), CPAL, SQLite y Signalsmith Stretch (MIT). Letra y render de tabs: alphaTab; síntesis de la práctica: alphaTab + SoundFont Sonivox incluido; separación de stems: Demucs v4 vía audio-separator (worker local).</p>
          <div className="rig-actions">
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void open('https://bastiangallardo94.github.io/my-guitar-home/')}>Ver prototipo de diseño ↗</button>
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void open('https://github.com/bastiangallardo94/my-guitar-home')}>Repositorio ↗</button>
          </div>
        </section>
      </div>
    </div>
  );
}
