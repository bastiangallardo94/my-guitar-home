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
  storeRigSoon,
  themeForPreset,
  toFxSpecs,
  type EffectType,
  type PedalThemeId,
  type RigNode,
} from '../lib/rig';
import { loadAudioPrefs, storeAudioPrefsSoon } from '../lib/audioPrefs';
import PresetsModal from '../components/PresetsModal';
import AmpLibraryModal from '../components/AmpLibraryModal';
import { fetchAmpAsset, type AmpLibraryItem } from '../lib/ampLibrary';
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
import { useI18n } from '../lib/i18n';
import type { AudioDevices, AudioDiagnostics, EngineInfo, Levels, LoadedExtra, Song, TunerStatus } from '../types';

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
  const { t } = useI18n();
  const active = Math.round(Math.max(0, Math.min(1, value)) * BAR_COUNT);
  const pct = Math.round(value * 100);
  return (
    <div className="meter-block">
      <span className="meter-label">{label}</span>
      <div className="level-meter" role="img" aria-label={t('{label}: {pct} por ciento', { label, pct })}>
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
  const { t } = useI18n();
  const initialRig = useMemo(() => loadStoredRig(), []);
  const initialPrefs = useMemo(() => loadAudioPrefs(), []);
  const initialUserPresets = useMemo(() => loadUserPresets(), []);
  const [presetName, setPresetName] = useState(initialRig.presetName);
  const [nodes, setNodes] = useState<RigNode[]>(initialRig.nodes);
  const [theme, setTheme] = useState<PedalThemeId>(initialRig.theme);
  const [userPresets, setUserPresets] = useState<UserRigPreset[]>(initialUserPresets);
  const [presetsOpen, setPresetsOpen] = useState(false);
  const [ampLibOpen, setAmpLibOpen] = useState(false);
  const [ampBusyId, setAmpBusyId] = useState<string | null>(null);
  const [ampLibError, setAmpLibError] = useState('');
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
  const [inputChannel, setInputChannel] = useState(initialPrefs.inputChannel ?? 0);
  const [running, setRunning] = useState(false);
  const [info, setInfo] = useState<EngineInfo | null>(null);
  const [levels, setLevels] = useState<Levels>({ input: 0, output: 0 });
  const [channelLevels, setChannelLevels] = useState<number[]>([]);
  const [tuner, setTuner] = useState<TunerStatus>(EMPTY_TUNER);
  const [fxModels, setFxModels] = useState<Record<string, LoadedExtra>>({});
  const [modelBusy, setModelBusy] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [diag, setDiag] = useState<AudioDiagnostics | null>(null);
  const [diagBusy, setDiagBusy] = useState(false);
  const [diagTick, setDiagTick] = useState(0);
  const [toneOn, setToneOn] = useState(false);
  const runningRef = useRef(false);
  const modelInputRef = useRef<HTMLInputElement>(null);

  const selected = nodes.find((n) => n.id === selectedId) ?? nodes[0] ?? null;
  const presetOptions = useMemo(() => allPresetOptions(userPresets), [userPresets]);

  useEffect(() => {
    setAssignedName(currentSong ? presetForSong(currentSong.id) : null);
  }, [currentSong]);

  /* Persistencia y sincronización inicial con el backend */
  useEffect(() => {
    storeRigSoon({ presetName, nodes, theme });
  }, [presetName, nodes, theme]);

  useEffect(() => {
    if (!allowedTypes.includes(addType)) setAddType(allowedTypes[0]);
  }, [allowedTypes, addType]);

  useEffect(() => {
    storeAudioPrefsSoon({ input, output, inputGain: inputGain / 100, masterGain: masterGain / 100, inputChannel });
  }, [input, output, inputGain, masterGain, inputChannel]);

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
          if (savedName) {
            if (list.includes(savedName)) return savedName;
            const lower = savedName.toLowerCase();
            // Migra nombres antiguos/ambiguos (p. ej. «Scarlett 2i2 4th Gen» →
            // «Scarlett 2i2 4th Gen, USB Audio») y dispositivos virtuales antiguos.
            const match = list.find((name) => {
              const nl = name.toLowerCase();
              return nl === lower || nl.startsWith(`${lower},`) || nl.startsWith(lower) || lower.startsWith(nl);
            });
            if (match) return match;
            if (lower.includes('default')) {
              if (fallback && list.includes(fallback)) return fallback;
              const defMatch = list.find((name) => name.toLowerCase().includes('default audio device'));
              if (defMatch) return defMatch;
            }
          }
          if (fallback && list.includes(fallback)) return fallback;
          return list[0] || '';
        };
        setInput(pick(saved.input, dev.inputs, dev.defaultInput));
        setOutput(pick(saved.output, dev.outputs, dev.defaultOutput));
        const savedChannel = Math.min(7, Math.max(0, Math.floor(saved.inputChannel ?? 0)));
        setInputChannel(savedChannel);
        void api.setInputChannel(savedChannel).catch(() => undefined);
        if (status.running) {
          setInfo(status);
          setRunning(true);
          if (status.inputDevice) setInput(status.inputDevice);
          if (status.outputDevice) setOutput(status.outputDevice);
        }
        await api.setFxChain(toFxSpecs(initialRig.nodes));
        const loadedModels = await api.listFxModels().catch(() => null);
        if (!cancelled && loadedModels) {
          const loadedMap: Record<string, LoadedExtra> = {};
          for (const m of loadedModels) loadedMap[m.id] = m;
          setFxModels(loadedMap);
        }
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
      if (document.hidden) return;
      try {
        const m = await api.audioMeters();
        setLevels((prev) => ({
          input: Math.max(m.levels.input, prev.input * 0.8),
          output: Math.max(m.levels.output, prev.output * 0.8),
        }));
        setTuner(m.tuner);
        setChannelLevels(m.inputChannelLevels ?? []);
      } catch {
        /* noop */
      }
    }, 100);
    return () => {
      window.clearInterval(id);
    };
  }, [running]);

  useEffect(() => {
    // El afinador nativo solo se activa mientras la vista Guitarra está abierta.
    void api.setTunerEnabled(true).catch(() => undefined);
    return () => {
      void api.setTunerEnabled(false).catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    setDiagBusy(true);
    api
      .audioDiagnostics(input || undefined, output || undefined)
      .then((d) => {
        if (!cancelled) setDiag(d);
      })
      .catch(() => undefined)
      .finally(() => {
        if (!cancelled) setDiagBusy(false);
      });
    return () => {
      cancelled = true;
    };
  }, [input, output, running, diagTick]);

  async function toggleTestTone() {
    const next = !toneOn;
    try {
      await api.setTestTone(next);
      setToneOn(next);
      onNotify(t(next ? 'Tono de prueba activado (440 Hz).' : 'Tono de prueba desactivado.'));
    } catch (err) {
      onNotify(t('No se pudo cambiar el tono de prueba: {err}', { err: String(err) }));
    }
  }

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
    api.setFxChain(toFxSpecs(next)).catch((err) => setError(t('No se pudo aplicar la cadena: {err}', { err: String(err) })));
  }

  function applyPreset(name: string) {
    const next = nodesFromAnyPreset(name, userPresets);
    setSelectedId(next[0]?.id ?? null);
    setNodes(next);
    setPresetName(name);
    const presetTheme = themeForAnyPreset(name, userPresets);
    if (presetTheme) setTheme(presetTheme);
    api.setFxChain(toFxSpecs(next)).catch((err) => setError(t('No se pudo aplicar el preset: {err}', { err: String(err) })));
  }

  function saveCurrentAsPreset(name: string) {
    const preset = makeUserPreset(name, nodes, theme);
    const next = [...userPresets, preset];
    setUserPresets(next);
    storeUserPresets(next);
    setPresetName(name);
    onNotify(t('Preset «{name}» guardado.', { name }));
  }

  function renameUserPreset(oldName: string, newName: string) {
    const next = userPresets.map((p) => (p.name === oldName ? { ...p, name: newName } : p));
    setUserPresets(next);
    storeUserPresets(next);
    if (presetName === oldName) setPresetName(newName);
    onNotify(t('Preset renombrado a «{name}».', { name: newName }));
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
    onNotify(t('Preset duplicado como «{name}».', { name: newName }));
  }

  function deleteUserPreset(name: string) {
    const next = userPresets.filter((p) => p.name !== name);
    setUserPresets(next);
    storeUserPresets(next);
    if (presetName === name) setPresetName('Personalizado');
    onNotify(t('Preset «{name}» eliminado.', { name }));
  }

  function toggleSongAssignment() {
    if (!currentSong) return;
    if (assignedName) {
      assignPresetToSong(currentSong.id, null);
      setAssignedName(null);
      onNotify(t('Rig desasignado de «{name}».', { name: currentSong.title }));
    } else if (presetName !== 'Personalizado') {
      assignPresetToSong(currentSong.id, presetName);
      setAssignedName(presetName);
      onNotify(t('Rig «{rig}» asignado a «{song}».', { rig: presetName, song: currentSong.title }));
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
    api.setFxBypass(id, enabled).catch((err) => setError(t('No se pudo cambiar el bypass: {err}', { err: String(err) })));
  }

  function changeParam(id: string, key: string, value: number) {
    setNodes((prev) => prev.map((n) => (n.id === id ? { ...n, params: { ...n.params, [key]: value } } : n)));
    api.setFxParam(id, key, value).catch((err) => setError(t('No se pudo aplicar el parámetro: {err}', { err: String(err) })));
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
      onNotify(node.type === 'nam' ? t('Modelo NAM cargado: {name}', { name: info.name }) : t('IR cargado: {name}', { name: info.name }));
    } catch (err) {
      setError(t('No se pudo cargar el archivo: {err}', { err: String(err) }));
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
      onNotify(t('Modelo quitado.'));
    } catch (err) {
      setError(t('No se pudo quitar el modelo: {err}', { err: String(err) }));
    }
  }

  async function applyAmpLibraryItem(item: AmpLibraryItem) {
    if (ampBusyId) return;
    setAmpBusyId(item.id);
    setAmpLibError('');
    try {
      const [ampBytes, irBytes] = await Promise.all([fetchAmpAsset(item.amp), fetchAmpAsset(item.ir)]);
      let ampNode = (selected?.type === 'nam' ? selected : undefined) ?? nodes.find((n) => n.type === 'nam');
      let irNode = (selected?.type === 'ir' ? selected : undefined) ?? nodes.find((n) => n.type === 'ir');
      // Al cargar un ampli + IR de la biblioteca, evita apilar el Amp/Cab
      // genéricos (se desactivan, sin borrarlos por si el usuario los quiere).
      let next = nodes.map((n) =>
        n.type === 'amp' || n.type === 'cab' ? { ...n, enabled: false } : n,
      );
      const added: RigNode[] = [];
      if (!ampNode) {
        ampNode = makeNode('nam');
        added.push(ampNode);
      }
      if (!irNode) {
        irNode = makeNode('ir');
        added.push(irNode);
      }
      if (added.length > 0) {
        const ambient = new Set(['delay', 'reverb', 'chorus', 'phaser', 'flanger', 'tremolo']);
        let insertAt = next.findIndex((n) => ambient.has(n.type));
        if (insertAt < 0) insertAt = next.length;
        next = [...next.slice(0, insertAt), ...added, ...next.slice(insertAt)];
      }
      const nextWithEnabled = next.map((n) => {
        if (n.id === ampNode!.id) {
          return { ...n, enabled: true, params: { ...n.params, input: 0, level: item.levelDb ?? 0, mix: 100 } };
        }
        if (n.id === irNode!.id) {
          return { ...n, enabled: true, params: { ...n.params, mix: 100, level: 0 } };
        }
        return n;
      });
      setNodes(nextWithEnabled);
      setPresetName('Personalizado');
      setSelectedId(ampNode.id);
      await api.setFxChain(toFxSpecs(nextWithEnabled));
      const [ampInfo, irInfo] = await Promise.all([
        api.loadFxNam(ampNode.id, `${item.id}.nam`, ampBytes),
        api.loadFxIr(irNode.id, `${item.irId}.wav`, irBytes),
      ]);
      setFxModels((prev) => ({ ...prev, [ampNode!.id]: ampInfo, [irNode!.id]: irInfo }));
      setAmpLibOpen(false);
      onNotify(t('Ampli cargado: {name} + {ir}', { name: item.name, ir: item.irName }));
    } catch (err) {
      setAmpLibError(t('No se pudo cargar el ampli: {err}', { err: String(err) }));
    } finally {
      setAmpBusyId(null);
    }
  }

  function changeInputChannel(value: number) {
    setInputChannel(value);
    void api.setInputChannel(value).catch(() => undefined);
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
    setToneOn(false);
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
      setDiagTick((v) => v + 1);
    }
  }

  async function stopEngine() {
    try {
      await api.stopAudio();
    } catch (err) {
      onNotify(t('No se pudo detener el motor: {err}', { err: String(err) }));
    }
    setRunning(false);
    setToneOn(false);
    setLevels({ input: 0, output: 0 });
    setChannelLevels([]);
    setTuner(EMPTY_TUNER);
    setInfo((prev) => (prev ? { ...prev, running: false } : prev));
    setDiagTick((v) => v + 1);
  }

  const selectedModel = selected ? fxModels[selected.id] : undefined;
  const tunerCents = Math.max(-50, Math.min(50, tuner.cents));
  const tunerLabel = tuner.active ? `${tuner.note}${tuner.octave}` : '—';
  const diagErrors = diag?.checks.filter((c) => c.status === 'error').length ?? 0;
  const diagWarns = diag?.checks.filter((c) => c.status === 'warn').length ?? 0;
  const diagStatus = diagErrors > 0 ? 'error' : diagWarns > 0 ? 'warn' : 'ok';

  return (
    <div className="view-inner">
      <header className="view-head">
        <div>
          <span className="eyebrow">{t('Estudio')}</span>
          <h1>{t('Tu guitarra')}</h1>
          <p className="subtitle">{t('Motor de audio nativo (CPAL) con tu pedalboard en tiempo real: la señal de tu guitarra entra, pasa por la cadena de efectos DSP (incluidos modelos NAM e IR reales) y sale por tu dispositivo de salida.')}</p>
        </div>
      </header>

      {error && <div className="banner-error" role="alert">{t(error)}</div>}

      <section className="card rig-card engine-card" aria-labelledby="engine-title">
        <div className="engine-head">
          <h2 id="engine-title">{t('Motor de audio y entrada')}</h2>
          <span className={`status-pill ${running ? 'on' : ''}`}>{running ? t('● Motor activo') : t('○ Motor detenido')}</span>
        </div>
        <div className="engine-grid">
          <div className="engine-col">
            <label className="field">
              <span>{t('Entrada de guitarra')}</span>
              <select className="select" value={input} disabled={running} onChange={(e) => setInput(e.target.value)}>
                {(!devices || devices.inputs.length === 0) && <option value="">{t('Sin entradas detectadas')}</option>}
                {devices?.inputs.map((name) => <option key={name} value={name}>{name}{name === devices.defaultInput ? ` (${t('predeterminado')})` : ''}</option>)}
              </select>
            </label>
            <label className="field">
              <span>{t('Salida de audio')}</span>
              <select className="select" value={output} disabled={running} onChange={(e) => setOutput(e.target.value)}>
                {(!devices || devices.outputs.length === 0) && <option value="">{t('Sin salidas detectadas')}</option>}
                {devices?.outputs.map((name) => <option key={name} value={name}>{name}{name === devices.defaultOutput ? ` (${t('predeterminado')})` : ''}</option>)}
              </select>
            </label>
            <div className="rig-actions">
              {running ? (
                <button type="button" className="btn btn-secondary" onClick={() => void stopEngine()}>{t('Detener motor')}</button>
              ) : (
                <button type="button" className="btn btn-primary" disabled={busy || !input || !output} onClick={() => void startEngine()}>
                  {busy ? t('Abriendo audio…') : t('Iniciar audio')}
                </button>
              )}
              <span className="hint">
                {running && info
                  ? t('{rate} · entrada {in} can · salida {out} can', {
                      rate: info.sampleRate ? `${info.sampleRate / 1000} kHz` : '',
                      in: info.inputChannels ?? '?',
                      out: info.outputChannels ?? '?',
                    })
                  : t('Entrada y salida deben compartir frecuencia de muestreo (48 kHz recomendado).')}
              </span>
            </div>
          </div>
          <div className="engine-col">
            <div className="gain-row">
              <label className="slider-field">
                <span className="slider-top"><span>{t('Ganancia de entrada')}</span><output>{inputGain} %</output></span>
                <input type="range" min="0" max="200" step="5" value={inputGain} onChange={(e) => changeInputGain(Number(e.target.value))} />
              </label>
              <label className="slider-field">
                <span className="slider-top"><span>{t('Volumen de salida')}</span><output>{masterGain} %</output></span>
                <input type="range" min="0" max="100" step="5" value={masterGain} onChange={(e) => changeMasterGain(Number(e.target.value))} />
              </label>
            </div>
            <div className="meters-row">
              <Meter value={levels.input} label={t('Entrada')} />
              <Meter value={levels.output} label={t('Salida')} />
            </div>
            <div className="tuner" aria-label={t('Afinador')}>
              <div className="tuner-note" title={t('Nota detectada')}>{tunerLabel}</div>
              <div className="tuner-body">
                <div className="tuner-scale" aria-hidden="true">
                  <span className="tuner-center" />
                  <span className="tuner-needle" style={{ left: `${50 + tunerCents}%` }} />
                </div>
                <span className="hint">
                  {tuner.active
                    ? t('{cents} cents · {freq} Hz · A4 = 440 Hz', {
                        cents: `${tuner.cents >= 0 ? '+' : ''}${tuner.cents.toFixed(0)}`,
                        freq: tuner.frequency.toFixed(1),
                      })
                    : running
                      ? t('Afinador: toca una cuerda…')
                      : t('Afinador: inicia el motor para afinar')}
                </span>
              </div>
            </div>
            <p className="hint">{t('Usa auriculares para evitar acoples. Si no escuchas nada, revisa que la interfaz y la salida usen la misma frecuencia y que el monitoreo directo de la Scarlett no esté duplicando la señal.')}</p>
          </div>
        </div>
      </section>

      <section className="card rig-card diag-card" aria-labelledby="diag-title">
        <div className="engine-head">
          <h2 id="diag-title">{t('Diagnóstico de conexión')}</h2>
          <span className={`status-pill diag-pill ${diagStatus}`}>
            {diagStatus === 'error' ? t('Hay errores') : diagStatus === 'warn' ? t('Hay avisos') : t('Todo listo')}
          </span>
        </div>
        {diag ? (
          <>
            <p className="hint">
              {t('Host de audio: {host} · Entrada: {in} · Salida: {out}', {
                host: diag.host,
                in: diag.inputDevice || t('predeterminado'),
                out: diag.outputDevice || t('predeterminado'),
              })}
            </p>
            <ul className="diag-list">
              {diag.checks.map((c) => (
                <li key={c.id} className={`diag-item diag-${c.status}`}>
                  <span className={`status-dot ${c.status === 'ok' ? 'ok' : c.status === 'error' ? 'bad' : 'warn'}`} aria-hidden="true" />
                  <div>
                    <strong>{t(c.title)}</strong>
                    <span>{t(c.detail)}</span>
                    {c.hint && <small>{t(c.hint)}</small>}
                  </div>
                </li>
              ))}
            </ul>
            <div className="diag-live">
              <div className="diag-signal">
                <strong>{t('Señal de entrada')}</strong>
                <Meter value={levels.input} label={t('Entrada')} />
                <span className="hint">
                  {running
                    ? levels.input > 0.02
                      ? t('Señal detectada ({pct} %)', { pct: Math.round(levels.input * 100) })
                      : t('Sin señal: toca la guitarra y revisa entrada, ganancia e interruptor INST.')
                    : t('Inicia el audio para ver la señal.')}
                </span>
                {running && (() => {
                  const channels = Math.min(8, Math.max(2, diag.inputChannels ?? 2));
                  const other = channelLevels.findIndex((v, i) => i < channels && i !== inputChannel && v > 0.04);
                  if ((channelLevels[inputChannel] ?? 0) <= 0.02 && other >= 0) {
                    return (
                      <div className="diag-suggestion" role="status">
                        <span>{t('Hay señal en el Canal {n}.', { n: other + 1 })}</span>
                        <button type="button" className="btn btn-secondary btn-sm" onClick={() => changeInputChannel(other)}>
                          {t('Usar Canal {n}', { n: other + 1 })}
                        </button>
                      </div>
                    );
                  }
                  return null;
                })()}
              </div>
              <div className="rig-actions diag-actions">
                <button type="button" className="btn btn-secondary btn-sm" disabled={diagBusy} onClick={() => setDiagTick((v) => v + 1)}>
                  {diagBusy ? t('Comprobando…') : t('Actualizar diagnóstico')}
                </button>
                <button type="button" className="btn btn-secondary btn-sm" disabled={!running} aria-pressed={toneOn} onClick={() => void toggleTestTone()}>
                  {toneOn ? t('Detener tono de prueba') : t('Probar salida (440 Hz)')}
                </button>
              </div>
            </div>
            <div className="diag-channels-block">
              <label className="field diag-channel-field">
                <span>{t('Canal de entrada')}</span>
                <select
                  className="select select-sm"
                  value={inputChannel}
                  onChange={(e) => changeInputChannel(Number(e.target.value))}
                  aria-label={t('Canal de entrada')}
                >
                  {Array.from({ length: Math.min(8, Math.max(1, diag.inputChannels ?? 1)) }, (_, i) => (
                    <option key={i} value={i}>{t('Canal {n}', { n: i + 1 })}</option>
                  ))}
                </select>
              </label>
              <div className="diag-channels" role="group" aria-label={t('Niveles por canal de entrada')}>
                {Array.from({ length: Math.min(8, Math.max(2, diag.inputChannels ?? 2)) }, (_, i) => {
                  const value = channelLevels[i] ?? 0;
                  return (
                    <button
                      key={i}
                      type="button"
                      className={`diag-channel ${i === inputChannel ? 'active' : ''}`}
                      aria-pressed={i === inputChannel}
                      onClick={() => changeInputChannel(i)}
                      title={t('Usar Canal {n}', { n: i + 1 })}
                    >
                      <span>{t('Canal {n}', { n: i + 1 })}</span>
                      <span className="diag-channel-meter"><i style={{ width: `${Math.min(100, Math.round(value * 100))}%` }} /></span>
                      <small>{Math.round(value * 100)} %</small>
                    </button>
                  );
                })}
              </div>
            </div>
          </>
        ) : (
          <p className="hint">{t('Comprobando conexión…')}</p>
        )}
      </section>

      <div className="rig-grid board-layout" data-pedal-theme={theme}>
        <section className="card rig-card board-card" aria-labelledby="fx-title">
          <div className="board-head">
            <div>
              <h2 id="fx-title">{t('Cadena de efectos')}</h2>
              <p className="hint">{t('Señal en serie: entrada → pedales → salida. Los cambios se aplican en tiempo real al motor.')}</p>
            </div>
            <div className="board-tools">
              <label className="tool-label" htmlFor="rig-theme">{t('Tema')}</label>
              <select
                id="rig-theme"
                className="select select-sm"
                value={theme}
                onChange={(e) => setTheme(e.target.value as PedalThemeId)}
                title={t(PEDAL_THEMES.find((th) => th.id === theme)?.desc ?? '')}
              >
                {PEDAL_THEMES.map((th) => <option key={th.id} value={th.id}>{th.name}</option>)}
              </select>
              <label className="tool-label" htmlFor="rig-preset">{t('Preset')}</label>
              <select id="rig-preset" className="select select-sm" value={presetOptions.some((p) => p.name === presetName) ? presetName : ''} onChange={(e) => applyPreset(e.target.value)}>
                {!presetOptions.some((p) => p.name === presetName) && <option value="">{t('Personalizado')}</option>}
                <optgroup label={t('Fábrica')}>
                  {presetOptions.filter((p) => p.factory).map((p) => <option key={p.name} value={p.name}>{t(p.name)}</option>)}
                </optgroup>
                {presetOptions.some((p) => !p.factory) && (
                  <optgroup label={t('Mis presets')}>
                    {presetOptions.filter((p) => !p.factory).map((p) => <option key={p.name} value={p.name}>{t(p.name)}</option>)}
                  </optgroup>
                )}
              </select>
              <button type="button" className="btn btn-secondary btn-sm" onClick={() => setPresetsOpen(true)}>{t('Presets…')}</button>
              <button type="button" className="btn btn-secondary btn-sm amp-lib-open" onClick={() => { setAmpLibError(''); setAmpLibOpen(true); }}>
                {t('Amplis (20)')}
              </button>
              <label className="tool-label" htmlFor="rig-add">{t('Añadir')}</label>
              <select id="rig-add" className="select select-sm" value={addType} onChange={(e) => setAddType(e.target.value as EffectType)}>
                {allowedTypes.map((ty) => <option key={ty} value={ty}>{t(EFFECT_DEFS[ty].name)}</option>)}
              </select>
              <button type="button" className="btn btn-primary btn-sm" onClick={addEffect}>{t('+ Añadir')}</button>
            </div>
          </div>

          {currentSong && (
            <div className="assign-bar" aria-label={t('Asignación de rig a la canción')}>
              <span className="hint">
                {t('Canción actual:')} <strong>{currentSong.title}</strong>
              </span>
              {assignedName ? (
                <>
                  <span className="chip chip-ok">{t('Rig asignado: {name}', { name: t(assignedName ?? '') })}</span>
                  <button type="button" className="btn btn-ghost btn-sm" onClick={toggleSongAssignment}>{t('Quitar asignación')}</button>
                </>
              ) : (
                <>
                  <span className="chip">{t('Sin rig asignado')}</span>
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    disabled={presetName === 'Personalizado'}
                    title={presetName === 'Personalizado' ? t('Guarda el rig como preset para poder asignarlo') : t('Asignar «{name}» a esta canción', { name: presetName })}
                    onClick={toggleSongAssignment}
                  >
                    {t('Asignar preset actual')}
                  </button>
                </>
              )}
            </div>
          )}

          <div className="chain-scroll">
            <div className="chain-end" aria-hidden="true"><strong>IN</strong><small>{t('Entrada')}</small></div>
            {nodes.length === 0 ? (
              <div className="chain-empty">{t('Cadena vacía. Añade un efecto desde la barra superior.')}</div>
            ) : (
              <ol className="chain" aria-label={t('Cadena de efectos en orden de señal')}>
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
                        <span className="pedal-cat">{t(def.category)}</span>
                        <label className="switch" title={node.enabled ? t('Activo') : t('En bypass')}>
                          <input type="checkbox" role="switch" checked={node.enabled} aria-label={t('Activar {name}', { name: t(def.name) })} onChange={(e) => toggleBypass(node.id, e.target.checked)} />
                          <span className="switch-track" aria-hidden="true" />
                        </label>
                      </div>
                      <button type="button" className="pedal-name" aria-pressed={isSel} onClick={() => setSelectedId(node.id)}>{t(def.name)}</button>
                      <img className="pedal-art" src={pedalArtSrc(node.type, theme)} alt="" width="104" height="62" loading="lazy" />
                      <p className="pedal-summary">
                        {def.params.slice(0, 2).map((p) => `${t(p.label)} ${formatParam(node.params[p.key] ?? p.default, p)}`).join(' · ')}
                      </p>
                      <span className="pedal-status">{node.enabled ? (fxModels[node.id] ? t('Modelo cargado') : '') : t('En bypass')}</span>
                      <div className="pedal-move">
                        <span
                          className="pedal-grip"
                          draggable
                          title={t('Arrastrar para reordenar')}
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
                        <button type="button" className="btn btn-ghost btn-sm btn-icon" disabled={i === 0} aria-label={t('Mover {name} a la izquierda', { name: t(def.name) })} onClick={() => moveEffect(node.id, -1)}>←</button>
                        <span className="move-pos">{i + 1}/{nodes.length}</span>
                        <button type="button" className="btn btn-ghost btn-sm btn-icon" disabled={i === nodes.length - 1} aria-label={t('Mover {name} a la derecha', { name: t(def.name) })} onClick={() => moveEffect(node.id, 1)}>→</button>
                      </div>
                    </li>
                  );
                })}
              </ol>
            )}
            <div className="chain-end" aria-hidden="true"><strong>OUT</strong><small>{t('Salida')}</small></div>
          </div>
          <p className="hint">{t('Haz clic en el nombre de un pedal para ajustar sus parámetros. Usa ← → para reordenar; el motor recibe los cambios al instante. Cambiar de tema solo cambia la piel y el catálogo de efectos firma, nunca tu cadena.')}</p>
        </section>

        <aside className="card rig-card inspector" aria-label={t('Inspector del pedal seleccionado')}>
          {selected ? (
            (() => {
              const def = EFFECT_DEFS[selected.type];
              const isModelEffect = selected.type === 'nam' || selected.type === 'ir';
              return (
                <>
                  <div className="inspector-top">
                    <span className="chip chip-accent">{t(def.category)}</span>
                    <label className="switch" title={selected.enabled ? t('Activo') : t('En bypass')}>
                      <input type="checkbox" role="switch" checked={selected.enabled} aria-label={t('Activar {name}', { name: t(def.name) })} onChange={(e) => toggleBypass(selected.id, e.target.checked)} />
                      <span className="switch-track" aria-hidden="true" />
                    </label>
                  </div>
                  <img className="inspector-art" src={pedalArtSrc(selected.type, theme)} alt="" width="160" height="122" loading="lazy" />
                  <div>
                    <h2>{t(def.name)}</h2>
                    <p className="hint">{t(def.desc)}</p>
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
                              {modelBusy ? t('Cargando…') : t('Cambiar archivo')}
                            </button>
                            <button type="button" className="btn btn-ghost btn-sm" onClick={() => void removeModel(selected.id)}>
                              {t('Quitar modelo')}
                            </button>
                          </div>
                        </>
                      ) : (
                        <>
                          <p className="hint">
                            {selected.type === 'nam'
                              ? t('Sin modelo cargado: la señal pasa limpia. Carga un archivo .nam (WaveNet, LSTM, Linear, Sequential).')
                              : t('Sin IR cargado: la señal pasa limpia. Carga un WAV de respuesta de impulso (mono, hasta 4096 taps).')}
                          </p>
                          <div className="rig-actions">
                            <button type="button" className="btn btn-primary btn-sm" disabled={modelBusy} onClick={() => modelInputRef.current?.click()}>
                              {modelBusy ? t('Cargando…') : selected.type === 'nam' ? t('Cargar modelo .nam') : t('Cargar IR .wav')}
                            </button>
                            <button type="button" className="btn btn-secondary btn-sm" onClick={() => { setAmpLibError(''); setAmpLibOpen(true); }}>
                              {t('Elegir de biblioteca')}
                            </button>
                          </div>
                        </>
                      )}
                    </div>
                  )}
                  <div className="params">
                    {def.params.map((param) => {
                      const value = selected.params[param.key] ?? param.default;
                      return (
                        <label key={param.key} className="slider-field">
                          <span className="slider-top"><span>{t(param.label)}</span><output>{formatParam(value, param)}</output></span>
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
                    <span className="hint">{selected.enabled ? t('Cambios en tiempo real') : t('En bypass: no procesa señal')}</span>
                    <button type="button" className="btn btn-ghost btn-sm" onClick={() => removeEffect(selected.id)}>{t('Quitar efecto')}</button>
                  </div>
                </>
              );
            })()
          ) : (
            <div className="empty-state">
              <h2>{t('Ajusta tu sonido')}</h2>
              <p>{t('Añade un efecto a la cadena y selecciónalo para editar sus parámetros.')}</p>
            </div>
          )}
        </aside>
      </div>

      {ampLibOpen && (
        <AmpLibraryModal
          busyId={ampBusyId}
          error={ampLibError}
          onSelect={(item) => void applyAmpLibraryItem(item)}
          onClose={() => setAmpLibOpen(false)}
        />
      )}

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
