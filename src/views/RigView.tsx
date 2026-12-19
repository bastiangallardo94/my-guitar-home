import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api';
import {
  EFFECT_DEFS,
  PEDAL_THEMES,
  RIG_PRESETS,
  effectsForTheme,
  formatParam,
  loadStoredRig,
  makeNode,
  nodesFromPreset,
  pedalArtSrc,
  storeRig,
  themeForPreset,
  toFxSpecs,
  type EffectType,
  type PedalThemeId,
  type RigNode,
} from '../lib/rig';
import { loadAudioPrefs, storeAudioPrefs } from '../lib/audioPrefs';
import PresetsModal from '../components/PresetsModal';
import {
  allPresetOptions,
  assignPresetToSong,
  findAnyPreset,
  loadUserPresets,
  makeUserPreset,
  nodesFromAnyPreset,
  presetForSong,
  storeUserPresets,
  themeForAnyPreset,
  type UserRigPreset,
} from '../lib/rig';
import type { AudioDevices, EngineInfo, Levels, LoadedExtra, Song, TunerStatus } from '../types';

const BAR_COUNT = 22;
const EMPTY_TUNER: TunerStatus = {
  active: false,
  frequency: 0,
  note: '',
  octave: 0,
  cents: 0,
  level: 0,
  confidence: 0,
};

function Meter({ value, label }: { value: number; label: string }) {
  const active = Math.round(Math.max(0, Math.min(1, value)) * BAR_COUNT);
  return (
    <div className="meter-block">
      <span className="meter-label">{label}</span>
      <div className="level-meter" role="img" aria-label={`${label}: ${Math.round(value * 100)} por ciento`}>
        {Array.from({ length: BAR_COUNT }).map((_, i) => (
          <i key={i} className={i < active ? 'on' : ''} />
        ))}
      </div>
    </div>
  );
}

