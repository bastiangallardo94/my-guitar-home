import { useEffect, useState } from 'react';
import { api } from '../api';
import { useI18n } from '../lib/i18n';
import type { AppInfo, StorageUsage, WorkerStatus } from '../types';

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

export default function SettingsView({ onNotify }: { onNotify: (message: string) => void }) {
  const { t, lang, setLang } = useI18n();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [devices, setDevices] = useState<{ inputs: string[]; outputs: string[] } | null>(null);
  const [worker, setWorker] = useState<WorkerStatus | null>(null);
  const [usage, setUsage] = useState<StorageUsage | null>(null);
  const [storageBusy, setStorageBusy] = useState(false);

  const refreshUsage = () =>
    api
      .storageUsage()
      .then((u) => setUsage(u))
      .catch(() => undefined);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => undefined);
    api.listAudioDevices().then((d) => setDevices({ inputs: d.inputs, outputs: d.outputs })).catch(() => undefined);
    api.workerStatus().then(setWorker).catch(() => undefined);
    void refreshUsage();
  }, []);

  async function clearSynthCache() {
    setStorageBusy(true);
    try {
      const freed = await api.clearSynthCache();
      onNotify(t('Caché de synth liberada: {size}', { size: formatBytes(freed) }));
      await refreshUsage();
    } catch (err) {
      onNotify(t('No se pudo limpiar la caché de synth: {err}', { err: String(err) }));
    } finally {
      setStorageBusy(false);
    }
  }

  async function open(url: string) {
    try {
      await api.openExternal(url);
    } catch (err) {
      onNotify(t('No se pudo abrir el navegador: {err}', { err: String(err) }));
    }
  }

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">{t('Configuración')}</span>
          <h1>{t('Ajustes')}</h1>
          <p className="subtitle">{t('Dispositivos, separación de stems, información de esta implementación y accesos útiles.')}</p>
        </div>
      </header>
      <div className="settings-grid">
        <section className="card rig-card">
          <h2>{t('Dispositivos detectados')}</h2>
          {devices ? (
            <>
              <h3>{t('Entradas')}</h3>
              <ul className="plain-list">{devices.inputs.length ? devices.inputs.map((n) => <li key={n}>{n}</li>) : <li className="muted">{t('Ninguna')}</li>}</ul>
              <h3>{t('Salidas')}</h3>
              <ul className="plain-list">{devices.outputs.length ? devices.outputs.map((n) => <li key={n}>{n}</li>) : <li className="muted">{t('Ninguna')}</li>}</ul>
            </>
          ) : (
            <p className="hint">{t('Cargando dispositivos…')}</p>
          )}
        </section>

        <section className="card rig-card" aria-labelledby="language-title">
          <h2 id="language-title">{t('Idioma')}</h2>
          <label className="field">
            <span>{t('Idioma de la interfaz')}</span>
            <select className="select" value={lang} onChange={(e) => setLang(e.target.value === 'en' ? 'en' : 'es')}>
              <option value="es">Español</option>
              <option value="en">English</option>
            </select>
          </label>
          <p className="hint">{t('El idioma se guarda en este equipo. Algunos mensajes de error del motor llegan en español.')}</p>
        </section>

        <section className="card rig-card" aria-labelledby="stems-settings-title">
          <h2 id="stems-settings-title">{t('Separación de stems')}</h2>
          {worker ? (
            <>
              <ul className="status-list">
                <li>
                  <span className={`status-dot ${worker.scriptReady ? 'ok' : 'bad'}`} aria-hidden="true" />
                  {worker.scriptReady ? t('Worker Python encontrado') : t('Worker Python no encontrado')}
                  <code>{worker.scriptPath}</code>
                </li>
                <li>
                  <span className={`status-dot ${worker.pythonReady ? 'ok' : 'bad'}`} aria-hidden="true" />
                  {worker.pythonReady ? t('Entorno Python listo') : t('Entorno Python pendiente')}
                  <code>{worker.pythonPath}</code>
                </li>
                <li>
                  <span className="status-dot ok" aria-hidden="true" />
                  {t('Carpeta de modelos')}
                  <code>{worker.modelsDir}</code>
                </li>
              </ul>
              <p className="hint">{t(worker.hint)}</p>
              <h3>{t('Modelos')}</h3>
              <ul className="model-status-list">
                {worker.models.map((m) => (
                  <li key={m.id}>
                    <div>
                      <strong>{t(m.name)}</strong>
                      <span className="hint">{t(m.license)}</span>
                    </div>
                    <span className={`chip ${m.installed ? 'chip-ok' : ''}`}>
                      {m.installed ? t('Descargado') : t('Se descarga al usar')}
                    </span>
                  </li>
                ))}
              </ul>
              <p className="hint">
                {t('Los pesos no se incluyen en la app ni en el repositorio: se descargan bajo demanda en tu equipo. Para preparar o reparar el worker:')}{' '}
                <code>cd worker &amp;&amp; ./setup.sh</code>.
              </p>
            </>
          ) : (
            <p className="hint">{t('Consultando estado del worker…')}</p>
          )}
        </section>

        <section className="card rig-card" aria-labelledby="storage-settings-title">
          <h2 id="storage-settings-title">{t('Almacenamiento')}</h2>
          {usage ? (
            <>
              <ul className="plain-list storage-usage">
                <li><span>{t('Tabs')}</span><strong>{formatBytes(usage.tabsBytes)}</strong></li>
                <li><span>{t('Audio original')}</span><strong>{formatBytes(usage.audioBytes)}</strong></li>
                <li><span>{t('Stems')}</span><strong>{formatBytes(usage.stemsBytes)}</strong></li>
                <li><span>{t('Caché de synth')}</span><strong>{formatBytes(usage.synthBytes)}</strong></li>
                <li><span>{t('Modelos NAM/IR')}</span><strong>{formatBytes(usage.fxBytes)}</strong></li>
                <li><span>{t('Base de datos')}</span><strong>{formatBytes(usage.dbBytes)}</strong></li>
                <li className="storage-total"><span>{t('Total')}</span><strong>{formatBytes(usage.totalBytes)}</strong></li>
              </ul>
              <p className="hint">
                {t('El audio, los stems y los modelos se guardan localmente. La caché de synth se limpia automáticamente al superar 256 MB y puede vaciarse ahora.')}
              </p>
              <div className="rig-actions">
                <button type="button" className="btn btn-secondary btn-sm" disabled={storageBusy || usage.synthBytes === 0} onClick={() => void clearSynthCache()}>
                  {storageBusy ? t('Limpiando…') : t('Limpiar caché de synth')}
                </button>
              </div>
            </>
          ) : (
            <p className="hint">{t('Calculando uso de disco…')}</p>
          )}
        </section>

        <section className="card rig-card">
          <h2>{t('Acerca de')}</h2>
          <p><strong>{info?.name ?? 'My Guitar Home'}</strong> {info?.version ?? ''} · {t('Fase 1 (MVP en construcción)')}</p>
          <p className="hint">
            {t('Licencia {license}. Hecho con Tauri 2, React, alphaTab (MPL-2.0), CPAL, SQLite, Signalsmith Stretch (MIT), RustySynth (MIT) y nam-rs (MIT). Letra y render de tabs: alphaTab; synth nativo de la tab: MIDI de alphaTab + SoundFont Sonivox con RustySynth; separación de stems: Demucs v4 vía audio-separator (worker local).', { license: info?.license ?? 'GPL-3.0-or-later' })}
          </p>
          <div className="rig-actions">
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void open('https://bastiangallardo94.github.io/my-guitar-home/')}>{t('Ver prototipo de diseño ↗')}</button>
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void open('https://github.com/bastiangallardo94/my-guitar-home')}>{t('Repositorio ↗')}</button>
          </div>
        </section>
      </div>
    </div>
  );
}
