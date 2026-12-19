import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api';
import {
  EFFECT_DEFS,
  PEDAL_THEMES,
  allPresetOptions,
  formatParam,
  loadStoredRig,
  loadUserPresets,
  nodesFromAnyPreset,
  storeRig,
  themeForAnyPreset,
  toFxSpecs,
  type PedalThemeId,
  type RigNode,
} from '../lib/rig';

interface Props {
  onClose: () => void;
  onOpenRig: () => void;
  onNotify: (message: string) => void;
}

/** Modal de pedalboard rápido para ajustar el rig sin salir de Práctica.
 *  Comparte el rig con la vista Guitarra a través de localStorage (`mgh.rig.v1`). */
export default function QuickRigModal({ onClose, onOpenRig, onNotify }: Props) {
  const initial = useMemo(() => loadStoredRig(), []);
  const userPresets = useMemo(() => loadUserPresets(), []);
  const presetOptions = useMemo(() => allPresetOptions(userPresets), [userPresets]);
  const [presetName, setPresetName] = useState(initial.presetName);
  const [theme, setTheme] = useState<PedalThemeId>(initial.theme);
  const [nodes, setNodes] = useState<RigNode[]>(initial.nodes);
  const [selectedId, setSelectedId] = useState<string | null>(initial.nodes[0]?.id ?? null);
  const closeRef = useRef<HTMLButtonElement>(null);

  const selected = nodes.find((n) => n.id === selectedId) ?? nodes[0] ?? null;

  useEffect(() => {
    storeRig({ presetName, nodes, theme });
  }, [presetName, nodes, theme]);

  useEffect(() => {
    // Asegura que el motor tenga el mismo rig que la vista Guitarra.
    api.setFxChain(toFxSpecs(initial.nodes)).catch(() => undefined);
    closeRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function applyPreset(name: string) {
    const next = nodesFromAnyPreset(name, userPresets);
    setNodes(next);
    setPresetName(name);
    setSelectedId(next[0]?.id ?? null);
    const t = themeForAnyPreset(name, userPresets);
    if (t) setTheme(t);
    api.setFxChain(toFxSpecs(next)).catch((err) => onNotify(`No se pudo aplicar el preset: ${String(err)}`));
  }

  function toggleBypass(node: RigNode, enabled: boolean) {
    setNodes((prev) => prev.map((n) => (n.id === node.id ? { ...n, enabled } : n)));
    api.setFxBypass(node.id, enabled).catch((err) => onNotify(`No se pudo cambiar el bypass: ${String(err)}`));
  }

  function changeParam(nodeId: string, key: string, value: number) {
    setNodes((prev) => prev.map((n) => (n.id === nodeId ? { ...n, params: { ...n.params, [key]: value } } : n)));
    api.setFxParam(nodeId, key, value).catch((err) => onNotify(`No se pudo aplicar el parámetro: ${String(err)}`));
  }

  const selectedDef = selected ? EFFECT_DEFS[selected.type] : null;

  return (
    <div className="modal-overlay" role="presentation" onClick={onClose}>
      <div
        className="quick-rig card"
        role="dialog"
        aria-modal="true"
        aria-labelledby="quick-rig-title"
        onClick={(e) => e.stopPropagation()}
      >
        <header className="quick-rig-head">
          <div>
            <span className="eyebrow">Rig rápido</span>
            <h2 id="quick-rig-title">Pedalboard</h2>
          </div>
          <button ref={closeRef} type="button" className="btn btn-ghost btn-sm" onClick={onClose} aria-label="Cerrar pedalboard rápido">
            ✕ Cerrar
          </button>
        </header>

        <div className="quick-rig-tools">
          <label className="field field-inline">
            <span className="tool-label">Preset</span>
            <select className="select select-sm" value={presetOptions.some((p) => p.name === presetName) ? presetName : ''} onChange={(e) => applyPreset(e.target.value)}>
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
          </label>
          <label className="field field-inline">
            <span className="tool-label">Tema</span>
            <select className="select select-sm" value={theme} onChange={(e) => setTheme(e.target.value as PedalThemeId)}>
              {PEDAL_THEMES.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}
            </select>
          </label>
        </div>

        <div className="quick-rig-body">
          <div className="quick-rig-chain" role="list" aria-label="Pedales del rig">
            {nodes.length === 0 && <p className="hint">La cadena está vacía.</p>}
            {nodes.map((node, i) => {
              const def = EFFECT_DEFS[node.type];
              const isSel = selected?.id === node.id;
              return (
                <div key={node.id} role="listitem" className={`qr-pedal ${node.enabled ? '' : 'is-bypassed'} ${isSel ? 'is-selected' : ''}`}>
                  <button type="button" className="qr-pedal-select" aria-pressed={isSel} onClick={() => setSelectedId(node.id)}>
                    <span className="qr-pos">{i + 1}</span>
                    <span className="qr-name">{def.name}</span>
                  </button>
                  <label className="switch" title={node.enabled ? 'Activo' : 'En bypass'}>
                    <input type="checkbox" role="switch" checked={node.enabled} aria-label={`Activar ${def.name}`} onChange={(e) => toggleBypass(node, e.target.checked)} />
                    <span className="switch-track" aria-hidden="true" />
                  </label>
                </div>
              );
            })}
          </div>

          <div className="quick-rig-params">
            {selected && selectedDef ? (
              <>
                <div className="qr-param-head">
                  <h3>{selectedDef.name}</h3>
                  <span className="chip chip-accent">{selectedDef.category}</span>
                </div>
                <p className="hint">{selectedDef.desc}</p>
                {selectedDef.params.map((param) => {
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
                {(selected.type === 'nam' || selected.type === 'ir') && (
                  <p className="hint">Los modelos .nam / IR se cargan desde la vista Guitarra.</p>
                )}
              </>
            ) : (
              <p className="hint">Selecciona un pedal para ajustar sus parámetros.</p>
            )}
          </div>
        </div>

        <footer className="quick-rig-foot">
          <span className="hint">Los cambios se guardan y se aplican al motor al instante; la vista Guitarra los conserva.</span>
          <div className="rig-actions">
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => {
                onClose();
                onOpenRig();
              }}
            >
              Abrir pedalboard completo →
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