export default function RigView({
  onNotify,
  currentSong = null,
}: {
  onNotify: (message: string) => void;
  currentSong?: Song | null;
}) {
  const initialRig = useMemo(() => loadStoredRig(), []);
  const initialPrefs = useMemo(() => loadAudioPrefs(), []);
  const initialUserPresets = useMemo(() => loadUserPresets(), []);
  const [presetName, setPresetName] = useState(initialRig.presetName);
  const [nodes, setNodes] = useState<RigNode[]>(initialRig.nodes);
  const [theme, setTheme] = useState<PedalThemeId>(initialRig.theme);
  const [userPresets, setUserPresets] = useState<UserRigPreset[]>(initialUserPresets);
  const [presetsOpen, setPresetsOpen] = useState(false);
  const [assignedName, setAssignedName] = useState<string | null>(() =>
    currentSong ? presetForSong(currentSong.id) : null,
  );
  const [dragId, setDragId] = useState<string | null>(null);
  const [dropTarget, setDropTarget] = useState<{ id: string; pos: 'before' | 'after' } | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(initialRig.nodes[0]?.id ?? null);
  const allowedTypes = useMemo(() => effectsForTheme(theme), [theme]);
  const [addType, setAddType] = useState<EffectType>(() => {
    const allowed = effectsForTheme(initialRig.theme);
    return allowed.includes('drive') ? 'drive' : allowed[0];
  });

  const [devices, setDevices] = useState<AudioDevices | null>(null);
  const [input, setInput] = useState(initialPrefs.input);
  const [output, setOutput] = useState(initialPrefs.output);
  const [inputGain, setInputGain] = useState(Math.round(initialPrefs.inputGain * 100));
  const [masterGain, setMasterGain] = useState(Math.round(initialPrefs.masterGain * 100));
  const [running, setRunning] = useState(false);
  const [info, setInfo] = useState<EngineInfo | null>(null);
  const [levels, setLevels] = useState<Levels>({ input: 0, output: 0 });
  const [tuner, setTuner] = useState<TunerStatus>(EMPTY_TUNER);
  const [fxModels, setFxModels] = useState<Record<string, LoadedExtra>>({});
  const [modelBusy, setModelBusy] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const runningRef = useRef(false);
  const modelInputRef = useRef<HTMLInputElement>(null);

  const selected = nodes.find((n) => n.id === selectedId) ?? nodes[0] ?? null;
  const presetOptions = useMemo(() => allPresetOptions(userPresets), [userPresets]);

  useEffect(() => {
    setAssignedName(currentSong ? presetForSong(currentSong.id) : null);
  }, [currentSong]);

  /* Persistencia y sincronización inicial con el backend */
  useEffect(() => {
    storeRig({ presetName, nodes, theme });
  }, [presetName, nodes, theme]);

  useEffect(() => {
    if (!allowedTypes.includes(addType)) setAddType(allowedTypes[0]);
  }, [allowedTypes, addType]);

  useEffect(() => {
    storeAudioPrefs({ input, output, inputGain: inputGain / 100, masterGain: masterGain / 100 });
  }, [input, output, inputGain, masterGain]);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const [dev, status, models] = await Promise.all([
          api.listAudioDevices(),
          api.audioStatus(),
          api.listFxModels().catch(() => [] as LoadedExtra[]),
        ]);
        if (cancelled) return;
        setDevices(dev);
        const map: Record<string, LoadedExtra> = {};
        for (const m of models) map[m.id] = m;
        setFxModels(map);
        const saved = loadAudioPrefs();
        const pick = (savedName: string, list: string[], fallback?: string | null) => {
          if (savedName && (list.includes(savedName) || savedName.toLowerCase().includes('default'))) return savedName;
          return fallback || list[0] || '';
        };
        setInput(pick(saved.input, dev.inputs, dev.defaultInput));
        setOutput(pick(saved.output, dev.outputs, dev.defaultOutput));
        if (status.running) {
          setInfo(status);
          setRunning(true);
          if (status.inputDevice) setInput(status.inputDevice);
          if (status.outputDevice) setOutput(status.outputDevice);
        }
        await api.setFxChain(toFxSpecs(initialRig.nodes));
      } catch (err) {
        if (!cancelled) setError(`No se pudo inicializar el audio: ${String(err)}`);
      }
    })();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    runningRef.current = running;
    if (!running) {
      setTuner(EMPTY_TUNER);
      return;
    }
    const id = window.setInterval(async () => {
      try {
        const v = await api.audioLevels();
        setLevels((prev) => ({
          input: Math.max(v.input, prev.input * 0.8),
          output: Math.max(v.output, prev.output * 0.8),
        }));
      } catch {
        /* noop */
      }
    }, 70);
    const tunerId = window.setInterval(async () => {
      try {
        setTuner(await api.tunerStatus());
      } catch {
        /* noop */
      }
    }, 160);
    return () => {
      window.clearInterval(id);
      window.clearInterval(tunerId);
    };
  }, [running]);

  useEffect(() => {
    return () => {
      // El motor sigue sonando al salir de la vista; solo dejamos de consultar medidores.
      void runningRef.current;
    };
  }, []);

  function applyNodes(next: RigNode[], preset = 'Personalizado') {
    setNodes(next);
    setPresetName(preset);
    if (!next.some((n) => n.id === selectedId)) setSelectedId(next[0]?.id ?? null);
    api.setFxChain(toFxSpecs(next)).catch((err) => setError(`No se pudo aplicar la cadena: ${String(err)}`));
  }

  function applyPreset(name: string) {
    const next = nodesFromAnyPreset(name, userPresets);
    setSelectedId(next[0]?.id ?? null);
    setNodes(next);
    setPresetName(name);
    const presetTheme = themeForAnyPreset(name, userPresets);
    if (presetTheme) setTheme(presetTheme);
    api.setFxChain(toFxSpecs(next)).catch((err) => setError(`No se pudo aplicar el preset: ${String(err)}`));
  }

  function saveCurrentAsPreset(name: string) {
    const preset = makeUserPreset(name, nodes, theme);
    const next = [...userPresets, preset];
    setUserPresets(next);
    storeUserPresets(next);
    setPresetName(name);
    onNotify(`Preset «${name}» guardado.`);
  }

  function renameUserPreset(oldName: string, newName: string) {
    const next = userPresets.map((p) => (p.name === oldName ? { ...p, name: newName } : p));
    setUserPresets(next);
    storeUserPresets(next);
    if (presetName === oldName) setPresetName(newName);
    onNotify(`Preset renombrado a «${newName}».`);
  }

  function duplicatePreset(sourceName: string, newName: string) {
    const source = findAnyPreset(sourceName, userPresets);
    if (!source) return;
    const sourceNodes = nodesFromAnyPreset(sourceName, userPresets);
    const sourceTheme = source.theme ?? theme;
    const copy = makeUserPreset(newName, sourceNodes, sourceTheme);
    const next = [...userPresets, copy];
    setUserPresets(next);
    storeUserPresets(next);
    onNotify(`Preset duplicado como «${newName}».`);
  }

  function deleteUserPreset(name: string) {
    const next = userPresets.filter((p) => p.name !== name);
    setUserPresets(next);
    storeUserPresets(next);
    if (presetName === name) setPresetName('Personalizado');
    onNotify(`Preset «${name}» eliminado.`);
  }

  function toggleSongAssignment() {
    if (!currentSong) return;
    if (assignedName) {
      assignPresetToSong(currentSong.id, null);
      setAssignedName(null);
      onNotify(`Rig desasignado de «${currentSong.title}».`);
    } else if (presetName !== 'Personalizado') {
      assignPresetToSong(currentSong.id, presetName);
      setAssignedName(presetName);
      onNotify(`Rig «${presetName}» asignado a «${currentSong.title}».`);
    }
  }

  function reorderByDrop(draggedId: string, targetId: string, pos: 'before' | 'after') {
    if (draggedId === targetId) return;
    const dragged = nodes.find((n) => n.id === draggedId);
    if (!dragged) return;
    const rest = nodes.filter((n) => n.id !== draggedId);
    let targetIdx = rest.findIndex((n) => n.id === targetId);
    if (targetIdx < 0) return;
    if (pos === 'after') targetIdx += 1;
    applyNodes([...rest.slice(0, targetIdx), dragged, ...rest.slice(targetIdx)]);
  }

  function addEffect() {
    const node = makeNode(addType);
    const next = [...nodes, node];
    setSelectedId(node.id);
    applyNodes(next);
  }

  function removeEffect(id: string) {
    setFxModels((prev) => {
      if (!(id in prev)) return prev;
      const copy = { ...prev };
      delete copy[id];
      return copy;
    });
    void api.removeFxModel(id).catch(() => undefined);
    applyNodes(nodes.filter((n) => n.id !== id));
  }

  function moveEffect(id: string, dir: -1 | 1) {
    const idx = nodes.findIndex((n) => n.id === id);
    const target = idx + dir;
    if (idx < 0 || target < 0 || target >= nodes.length) return;
    const next = nodes.slice();
    [next[idx], next[target]] = [next[target], next[idx]];
    applyNodes(next);
  }

  function toggleBypass(id: string, enabled: boolean) {
    setNodes((prev) => prev.map((n) => (n.id === id ? { ...n, enabled } : n)));
    api.setFxBypass(id, enabled).catch((err) => setError(`No se pudo cambiar el bypass: ${String(err)}`));
  }

  function changeParam(id: string, key: string, value: number) {
    setNodes((prev) => prev.map((n) => (n.id === id ? { ...n, params: { ...n.params, [key]: value } } : n)));
    api.setFxParam(id, key, value).catch((err) => setError(`No se pudo aplicar el parámetro: ${String(err)}`));
  }

  async function handleModelFile(files: FileList | null) {
    const file = files?.[0];
    const node = selected;
    if (!file || !node || (node.type !== 'nam' && node.type !== 'ir')) return;
    setModelBusy(true);
    setError('');
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const info =
        node.type === 'nam'
          ? await api.loadFxNam(node.id, file.name, bytes)
          : await api.loadFxIr(node.id, file.name, bytes);
      setFxModels((prev) => ({ ...prev, [node.id]: info }));
      onNotify(node.type === 'nam' ? `Modelo NAM cargado: ${info.name}` : `IR cargado: ${info.name}`);
    } catch (err) {
      setError(`No se pudo cargar el archivo: ${String(err)}`);
    } finally {
      setModelBusy(false);
      if (modelInputRef.current) modelInputRef.current.value = '';
    }
  }

  async function removeModel(nodeId: string) {
    try {
      await api.removeFxModel(nodeId);
      setFxModels((prev) => {
        const copy = { ...prev };
        delete copy[nodeId];
        return copy;
      });
      onNotify('Modelo quitado.');
    } catch (err) {
      setError(`No se pudo quitar el modelo: ${String(err)}`);
    }
  }

  function changeInputGain(value: number) {
    setInputGain(value);
    api.setAudioGains(value / 100, masterGain / 100).catch(() => undefined);
  }
  function changeMasterGain(value: number) {
    setMasterGain(value);
    api.setAudioGains(inputGain / 100, value / 100).catch(() => undefined);
  }

  async function startEngine() {
    setBusy(true);
    setError('');
    try {
      await api.setFxChain(toFxSpecs(nodes));
      await api.setAudioGains(inputGain / 100, masterGain / 100);
      const inf = await api.startAudio(input || undefined, output || undefined, inputGain / 100, masterGain / 100);
      setInfo(inf);
      setRunning(true);
    } catch (err) {
      setError(String(err));
      setRunning(false);
    } finally {
      setBusy(false);
    }
  }

  async function stopEngine() {
    try {
      await api.stopAudio();
    } catch (err) {
      onNotify(`No se pudo detener el motor: ${String(err)}`);
    }
    setRunning(false);
    setLevels({ input: 0, output: 0 });
    setTuner(EMPTY_TUNER);
    setInfo((prev) => (prev ? { ...prev, running: false } : prev));
  }

  const selectedModel = selected ? fxModels[selected.id] : undefined;
  const tunerCents = Math.max(-50, Math.min(50, tuner.cents));
  const tunerLabel = tuner.active ? `${tuner.note}${tuner.octave}` : '—';

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">Estudio</span>
          <h1>Tu guitarra</h1>
          <p className="subtitle">Motor de audio nativo (CPAL) con tu pedalboard en tiempo real: la señal de tu guitarra entra, pasa por la cadena de efectos DSP (incluidos modelos NAM e IR reales) y sale por tu dispositivo de salida.</p>
        </div>
      </header>

      {error && <div className="banner-error" role="alert">{error}</div>}

      <section className="card rig-card engine-card" aria-labelledby="engine-title">
        <div className="engine-head">
          <h2 id="engine-title">Motor de audio y entrada</h2>
          <span className={`status-pill ${running ? 'on' : ''}`}>{running ? '● Motor activo' : '○ Motor detenido'}</span>
        </div>
        <div className="engine-grid">
          <div className="engine-col">
            <label className="field">
              <span>Entrada de guitarra</span>
              <select className="select" value={input} disabled={running} onChange={(e) => setInput(e.target.value)}>
                {(!devices || devices.inputs.length === 0) && <option value="">Sin entradas detectadas</option>}
                {devices?.inputs.map((name) => <option key={name} value={name}>{name}{name === devices.defaultInput ? ' (predeterminado)' : ''}</option>)}
              </select>
            </label>
            <label className="field">
              <span>Salida de audio</span>
              <select className="select" value={output} disabled={running} onChange={(e) => setOutput(e.target.value)}>
                {(!devices || devices.outputs.length === 0) && <option value="">Sin salidas detectadas</option>}
                {devices?.outputs.map((name) => <option key={name} value={name}>{name}{name === devices.defaultOutput ? ' (predeterminado)' : ''}</option>)}
              </select>
            </label>
            <div className="rig-actions">
              {running ? (
                <button type="button" className="btn btn-secondary" onClick={() => void stopEngine()}>Detener motor</button>
              ) : (
                <button type="button" className="btn btn-primary" disabled={busy || !input || !output} onClick={() => void startEngine()}>
                  {busy ? 'Abriendo audio…' : 'Iniciar audio'}
                </button>
              )}
              <span className="hint">
                {running && info
                  ? `${info.sampleRate ? `${info.sampleRate / 1000} kHz` : ''} · entrada ${info.inputChannels ?? '?'} can · salida ${info.outputChannels ?? '?'} can`
                  : 'Entrada y salida deben compartir frecuencia de muestreo (48 kHz recomendado).'}
              </span>
            </div>
          </div>
          <div className="engine-col">
            <div className="gain-row">
              <label className="slider-field">
                <span className="slider-top"><span>Ganancia de entrada</span><output>{inputGain} %</output></span>
                <input type="range" min="0" max="200" step="5" value={inputGain} onChange={(e) => changeInputGain(Number(e.target.value))} />
              </label>
              <label className="slider-field">
                <span className="slider-top"><span>Volumen de salida</span><output>{masterGain} %</output></span>
                <input type="range" min="0" max="100" step="5" value={masterGain} onChange={(e) => changeMasterGain(Number(e.target.value))} />
              </label>
            </div>
            <div className="meters-row">
              <Meter value={levels.input} label="Entrada" />
              <Meter value={levels.output} label="Salida" />
            </div>
            <div className="tuner" aria-label="Afinador">
              <div className="tuner-note" title="Nota detectada">{tunerLabel}</div>
              <div className="tuner-body">
                <div className="tuner-scale" aria-hidden="true">
                  <span className="tuner-center" />
                  <span className="tuner-needle" style={{ left: `${50 + tunerCents}%` }} />
                </div>
                <span className="hint">
                  {tuner.active
                    ? `${tuner.cents >= 0 ? '+' : ''}${tuner.cents.toFixed(0)} cents · ${tuner.frequency.toFixed(1)} Hz · A4 = 440 Hz`
                    : running
                      ? 'Afinador: toca una cuerda…'
                      : 'Afinador: inicia el motor para afinar'}
                </span>
              </div>
            </div>
            <p className="hint">Usa auriculares para evitar acoples. Si no escuchas nada, revisa que la interfaz y la salida usen la misma frecuencia y que el monitoreo directo de la Scarlett no esté duplicando la señal.</p>
          </div>
        </div>
      </section>

      <div className="rig-grid board-layout" data-pedal-theme={theme}>
        <section className="card rig-card board-card" aria-labelledby="fx-title">
          <div className="board-head">
            <div>
              <h2 id="fx-title">Cadena de efectos</h2>
              <p className="hint">Señal en serie: entrada → pedales → salida. Los cambios se aplican en tiempo real al motor.</p>
            </div>
            <div className="board-tools">
              <label className="tool-label" htmlFor="rig-theme">Tema</label>
              <select
                id="rig-theme"
                className="select select-sm"
                value={theme}
                onChange={(e) => setTheme(e.target.value as PedalThemeId)}
                title={PEDAL_THEMES.find((t) => t.id === theme)?.desc}
              >
                {PEDAL_THEMES.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}
              </select>
              <label className="tool-label" htmlFor="rig-preset">Preset</label>
              <select id="rig-preset" className="select select-sm" value={presetOptions.some((p) => p.name === presetName) ? presetName : ''} onChange={(e) => applyPreset(e.target.value)}>
                {!presetOptions.some((p) => p.name === presetName) && <option value="">Personalizado</option>}
                <optgroup label="Fábrica">
                  {presetOptions.filter((p) => p.factory).map((p) => <option key={p.name} value={p.name}>{p.name}</option>)}
                </optgroup>
                {presetOptions.some((p) => !p.factory) && (
                  <optgroup label="Mis presets">
                    {presetOptions.filter((p) => !p.factory).map((p) => <option key={p.name} value={p.name}>{p.name}</option>)}
                  </optgroup>
                )}
              </select>
              <button type="button" className="btn btn-secondary btn-sm" onClick={() => setPresetsOpen(true)}>Presets…</button>
              <label className="tool-label" htmlFor="rig-add">Añadir</label>
              <select id="rig-add" className="select select-sm" value={addType} onChange={(e) => setAddType(e.target.value as EffectType)}>
                {allowedTypes.map((t) => <option key={t} value={t}>{EFFECT_DEFS[t].name}</option>)}
              </select>
              <button type="button" className="btn btn-primary btn-sm" onClick={addEffect}>+ Añadir</button>
            </div>
          </div>

          {currentSong && (
            <div className="assign-bar" aria-label="Asignación de rig a la canción">
              <span className="hint">
                Canción actual: <strong>{currentSong.title}</strong>
              </span>
              {assignedName ? (
                <>
                  <span className="chip chip-ok">Rig asignado: {assignedName}</span>
                  <button type="button" className="btn btn-ghost btn-sm" onClick={toggleSongAssignment}>Quitar asignación</button>
                </>
              ) : (
                <>
                  <span className="chip">Sin rig asignado</span>
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    disabled={presetName === 'Personalizado'}
                    title={presetName === 'Personalizado' ? 'Guarda el rig como preset para poder asignarlo' : `Asignar «${presetName}» a esta canción`}
                    onClick={toggleSongAssignment}
                  >
                    Asignar preset actual
                  </button>
                </>
              )}
            </div>
          )}

          <div className="chain-scroll">
            <div className="chain-end" aria-hidden="true"><strong>IN</strong><small>Entrada</small></div>
            {nodes.length === 0 ? (
              <div className="chain-empty">Cadena vacía. Añade un efecto desde la barra superior.</div>
            ) : (
              <ol className="chain" aria-label="Cadena de efectos en orden de señal">
                {nodes.map((node, i) => {
                  const def = EFFECT_DEFS[node.type];
                  const isSel = selected?.id === node.id;
                  return (
                    <li
                      key={node.id}
                      className={`pedal ${node.enabled ? '' : 'is-bypassed'} ${isSel ? 'is-selected' : ''} ${dragId === node.id ? 'is-dragging' : ''} ${dropTarget?.id === node.id ? `drop-${dropTarget.pos}` : ''}`}
                      data-type={node.type}
                      style={{ ['--pc' as string]: def.color }}
                      onDragOver={(e) => {
                        if (!dragId || dragId === node.id) return;
                        e.preventDefault();
                        e.dataTransfer.dropEffect = 'move';
                        const rect = e.currentTarget.getBoundingClientRect();
                        const pos = e.clientX < rect.left + rect.width / 2 ? 'before' : 'after';
                        if (dropTarget?.id !== node.id || dropTarget.pos !== pos) setDropTarget({ id: node.id, pos });
                      }}
                      onDragLeave={() => {
                        if (dropTarget?.id === node.id) setDropTarget(null);
                      }}
                      onDrop={(e) => {
                        e.preventDefault();
                        if (dragId && dragId !== node.id) {
                          const pos = dropTarget?.id === node.id ? dropTarget.pos : 'after';
                          reorderByDrop(dragId, node.id, pos);
                        }
                        setDragId(null);
                        setDropTarget(null);
                      }}
                    >
                      <div className="pedal-head">
                        <span className="pedal-cat">{def.category}</span>
                        <label className="switch" title={node.enabled ? 'Activo' : 'En bypass'}>
                          <input type="checkbox" role="switch" checked={node.enabled} aria-label={`Activar ${def.name}`} onChange={(e) => toggleBypass(node.id, e.target.checked)} />
                          <span className="switch-track" aria-hidden="true" />
                        </label>
                      </div>
                      <button type="button" className="pedal-name" aria-pressed={isSel} onClick={() => setSelectedId(node.id)}>{def.name}</button>
                      <img className="pedal-art" src={pedalArtSrc(node.type, theme)} alt="" width="104" height="62" loading="lazy" />
                      <p className="pedal-summary">
                        {def.params.slice(0, 2).map((p) => `${p.label} ${formatParam(node.params[p.key] ?? p.default, p)}`).join(' · ')}
                      </p>
                      <span className="pedal-status">{node.enabled ? (fxModels[node.id] ? 'Modelo cargado' : '') : 'En bypass'}</span>
                      <div className="pedal-move">
                        <span
                          className="pedal-grip"
                          draggable
                          title="Arrastrar para reordenar"
                          aria-hidden="true"
                          onDragStart={(e) => {
                            e.dataTransfer.setData('text/plain', node.id);
                            e.dataTransfer.effectAllowed = 'move';
                            setDragId(node.id);
                          }}
                          onDragEnd={() => {
                            setDragId(null);
                            setDropTarget(null);
                          }}
                        >
                          ⠿
                        </span>
                        <button type="button" className="btn btn-ghost btn-sm btn-icon" disabled={i === 0} aria-label={`Mover ${def.name} a la izquierda`} onClick={() => moveEffect(node.id, -1)}>←</button>
                        <span className="move-pos">{i + 1}/{nodes.length}</span>
                        <button type="button" className="btn btn-ghost btn-sm btn-icon" disabled={i === nodes.length - 1} aria-label={`Mover ${def.name} a la derecha`} onClick={() => moveEffect(node.id, 1)}>→</button>
                      </div>
                    </li>
                  );
                })}
              </ol>
            )}
            <div className="chain-end" aria-hidden="true"><strong>OUT</strong><small>Salida</small></div>
          </div>
          <p className="hint">Haz clic en el nombre de un pedal para ajustar sus parámetros. Usa ← → para reordenar; el motor recibe los cambios al instante. Cambiar de tema solo cambia la piel y el catálogo de efectos firma, nunca tu cadena.</p>
        </section>

        <aside className="card rig-card inspector" aria-label="Inspector del pedal seleccionado">
          {selected ? (
            (() => {
              const def = EFFECT_DEFS[selected.type];
              const isModelEffect = selected.type === 'nam' || selected.type === 'ir';
              return (
                <>
                  <div className="inspector-top">
                    <span className="chip chip-accent">{def.category}</span>
                    <label className="switch" title={selected.enabled ? 'Activo' : 'En bypass'}>
                      <input type="checkbox" role="switch" checked={selected.enabled} aria-label={`Activar ${def.name}`} onChange={(e) => toggleBypass(selected.id, e.target.checked)} />
                      <span className="switch-track" aria-hidden="true" />
                    </label>
                  </div>
                  <img className="inspector-art" src={pedalArtSrc(selected.type, theme)} alt="" width="160" height="122" loading="lazy" />
                  <div>
                    <h2>{def.name}</h2>
                    <p className="hint">{def.desc}</p>
                  </div>
                  {isModelEffect && (
                    <div className="model-loader">
                      <input
                        ref={modelInputRef}
                        type="file"
                        accept={selected.type === 'nam' ? '.nam,application/json' : '.wav,audio/wav,audio/x-wav'}
                        hidden
                        onChange={(e) => void handleModelFile(e.target.files)}
                      />
                      {selectedModel ? (
                        <>
                          <div className="model-meta">
                            <strong>{selectedModel.name}</strong>
                            <small>{selectedModel.fileName}</small>
                            <span className="hint">{selectedModel.detail}</span>
                          </div>
                          <div className="rig-actions">
                            <button type="button" className="btn btn-secondary btn-sm" disabled={modelBusy} onClick={() => modelInputRef.current?.click()}>
                              {modelBusy ? 'Cargando…' : 'Cambiar archivo'}
                            </button>
                            <button type="button" className="btn btn-ghost btn-sm" onClick={() => void removeModel(selected.id)}>
                              Quitar modelo
                            </button>
                          </div>
                        </>
                      ) : (
                        <>
                          <p className="hint">
                            {selected.type === 'nam'
                              ? 'Sin modelo cargado: la señal pasa limpia. Carga un archivo .nam (WaveNet, LSTM, Linear, Sequential).'
                              : 'Sin IR cargado: la señal pasa limpia. Carga un WAV de respuesta de impulso (mono, hasta 4096 taps).'}
                          </p>
                          <button type="button" className="btn btn-primary btn-sm" disabled={modelBusy} onClick={() => modelInputRef.current?.click()}>
                            {modelBusy ? 'Cargando…' : selected.type === 'nam' ? 'Cargar modelo .nam' : 'Cargar IR .wav'}
                          </button>
                        </>
                      )}
                    </div>
                  )}
                  <div className="params">
                    {def.params.map((param) => {
                      const value = selected.params[param.key] ?? param.default;
                      return (
                        <label key={param.key} className="slider-field">
                          <span className="slider-top"><span>{param.label}</span><output>{formatParam(value, param)}</output></span>
                          <input
                            type="range"
                            min={param.min}
                            max={param.max}
                            step={param.step}
                            value={value}
                            onChange={(e) => changeParam(selected.id, param.key, Number(e.target.value))}
                          />
                        </label>
                      );
                    })}
                  </div>
                  <div className="inspector-foot">
                    <span className="hint">{selected.enabled ? 'Cambios en tiempo real' : 'En bypass: no procesa señal'}</span>
                    <button type="button" className="btn btn-ghost btn-sm" onClick={() => removeEffect(selected.id)}>Quitar efecto</button>
                  </div>
                </>
              );
            })()
          ) : (
            <div className="empty-state">
              <h2>Ajusta tu sonido</h2>
              <p>Añade un efecto a la cadena y selecciónalo para editar sus parámetros.</p>
            </div>
          )}
        </aside>
      </div>

      {presetsOpen && (
        <PresetsModal
          userPresets={userPresets}
          currentPreset={presetName}
          currentTheme={theme}
          currentNodes={nodes}
          onApply={applyPreset}
          onSaveCurrent={saveCurrentAsPreset}
          onRename={renameUserPreset}
          onDuplicate={duplicatePreset}
          onDelete={deleteUserPreset}
          onClose={() => setPresetsOpen(false)}
        />
      )}
    </div>
  );
}
