import { useEffect, useMemo, useRef, useState } from 'react';
import { useModalFocus } from '../lib/useModalFocus';
import { useI18n } from '../lib/i18n';
import {
  PEDAL_THEMES,
  RIG_PRESETS,
  allPresetOptions,
  validatePresetName,
  type PedalThemeId,
  type RigNode,
  type UserRigPreset,
} from '../lib/rig';

interface Props {
  userPresets: UserRigPreset[];
  currentPreset: string;
  currentTheme: PedalThemeId;
  currentNodes: RigNode[];
  onApply: (name: string) => void;
  onSaveCurrent: (name: string) => void;
  onRename: (oldName: string, newName: string) => void;
  onDuplicate: (sourceName: string, newName: string) => void;
  onDelete: (name: string) => void;
  onClose: () => void;
}

type Action =
  | { mode: 'save'; value: string; error: string }
  | { mode: 'rename'; source: string; value: string; error: string }
  | { mode: 'duplicate'; source: string; value: string; error: string };

function themeName(id: PedalThemeId | undefined, t: (k: string) => string): string {
  if (!id) return t('Sin tema');
  return PEDAL_THEMES.find((t) => t.id === id)?.name ?? id;
}

export default function PresetsModal({
  userPresets,
  currentPreset,
  currentTheme,
  currentNodes,
  onApply,
  onSaveCurrent,
  onRename,
  onDuplicate,
  onDelete,
  onClose,
}: Props) {
  const { t } = useI18n();
  const [action, setAction] = useState<Action>({ mode: 'save', value: '', error: '' });
  const dialogRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const options = useMemo(() => allPresetOptions(userPresets), [userPresets]);
  const currentThemeName = PEDAL_THEMES.find((t) => t.id === currentTheme)?.name ?? currentTheme;

  useModalFocus(dialogRef, onClose);

  const actionSource = action.mode === 'save' ? '' : action.source;
  useEffect(() => {
    if (action.mode !== 'save') inputRef.current?.focus();
  }, [action.mode, actionSource]);

  function startRename(name: string) {
    setAction({ mode: 'rename', source: name, value: name, error: '' });
  }
  function startDuplicate(name: string) {
    setAction({ mode: 'duplicate', source: name, value: `${name} copia`, error: '' });
  }

  function submitAction(e: React.FormEvent) {
    e.preventDefault();
    if (action.mode === 'save') {
      const res = validatePresetName(action.value, userPresets);
      if (!res.ok) {
        setAction({ ...action, error: res.error });
        return;
      }
      onSaveCurrent(res.name);
      setAction({ mode: 'save', value: '', error: '' });
      return;
    }
    if (action.mode === 'rename') {
      const res = validatePresetName(action.value, userPresets, { allowExisting: action.source });
      if (!res.ok) {
        setAction({ ...action, error: res.error });
        return;
      }
      onRename(action.source, res.name);
      setAction({ mode: 'save', value: '', error: '' });
      return;
    }
    const res = validatePresetName(action.value, userPresets);
    if (!res.ok) {
      setAction({ ...action, error: res.error });
      return;
    }
    onDuplicate(action.source, res.name);
    setAction({ mode: 'save', value: '', error: '' });
  }

  function handleDelete(name: string) {
    if (!window.confirm(t('¿Eliminar el preset «{name}»?', { name: t(name) }))) return;
    onDelete(name);
    if (action.mode !== 'save' && action.source === name) {
      setAction({ mode: 'save', value: '', error: '' });
    }
  }

  return (
    <div className="modal-overlay" role="presentation" onClick={onClose}>
      <div
        ref={dialogRef}
        className="quick-rig presets-modal card"
        role="dialog"
        aria-modal="true"
        aria-labelledby="presets-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="quick-rig-head">
          <div>
            <span className="eyebrow">{t('Rig')}</span>
            <h2 id="presets-title">{t('Presets')}</h2>
          </div>
          <button type="button" className="btn btn-ghost btn-sm" onClick={onClose}>
            ✕ {t('Cerrar')}
          </button>
        </header>

        <form className="preset-save-form" onSubmit={submitAction}>
          {action.mode === 'save' && (
            <>
              <label className="field field-inline">
                <span className="tool-label">{t('Guardar rig actual como')}</span>
                <input
                  className="text-input"
                  type="text"
                  value={action.value}
                  maxLength={48}
                  placeholder={t('Mi preset')}
                  aria-label={t('Nombre del nuevo preset')}
                  onChange={(e) => setAction({ ...action, value: e.target.value, error: '' })}
                />
              </label>
              <button type="submit" className="btn btn-primary btn-sm">{t('Guardar')}</button>
              <span className="hint">
                {t('{nodes} pedales · tema {theme} · {factory} de fábrica + {own} tuyos', { nodes: currentNodes.length, theme: currentThemeName, factory: RIG_PRESETS.length, own: userPresets.length })}
              </span>
            </>
          )}
          {action.mode !== 'save' && (
            <>
              <label className="field field-inline">
                <span className="tool-label">
                  {action.mode === 'rename' ? t('Nuevo nombre para «{name}»', { name: t(action.source) }) : t('Nombre de la copia de «{name}»', { name: t(action.source) })}
                </span>
                <input
                  ref={inputRef}
                  className="text-input"
                  type="text"
                  value={action.value}
                  maxLength={48}
                  aria-label={action.mode === 'rename' ? t('Nuevo nombre del preset') : t('Nombre de la copia')}
                  onChange={(e) => setAction({ ...action, value: e.target.value, error: '' })}
                />
              </label>
              <button type="submit" className="btn btn-primary btn-sm">
                {action.mode === 'rename' ? t('Renombrar') : t('Duplicar')}
              </button>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => setAction({ mode: 'save', value: '', error: '' })}>
                Cancelar
              </button>
            </>
          )}
          {action.error && <span className="preset-error" role="alert">{t(action.error)}</span>}
        </form>

        <ul className="preset-list" aria-label={t('Presets disponibles')}>
          {options.map((opt) => {
            const isActive = opt.name === currentPreset;
            return (
              <li key={opt.name} className={`preset-row ${isActive ? 'is-active' : ''}`}>
                <div className="preset-info">
                  <strong>{t(opt.name)}</strong>
                  <small>
                    {t('{kind} · {count} pedales · tema {theme}', { kind: opt.factory ? t('Fábrica') : t('Usuario'), count: opt.nodeCount, theme: themeName(opt.theme, t) })}
                  </small>
                </div>
                <div className="preset-actions">
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    aria-pressed={isActive}
                    onClick={() => {
                      onApply(opt.name);
                      onClose();
                    }}
                  >
                    {isActive ? t('Activo') : t('Cargar')}
                  </button>
                  {!opt.factory && (
                    <>
                      <button type="button" className="btn btn-ghost btn-sm" onClick={() => startRename(opt.name)}>
                        Renombrar
                      </button>
                      <button type="button" className="btn btn-ghost btn-sm" onClick={() => handleDelete(opt.name)}>
                        Eliminar
                      </button>
                    </>
                  )}
                  <button type="button" className="btn btn-ghost btn-sm" onClick={() => startDuplicate(opt.name)}>
                    Duplicar
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}
